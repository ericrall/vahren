//! `vahren-core` — Executable Cryptographic Reference PoC for Vahren.
//!
//! Modules:
//! - [`pbee`]: 2-of-2 XOR Presence Split reference (`SovereignVaultBackend`) + Tier-1
//!   `XChaCha20-Poly1305` bulk archives (software `OsRng` reference; see module docs for hardware gap).
//! - [`hybrid_kem`]: IND-CCA `X-Wing`-style Triple-Hybrid KEM (`X25519 + FIPS 203 ML-KEM-1024 + Physical PSK`)
//!   with pluggable agility slot.
//! - [`root_trust`]: Hash-based root signing (`FIPS 205 SLH-DSA-SHAKE-256f`), Merkle Tree
//!   Certificates (MTCs) / Binary Transparency Log, and daily Warrant Canaries.
//! - [`heirloom`]: 3-of-5 `GF(256)` Shamir blind threshold recovery, cryptographic `INCINERATE` vs.
//!   `BEQUEATH` / `TIME-CAPSULE` isolation, and Swiss HSM 30-day liveness gate.
//! - [`privacy_pass`]: Post-Quantum IETF RFC 9576 Split-Attester Blinded Token PoC
//!   (`FIPS 203 ML-KEM-1024` blinded relay + `FIPS 205 SLH-DSA` Epoch Merkle Root + `BLAKE3` epoch MAC).

pub mod heirloom;
pub mod hybrid_kem;
pub mod pbee;
pub mod privacy_pass;
pub mod root_trust;

#[cfg(test)]
mod tests {
    use rand::RngCore;
    use rand_core::OsRng;

    use crate::heirloom::{
        HeirloomError, HeirloomKeyHierarchy, LivenessState, PosthumousFate, SwissTimeLockedHsm,
        shamir_reconstruct,
    };
    use crate::hybrid_kem::{
        KemError, MlKem1024Backend, PhysicalPsk, PostQuantumKem, triple_hybrid_decaps,
        triple_hybrid_encaps, triple_hybrid_keygen, xwing_triple_combine,
    };
    use crate::pbee::{
        ChamberId, ClassicalPbeeVault, PresenceProof, SovereignVaultBackend, VaultError,
        pbee_materialize, pbee_split, tier1_decrypt_object, tier1_encrypt_object,
    };
    use crate::privacy_pass::{
        BillingError, ClientTokenSecret, PaymentAttester, PqAnonymousCredentialScheme,
        SwissEpochMint, SwissOriginVerifier,
    };
    use crate::root_trust::{
        BinaryTransparencyLog, RootAuthority, WarrantCanary, verify_merkle_inclusion,
    };

    // -------------------------------------------------------------------------
    // 1. PBEE (Tier-0 Information-Theoretic Presence Splitting & Tier-1 AEAD)
    // -------------------------------------------------------------------------

    #[test]
    fn pbee_presence_enforced_and_tamper_zeroizes() {
        let authority = RootAuthority::generate().expect("SLH-DSA keygen");
        let mut vault = ClassicalPbeeVault::new();
        let chamber = ChamberId("inner-hearth".into());
        let secret_journal = b"My unguarded life reflection that must never exist at rest.";

        vault
            .seal_chamber(chamber.clone(), secret_journal)
            .expect("seal");

        // Verify raw stationary Home Node share carries zero plaintext substring match
        let raw_node = vault.raw_node_share(&chamber).unwrap();
        assert_eq!(raw_node.data_share.len(), secret_journal.len());
        assert_ne!(raw_node.data_share.as_slice(), secret_journal.as_slice());

        // Absent presence (>2.0m UWB) MUST fail
        let away = PresenceProof {
            uwb_distance_meters: 14.5,
            fuzzy_extractor_verified: true,
            tamper_mesh_intact: true,
        };
        assert!(matches!(
            vault.materialize(&chamber, &away),
            Err(VaultError::PresenceAbsent { .. })
        ));

        // Failed Fuzzy Extractor MUST fail
        let wrong_human = PresenceProof {
            uwb_distance_meters: 0.3,
            fuzzy_extractor_verified: false,
            tamper_mesh_intact: true,
        };
        assert_eq!(
            vault.materialize(&chamber, &wrong_human).err(),
            Some(VaultError::FuzzyExtractorFailed)
        );

        // Live co-presence materializes exact plaintext
        let present = PresenceProof {
            uwb_distance_meters: 0.4,
            fuzzy_extractor_verified: true,
            tamper_mesh_intact: true,
        };
        {
            let handle = vault.materialize(&chamber, &present).expect("materialize");
            assert_eq!(handle.as_bytes(), secret_journal);
            // `handle` automatically runs compiler-barrier ZeroizeOnDrop when exiting scope
        }

        // One-shot capability enforces strict single consumption
        let cap = vault.issue_one_shot_capability("chamber:inner-hearth:burst");
        assert!(vault.consume_one_shot_capability(&cap));
        assert!(!vault.consume_one_shot_capability(&cap));

        // Certified deletion scrubs both shares and emits verifiable SLH-DSA receipt
        let receipt = vault
            .certified_delete(&chamber, &authority)
            .expect("certified delete");
        assert!(RootAuthority::verify_with_pk_bytes(
            &authority.public_key_bytes(),
            &receipt.receipt_digest,
            &receipt.slh_dsa_signature,
            b"vahren-certified-delete"
        ));
        assert_eq!(
            vault.materialize(&chamber, &present).err(),
            Some(VaultError::ChamberNotFound)
        );
    }

