//! Heirloom Protocol: Information-Theoretic `GF(256)` Shamir Threshold Recovery (3-of-5),
//! Cryptographic Posthumous Disposition (`INCINERATE` vs. `BEQUEATH` vs. `TIME-CAPSULE`),
//! and Swiss *Stiftung* Blind HSM 30-Day Liveness Gate.

use rand::RngCore;
use rand_core::OsRng;
use zeroize::{Zeroize, ZeroizeOnDrop};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PosthumousFate {
    /// Excluded from the Estate Root completely; dies cleanly with the user.
    Incinerate,
    /// Derivable cleanly from the reconstructed 3-of-5 Estate Root after liveness expiry.
    Bequeath,
    /// Bound to a future target release epoch (e.g., child's 18th birthday).
    TimeCapsule { unlock_epoch_day: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeirloomError {
    InvalidThreshold,
    InsufficientShards { needed: usize, got: usize },
    DuplicateShardIndices,
    MismatchedShardLengths,
    HsmLivenessPending { days_remaining: u64 },
    HsmAbortedByOwner,
    HsmInvalidTransition,
    ChamberIncinerated,
    TimeCapsuleLocked { current_day: u64, unlock_day: u64 },
}

/// One Shamir share over `GF(256)` (AES irreducible polynomial `x^8 + x^4 + x^3 + x + 1`).
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct RecoveryShard {
    pub index: u8, // 1..=255 (never 0)
    pub label: String,
    pub bytes: Vec<u8>,
}

/// Split `secret` into `n` shares requiring at least `t` shares to reconstruct.
/// Any `<= t - 1` shares carry provably zero mutual information (`I = 0`).
pub fn shamir_split(
    secret: &[u8],
    threshold: u8,
    total_shares: u8,
    labels: &[&str],
) -> Result<Vec<RecoveryShard>, HeirloomError> {
    if threshold < 2 || total_shares < threshold || labels.len() != total_shares as usize {
        return Err(HeirloomError::InvalidThreshold);
    }

    let mut shards: Vec<RecoveryShard> = (1..=total_shares)
        .map(|idx| RecoveryShard {
            index: idx,
            label: labels[(idx - 1) as usize].to_string(),
            bytes: Vec::with_capacity(secret.len()),
        })
        .collect();

    let mut coeffs = vec![0u8; threshold as usize];
    for &secret_byte in secret {
        coeffs[0] = secret_byte;
        OsRng.fill_bytes(&mut coeffs[1..]);

        for shard in &mut shards {
            shard.bytes.push(gf256_eval_poly(&coeffs, shard.index));
        }
    }
    coeffs.zeroize();

    Ok(shards)
}

/// Reconstruct the secret from `>= threshold` distinct Shamir shares using Lagrange interpolation at `x = 0`.
pub fn shamir_reconstruct(
    shards: &[RecoveryShard],
    threshold: usize,
) -> Result<Vec<u8>, HeirloomError> {
    if threshold < 2 {
        return Err(HeirloomError::InvalidThreshold);
    }
    if shards.len() < threshold {
        return Err(HeirloomError::InsufficientShards {
            needed: threshold,
            got: shards.len(),
        });
    }

    let used = &shards[..threshold];
    let len = used[0].bytes.len();
    for (i, s) in used.iter().enumerate() {
        if s.index == 0 || s.bytes.len() != len {
            return Err(HeirloomError::MismatchedShardLengths);
        }
        for other in &used[i + 1..] {
            if s.index == other.index {
                return Err(HeirloomError::DuplicateShardIndices);
            }
        }
    }

    let mut out = vec![0u8; len];
    for byte_pos in 0..len {
        let mut acc = 0u8;
        for (i, si) in used.iter().enumerate() {
            let xi = si.index;
            let yi = si.bytes[byte_pos];
            let mut basis = 1u8;
            for (j, sj) in used.iter().enumerate() {
                if i == j {
                    continue;
                }
                let xj = sj.index;
                // Lagrange basis at x = 0: prod_{j != i} (0 - xj) / (xi - xj) = xj / (xi ^ xj) in GF(2^8)
                basis = gf256_mul(basis, gf256_div(xj, xi ^ xj));
            }
            acc ^= gf256_mul(yi, basis);
        }
        out[byte_pos] = acc;
    }

    Ok(out)
}

/// Swiss *Stiftung* Blind HSM Liveness Gate holding Shard 5.
/// Enforces a mandatory waiting period (e.g., 30 days) with owner abort capability
/// to defeat social engineering, coerced guardians, or premature estate release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LivenessState {
    Idle,
    CountdownStarted { trigger_day: u64 },
    AbortedByLivingOwner,
    Released,
}

pub struct SwissTimeLockedHsm {
    shard: RecoveryShard,
    required_delay_days: u64,
    pub state: LivenessState,
}

impl SwissTimeLockedHsm {
    pub fn new(shard: RecoveryShard, required_delay_days: u64) -> Self {
        Self {
            shard,
            required_delay_days,
            state: LivenessState::Idle,
        }
    }

    pub fn required_delay_days(&self) -> u64 {
        self.required_delay_days
    }

    pub fn initiate_recovery(&mut self, current_day: u64) -> Result<(), HeirloomError> {
        match self.state {
            LivenessState::Idle => {
                self.state = LivenessState::CountdownStarted {
                    trigger_day: current_day,
                };
                Ok(())
            }
            LivenessState::AbortedByLivingOwner => Err(HeirloomError::HsmAbortedByOwner),
            LivenessState::CountdownStarted { .. } | LivenessState::Released => {
                Err(HeirloomError::HsmInvalidTransition)
            }
        }
    }

    /// Living owner aborts an unauthorized or premature recovery immediately.
    pub fn owner_abort(&mut self) {
        self.state = LivenessState::AbortedByLivingOwner;
    }

    pub fn try_release_shard(&mut self, current_day: u64) -> Result<RecoveryShard, HeirloomError> {
        match self.state {
            LivenessState::Idle => Err(HeirloomError::HsmLivenessPending {
                days_remaining: self.required_delay_days,
            }),
            LivenessState::AbortedByLivingOwner => Err(HeirloomError::HsmAbortedByOwner),
            LivenessState::Released => Ok(self.shard.clone()),
            LivenessState::CountdownStarted { trigger_day } => {
                let elapsed = current_day.saturating_sub(trigger_day);
                if elapsed < self.required_delay_days {
                    Err(HeirloomError::HsmLivenessPending {
                        days_remaining: self.required_delay_days - elapsed,
                    })
                } else {
                    self.state = LivenessState::Released;
                    Ok(self.shard.clone())
                }
            }
        }
    }
}

/// Cryptographic separation proving that `INCINERATE` chambers can NEVER be derived from
/// the Heirloom Estate Root, even when all 5 recovery shards are assembled.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct HeirloomKeyHierarchy {
    /// Independent soul root for Chamber 1 (`INCINERATE`) — NEVER split into Estate shards.
    inner_hearth_root: [u8; 32],
    /// Estate root for `BEQUEATH` & `TIME-CAPSULE` chambers — split via 3-of-5 Shamir.
    estate_root: [u8; 32],
}

