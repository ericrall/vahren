//! `FIPS 205 SLH-DSA` Authenticated Swiss HSM Shard 5 Liveness Gate Protocol (`v0.2a`).
//!
//! Wraps `vahren_core::heirloom::SwissTimeLockedHsm` with pure hash-based post-quantum
//! signatures (`FIPS 205 SLH-DSA-SHAKE-256f`) and monotonic anti-replay nonces so:
//! - Only the living sanctuary owner can reset the liveness clock (`Heartbeat`) or permanently
//!   halt a premature/coerced recovery (`Abort`).
//! - A compromised relay or network attacker cannot forge an abort, suppress an abort, or
//!   replay an old heartbeat to manipulate the 30-day Shard 5 release gate.
//! - Zero RSA and zero structured-lattice assumptions in the root liveness authenticator.

use serde::{Deserialize, Serialize};
use vahren_core::heirloom::{HeirloomError, LivenessState, RecoveryShard, SwissTimeLockedHsm};
use vahren_core::root_trust::RootAuthority;

const HSM_LIVENESS_CONTEXT: &[u8] = b"vahren-hsm-liveness-v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum OwnerActionKind {
    Heartbeat,
    Abort { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedLivenessAction {
    pub vault_id: String,
    pub epoch_day: u64,
    pub nonce: u64,
    pub kind: OwnerActionKind,
    pub slh_dsa_signature: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HsmAlertReceipt {
    pub vault_id: String,
    pub trigger_day: u64,
    pub earliest_release_day: u64,
    pub guardian_request_digest_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HsmGateError {
    InvalidSignature,
    VaultIdMismatch,
    ReplayNonceRejected { min_expected: u64, got: u64 },
    Heirloom(HeirloomError),
}

/// Living owner's post-quantum liveness key (`FIPS 205 SLH-DSA-SHAKE-256f`).
pub struct OwnerLivenessSigner {
    vault_id: String,
    authority: RootAuthority,
}

impl OwnerLivenessSigner {
    pub fn generate(vault_id: impl Into<String>) -> Result<Self, String> {
        let authority = RootAuthority::generate()?;
        Ok(Self {
            vault_id: vault_id.into(),
            authority,
        })
    }

    pub fn vault_id(&self) -> &str {
        &self.vault_id
    }

    pub fn public_key_bytes(&self) -> Vec<u8> {
        self.authority.public_key_bytes()
    }

    pub fn sign_heartbeat(&self, epoch_day: u64, nonce: u64) -> Result<SignedLivenessAction, String> {
        self.sign_action(epoch_day, nonce, OwnerActionKind::Heartbeat)
    }

    pub fn sign_abort(
        &self,
        epoch_day: u64,
        nonce: u64,
        reason: impl Into<String>,
    ) -> Result<SignedLivenessAction, String> {
        self.sign_action(
            epoch_day,
            nonce,
            OwnerActionKind::Abort {
                reason: reason.into(),
            },
        )
    }

    fn sign_action(
        &self,
        epoch_day: u64,
        nonce: u64,
        kind: OwnerActionKind,
    ) -> Result<SignedLivenessAction, String> {
        let payload = canonical_action_payload(&self.vault_id, epoch_day, nonce, &kind);
        let sig = self.authority.sign(&payload, HSM_LIVENESS_CONTEXT)?;
        Ok(SignedLivenessAction {
            vault_id: self.vault_id.clone(),
            epoch_day,
            nonce,
            kind,
            slh_dsa_signature: sig,
        })
    }
}

/// Blind Swiss *Stiftung* HSM vault holding Shard 5 with `SLH-DSA` authenticated owner controls.
pub struct AuthenticatedSwissHsm {
    vault_id: String,
    owner_slh_dsa_pk: Vec<u8>,
    required_delay_days: u64,
    last_seen_nonce: u64,
    pub last_checkin_day: u64,
    inner: SwissTimeLockedHsm,
}

impl AuthenticatedSwissHsm {
    pub fn new(
        vault_id: impl Into<String>,
        owner_slh_dsa_pk: Vec<u8>,
        shard_5: RecoveryShard,
        required_delay_days: u64,
        initial_day: u64,
    ) -> Self {
        Self {
            vault_id: vault_id.into(),
            owner_slh_dsa_pk,
            required_delay_days,
            last_seen_nonce: 0,
            last_checkin_day: initial_day,
            inner: SwissTimeLockedHsm::new(shard_5, required_delay_days),
        }
    }

    pub fn state(&self) -> LivenessState {
        self.inner.state
    }

    /// Initiates a 30-day liveness countdown (e.g., when 2 guardians request Shard 5) and emits
    /// a tamper-evident alert receipt that is broadcast to every owner device.
    pub fn initiate_heir_recovery(
        &mut self,
        current_day: u64,
        guardian_request_bytes: &[u8],
    ) -> Result<HsmAlertReceipt, HsmGateError> {
        self.inner
            .initiate_recovery(current_day)
            .map_err(HsmGateError::Heirloom)?;
        let digest = blake3::hash(guardian_request_bytes);
        Ok(HsmAlertReceipt {
            vault_id: self.vault_id.clone(),
            trigger_day: current_day,
            earliest_release_day: current_day.saturating_add(self.required_delay_days),
            guardian_request_digest_hex: hex::encode(digest.as_bytes()),
        })
    }

    pub fn required_delay_days(&self) -> u64 {
        self.required_delay_days
    }

    /// Verifies and executes an owner-signed `Heartbeat` or `Abort` command.
    pub fn submit_owner_action(
        &mut self,
        action: &SignedLivenessAction,
    ) -> Result<LivenessState, HsmGateError> {
        if action.vault_id != self.vault_id {
            return Err(HsmGateError::VaultIdMismatch);
        }
        if action.nonce <= self.last_seen_nonce {
            return Err(HsmGateError::ReplayNonceRejected {
                min_expected: self.last_seen_nonce.saturating_add(1),
                got: action.nonce,
            });
        }
        let payload =
            canonical_action_payload(&action.vault_id, action.epoch_day, action.nonce, &action.kind);
        if !RootAuthority::verify_with_pk_bytes(
            &self.owner_slh_dsa_pk,
            &payload,
            &action.slh_dsa_signature,
            HSM_LIVENESS_CONTEXT,
        ) {
            return Err(HsmGateError::InvalidSignature);
        }

        self.last_seen_nonce = action.nonce;
        match &action.kind {
            OwnerActionKind::Heartbeat => {
                self.last_checkin_day = action.epoch_day;
                if matches!(self.inner.state, LivenessState::CountdownStarted { .. }) {
                    self.inner.state = LivenessState::Idle;
                }
            }
            OwnerActionKind::Abort { .. } => {
                self.inner.owner_abort();
            }
        }
        Ok(self.inner.state)
    }

    /// Releases Shard 5 strictly if the uncontested delay window has expired without owner abort.
    pub fn try_release_shard_5(&mut self, current_day: u64) -> Result<RecoveryShard, HsmGateError> {
        self.inner
            .try_release_shard(current_day)
            .map_err(HsmGateError::Heirloom)
    }
}

fn canonical_action_payload(
    vault_id: &str,
    epoch_day: u64,
    nonce: u64,
    kind: &OwnerActionKind,
) -> Vec<u8> {
    let (tag, detail) = match kind {
        OwnerActionKind::Heartbeat => ("HEARTBEAT", ""),
        OwnerActionKind::Abort { reason } => ("ABORT", reason.as_str()),
    };
    let mut out = Vec::with_capacity(64 + vault_id.len() + detail.len());
    out.extend_from_slice(b"VAHREN-HSM-LIVENESS-v2");
    out.extend_from_slice(&(vault_id.len() as u32).to_be_bytes());
    out.extend_from_slice(vault_id.as_bytes());
    out.extend_from_slice(&epoch_day.to_be_bytes());
    out.extend_from_slice(&nonce.to_be_bytes());
    out.extend_from_slice(&(tag.len() as u32).to_be_bytes());
    out.extend_from_slice(tag.as_bytes());
    out.extend_from_slice(&(detail.len() as u32).to_be_bytes());
    out.extend_from_slice(detail.as_bytes());
    out
}
