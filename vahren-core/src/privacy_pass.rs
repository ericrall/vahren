//! RFC 9474 / RFC 9576 Unlinkable Paid Conversion (`Privacy Pass` RSA Blind Signatures).
//!
//! Mathematically severs payment identity at `Vahren Operations PBC` (US Billing Issuer)
//! from vault/AI consumption at `Vahren Stiftung` (Swiss Sync Relays & Confidential GPUs):
//! 1. Client generates random 32-byte entitlement token `T` locally and blinds it -> `B(T, r)`.
//! 2. Billing Issuer verifies payment (Apple Pay / Card / Cash) and signs ONLY `B(T, r)`.
//! 3. Client strips blinding factor `r` locally -> valid `(T, Sig(T))`.
//! 4. Swiss Origin verifies `Sig(T)` + checks double-spend nullifier, learning ZERO payer identity.

use std::collections::HashSet;

use blind_rsa_signatures::{
    BlindSignature, BlindingResult, DefaultRng, KeyPair, MessageRandomizer, PSS, PublicKey,
    Randomized, SecretKey, Sha384, Signature,
};
use rand::RngCore;
use rand_core::OsRng;
use sha3::{Digest, Sha3_256};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BillingError {
    KeyGenFailed,
    BlindingFailed,
    SigningFailed,
    UnblindingFailed,
    InvalidCredential,
    TokenAlreadySpent,
}

/// US Billing Gateway (`Vahren Operations PBC`) — sees payment + blinded bytes ONLY.
pub struct BillingIssuer {
    pub pk: PublicKey<Sha384, PSS, Randomized>,
    sk: SecretKey<Sha384, PSS, Randomized>,
    /// Audit log of blinded requests signed (proves PBC never sees unblinded tokens).
    pub signed_blind_transcripts: Vec<Vec<u8>>,
}

impl BillingIssuer {
    /// Generates an RFC 9474 RSA-2048 blind-signing keypair for an entitlement epoch.
    pub fn generate() -> Result<Self, BillingError> {
        let kp = KeyPair::<Sha384, PSS, Randomized>::generate(&mut DefaultRng, 2048)
            .map_err(|_| BillingError::KeyGenFailed)?;
        Ok(Self {
            pk: kp.pk,
            sk: kp.sk,
            signed_blind_transcripts: Vec::new(),
        })
    }

    /// Blindly signs a client's blinded entitlement request after verifying fiat/voucher payment.
    pub fn blind_sign_after_payment(
        &mut self,
        blind_message: &[u8],
    ) -> Result<BlindSignature, BillingError> {
        self.signed_blind_transcripts.push(blind_message.to_vec());
        self.sk
            .blind_sign(blind_message)
            .map_err(|_| BillingError::SigningFailed)
    }
}

/// Client-side ephemeral blinding state held locally until the blind signature returns.
pub struct PendingBlindToken {
    token_bytes: [u8; 32],
    blinding_result: BlindingResult,
}

impl PendingBlindToken {
    pub fn prepare(
        issuer_pk: &PublicKey<Sha384, PSS, Randomized>,
    ) -> Result<Self, BillingError> {
        let mut token_bytes = [0u8; 32];
        OsRng.fill_bytes(&mut token_bytes);

        let blinding_result = issuer_pk
            .blind(&mut DefaultRng, token_bytes)
            .map_err(|_| BillingError::BlindingFailed)?;

        Ok(Self {
            token_bytes,
            blinding_result,
        })
    }

    /// Bytes sent to the Billing Issuer (mathematically blind — statistically independent of `token_bytes`).
    pub fn blinded_request_bytes(&self) -> &[u8] {
        &self.blinding_result.blind_message
    }

    /// Unblinds the issuer's signature locally into a ready-to-redeem anonymous credential.
    pub fn finalize(
        self,
        issuer_pk: &PublicKey<Sha384, PSS, Randomized>,
        blind_sig: &BlindSignature,
    ) -> Result<AnonymousEntitlementToken, BillingError> {
        let signature = issuer_pk
            .finalize(blind_sig, &self.blinding_result, self.token_bytes)
            .map_err(|_| BillingError::UnblindingFailed)?;

        Ok(AnonymousEntitlementToken {
            token_bytes: self.token_bytes,
            msg_randomizer: self.blinding_result.msg_randomizer,
            signature,
        })
    }
}

/// Unlinked anonymous entitlement credential redeemed over OHTTP at Swiss Relays / Confidential GPUs.
#[derive(Clone)]
pub struct AnonymousEntitlementToken {
    pub token_bytes: [u8; 32],
    pub msg_randomizer: Option<MessageRandomizer>,
    pub signature: Signature,
}

/// Swiss Origin Service (`Vahren Stiftung` Relay / Confidential GPU) — verifies token without knowing payer.
pub struct SwissOriginVerifier {
    issuer_pk: PublicKey<Sha384, PSS, Randomized>,
    spent_nullifiers: HashSet<[u8; 32]>,
}

impl SwissOriginVerifier {
    pub fn new(issuer_pk: PublicKey<Sha384, PSS, Randomized>) -> Self {
        Self {
            issuer_pk,
            spent_nullifiers: HashSet::new(),
        }
    }

    /// Verifies cryptographic validity and enforces single-spend nullifier tracking.
    pub fn redeem(&mut self, token: &AnonymousEntitlementToken) -> Result<[u8; 32], BillingError> {
        self.issuer_pk
            .verify(&token.signature, token.msg_randomizer, token.token_bytes)
            .map_err(|_| BillingError::InvalidCredential)?;

        let nullifier: [u8; 32] = Sha3_256::digest(token.token_bytes).into();
        if !self.spent_nullifiers.insert(nullifier) {
            return Err(BillingError::TokenAlreadySpent);
        }

        Ok(nullifier)
    }

    pub fn spent_count(&self) -> usize {
        self.spent_nullifiers.len()
    }
}
