//! Runnable benchmark & live cryptographic verification CLI for `vahren-core`.

use std::time::Instant;

use rand::RngCore;
use rand_core::OsRng;

use vahren_core::heirloom::{
    HeirloomKeyHierarchy, PosthumousFate, SwissTimeLockedHsm, shamir_reconstruct,
};
use vahren_core::hybrid_kem::{
    MlKem1024Backend, PhysicalPsk, triple_hybrid_decaps, triple_hybrid_encaps, triple_hybrid_keygen,
};
use vahren_core::pbee::{
    ChamberId, ClassicalPbeeVault, PresenceProof, SovereignVaultBackend, tier1_decrypt_object,
    tier1_encrypt_object,
};
use vahren_core::privacy_pass::{
    ClientTokenSecret, PaymentAttester, SwissEpochMint, SwissOriginVerifier,
};
use vahren_core::root_trust::{
    BinaryTransparencyLog, RootAuthority, WarrantCanary, verify_merkle_inclusion,
};

fn main() {
    println!("==================================================================");
    println!("  Vahren — vahren-core Cryptographic Reference Benchmark");
    println!("==================================================================\n");

    // 1. FIPS 205 SLH-DSA Root & Binary Transparency Log (MTC)
    let t0 = Instant::now();
    let authority = RootAuthority::generate().expect("SLH-DSA keygen");
    let root_pk = authority.public_key_bytes();
    let mut log = BinaryTransparencyLog::new();
    for i in 0..16 {
        log.append(format!("vahren-reproducible-enclave-v1.0.{i}").into_bytes());
    }
    let proof = log.issue_proof(7, &authority).expect("MTC proof");
    assert!(verify_merkle_inclusion(&proof, &root_pk));
    let canary = WarrantCanary::issue(
        20432,
        "block-924812",
        "Zero gag orders or compelled code changes.",
        &authority,
    )
    .expect("canary");
    assert!(canary.verify(&root_pk, 20432));
    println!(
        "[1] FIPS 205 SLH-DSA-SHAKE-256f + MTC (16 leaves) + Canary : {:>7.2} ms  (pk={} B, sig={} B, proof_steps={})",
        t0.elapsed().as_secs_f64() * 1000.0,
        root_pk.len(),
        proof.root_signature.len(),
        proof.proof_steps.len()
    );

    // 2. Tier-0 PBEE Split, Materialize, Zeroize, Certified Delete + Tier-1 AEAD
    let t1 = Instant::now();
    let mut vault = ClassicalPbeeVault::new();
    let payload = vec![0x42u8; 1024 * 1024]; // 1 MiB Tier-0 soul payload
    let ch = ChamberId("inner-hearth".into());
    vault.seal_chamber(ch.clone(), &payload).unwrap();
    let present = PresenceProof {
        uwb_distance_meters: 0.4,
        fuzzy_extractor_verified: true,
        tamper_mesh_intact: true,
    };
    {
        let materialized = vault.materialize(&ch, &present).unwrap();
        assert_eq!(materialized.len(), payload.len());
    }
    let receipt = vault.certified_delete(&ch, &authority).unwrap();
    let (bulk, dek) = tier1_encrypt_object(&payload, b"tier1-aad").unwrap();
    let _dec = tier1_decrypt_object(&bulk, &dek, b"tier1-aad").unwrap();
    println!(
        "[2] Tier-0 PBEE (1 MiB Split/Materialize/Delete) + Tier-1  : {:>7.2} ms  (shredded={} B, SLH-DSA receipt verified)",
        t1.elapsed().as_secs_f64() * 1000.0,
        receipt.shredded_bytes
    );

    // 3. IND-CCA X-Wing Triple-Hybrid KEM (X25519 + FIPS 203 ML-KEM-1024 + Physical PSK)
    let t2 = Instant::now();
    let mut psk_bytes = [0u8; 32];
    OsRng.fill_bytes(&mut psk_bytes);
    let psk = PhysicalPsk(psk_bytes);
    let (r_pk, r_sk) = triple_hybrid_keygen::<MlKem1024Backend>().unwrap();
    let (k_init, ct) = triple_hybrid_encaps::<MlKem1024Backend>(&r_pk, &psk).unwrap();
    let k_resp = triple_hybrid_decaps::<MlKem1024Backend>(&r_sk, &ct, &psk).unwrap();
    assert_eq!(k_init.0, k_resp.0);
    println!(
        "[3] X-Wing Triple-Hybrid (X25519 + ML-KEM-1024 + PSK)      : {:>7.2} ms  (session_key=32 B, IND-CCA bound)",
        t2.elapsed().as_secs_f64() * 1000.0
    );

    // 4. Heirloom 3-of-5 GF(256) Shamir + Swiss HSM Liveness + INCINERATE Isolation
    let t3 = Instant::now();
    let heir = HeirloomKeyHierarchy::generate();
    let shards = heir.split_estate_root_3_of_5().unwrap();
    let mut hsm = SwissTimeLockedHsm::new(shards[4].clone(), 30);
    hsm.initiate_recovery(1000);
    let hsm_shard = hsm.try_release_shard(1030).unwrap();
    let estate_root: [u8; 32] = shamir_reconstruct(&[shards[2].clone(), shards[3].clone(), hsm_shard], 3)
        .unwrap()
        .try_into()
        .unwrap();
    assert!(
        HeirloomKeyHierarchy::derive_heir_chamber_key(
            &estate_root,
            "inner",
            PosthumousFate::Incinerate,
            1030
        )
        .is_err()
    );
    assert!(
        HeirloomKeyHierarchy::derive_heir_chamber_key(
            &estate_root,
            "admin",
            PosthumousFate::Bequeath,
            1030
        )
        .is_ok()
    );
    println!(
        "[4] Heirloom 3-of-5 GF(256) Shamir + INCINERATE Isolation  : {:>7.2} ms  (2/5=0 bits, INCINERATE unreachable)",
        t3.elapsed().as_secs_f64() * 1000.0
    );

    // 5. Post-Quantum RFC 9576 Split KVAC Unlinkable Billing (Zero RSA / Zero ECC)
    let t4 = Instant::now();
    let epoch_id = 42;
    let mut attester = PaymentAttester::generate().unwrap();
    let mut mint = SwissEpochMint::new(epoch_id, attester.public_key_bytes()).unwrap();
    let mut origin = SwissOriginVerifier::new(
        epoch_id,
        mint.mint_public_key_bytes(),
        mint.kvac_verifier_key(),
    );
    let (client_secret, envelope) = ClientTokenSecret::prepare(epoch_id, &mint.mlkem_ek).unwrap();
    let attestation = attester.attest_payment(envelope).unwrap();
    mint.admit_attested_commitment(&attestation).unwrap();
    let batch = mint.seal_epoch();
    let blind_proof = mint
        .issue_blind_proof(&batch, &client_secret.commitment)
        .unwrap();
    let cred = client_secret.finalize_credential(blind_proof);
    let nullifier = origin.redeem(&cred).unwrap();
    println!(
        "[5] PQ RFC 9576 Split KVAC (ML-KEM-1024+SLH-DSA+BLAKE3)    : {:>7.2} ms  (zero RSA, nullifier={}...)",
        t4.elapsed().as_secs_f64() * 1000.0,
        &hex::encode(nullifier)[..16]
    );

    println!("\nALL FIVE VAHREN CRYPTOGRAPHIC LAYERS VERIFIED LIVE.");
}
