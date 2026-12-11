//! Property-based invariants for `vahren-sync` (`v0.2a` ZK sync frames & fork-preserving merge).

use proptest::prelude::*;
use vahren_sync::envelope::{
    DeltaOp, GENESIS_CHAIN_HASH, ReplicatedJournalState, SYNC_FRAME_BUCKET, SyncDelta,
    UniformSyncFrame, compute_delta_rev_hash,
};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn prop_uniform_sync_frame_4k_alignment_and_tamper_rejection(
        sync_key in any::<[u8; 32]>(),
        stream_id in any::<[u8; 32]>(),
        prev_hash in any::<[u8; 32]>(),
        seq in 1u64..10_000u64,
        title in ".{0,120}",
        body in ".{0,5000}",
        flip_idx in any::<usize>(),
    ) {
        let delta = SyncDelta {
            device_id: "prop-dev".into(),
            record_id: "rec-prop".into(),
            lamport_ts: seq,
            base_rev_hash: None,
            op: DeltaOp::UpsertEntry {
                title,
                body,
                tags: vec!["tag".into()],
                updated_at: 1_796_900_000 + seq,
            },
        };
        let mut frame = UniformSyncFrame::seal(&sync_key, &stream_id, seq, prev_hash, &delta)
            .expect("seal");
        prop_assert!(frame.ciphertext.len() >= SYNC_FRAME_BUCKET + 16);
        prop_assert_eq!(frame.ciphertext.len() % SYNC_FRAME_BUCKET, 16);

        let opened = frame.open(&sync_key, &stream_id, seq, &prev_hash).expect("open");
        prop_assert_eq!(opened, delta);

        // Wrong seq (reorder/rollback) fails
        prop_assert!(frame.open(&sync_key, &stream_id, seq + 1, &prev_hash).is_err());

        // Wrong prev_hash fails
        let mut bad_prev = prev_hash;
        bad_prev[0] ^= 0x01;
        prop_assert!(frame.open(&sync_key, &stream_id, seq, &bad_prev).is_err());

        // Bitflip in ciphertext fails frame hash & Poly1305
        let idx = flip_idx % frame.ciphertext.len();
        frame.ciphertext[idx] ^= 0x01;
        prop_assert!(frame.open(&sync_key, &stream_id, seq, &prev_hash).is_err());
    }

    #[test]
    fn prop_concurrent_merge_is_commutative_and_never_loses_edits(
        body_a in "[a-zA-Z0-9 ]{1,120}",
        body_b in "[a-zA-Z0-9 ]{1,120}",
        ts_a in 2u64..50u64,
        ts_b in 2u64..50u64,
    ) {
        prop_assume!(body_a != body_b);
        let base = SyncDelta {
            device_id: "origin".into(),
            record_id: "r1".into(),
            lamport_ts: 1,
            base_rev_hash: None,
            op: DeltaOp::UpsertEntry {
                title: "Base".into(),
                body: "Initial".into(),
                tags: vec![],
                updated_at: 10,
            },
        };
        let base_rev = compute_delta_rev_hash(&base);

        let delta_a = SyncDelta {
            device_id: "dev-a".into(),
            record_id: "r1".into(),
            lamport_ts: ts_a,
            base_rev_hash: Some(base_rev.clone()),
            op: DeltaOp::UpsertEntry {
                title: "Base".into(),
                body: body_a.clone(),
                tags: vec![],
                updated_at: 20,
            },
        };
        let delta_b = SyncDelta {
            device_id: "dev-b".into(),
            record_id: "r1".into(),
            lamport_ts: ts_b,
            base_rev_hash: Some(base_rev),
            op: DeltaOp::UpsertEntry {
                title: "Base".into(),
                body: body_b.clone(),
                tags: vec![],
                updated_at: 21,
            },
        };

        let mut s1 = ReplicatedJournalState::default();
        s1.apply_delta(&base);
        s1.apply_delta(&delta_a);
        s1.apply_delta(&delta_b);

        let mut s2 = ReplicatedJournalState::default();
        s2.apply_delta(&base);
        s2.apply_delta(&delta_b);
        s2.apply_delta(&delta_a);

        // Commutative convergence regardless of delivery order
        prop_assert_eq!(&s1.entries, &s2.entries);
        // Neither edit is ever silently dropped
        let all_bodies: Vec<&str> = s1.entries.values().map(|e| e.body.as_str()).collect();
        prop_assert!(all_bodies.contains(&body_a.as_str()));
        prop_assert!(all_bodies.contains(&body_b.as_str()));
        let _ = GENESIS_CHAIN_HASH;
    }
}
