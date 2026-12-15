//! `vahren-sync` — End-to-End Encrypted Blind-Relay Delta Sync & Swiss HSM Shard 5 Liveness Gate (`v0.2a`).
//!
//! Transport-agnostic, zero-network protocol crate (no legacy RSA dependencies) proving:
//! - [`envelope`]: Uniform 4 KiB-padded `XChaCha20-Poly1305` hash-chained sync frames with strict
//!   `InnerHearth` (`INCINERATE`) vs `FamilyEstate` (`BEQUEATH`) stream isolation, zero-tell Decoy
//!   sync rejection, and order-independent causal-frontier journal merge.
//! - [`hsm_gate`]: `FIPS 205 SLH-DSA-SHAKE-256f` authenticated owner heartbeat & abort protocol
//!   protecting the planned Swiss HSM 30-day Shard 5 liveness gate against forged or replayed actions.

#![forbid(unsafe_code)]

pub mod backup_key;
pub mod client;
pub mod envelope;
pub mod folder;
pub mod hsm_gate;

#[cfg(test)]
mod tests {
    use vahren_core::heirloom::{HeirloomError, LivenessState, shamir_reconstruct, shamir_split};
    use vahren_vault::crypto::{UnlockedKeys, VaultMode};

    use crate::envelope::{
        DeltaOp, DumbSwissRelay, GENESIS_CHAIN_HASH, ReplicatedJournalState, SYNC_FRAME_BUCKET,
        SyncDelta, SyncError, SyncKeyMaterial, SyncScope, UniformSyncFrame, compute_delta_rev_hash,
        verify_and_decode_frames,
    };
    use crate::hsm_gate::{AuthenticatedSwissHsm, HsmGateError, OwnerLivenessSigner};

    fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
        !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
    }

    #[test]
    fn decoy_vault_is_barred_from_syncing_and_relay_sees_zero_plaintext() {
        let decoy_keys = UnlockedKeys::generate(VaultMode::Decoy);
        assert_eq!(
            SyncKeyMaterial::derive_from_unlocked(&decoy_keys).err(),
            Some(SyncError::DecoySyncForbidden)
        );

        let real_keys = UnlockedKeys::generate(VaultMode::Real);
        let sync_keys = SyncKeyMaterial::derive_from_unlocked(&real_keys).unwrap();
        let (ih_key, ih_stream) = sync_keys.key_and_stream(SyncScope::InnerHearth);
        let (fe_key, fe_stream) = sync_keys.key_and_stream(SyncScope::FamilyEstate);
        assert_ne!(ih_key, fe_key);
        assert_ne!(ih_stream, fe_stream);

        let mut relay = DumbSwissRelay::new();

        let secret_delta = SyncDelta {
            device_id: "macbook-pro".into(),
            record_id: "rec-inner-001".into(),
            lamport_ts: 1,
            base_rev_hash: None,
            op: DeltaOp::UpsertEntry {
                title: "MIDNIGHT_CONFESSION_9921".into(),
                body: "RAW_SOUL_ENTRY_THAT_MUST_NEVER_LEAK_TO_SWISS_RELAY".into(),
                tags: vec!["private".into()],
                updated_at: 1_796_900_000,
            },
        };
        let frame1 =
            UniformSyncFrame::seal(ih_key, ih_stream, 1, GENESIS_CHAIN_HASH, &secret_delta)
                .unwrap();
        assert_eq!(frame1.ciphertext.len(), SYNC_FRAME_BUCKET + 16);
        relay.push_frame(frame1.clone()).unwrap();

        // Relay dump must contain zero plaintext substrings
        let raw_relay = relay.dump_all_opaque_bytes();
        assert!(!contains_subslice(&raw_relay, b"MIDNIGHT_CONFESSION_9921"));
        assert!(!contains_subslice(&raw_relay, b"RAW_SOUL_ENTRY"));
        assert!(!contains_subslice(&raw_relay, b"macbook-pro"));
        assert!(!contains_subslice(&raw_relay, b"rec-inner-001"));

        // Second device (iOS) pulls and verifies chain cleanly
        let pulled = relay.pull_frames_since(ih_stream, 0);
        let (decoded, next_seq, head_hash) =
            verify_and_decode_frames(&pulled, ih_key, ih_stream, 1, GENESIS_CHAIN_HASH).unwrap();
        assert_eq!(decoded, vec![secret_delta]);
        assert_eq!(next_seq, 2);
        assert_eq!(head_hash, frame1.frame_hash);

        // Malicious relay attempting rollback / replay of seq=1 at seq=2 fails immediately
        let mut forged = frame1.clone();
        forged.seq = 2;
        assert!(
            verify_and_decode_frames(&[forged], ih_key, ih_stream, 2, frame1.frame_hash).is_err()
        );
    }

    #[test]
    fn concurrent_offline_edits_preserve_both_revisions_deterministically() {
        let base = SyncDelta {
            device_id: "mac".into(),
            record_id: "entry-42".into(),
            lamport_ts: 1,
            base_rev_hash: None,
            op: DeltaOp::UpsertEntry {
                title: "Sunday Reflection".into(),
                body: "Initial paragraph.".into(),
                tags: vec!["weekly".into()],
                updated_at: 100,
            },
        };
        let base_rev = compute_delta_rev_hash(&base);

        let edit_mac = SyncDelta {
            device_id: "mac".into(),
            record_id: "entry-42".into(),
            lamport_ts: 2,
            base_rev_hash: Some(base_rev.clone()),
            op: DeltaOp::UpsertEntry {
                title: "Sunday Reflection".into(),
                body: "Written offline on MacBook during flight.".into(),
                tags: vec!["weekly".into()],
                updated_at: 200,
            },
        };
        let edit_ios = SyncDelta {
            device_id: "iphone".into(),
            record_id: "entry-42".into(),
            lamport_ts: 2,
            base_rev_hash: Some(base_rev),
            op: DeltaOp::UpsertEntry {
                title: "Sunday Reflection".into(),
                body: "Written offline on iPhone on train.".into(),
                tags: vec!["weekly".into()],
                updated_at: 205,
            },
        };

        // Apply in order (base -> mac -> ios) vs reverse order (base -> ios -> mac)
        let mut state_a = ReplicatedJournalState::default();
        state_a.apply_delta(&base);
        state_a.apply_delta(&edit_mac);
        state_a.apply_delta(&edit_ios);

        let mut state_b = ReplicatedJournalState::default();
        state_b.apply_delta(&base);
        state_b.apply_delta(&edit_ios);
        state_b.apply_delta(&edit_mac);

        // Order-independent convergence with zero silent data loss (canonical + conflict copy)
        assert_eq!(state_a.entries, state_b.entries);
        assert_eq!(state_a.entries.len(), 2);
        let bodies: Vec<&str> = state_a.entries.values().map(|e| e.body.as_str()).collect();
        assert!(bodies.contains(&"Written offline on MacBook during flight."));
        assert!(bodies.contains(&"Written offline on iPhone on train."));
    }

    #[test]
    fn slh_dsa_hsm_liveness_gate_and_posthumous_estate_sync_isolation() {
        let real_keys = UnlockedKeys::generate(VaultMode::Real);
        let sync_keys = SyncKeyMaterial::derive_from_unlocked(&real_keys).unwrap();
        let mut relay = DumbSwissRelay::new();

        // Owner syncs BOTH Inner Hearth (INCINERATE) and Family Estate (BEQUEATH) to dumb Swiss relay
        let (ih_key, ih_stream) = sync_keys.key_and_stream(SyncScope::InnerHearth);
        let (fe_key, fe_stream) = sync_keys.key_and_stream(SyncScope::FamilyEstate);

        let inner_delta = SyncDelta {
            device_id: "mac".into(),
            record_id: "soul-1".into(),
            lamport_ts: 1,
            base_rev_hash: None,
            op: DeltaOp::UpsertEntry {
                title: "Private Soul Diary".into(),
                body: "Must die cleanly with me.".into(),
                tags: vec![],
                updated_at: 1000,
            },
        };
        let estate_delta = SyncDelta {
            device_id: "mac".into(),
            record_id: "deed-1".into(),
            lamport_ts: 1,
            base_rev_hash: None,
            op: DeltaOp::UpsertEntry {
                title: "Family Estate Deed".into(),
                body: "Contact attorney & check safe deposit box #44.".into(),
                tags: vec!["estate".into()],
                updated_at: 1001,
            },
        };

        let ih_frame =
            UniformSyncFrame::seal(ih_key, ih_stream, 1, GENESIS_CHAIN_HASH, &inner_delta).unwrap();
        let fe_frame =
            UniformSyncFrame::seal(fe_key, fe_stream, 1, GENESIS_CHAIN_HASH, &estate_delta)
                .unwrap();
        relay.push_frame(ih_frame).unwrap();
        relay.push_frame(fe_frame).unwrap();

        // Split ONLY EstateRoot (secondary_root) into 3-of-5 shards; deposit Shard 5 in Swiss HSM
        let shards = shamir_split(
            &real_keys.secondary_root,
            3,
            5,
            &["S1", "S2", "Guardian A", "Guardian B", "Swiss HSM"],
        )
        .unwrap();

        let signer = OwnerLivenessSigner::generate("vault-alice-001").unwrap();
        let mut hsm = AuthenticatedSwissHsm::new(
            "vault-alice-001",
            signer.public_key_bytes(),
            shards[4].clone(),
            30,
            20_000,
        );

        // Unauthorized premature trigger on day 20_010
        let alert = hsm
            .initiate_heir_recovery(20_010, b"premature-request")
            .unwrap();
        assert_eq!(alert.earliest_release_day, 20_040);
        assert_eq!(
            hsm.try_release_shard_5(20_025).err(),
            Some(HsmGateError::Heirloom(HeirloomError::HsmLivenessPending {
                days_remaining: 15
            }))
        );

        // Forged SLH-DSA abort signature MUST be rejected
        let mut forged_abort = signer.sign_abort(20_015, 1, "forged").unwrap();
        forged_abort.slh_dsa_signature[0] ^= 0x01;
        assert_eq!(
            hsm.submit_owner_action(&forged_abort).err(),
            Some(HsmGateError::InvalidSignature)
        );

        // Legitimate SLH-DSA owner heartbeat resets countdown back to Idle!
        let hb = signer.sign_heartbeat(20_016, 1).unwrap();
        assert_eq!(hsm.submit_owner_action(&hb).unwrap(), LivenessState::Idle);

        // Replaying nonce=1 MUST be rejected
        assert_eq!(
            hsm.submit_owner_action(&hb).err(),
            Some(HsmGateError::ReplayNonceRejected {
                min_expected: 2,
                got: 1
            })
        );

        // Owner abort permanently locks HSM even past day 30
        hsm.initiate_heir_recovery(20_020, b"coerced-request").unwrap();
        let abort = signer.sign_abort(20_022, 2, "I am alive").unwrap();
        assert_eq!(
            hsm.submit_owner_action(&abort).unwrap(),
            LivenessState::AbortedByLivingOwner
        );
        assert_eq!(
            hsm.try_release_shard_5(20_100).err(),
            Some(HsmGateError::Heirloom(HeirloomError::HsmAbortedByOwner))
        );

        // Now test legitimate uncontested estate expiry with fresh HSM instance
        let mut estate_hsm = AuthenticatedSwissHsm::new(
            "vault-alice-001",
            signer.public_key_bytes(),
            shards[4].clone(),
            30,
            20_000,
        );
        estate_hsm
            .initiate_heir_recovery(21_000, b"verified-family-claim")
            .unwrap();
        let released_s5 = estate_hsm.try_release_shard_5(21_030).unwrap();

        // Combine Guardian A + Guardian B + Released Swiss HSM Shard 5 -> reconstruct EstateRoot
        let quorum = vec![shards[2].clone(), shards[3].clone(), released_s5];
        let recovered_estate: [u8; 32] = shamir_reconstruct(&quorum, 3).unwrap().try_into().unwrap();
        assert_eq!(recovered_estate, real_keys.secondary_root);

        // Heir derives Estate sync key ONLY -> decrypts FamilyEstate frames off dumb Swiss relay!
        let (heir_fe_key, heir_fe_stream) = SyncKeyMaterial::derive_estate_only(&recovered_estate);
        let fe_frames = relay.pull_frames_since(&heir_fe_stream, 0);
        let (decoded_fe, _, _) =
            verify_and_decode_frames(&fe_frames, &heir_fe_key, &heir_fe_stream, 1, GENESIS_CHAIN_HASH)
                .unwrap();
        assert_eq!(decoded_fe, vec![estate_delta]);

        // Even if the dumb relay hands the heir the raw InnerHearth frame, Poly1305 rejects it!
        let ih_frames = relay.pull_frames_since(ih_stream, 0);
        assert!(
            ih_frames[0]
                .open(&heir_fe_key, ih_stream, 1, &GENESIS_CHAIN_HASH)
                .is_err()
        );
    }
}
