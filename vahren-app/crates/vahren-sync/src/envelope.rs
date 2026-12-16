//! End-to-End Encrypted Blind-Relay Delta Sync Envelope & Causal-Frontier Journal Merge.
//!
//! Security & sovereignty invariants:
//! 1. **Travel Decoy NEVER syncs:** `SyncKeyMaterial::derive_from_unlocked` rejects `VaultMode::Decoy`
//!    so coercion decoys leave zero cloud footprint.
//! 2. **Strict `INCINERATE` vs `BEQUEATH` stream isolation:** `InnerHearth` sync keys & opaque
//!    `stream_id` derive strictly from `primary_root`; `FamilyEstate` sync keys & `stream_id`
//!    derive strictly from `secondary_root` (`EstateRoot`). Heirs recovering 3-of-5 shards can
//!    decrypt synced `FamilyEstate` frames from a relay while `InnerHearth` frames fail Poly1305.
//! 3. **Uniform 4 KiB Padded Frames + Hash-Chain Anti-Rollback:** Every `UniformSyncFrame` is
//!    padded to an exact multiple of 4096 bytes (+ 16B Poly1305 tag) with AAD binding
//!    `(stream_id, seq, prev_frame_hash)` so a malicious relay cannot drop, reorder, splice, or
//!    roll back history undetected.
//! 4. **Order-Independent Causal-Frontier Merge:** Materialized record state is computed as a pure
//!    deterministic function of the unordered set of received deltas — causal ancestors arriving out
//!    of order never create phantom conflicts, and concurrent offline edits (including edits racing
//!    with a `SoftDelete`) never silently drop user writing regardless of arrival order.

use std::collections::{BTreeMap, BTreeSet};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::RngCore;
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use vahren_vault::crypto::{UnlockedKeys, VaultMode, pad_payload_bucket, unpad_payload};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// Fixed padding bucket for every encrypted sync frame sent to a blind relay (4 KiB).
pub const SYNC_FRAME_BUCKET: usize = 4096;

/// Genesis parent hash for `seq == 1` of any sync stream.
pub const GENESIS_CHAIN_HASH: [u8; 32] = [0u8; 32];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncScope {
    /// Private journal stream derived strictly from `InnerHearthRoot` (`INCINERATE`).
    InnerHearth,
    /// Family & Life stream derived strictly from `EstateRoot` (`BEQUEATH`).
    FamilyEstate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncError {
    DecoySyncForbidden,
    InvalidChainLink { expected_seq: u64, got_seq: u64 },
    ParentHashMismatch,
    FrameHashMismatch,
    AuthenticationFailed,
    SerializationError(String),
}

/// Isolated sync encryption keys & opaque relay stream IDs derived from `UnlockedKeys`.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct SyncKeyMaterial {
    inner_hearth_key: [u8; 32],
    inner_hearth_stream_id: [u8; 32],
    family_estate_key: [u8; 32],
    family_estate_stream_id: [u8; 32],
}

impl SyncKeyMaterial {
    /// Derives isolated sync streams strictly for `VaultMode::Real`.
    /// Travel Decoy vaults are structurally barred from syncing.
    pub fn derive_from_unlocked(keys: &UnlockedKeys) -> Result<Self, SyncError> {
        if keys.mode != VaultMode::Real {
            return Err(SyncError::DecoySyncForbidden);
        }
        Ok(Self {
            inner_hearth_key: derive_domain_key(
                &keys.primary_root,
                b"VAHREN-SYNC-KEY-v1|inner-hearth",
            ),
            inner_hearth_stream_id: derive_domain_key(
                &keys.primary_root,
                b"VAHREN-SYNC-STREAM-v1|inner-hearth",
            ),
            family_estate_key: derive_domain_key(
                &keys.secondary_root,
                b"VAHREN-SYNC-KEY-v1|family-estate",
            ),
            family_estate_stream_id: derive_domain_key(
                &keys.secondary_root,
                b"VAHREN-SYNC-STREAM-v1|family-estate",
            ),
        })
    }

    /// Derives ONLY the `FamilyEstate` sync key & stream ID from a reconstructed 3-of-5
    /// `EstateRoot` (posthumous heir recovery path — zero access to `InnerHearth`).
    pub fn derive_estate_only(estate_root: &[u8; 32]) -> ([u8; 32], [u8; 32]) {
        (
            derive_domain_key(estate_root, b"VAHREN-SYNC-KEY-v1|family-estate"),
            derive_domain_key(estate_root, b"VAHREN-SYNC-STREAM-v1|family-estate"),
        )
    }

