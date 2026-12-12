//! Pure Hash-Based Root of Trust (`NIST FIPS 205 SLH-DSA-SHAKE-256f`),
//! IETF PLANTS-inspired Merkle Tree Certificates (MTCs) / Binary Transparency Log,
//! and Daily Beacon-Anchored Warrant Canaries.
//!
//! Root-of-trust signatures rely solely on the hash-function security of SHAKE-256 / SHA3-256
//! (independent of RSA, ECDSA P-256, and lattice assumptions). Key encapsulation elsewhere in
//! `vahren-core` uses hybrid `X25519 + FIPS 203 ML-KEM-1024` (combining classical ECC with
//! Module-LWE so an attacker must break both).

use fips205::slh_dsa_shake_256f;
use fips205::traits::{SerDes, Signer, Verifier};
use sha3::{Digest, Sha3_256};

/// Vahren Swiss *Stiftung* hash-based root signing authority (`FIPS 205 SLH-DSA-SHAKE-256f`).
pub struct RootAuthority {
    pk: slh_dsa_shake_256f::PublicKey,
    sk: slh_dsa_shake_256f::PrivateKey,
}

impl RootAuthority {
    pub fn generate() -> Result<Self, String> {
        let (pk, sk) =
            slh_dsa_shake_256f::try_keygen().map_err(|e| format!("SLH-DSA keygen failed: {e}"))?;
        Ok(Self { pk, sk })
    }

    pub fn public_key_bytes(&self) -> Vec<u8> {
        self.pk.clone().into_bytes().to_vec()
    }

    pub fn sign(&self, message: &[u8], context: &[u8]) -> Result<Vec<u8>, String> {
        let sig = self
            .sk
            .try_sign(message, context, true)
            .map_err(|e| format!("SLH-DSA sign failed: {e}"))?;
        Ok(sig.to_vec())
    }

    pub fn verify_with_pk_bytes(
        pk_bytes: &[u8],
        message: &[u8],
        signature: &[u8],
        context: &[u8],
    ) -> bool {
        let Ok(pk_arr): Result<[u8; slh_dsa_shake_256f::PK_LEN], _> = pk_bytes.try_into() else {
            return false;
        };
        let Ok(sig_arr): Result<[u8; slh_dsa_shake_256f::SIG_LEN], _> = signature.try_into() else {
            return false;
        };
        let Ok(pk) = slh_dsa_shake_256f::PublicKey::try_from_bytes(pk_arr) else {
            return false;
        };
        pk.verify(message, &sig_arr, context)
    }
}

/// Compact logarithmic inclusion proof step inside a Binary Transparency / MTC Merkle Tree.
#[derive(Debug, Clone)]
pub struct MerkleStep {
    pub sibling_hash: [u8; 32],
    pub sibling_is_left: bool,
}

/// Compact Merkle Tree Certificate / Enclave Binary Transparency Inclusion Proof.
/// Amortizes a single 49.8 KB `SLH-DSA-SHAKE-256f` root signature across thousands of
/// reproducible enclave images or client releases with `O(log N)` handshake proofs.
#[derive(Debug, Clone)]
pub struct MerkleInclusionProof {
    pub leaf_index: usize,
    pub leaf_data: Vec<u8>,
    pub proof_steps: Vec<MerkleStep>,
    pub signed_root: [u8; 32],
    pub root_signature: Vec<u8>,
}

pub struct BinaryTransparencyLog {
    leaves: Vec<Vec<u8>>,
    leaf_hashes: Vec<[u8; 32]>,
}

impl BinaryTransparencyLog {
    pub fn new() -> Self {
        Self {
            leaves: Vec::new(),
            leaf_hashes: Vec::new(),
        }
    }

    pub fn append(&mut self, entry: Vec<u8>) -> usize {
        let idx = self.leaves.len();
        self.leaf_hashes.push(hash_leaf(&entry));
        self.leaves.push(entry);
        idx
    }

    pub fn root(&self) -> [u8; 32] {
        if self.leaf_hashes.is_empty() {
            return [0u8; 32];
        }
        let mut level = self.leaf_hashes.clone();
        while level.len() > 1 {
            let mut next = Vec::with_capacity(level.len().div_ceil(2));
            for chunk in level.chunks(2) {
                if chunk.len() == 2 {
                    next.push(hash_node(&chunk[0], &chunk[1]));
                } else {
                    next.push(hash_node(&chunk[0], &chunk[0]));
                }
            }
            level = next;
        }
        level[0]
    }

