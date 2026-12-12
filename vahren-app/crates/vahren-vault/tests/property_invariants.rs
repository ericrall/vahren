//! Property-based cryptographic & container uniformity invariants for `vahren-vault` (NLnet M1).
//!
//! Verifies across randomized payloads:
//! - Exact 512B (record) and 4 KiB (attachment) bucket padding alignment & lossless round-trip
//! - `XChaCha20-Poly1305` AAD binding (`record_id`, `bucket_tag`) and 1-bit tamper rejection
//! - 24-word Emergency Recovery Sheet (184-bit entropy + 8-bit BLAKE3 checksum) lossless recovery,
//!   flexible formatting tolerance, 100% checksum-word tamper rejection, and distinct-KEK isolation
//! - Cryptographic chamber key & opaque bucket tag separation across independent roots

use proptest::prelude::*;
use vahren_vault::crypto::{
    ATTACHMENT_PADDING_BUCKET, CHAMBER_FAMILY_ESTATE, CHAMBER_INNER_HEARTH, RECORD_PADDING_BUCKET,
    TOUCHID_WRAP_LEN, UnlockedKeys, VaultMode, decrypt_attachment_aead, decrypt_record_aead,
    derive_bucket_tag, derive_chamber_subkey, encrypt_attachment_aead, encrypt_record_aead,
    open_touchid_root_wrap, pad_payload_bucket, seal_touchid_root_wrap, unpad_payload,
};
use vahren_vault::heirloom::{decode_shard_paper_code, encode_shard_paper_code};
use vahren_vault::recovery_kit::{
    WORDLIST, encode_entropy_to_mnemonic, parse_recovery_mnemonic,
};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn prop_bucket_padding_exact_alignment_and_roundtrip(
        payload in prop::collection::vec(any::<u8>(), 0..9000),
        use_attachment_bucket in any::<bool>(),
    ) {
        let bucket = if use_attachment_bucket {
            ATTACHMENT_PADDING_BUCKET
        } else {
            RECORD_PADDING_BUCKET
        };
        let padded = pad_payload_bucket(&payload, bucket);
        prop_assert!(padded.len() >= bucket);
        prop_assert_eq!(padded.len() % bucket, 0);

        let unpadded = unpad_payload(&padded).expect("unpad");
        prop_assert_eq!(unpadded, payload);
    }

    #[test]
    fn prop_record_aead_512b_uniformity_and_tamper_rejection(
        key in any::<[u8; 32]>(),
        bucket_tag in any::<[u8; 32]>(),
        record_id in "[a-f0-9]{8,32}",
        payload in prop::collection::vec(any::<u8>(), 0..3000),
        flip_idx in any::<usize>(),
    ) {
        let (nonce, mut ct) =
            encrypt_record_aead(&key, &record_id, &bucket_tag, &payload).expect("encrypt");
        prop_assert!(ct.len() >= RECORD_PADDING_BUCKET + 16);
        prop_assert_eq!(ct.len() % RECORD_PADDING_BUCKET, 16);

        let dec = decrypt_record_aead(&key, &record_id, &bucket_tag, &nonce, &ct).expect("decrypt");
        prop_assert_eq!(dec, payload);

        // Wrong record_id AAD fails
        let wrong_id = format!("{record_id}x");
        prop_assert!(decrypt_record_aead(&key, &wrong_id, &bucket_tag, &nonce, &ct).is_err());

        // Wrong bucket_tag AAD fails
        let mut wrong_tag = bucket_tag;
        wrong_tag[0] ^= 0x01;
        prop_assert!(decrypt_record_aead(&key, &record_id, &wrong_tag, &nonce, &ct).is_err());

        // Any single bit flip in ciphertext or tag fails
        let idx = flip_idx % ct.len();
        ct[idx] ^= 0x01;
        prop_assert!(decrypt_record_aead(&key, &record_id, &bucket_tag, &nonce, &ct).is_err());
    }

    #[test]
    fn prop_attachment_aead_4k_uniformity_and_roundtrip(
        key in any::<[u8; 32]>(),
        bucket_tag in any::<[u8; 32]>(),
        att_id in "[a-f0-9]{8,32}",
        payload in prop::collection::vec(any::<u8>(), 0..10000),
    ) {
        let (nonce, ct) =
            encrypt_attachment_aead(&key, &att_id, &bucket_tag, &payload).expect("encrypt");
        prop_assert!(ct.len() >= ATTACHMENT_PADDING_BUCKET + 16);
        prop_assert_eq!(ct.len() % ATTACHMENT_PADDING_BUCKET, 16);

        let dec =
            decrypt_attachment_aead(&key, &att_id, &bucket_tag, &nonce, &ct).expect("decrypt");
        prop_assert_eq!(dec, payload);
    }

    #[test]
    fn prop_recovery_24_word_mnemonic_roundtrip_and_tamper_guarantees(
        entropy in any::<[u8; 23]>(),
        alt_offset in 1usize..255usize,
        corrupt_pos in 0usize..23usize,
    ) {
        let (words, kek, fp) = encode_entropy_to_mnemonic(&entropy);
        prop_assert_eq!(words.len(), 24);
        prop_assert_eq!(fp.len(), 12);

        // Plain space-separated round-trip
        let parsed = parse_recovery_mnemonic(&words.join(" ")).expect("parse plain");
        prop_assert_eq!(parsed, kek);

        // Numbered, mixed-case, comma/newline formatted round-trip (as typed from printed sheet)
        let formatted: String = words
            .iter()
            .enumerate()
            .map(|(i, w)| format!("{}. {}", i + 1, w.to_ascii_uppercase()))
            .collect::<Vec<_>>()
            .join(", ");
        let parsed_fmt = parse_recovery_mnemonic(&formatted).expect("parse formatted");
        prop_assert_eq!(parsed_fmt, kek);

        // Altering the 24th (checksum) word to ANY other wordlist entry MUST ALWAYS fail
        let mut bad_checksum_words = words.clone();
        let orig_chk_idx = WORDLIST
            .iter()
            .position(|&w| w == bad_checksum_words[23])
            .unwrap();
        bad_checksum_words[23] = WORDLIST[(orig_chk_idx + alt_offset) % 256].to_string();
        prop_assert!(parse_recovery_mnemonic(&bad_checksum_words.join(" ")).is_err());

        // Altering any entropy word (1..23) either fails the 8-bit checksum (255/256)
        // OR derives a completely different 256-bit KEK (so Slot 2 AEAD always rejects)
        let mut tampered = words.clone();
        let orig_idx = WORDLIST
            .iter()
            .position(|&w| w == tampered[corrupt_pos])
            .unwrap();
        tampered[corrupt_pos] = WORDLIST[(orig_idx + alt_offset) % 256].to_string();
        if let Ok(other_kek) = parse_recovery_mnemonic(&tampered.join(" ")) {
            prop_assert_ne!(other_kek, kek);
        }
    }

    #[test]
    fn prop_chamber_key_and_bucket_isolation(
        root_a in any::<[u8; 32]>(),
        root_b in any::<[u8; 32]>(),
    ) {
        prop_assume!(root_a != root_b);
        prop_assert_ne!(
            derive_chamber_subkey(&root_a, CHAMBER_INNER_HEARTH),
            derive_chamber_subkey(&root_b, CHAMBER_INNER_HEARTH)
        );
        prop_assert_ne!(
            derive_chamber_subkey(&root_a, CHAMBER_INNER_HEARTH),
            derive_chamber_subkey(&root_a, CHAMBER_FAMILY_ESTATE)
        );
        prop_assert_ne!(
            derive_bucket_tag(&root_a, CHAMBER_INNER_HEARTH),
            derive_bucket_tag(&root_a, CHAMBER_FAMILY_ESTATE)
        );
    }

    #[test]
    fn prop_paper_envelope_code_roundtrip_normalization_and_tamper_rejection(
        index in 1u8..=5u8,
        shard_bytes in any::<[u8; 32]>(),
    ) {
        let code = encode_shard_paper_code(index, &shard_bytes);
        let expected_prefix = format!("VHRN-{index}-");
        prop_assert!(code.starts_with(&expected_prefix));

        // Exact round-trip
        let decoded = decode_shard_paper_code(&code).expect("decode exact");
        prop_assert_eq!(decoded.index, index);
        prop_assert_eq!(decoded.bytes.as_slice(), shard_bytes.as_slice());

        // Human look-alike normalization (lowercase, spaces, O->0, I/L->1)
        let noisy = code
            .to_ascii_lowercase()
            .replace('-', " ")
            .replacen(' ', "-", 2)
            .replace('0', "o")
            .replace('1', "l");
        // Note: replacing '1' in VHRN-1- prefix would turn index into 'l', so test body normalization:
        let (prefix, body) = code.split_at(7); // "VHRN-X-"
        let noisy_body = body
            .to_ascii_lowercase()
            .replace('-', " ")
            .replace('0', "O")
            .replace('1', "I");
        let _ = noisy;
        let decoded_noisy =
            decode_shard_paper_code(&format!("{prefix}{noisy_body}")).expect("decode noisy");
        prop_assert_eq!(decoded_noisy.bytes.as_slice(), shard_bytes.as_slice());

        // Changing the final character MUST fail canonical padding / checksum check 100% of the time
        let mut tampered = code.clone();
        let last = tampered.pop().unwrap();
        let alt = if last == 'A' { 'B' } else { 'A' };
        tampered.push(alt);
        prop_assert!(decode_shard_paper_code(&tampered).is_err());
    }

    #[test]
    fn prop_touchid_kek_root_wrap_roundtrip_aad_and_tamper_rejection(
        primary in any::<[u8; 32]>(),
        secondary in any::<[u8; 32]>(),
        vault_id in "[a-f0-9]{16,32}",
        flip_idx in 0usize..TOUCHID_WRAP_LEN,
        flip_mask in 1u8..=255u8,
    ) {
        let keys = UnlockedKeys {
            primary_root: primary,
            secondary_root: secondary,
            mode: VaultMode::Real,
        };
        let (kek, blob) = seal_touchid_root_wrap(&keys, &vault_id).expect("seal touchid wrap");
        prop_assert_eq!(blob.len(), TOUCHID_WRAP_LEN);

        // Exact unwrap restores identical Real roots
        let opened = open_touchid_root_wrap(&kek, &vault_id, &blob).expect("open touchid wrap");
        prop_assert_eq!(opened.primary_root, primary);
        prop_assert_eq!(opened.secondary_root, secondary);
        prop_assert_eq!(opened.mode, VaultMode::Real);

        // Wrong vault_id AAD MUST fail
        let wrong_vault = format!("{vault_id}x");
        prop_assert!(open_touchid_root_wrap(&kek, &wrong_vault, &blob).is_err());

        // Flipping ANY single byte in header, nonce, or ciphertext MUST fail
        let mut tampered = blob;
        tampered[flip_idx] ^= flip_mask;
        prop_assert!(open_touchid_root_wrap(&kek, &vault_id, &tampered).is_err());

        // Decoy keys MUST be rejected from Touch ID wrapping
        let decoy = UnlockedKeys {
            primary_root: primary,
            secondary_root: secondary,
            mode: VaultMode::Decoy,
        };
        prop_assert!(seal_touchid_root_wrap(&decoy, &vault_id).is_err());
    }
}