    pub fn key_and_stream(&self, scope: SyncScope) -> (&[u8; 32], &[u8; 32]) {
        match scope {
            SyncScope::InnerHearth => (&self.inner_hearth_key, &self.inner_hearth_stream_id),
            SyncScope::FamilyEstate => (&self.family_estate_key, &self.family_estate_stream_id),
        }
    }
}

/// Encrypted plaintext delta inside a [`UniformSyncFrame`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncDelta {
    pub device_id: String,
    pub record_id: String,
    pub lamport_ts: u64,
    pub base_rev_hash: Option<String>,
    pub op: DeltaOp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DeltaOp {
    UpsertEntry {
        title: String,
        body: String,
        tags: Vec<String>,
        updated_at: u64,
    },
    SoftDelete {
        deleted_at: u64,
    },
}

/// Opaque, fixed-bucket encrypted frame persisted by a blind E2EE relay (no plaintext access).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UniformSyncFrame {
    pub stream_id: [u8; 32],
    pub seq: u64,
    pub prev_frame_hash: [u8; 32],
    pub nonce: [u8; 24],
    pub ciphertext: Vec<u8>,
    pub frame_hash: [u8; 32],
}

impl UniformSyncFrame {
    /// Seals `delta` into a 4 KiB-padded `XChaCha20-Poly1305` frame bound to `(stream_id, seq, prev_frame_hash)`.
    pub fn seal(
        sync_key: &[u8; 32],
        stream_id: &[u8; 32],
        seq: u64,
        prev_frame_hash: [u8; 32],
        delta: &SyncDelta,
    ) -> Result<Self, SyncError> {
        if seq == 0 {
            return Err(SyncError::InvalidChainLink {
                expected_seq: 1,
                got_seq: 0,
            });
        }
        let mut raw_json =
            serde_json::to_vec(delta).map_err(|e| SyncError::SerializationError(e.to_string()))?;
        let mut padded = pad_payload_bucket(&raw_json, SYNC_FRAME_BUCKET);
        raw_json.zeroize();

        let mut nonce = [0u8; 24];
        OsRng.fill_bytes(&mut nonce);

        let aad = build_frame_aad(stream_id, seq, &prev_frame_hash);
        let cipher = XChaCha20Poly1305::new(sync_key.into());
        let ciphertext = cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &padded,
                    aad: &aad,
                },
            )
            .map_err(|_| SyncError::AuthenticationFailed)?;
        padded.zeroize();

        let frame_hash = compute_frame_hash(stream_id, seq, &prev_frame_hash, &nonce, &ciphertext);

        Ok(Self {
            stream_id: *stream_id,
            seq,
            prev_frame_hash,
            nonce,
            ciphertext,
            frame_hash,
        })
    }

    /// Verifies hash-chain link, `frame_hash`, and Poly1305 authentication before unpadding `SyncDelta`.
    pub fn open(
        &self,
        sync_key: &[u8; 32],
        expected_stream_id: &[u8; 32],
        expected_seq: u64,
        expected_prev_hash: &[u8; 32],
    ) -> Result<SyncDelta, SyncError> {
        if &self.stream_id != expected_stream_id || self.seq != expected_seq {
            return Err(SyncError::InvalidChainLink {
                expected_seq,
                got_seq: self.seq,
            });
        }
        if &self.prev_frame_hash != expected_prev_hash {
            return Err(SyncError::ParentHashMismatch);
        }
        let recomputed = compute_frame_hash(
            &self.stream_id,
            self.seq,
            &self.prev_frame_hash,
            &self.nonce,
            &self.ciphertext,
        );
        if recomputed != self.frame_hash {
            return Err(SyncError::FrameHashMismatch);
        }

        let aad = build_frame_aad(&self.stream_id, self.seq, &self.prev_frame_hash);
        let cipher = XChaCha20Poly1305::new(sync_key.into());
        let mut padded = cipher
            .decrypt(
                XNonce::from_slice(&self.nonce),
                Payload {
                    msg: &self.ciphertext,
                    aad: &aad,
                },
            )
            .map_err(|_| SyncError::AuthenticationFailed)?;
        let unpadded = unpad_payload(&padded).map_err(|_| SyncError::AuthenticationFailed)?;
        padded.zeroize();

        serde_json::from_slice(&unpadded).map_err(|e| SyncError::SerializationError(e.to_string()))
    }
}

/// Transport-agnostic blind E2EE relay simulator.
/// Stores ONLY opaque hash-chained [`UniformSyncFrame`]s keyed by 32-byte `stream_id`.
#[derive(Debug, Default)]
pub struct DumbSwissRelay {
    streams: BTreeMap<[u8; 32], Vec<UniformSyncFrame>>,
}