    /// Issue a signed Merkle Inclusion Proof (MTC-style) for `leaf_index`.
    pub fn issue_proof(
        &self,
        leaf_index: usize,
        authority: &RootAuthority,
    ) -> Result<MerkleInclusionProof, String> {
        if leaf_index >= self.leaves.len() {
            return Err("leaf index out of bounds".into());
        }

        let mut proof_steps = Vec::new();
        let mut level = self.leaf_hashes.clone();
        let mut idx = leaf_index;

        while level.len() > 1 {
            let is_right = idx % 2 == 1;
            let sibling_idx = if is_right {
                idx - 1
            } else if idx + 1 < level.len() {
                idx + 1
            } else {
                idx
            };

            proof_steps.push(MerkleStep {
                sibling_hash: level[sibling_idx],
                sibling_is_left: is_right,
            });

            let mut next = Vec::with_capacity(level.len().div_ceil(2));
            for chunk in level.chunks(2) {
                if chunk.len() == 2 {
                    next.push(hash_node(&chunk[0], &chunk[1]));
                } else {
                    next.push(hash_node(&chunk[0], &chunk[0]));
                }
            }
            level = next;
            idx /= 2;
        }

        let signed_root = level[0];
        let root_signature = authority.sign(&signed_root, b"vahren-bt-merkle-root")?;

        Ok(MerkleInclusionProof {
            leaf_index,
            leaf_data: self.leaves[leaf_index].clone(),
            proof_steps,
            signed_root,
            root_signature,
        })
    }
}

impl Default for BinaryTransparencyLog {
    fn default() -> Self {
        Self::new()
    }
}

/// Client-side verification of an MTC / Binary Transparency inclusion proof.
pub fn verify_merkle_inclusion(proof: &MerkleInclusionProof, root_pk_bytes: &[u8]) -> bool {
    if !RootAuthority::verify_with_pk_bytes(
        root_pk_bytes,
        &proof.signed_root,
        &proof.root_signature,
        b"vahren-bt-merkle-root",
    ) {
        return false;
    }

    let mut current = hash_leaf(&proof.leaf_data);
    let mut derived_index: usize = 0;
    for (level, step) in proof.proof_steps.iter().enumerate() {
        if level >= usize::BITS as usize {
            return false;
        }
        if step.sibling_is_left {
            derived_index |= 1usize << level;
            current = hash_node(&step.sibling_hash, &current);
        } else {
            current = hash_node(&current, &step.sibling_hash);
        }
    }

    derived_index == proof.leaf_index && current == proof.signed_root
}

fn hash_leaf(data: &[u8]) -> [u8; 32] {
    let mut h = Sha3_256::new();
    h.update([0x00]); // RFC 6962-style domain separation for leaf nodes
    h.update(data);
    h.finalize().into()
}

fn hash_node(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha3_256::new();
    h.update([0x01]); // Domain separation for internal nodes (prevents second-preimage attacks)
    h.update(left);
    h.update(right);
    h.finalize().into()
}

/// Daily `SLH-DSA`-signed Warrant Canary anchored to a public unpredictability beacon.
#[derive(Debug, Clone)]
pub struct WarrantCanary {
    pub epoch_day: u64,
    pub public_beacon_hex: String,
    pub statement: String,
    pub signature: Vec<u8>,
}

impl WarrantCanary {
    fn canonical_payload(epoch_day: u64, public_beacon_hex: &str, statement: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(24 + public_beacon_hex.len() + statement.len());
        out.extend_from_slice(b"VAHREN-CANARY-v2");
        out.extend_from_slice(&epoch_day.to_be_bytes());
        out.extend_from_slice(&(public_beacon_hex.len() as u32).to_be_bytes());
        out.extend_from_slice(public_beacon_hex.as_bytes());
        out.extend_from_slice(&(statement.len() as u32).to_be_bytes());
        out.extend_from_slice(statement.as_bytes());
        out
    }

    pub fn issue(
        epoch_day: u64,
        public_beacon_hex: &str,
        statement: &str,
        authority: &RootAuthority,
    ) -> Result<Self, String> {
        let payload = Self::canonical_payload(epoch_day, public_beacon_hex, statement);
        let signature = authority.sign(&payload, b"vahren-warrant-canary")?;
        Ok(Self {
            epoch_day,
            public_beacon_hex: public_beacon_hex.to_string(),
            statement: statement.to_string(),
            signature,
        })
    }

    pub fn verify(&self, root_pk_bytes: &[u8], expected_min_day: u64) -> bool {
        if self.epoch_day < expected_min_day {
            return false;
        }
        let payload =
            Self::canonical_payload(self.epoch_day, &self.public_beacon_hex, &self.statement);
        RootAuthority::verify_with_pk_bytes(
            root_pk_bytes,
            &payload,
            &self.signature,
            b"vahren-warrant-canary",
        )
    }
}