impl HeirloomKeyHierarchy {
    pub fn generate() -> Self {
        let mut inner = [0u8; 32];
        let mut estate = [0u8; 32];
        OsRng.fill_bytes(&mut inner);
        OsRng.fill_bytes(&mut estate);
        Self {
            inner_hearth_root: inner,
            estate_root: estate,
        }
    }

    pub fn split_estate_root_3_of_5(&self) -> Result<Vec<RecoveryShard>, HeirloomError> {
        shamir_split(
            &self.estate_root,
            3,
            5,
            &[
                "Shard 1: Forged Titanium NFC Key",
                "Shard 2: Home Sanctuary Cube (SRAM PUF)",
                "Shard 3: Guardian A (Blind)",
                "Shard 4: Guardian B (Blind)",
                "Shard 5: Swiss Stiftung Time-Locked HSM",
            ],
        )
    }

    pub fn derive_live_chamber_key(&self, chamber: &str, fate: PosthumousFate) -> [u8; 32] {
        match fate {
            PosthumousFate::Incinerate => derive_subkey(&self.inner_hearth_root, chamber),
            PosthumousFate::Bequeath => derive_subkey(&self.estate_root, chamber),
            PosthumousFate::TimeCapsule { unlock_epoch_day } => {
                derive_timecapsule_subkey(&self.estate_root, unlock_epoch_day, chamber)
            }
        }
    }