impl DumbSwissRelay {
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a frame if and only if it extends the stream's monotonic hash chain.
    pub fn push_frame(&mut self, frame: UniformSyncFrame) -> Result<u64, SyncError> {
        let log = self.streams.entry(frame.stream_id).or_default();
        let (expected_seq, expected_prev) = match log.last() {
            None => (1, GENESIS_CHAIN_HASH),
            Some(last) => (last.seq + 1, last.frame_hash),
        };
        if frame.seq != expected_seq {
            return Err(SyncError::InvalidChainLink {
                expected_seq,
                got_seq: frame.seq,
            });
        }
        if frame.prev_frame_hash != expected_prev {
            return Err(SyncError::ParentHashMismatch);
        }
        let expected_hash = compute_frame_hash(
            &frame.stream_id,
            frame.seq,
            &frame.prev_frame_hash,
            &frame.nonce,
            &frame.ciphertext,
        );
        if frame.frame_hash != expected_hash {
            return Err(SyncError::FrameHashMismatch);
        }
        let seq = frame.seq;
        log.push(frame);
        Ok(seq)
    }

    /// Pulls all opaque frames strictly after `after_seq`.
    pub fn pull_frames_since(&self, stream_id: &[u8; 32], after_seq: u64) -> Vec<UniformSyncFrame> {
        self.streams
            .get(stream_id)
            .map(|log| {
                log.iter()
                    .filter(|f| f.seq > after_seq)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Returns raw concatenated bytes stored across the entire relay (for zero-plaintext proofs).
    pub fn dump_all_opaque_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (sid, frames) in &self.streams {
            out.extend_from_slice(sid);
            for f in frames {
                out.extend_from_slice(&f.seq.to_be_bytes());
                out.extend_from_slice(&f.prev_frame_hash);
                out.extend_from_slice(&f.nonce);
                out.extend_from_slice(&f.ciphertext);
                out.extend_from_slice(&f.frame_hash);
            }
        }
        out
    }
}

/// Materialized record state tracked by the deterministic fork-preserving journal merger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplicatedEntry {
    pub record_id: String,
    pub rev_hash: String,
    pub lamport_ts: u64,
    pub device_id: String,
    pub title: String,
    pub body: String,
    pub tags: Vec<String>,
    pub updated_at: u64,
    pub deleted: bool,
}

/// Deterministic, associative, commutative, idempotent causal-frontier state table for synced records.
#[derive(Debug, Default, Clone)]
pub struct ReplicatedJournalState {
    pub entries: BTreeMap<String, ReplicatedEntry>,
    deltas_by_record: BTreeMap<String, BTreeMap<String, SyncDelta>>,
}

impl ReplicatedJournalState {
    /// Applies a verified [`SyncDelta`] deterministically by adding it to the record's causal DAG
    /// and recomputing the record's materialized frontier strictly from the unordered set of deltas:
    /// - Causal descendants (`base_rev_hash == Some(ancestor)`) cleanly supersede their ancestors
    ///   even if delivered out of order (`[D2, D1]` == `[D1, D2]`, zero phantom conflict copies).
    /// - Concurrent frontier heads (divergent branches) select a deterministic canonical winner by
    ///   `(lamport_ts, device_id, rev_hash)` AND preserve every distinct concurrent non-deleted edit
    ///   (including an edit racing against a concurrent `SoftDelete`) as a non-destructive conflict
    ///   copy so zero private writing is ever silently lost, regardless of arrival order.
    pub fn apply_delta(&mut self, delta: &SyncDelta) {
        let rev_hash = compute_delta_rev_hash(delta);
        self.deltas_by_record
            .entry(delta.record_id.clone())
            .or_default()
            .insert(rev_hash, delta.clone());
        self.recompute_record(&delta.record_id);
    }