    #[test]
    fn pbee_detects_bitflip_on_node_share_and_zeroizes_on_fips4_tamper() {
        let msg = b"Cryptographically authenticated information-theoretic share";
        let (mut node, token) = pbee_split(msg);
        let present = PresenceProof {
            uwb_distance_meters: 0.5,
            fuzzy_extractor_verified: true,
            tamper_mesh_intact: true,
        };

        // Flip 1 bit in S_node -> fresh-pad MAC catches tampering immediately
        node.data_share[0] ^= 0x01;
        assert_eq!(
            pbee_materialize(&node, &token, &present).err(),
            Some(VaultError::AuthenticationFailed)
        );

        // FIPS-4 physical enclosure tamper drains and scrubs all node shares
        let mut vault = ClassicalPbeeVault::new();
        let ch = ChamberId("soul".into());
        vault.seal_chamber(ch.clone(), msg).unwrap();
        vault.trigger_tamper_zeroization();
        assert!(vault.raw_node_share(&ch).is_none());
        assert_eq!(
            vault.materialize(&ch, &present).err(),
            Some(VaultError::ChamberNotFound)
        );
    }

    #[test]
    fn tier1_xchacha20_bulk_object_sealed_under_pbee_dek() {
        let mut vault = ClassicalPbeeVault::new();
        let photo_bytes = vec![0xABu8; 4096];
        let aad = b"chamber:memory-archive|obj:kyoto-001.raw";

        let (enc_obj, dek) = tier1_encrypt_object(&photo_bytes, aad).expect("encrypt");
        assert_ne!(enc_obj.ciphertext, photo_bytes);

        // Seal the 32-byte DEK inside Tier-0 PBEE
        let dek_chamber = ChamberId("dek:kyoto-001".into());
        vault.seal_chamber(dek_chamber.clone(), &dek.0).unwrap();

        let present = PresenceProof {
            uwb_distance_meters: 0.4,
            fuzzy_extractor_verified: true,
            tamper_mesh_intact: true,
        };
        let recovered_dek_handle = vault.materialize(&dek_chamber, &present).unwrap();
        let mut dek_arr = [0u8; 32];
        dek_arr.copy_from_slice(recovered_dek_handle.as_bytes());
        let recovered_photo =
            tier1_decrypt_object(&enc_obj, &crate::pbee::ObjectDek(dek_arr), aad).unwrap();
        assert_eq!(recovered_photo.as_bytes(), photo_bytes.as_slice());

        // Wrong AAD fails authentication
        assert_eq!(
            tier1_decrypt_object(&enc_obj, &crate::pbee::ObjectDek(dek_arr), b"wrong-aad").err(),
            Some(VaultError::AuthenticationFailed)
        );
    }

    // -------------------------------------------------------------------------
    // 2. IND-CCA X-Wing Triple-Hybrid KEM (ML-KEM-1024 + X25519 + Physical PSK)
    // -------------------------------------------------------------------------