    /// Derive a chamber key strictly from the reconstructed Estate Root.
    /// Structurally rejects `INCINERATE` chambers and domain-separates `TIME-CAPSULE` unlock dates.
    /// NOTE: Cryptographic enforcement of `TIME-CAPSULE` against an heir holding `estate_root`
    /// requires wrapping the milestone key under an external timelock/HSM key held until `unlock_epoch_day`.
    pub fn derive_heir_chamber_key(
        reconstructed_estate_root: &[u8; 32],
        chamber: &str,
        fate: PosthumousFate,
        current_epoch_day: u64,
    ) -> Result<[u8; 32], HeirloomError> {
        match fate {
            PosthumousFate::Incinerate => Err(HeirloomError::ChamberIncinerated),
            PosthumousFate::Bequeath => Ok(derive_subkey(reconstructed_estate_root, chamber)),
            PosthumousFate::TimeCapsule { unlock_epoch_day } => {
                if current_epoch_day < unlock_epoch_day {
                    Err(HeirloomError::TimeCapsuleLocked {
                        current_day: current_epoch_day,
                        unlock_day: unlock_epoch_day,
                    })
                } else {
                    Ok(derive_timecapsule_subkey(
                        reconstructed_estate_root,
                        unlock_epoch_day,
                        chamber,
                    ))
                }
            }
        }
    }
}

fn derive_subkey(root: &[u8; 32], chamber: &str) -> [u8; 32] {
    let mut h = blake3::Hasher::new_keyed(root);
    h.update(b"VAHREN-CHAMBER-KEY-v1|");
    h.update(chamber.as_bytes());
    *h.finalize().as_bytes()
}

fn derive_timecapsule_subkey(root: &[u8; 32], unlock_epoch_day: u64, chamber: &str) -> [u8; 32] {
    let mut h = blake3::Hasher::new_keyed(root);
    h.update(b"VAHREN-CHAMBER-KEY-TIMECAPSULE-v1|");
    h.update(&unlock_epoch_day.to_be_bytes());
    h.update(&(chamber.len() as u32).to_be_bytes());
    h.update(chamber.as_bytes());
    *h.finalize().as_bytes()
}

// --- GF(256) arithmetic (irreducible polynomial 0x11B: x^8 + x^4 + x^3 + x + 1) ---

fn gf256_eval_poly(coeffs: &[u8], x: u8) -> u8 {
    let mut result = 0u8;
    for &c in coeffs.iter().rev() {
        result = gf256_mul(result, x) ^ c;
    }
    result
}

fn gf256_mul(mut a: u8, mut b: u8) -> u8 {
    let mut p = 0u8;
    for _ in 0..8 {
        let mask = (b & 1).wrapping_neg();
        p ^= a & mask;
        let hi_mask = (a >> 7).wrapping_neg();
        a = (a << 1) ^ (0x1b & hi_mask);
        b >>= 1;
    }
    p
}

fn gf256_pow(mut base: u8, mut exp: u8) -> u8 {
    let mut res = 1u8;
    while exp > 0 {
        if exp & 1 == 1 {
            res = gf256_mul(res, base);
        }
        base = gf256_mul(base, base);
        exp >>= 1;
    }
    res
}

fn gf256_div(a: u8, b: u8) -> u8 {
    debug_assert!(b != 0, "division by zero in GF(256)");
    if a == 0 {
        return 0;
    }
    // Fermat's little theorem in GF(2^8): b^(-1) = b^254
    let inv = gf256_pow(b, 254);
    gf256_mul(a, inv)
}