    fn recompute_record(&mut self, record_id: &str) {
        let conflict_prefix = format!("{record_id}__conflict_");
        let stale_keys: Vec<String> = self
            .entries
            .keys()
            .filter(|k| k.as_str() == record_id || k.starts_with(&conflict_prefix))
            .cloned()
            .collect();
        for k in stale_keys {
            self.entries.remove(&k);
        }

        let Some(revs) = self.deltas_by_record.get(record_id) else {
            return;
        };
        if revs.is_empty() {
            return;
        }

        let superseded: BTreeSet<&str> = revs
            .values()
            .filter_map(|d| d.base_rev_hash.as_deref())
            .collect();

        let mut frontier: Vec<ReplicatedEntry> = revs
            .iter()
            .filter(|(rev, _)| !superseded.contains(rev.as_str()))
            .map(|(rev, d)| delta_to_entry(d, rev))
            .collect();

        // Fallback in the pathological case of a cyclic base_rev_hash graph
        if frontier.is_empty() {
            frontier = revs
                .iter()
                .map(|(rev, d)| delta_to_entry(d, rev))
                .collect();
        }

        frontier.sort_by(|a, b| {
            (b.lamport_ts, &b.device_id, &b.rev_hash)
                .cmp(&(a.lamport_ts, &a.device_id, &a.rev_hash))
        });

        let mut winner = frontier.remove(0);
        let mut remaining_losers: Vec<ReplicatedEntry> = Vec::new();
        for loser in frontier {
            if !winner.deleted
                && !loser.deleted
                && let Some(merged_chat_body) =
                    vahren_vault::chat::try_merge_chat_bodies(&winner.body, &loser.body)
            {
                winner.body = merged_chat_body;
                winner.updated_at = winner.updated_at.max(loser.updated_at);
                continue;
            }
            remaining_losers.push(loser);
        }

        let winner_deleted = winner.deleted;
        let winner_title = winner.title.clone();
        let winner_body = winner.body.clone();
        let winner_tags = winner.tags.clone();
        self.entries.insert(winner.record_id.clone(), winner);

        for loser in remaining_losers {
            if loser.deleted {
                continue;
            }
            let content_differs = winner_deleted
                || winner_title != loser.title
                || winner_body != loser.body
                || winner_tags != loser.tags;
            if content_differs {
                let conflict_id = format!(
                    "{}__conflict_{}",
                    record_id,
                    &loser.rev_hash[..loser.rev_hash.len().min(8)]
                );
                let mut preserved = loser;
                preserved.record_id = conflict_id.clone();
                preserved.title = format!(
                    "{} (Conflict copy · {})",
                    preserved.title, preserved.device_id
                );
                self.entries.insert(conflict_id, preserved);
            }
        }
    }
}

fn delta_to_entry(delta: &SyncDelta, rev_hash: &str) -> ReplicatedEntry {
    match &delta.op {
        DeltaOp::SoftDelete { deleted_at } => ReplicatedEntry {
            record_id: delta.record_id.clone(),
            rev_hash: rev_hash.to_string(),
            lamport_ts: delta.lamport_ts,
            device_id: delta.device_id.clone(),
            title: String::new(),
            body: String::new(),
            tags: Vec::new(),
            updated_at: *deleted_at,
            deleted: true,
        },
        DeltaOp::UpsertEntry {
            title,
            body,
            tags,
            updated_at,
        } => ReplicatedEntry {
            record_id: delta.record_id.clone(),
            rev_hash: rev_hash.to_string(),
            lamport_ts: delta.lamport_ts,
            device_id: delta.device_id.clone(),
            title: title.clone(),
            body: body.clone(),
            tags: tags.clone(),
            updated_at: *updated_at,
            deleted: false,
        },
    }
}

/// Verifies an entire pulled frame slice against an expected hash-chain cursor and decodes every delta.
pub fn verify_and_decode_frames(
    frames: &[UniformSyncFrame],
    sync_key: &[u8; 32],
    stream_id: &[u8; 32],
    mut expected_seq: u64,
    mut expected_prev_hash: [u8; 32],
) -> Result<(Vec<SyncDelta>, u64, [u8; 32]), SyncError> {
    let mut deltas = Vec::with_capacity(frames.len());
    for frame in frames {
        let delta = frame.open(sync_key, stream_id, expected_seq, &expected_prev_hash)?;
        expected_seq += 1;
        expected_prev_hash = frame.frame_hash;
        deltas.push(delta);
    }
    Ok((deltas, expected_seq, expected_prev_hash))
}

fn derive_domain_key(root: &[u8; 32], domain: &[u8]) -> [u8; 32] {
    let mut h = blake3::Hasher::new_keyed(root);
    h.update(domain);
    *h.finalize().as_bytes()
}

fn build_frame_aad(stream_id: &[u8; 32], seq: u64, prev_frame_hash: &[u8; 32]) -> Vec<u8> {
    let mut aad = Vec::with_capacity(20 + 32 + 8 + 32);
    aad.extend_from_slice(b"vahren-sync-frame-v1");
    aad.extend_from_slice(stream_id);
    aad.extend_from_slice(&seq.to_be_bytes());
    aad.extend_from_slice(prev_frame_hash);
    aad
}

pub fn compute_frame_hash(
    stream_id: &[u8; 32],
    seq: u64,
    prev_frame_hash: &[u8; 32],
    nonce: &[u8; 24],
    ciphertext: &[u8],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"VAHREN-SYNC-HASH-v1|");
    h.update(stream_id);
    h.update(&seq.to_be_bytes());
    h.update(prev_frame_hash);
    h.update(nonce);
    h.update(ciphertext);
    *h.finalize().as_bytes()
}

pub fn compute_delta_rev_hash(delta: &SyncDelta) -> String {
    let serialized = serde_json::to_vec(delta).unwrap_or_default();
    hex::encode(&blake3::hash(&serialized).as_bytes()[..12])
}