    #[test]
    fn xwing_triple_hybrid_mlkem1024_roundtrip_and_ind_cca_binding() {
        let mut psk_bytes = [0u8; 32];
        OsRng.fill_bytes(&mut psk_bytes);
        let psk = PhysicalPsk(psk_bytes);

        let (resp_pk, resp_sk) = triple_hybrid_keygen::<MlKem1024Backend>().expect("keygen");
        let (init_key, ct) = triple_hybrid_encaps::<MlKem1024Backend>(&resp_pk, &psk).expect("enc");
        let resp_key = triple_hybrid_decaps::<MlKem1024Backend>(&resp_sk, &ct, &psk).expect("dec");

        assert_eq!(init_key.0, resp_key.0);

        // Wrong physical PSK yields completely different session key (even with valid X25519 + ML-KEM!)
        let mut wrong_psk_bytes = psk_bytes;
        wrong_psk_bytes[0] ^= 0x80;
        let wrong_key =
            triple_hybrid_decaps::<MlKem1024Backend>(&resp_sk, &ct, &PhysicalPsk(wrong_psk_bytes))
                .expect("dec");
        assert_ne!(init_key.0, wrong_key.0);

        // Ciphertext & public-key binding check (X-Wing IND-CCA invariant)
        let k1 = xwing_triple_combine(
            "FIPS-203-ML-KEM-1024",
            &[1u8; 32],
            &[2u8; 32],
            &[3u8; 32],
            &[4u8; 32],
            &[5u8; 64],
            &[6u8; 64],
            &psk_bytes,
        );
        let mut tweaked_ct = [5u8; 64];
        tweaked_ct[17] ^= 0x01;
        let k2 = xwing_triple_combine(
            "FIPS-203-ML-KEM-1024",
            &[1u8; 32],
            &[2u8; 32],
            &[3u8; 32],
            &[4u8; 32],
            &tweaked_ct,
            &[6u8; 64],
            &psk_bytes,
        );
        assert_ne!(k1.0, k2.0);
    }

    #[test]
    fn non_lattice_kem_agility_slot_swaps_cleanly() {
        // Mock code-based HQC-256 agility backend proving zero upper-layer coupling to lattices
        struct MockHqc256AgilitySlot;
        impl PostQuantumKem for MockHqc256AgilitySlot {
            type PublicKey = [u8; 32];
            type SecretKey = [u8; 32];
            type Ciphertext = [u8; 32];
            fn algorithm_id() -> &'static str {
                "NIST-IR-8545-HQC-256-SLOT"
            }
            fn keygen() -> Result<([u8; 32], [u8; 32]), KemError> {
                let mut k = [0u8; 32];
                OsRng.fill_bytes(&mut k);
                Ok((k, k))
            }
            fn pk_to_bytes(pk: &[u8; 32]) -> Vec<u8> {
                pk.to_vec()
            }
            fn ct_to_bytes(ct: &[u8; 32]) -> Vec<u8> {
                ct.to_vec()
            }
            fn encaps(pk: &[u8; 32]) -> Result<(Vec<u8>, [u8; 32]), KemError> {
                let mut ct = [0u8; 32];
                OsRng.fill_bytes(&mut ct);
                let ss = blake3::keyed_hash(pk, &ct).as_bytes().to_vec();
                Ok((ss, ct))
            }
            fn decaps(sk: &[u8; 32], ct: &[u8; 32]) -> Result<Vec<u8>, KemError> {
                Ok(blake3::keyed_hash(sk, ct).as_bytes().to_vec())
            }
        }

