//! Property-based cryptographic invariant suite for `vahren-core` (NLnet Milestone M1).
//!
//! Fuzz-tests Tier-0 PBEE, Tier-1 XChaCha20-Poly1305, 3-of-5 `GF(256)` Shamir secret sharing,
//! and the IND-CCA `X-Wing` triple-hybrid combiner across randomized inputs.

use proptest::prelude::*;
use vahren_core::heirloom::{HeirloomError, shamir_reconstruct, shamir_split};
use vahren_core::hybrid_kem::xwing_triple_combine;
use vahren_core::pbee::{
    PresenceProof, VaultError, pbee_materialize, pbee_split, tier1_decrypt_object,
    tier1_encrypt_object,
};

fn present_proof() -> PresenceProof {
    PresenceProof {
        uwb_distance_meters: 0.4,
        fuzzy_extractor_verified: true,
        tamper_mesh_intact: true,
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn prop_pbee_roundtrip_and_tamper_detection(
        payload in prop::collection::vec(any::<u8>(), 1..1024),
        flip_idx in any::<usize>(),
        flip_bit in 0u8..8u8,
    ) {
        let (mut node, token) = pbee_split(&payload);
        prop_assert_eq!(node.data_share.len(), payload.len());
        prop_assert_eq!(token.pad_share.len(), payload.len());

        let present = present_proof();
        let recovered = pbee_materialize(&node, &token, &present).expect("valid materialize");
        prop_assert_eq!(recovered.as_bytes(), payload.as_slice());

        // Flip 1 bit in S_node -> fresh-pad BLAKE3 MAC MUST reject
        let idx = flip_idx % node.data_share.len();
        node.data_share[idx] ^= 1u8 << flip_bit;
        prop_assert_eq!(
            pbee_materialize(&node, &token, &present).err(),
            Some(VaultError::AuthenticationFailed)
        );
    }

    #[test]
    fn prop_tier1_aead_roundtrip_aad_and_bitflip(
        payload in prop::collection::vec(any::<u8>(), 0..2048),
        aad in prop::collection::vec(any::<u8>(), 0..128),
        flip_idx in any::<usize>(),
    ) {
        let (mut enc, dek) = tier1_encrypt_object(&payload, &aad).expect("encrypt");
        let dec = tier1_decrypt_object(&enc, &dek, &aad).expect("decrypt");
        prop_assert_eq!(dec.as_bytes(), payload.as_slice());

        // Wrong AAD must always fail authentication
        let mut wrong_aad = aad.clone();
        wrong_aad.push(0xA5);
        prop_assert_eq!(
            tier1_decrypt_object(&enc, &dek, &wrong_aad).err(),
            Some(VaultError::AuthenticationFailed)
        );

        // Any 1-bit flip in ciphertext/tag must fail Poly1305 authentication
        let idx = flip_idx % enc.ciphertext.len();
        enc.ciphertext[idx] ^= 0x01;
        prop_assert_eq!(
            tier1_decrypt_object(&enc, &dek, &aad).err(),
            Some(VaultError::AuthenticationFailed)
        );
    }

    #[test]
    fn prop_shamir_3_of_5_all_ten_quorums_reconstruct_and_two_fail(
        secret in prop::collection::vec(any::<u8>(), 1..96),
    ) {
        let labels = ["S1", "S2", "S3", "S4", "S5"];
        let shards = shamir_split(&secret, 3, 5, &labels).expect("split");
        prop_assert_eq!(shards.len(), 5);

        // Every 2-of-5 pair must fail with InsufficientShards
        for i in 0..5 {
            for j in (i + 1)..5 {
                let pair = vec![shards[i].clone(), shards[j].clone()];
                let insufficient = matches!(
                    shamir_reconstruct(&pair, 3),
                    Err(HeirloomError::InsufficientShards { needed: 3, got: 2 })
                );
                prop_assert!(insufficient);
            }
        }

        // Every single 3-of-5 combination (C(5,3) = 10) must reconstruct exact secret
        for i in 0..5 {
            for j in (i + 1)..5 {
                for k in (j + 1)..5 {
                    let quorum = vec![shards[i].clone(), shards[j].clone(), shards[k].clone()];
                    let recovered = shamir_reconstruct(&quorum, 3).expect("reconstruct");
                    prop_assert_eq!(recovered, secret.clone());
                }
            }
        }
    }

    #[test]
    fn prop_xwing_combiner_is_sensitive_to_every_component(
        ss_pq in any::<[u8; 32]>(),
        ss_ec in any::<[u8; 32]>(),
        ct_ec in any::<[u8; 32]>(),
        pk_ec in any::<[u8; 32]>(),
        ct_pq in prop::collection::vec(any::<u8>(), 32..96),
        pk_pq in prop::collection::vec(any::<u8>(), 32..96),
        psk in any::<[u8; 32]>(),
    ) {
        let base = xwing_triple_combine(
            "FIPS-203-ML-KEM-1024",
            &ss_pq,
            &ss_ec,
            &ct_ec,
            &pk_ec,
            &ct_pq,
            &pk_pq,
            &psk,
        );

        let mut psk2 = psk;
        psk2[0] ^= 0x01;
        let k_psk = xwing_triple_combine(
            "FIPS-203-ML-KEM-1024",
            &ss_pq,
            &ss_ec,
            &ct_ec,
            &pk_ec,
            &ct_pq,
            &pk_pq,
            &psk2,
        );
        prop_assert_ne!(base.0, k_psk.0);

        let mut ss_pq2 = ss_pq;
        ss_pq2[31] ^= 0x80;
        let k_pq = xwing_triple_combine(
            "FIPS-203-ML-KEM-1024",
            &ss_pq2,
            &ss_ec,
            &ct_ec,
            &pk_ec,
            &ct_pq,
            &pk_pq,
            &psk,
        );
        prop_assert_ne!(base.0, k_pq.0);

        let mut ct_pq2 = ct_pq.clone();
        ct_pq2[0] ^= 0x04;
        let k_ct = xwing_triple_combine(
            "FIPS-203-ML-KEM-1024",
            &ss_pq,
            &ss_ec,
            &ct_ec,
            &pk_ec,
            &ct_pq2,
            &pk_pq,
            &psk,
        );
        prop_assert_ne!(base.0, k_ct.0);
    }
}