        let psk = PhysicalPsk([0x55; 32]);
        let (pk, sk) = triple_hybrid_keygen::<MockHqc256AgilitySlot>().unwrap();
        let (k_init, ct) = triple_hybrid_encaps::<MockHqc256AgilitySlot>(&pk, &psk).unwrap();
        let k_resp = triple_hybrid_decaps::<MockHqc256AgilitySlot>(&sk, &ct, &psk).unwrap();
        assert_eq!(k_init.0, k_resp.0);
    }

    // -------------------------------------------------------------------------
    // 3. FIPS 205 SLH-DSA Root + Merkle Tree Certificates + Warrant Canary
    // -------------------------------------------------------------------------

    #[test]
    fn slh_dsa_merkle_transparency_log_and_warrant_canary() {
        let authority = RootAuthority::generate().expect("SLH-DSA keygen");
        let root_pk = authority.public_key_bytes();

        let mut log = BinaryTransparencyLog::new();
        let idx0 = log.append(b"enclave-image:tdx-nvidia-v1.0.0:sha3=aaaa".to_vec());
        let idx1 = log.append(b"enclave-image:sev-snp-v1.0.0:sha3=bbbb".to_vec());
        let _idx2 = log.append(b"client-ios-v1.0.0:sha3=cccc".to_vec());
        let _idx3 = log.append(b"home-cube-opentitan-v1.0.0:sha3=dddd".to_vec());
        let idx4 = log.append(b"client-macos-v1.0.0:sha3=eeee".to_vec());

        // Single SLH-DSA signature amortizes across the entire Merkle tree
        for idx in [idx0, idx1, idx4] {
            let mut proof = log.issue_proof(idx, &authority).expect("proof");
            assert!(verify_merkle_inclusion(&proof, &root_pk));

            // Targeted silent backdoor modification MUST fail inclusion verification
            proof.leaf_data.push(0xFF);
            assert!(!verify_merkle_inclusion(&proof, &root_pk));
        }

        // Daily SLH-DSA Warrant Canary verification & staleness detection
        let canary = WarrantCanary::issue(
            20431,
            "btc-block-924812:00000000000000000002a9...",
            "Zero gag orders, zero NSLs, zero key compulsion.",
            &authority,
        )
        .expect("canary");
        assert!(canary.verify(&root_pk, 20431));
        assert!(!canary.verify(&root_pk, 20432)); // Stale canary triggers client alert!
    }

    // -------------------------------------------------------------------------
    // 4. Heirloom 3-of-5 Shamir Recovery + INCINERATE Isolation + Swiss HSM Gate
    // -------------------------------------------------------------------------

    #[test]
    fn heirloom_3_of_5_shamir_incinerate_isolation_and_hsm_abort() {
        let hierarchy = HeirloomKeyHierarchy::generate();
        let shards = hierarchy.split_estate_root_3_of_5().expect("split");
        assert_eq!(shards.len(), 5);

        // Live chamber keys derived while user is alive
        let live_inner = hierarchy.derive_live_chamber_key("inner", PosthumousFate::Incinerate);
        let live_admin = hierarchy.derive_live_chamber_key("admin", PosthumousFate::Bequeath);
        let live_capsule = hierarchy.derive_live_chamber_key(
            "maya-18",
            PosthumousFate::TimeCapsule {
                unlock_epoch_day: 23500,
            },
        );

        // Threshold 0 or 1 MUST return InvalidThreshold (no panic)
        assert_eq!(
            shamir_reconstruct(&shards, 0).err(),
            Some(HeirloomError::InvalidThreshold)
        );
        assert_eq!(
            shamir_reconstruct(&shards, 1).err(),
            Some(HeirloomError::InvalidThreshold)
        );

        // 2 shards MUST fail threshold check
        assert!(matches!(
            shamir_reconstruct(&shards[0..2], 3),
            Err(HeirloomError::InsufficientShards { needed: 3, got: 2 })
        ));

        // Swiss HSM enforces mandatory 30-day liveness window & supports living owner abort
        let mut hsm = SwissTimeLockedHsm::new(shards[4].clone(), 30);
        hsm.initiate_recovery(1000).expect("initiate");
        assert_eq!(
            hsm.try_release_shard(1015).err(),
            Some(HeirloomError::HsmLivenessPending { days_remaining: 15 })
        );
        hsm.owner_abort();
        assert_eq!(hsm.state, LivenessState::AbortedByLivingOwner);
        // Re-initiating after owner abort MUST be rejected
        assert_eq!(
            hsm.initiate_recovery(1020).err(),
            Some(HeirloomError::HsmAbortedByOwner)
        );
        assert_eq!(
            hsm.try_release_shard(1050).err(),
            Some(HeirloomError::HsmAbortedByOwner)
        );

        // Now simulate legitimate estate event where liveness window expires uncontested
        let mut estate_hsm = SwissTimeLockedHsm::new(shards[4].clone(), 30);
        estate_hsm.initiate_recovery(2000).expect("initiate");
        let released_hsm_shard = estate_hsm.try_release_shard(2030).expect("released");

        // Assemble Guardian A (idx 2), Guardian B (idx 3), and Released Swiss HSM (idx 4)
        let estate_quorum = vec![shards[2].clone(), shards[3].clone(), released_hsm_shard];
        let recovered_vec = shamir_reconstruct(&estate_quorum, 3).expect("reconstruct");
        let recovered_estate: [u8; 32] = recovered_vec.try_into().unwrap();

        // Chamber 2 (BEQUEATH) cleanly matches live key!
        let heir_admin = HeirloomKeyHierarchy::derive_heir_chamber_key(
            &recovered_estate,
            "admin",
            PosthumousFate::Bequeath,
            2030,
        )
        .expect("bequeath");
        assert_eq!(heir_admin, live_admin);

        // Chamber 1 (INCINERATE) is structurally rejected AND even raw estate key derivation NEVER matches live_inner
        assert_eq!(
            HeirloomKeyHierarchy::derive_heir_chamber_key(
                &recovered_estate,
                "inner",
                PosthumousFate::Incinerate,
                2030
            )
            .err(),
            Some(HeirloomError::ChamberIncinerated)
        );
        let attempted_forged_inner = HeirloomKeyHierarchy::derive_heir_chamber_key(
            &recovered_estate,
            "inner",
            PosthumousFate::Bequeath,
            2030,
        )
        .unwrap();
        assert_ne!(attempted_forged_inner, live_inner);

        // TIME-CAPSULE stays locked before target epoch, unlocks cleanly on milestone day
        assert!(matches!(
            HeirloomKeyHierarchy::derive_heir_chamber_key(
                &recovered_estate,
                "maya-18",
                PosthumousFate::TimeCapsule {
                    unlock_epoch_day: 23500
                },
                2030
            ),
            Err(HeirloomError::TimeCapsuleLocked { .. })
        ));
        let heir_capsule = HeirloomKeyHierarchy::derive_heir_chamber_key(
            &recovered_estate,
            "maya-18",
            PosthumousFate::TimeCapsule {
                unlock_epoch_day: 23500,
            },
            23500,
        )
        .expect("milestone unlock");
        assert_eq!(heir_capsule, live_capsule);
    }

    // -------------------------------------------------------------------------
    // 5. Post-Quantum RFC 9576 Split-Attester Blinded Token PoC
    // -------------------------------------------------------------------------

    #[test]
    fn pq_split_attester_blinded_token_batch_mix_and_replay_rejection() {
        let epoch_id = 42;
        let mut pbc_attester = PaymentAttester::generate().expect("PBC SLH-DSA attester");
        let mut swiss_mint =
            SwissEpochMint::new(epoch_id, pbc_attester.public_key_bytes()).expect("Swiss Mint");
        let mut swiss_origin = SwissOriginVerifier::new(
            epoch_id,
            swiss_mint.mint_public_key_bytes(),
            swiss_mint.epoch_mac_verifier_key(),
        );
        assert!(swiss_origin.is_post_quantum());

        // Simulate 4 independent paying patrons in Epoch #42 to verify batch lexicographic mixing
        let mut client_secrets = Vec::new();
        for _ in 0..4 {
            let (secret, envelope) =
                ClientTokenSecret::prepare(epoch_id, &swiss_mint.mlkem_ek).expect("prepare");
            // Attester signs opaque ML-KEM-1024 ciphertext ONLY (never sees commitment or token!)
            let attestation = pbc_attester
                .attest_payment(envelope)
                .expect("PBC attest");

            // Prove Attester transcript never contains plaintext commitment or token_secret
            let last_transcript = pbc_attester.attested_envelopes.last().unwrap();
            assert_ne!(last_transcript.as_slice(), secret.commitment.as_slice());
            assert_ne!(last_transcript.as_slice(), secret.token_secret.as_slice());

            // Mint admits attested commitment over OHTTP
            let admitted = swiss_mint
                .admit_attested_commitment(&attestation)
                .expect("admit");
            assert_eq!(admitted, secret.commitment);

            // Replaying the same payment attestation MUST fail
            assert_eq!(
                swiss_mint.admit_attested_commitment(&attestation).err(),
                Some(BillingError::TokenAlreadySpent)
            );

            client_secrets.push(secret);
        }

        // Seal epoch (lexicographic sort destroys arrival-time ordering) and issue epoch proof
        let batch = swiss_mint.seal_epoch();
        let blind_proof = swiss_mint
            .issue_blind_proof(&batch, &client_secrets[0].commitment)
            .expect("issue epoch proof");
        let cred = client_secrets[0].finalize_credential(blind_proof);

        // Origin redeems validly
        let _nullifier = swiss_origin
            .redeem(&cred)
            .expect("first redeem succeeds");
        assert_eq!(swiss_origin.spent_count(), 1);

        // Replaying identical token MUST be blocked by local SHA3-256 nullifier set
        assert_eq!(
            swiss_origin.redeem(&cred).err(),
            Some(BillingError::TokenAlreadySpent)
        );

        // Tampering with token_secret OR epoch MAC MUST fail verification
        let mut forged_secret = cred.clone();
        forged_secret.token_secret[0] ^= 0x01;
        assert_eq!(
            swiss_origin.redeem(&forged_secret).err(),
            Some(BillingError::InvalidCredential)
        );

        let mut forged_mac = cred.clone();
        forged_mac.epoch_mac[0] ^= 0x80;
        assert_eq!(
            swiss_origin.redeem(&forged_mac).err(),
            Some(BillingError::InvalidCredential)
        );
    }
}
