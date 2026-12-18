//! Exhaustive end-to-end test suite covering every Vahren login, unlock, lock,
//! recovery, decoy, re-key, backup-restore, and destroy path.

use tempfile::tempdir;
use vahren_vault::crypto::{
    CHAMBER_DECOY_NOTES, CHAMBER_INNER_HEARTH, KdfParams, VaultMode, random_touchid_kek,
};
use vahren_vault::SanctuaryVault;

#[test]
fn auth_01_touchid_first_create_lock_unlock_and_wrong_kek_rejection() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("vault.db");
    let mut v = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();

    let st0 = v.status().unwrap();
    assert!(!st0.initialized);
    assert!(!st0.unlocked);

    let kek = random_touchid_kek();
    let st = v.create_sanctuary_with_touchid_kek(&kek).unwrap();
    assert!(st.initialized);
    assert!(st.unlocked);
    assert_eq!(st.mode, Some(VaultMode::Real));
    assert!(!st.has_passphrase);
    assert!(v.has_touchid_wrap());

    v.save_entry(CHAMBER_INNER_HEARTH, None, "First Note".into(), "Private body".into(), false)
        .unwrap();

    // Lock clears keys and locks cleanly
    let locked = v.lock().unwrap();
    assert!(locked.initialized);
    assert!(!locked.unlocked);
    assert_eq!(locked.mode, None);

    // Wrong KEK rejected
    let wrong_kek = random_touchid_kek();
    assert!(v.unlock_with_touchid_kek(&wrong_kek).is_err());
    assert!(!v.status().unwrap().unlocked);

    // Random password rejected (Slot 0 is chaff on passwordless Touch ID vault)
    assert!(v.unlock("any-random-passphrase").is_err());

    // Correct Touch ID KEK unlocks & restores note
    let unlocked = v.unlock_with_touchid_kek(&kek).unwrap();
    assert!(unlocked.unlocked);
    assert_eq!(unlocked.mode, Some(VaultMode::Real));
    assert!(!unlocked.has_passphrase);
    let listed = v.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
    assert_eq!(listed.records.len(), 1);
    assert_eq!(listed.records[0].title, "First Note");
}

#[test]
fn auth_02_touchid_first_add_backup_password_keeps_touchid_and_enables_password() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("vault.db");
    let mut v = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();

    let kek = random_touchid_kek();
    v.create_sanctuary_with_touchid_kek(&kek).unwrap();

    // Too-short password rejected
    assert!(v.set_initial_passphrase("short").is_err());

    // Add Backup Password while unlocked
    let st = v.set_initial_passphrase("cedar-harbor-lantern").unwrap();
    assert!(st.has_passphrase);

    // Calling set_initial_passphrase a second time is rejected
    assert!(v.set_initial_passphrase("another-password-123").is_err());

    // Lock and unlock with Touch ID still works
    v.lock().unwrap();
    assert!(v.unlock_with_touchid_kek(&kek).unwrap().unlocked);

    // Lock and unlock with Backup Password ALSO works
    v.lock().unwrap();
    assert!(v.unlock("wrong-password-123").is_err());
    let st_pw = v.unlock("cedar-harbor-lantern").unwrap();
    assert!(st_pw.unlocked);
    assert_eq!(st_pw.mode, Some(VaultMode::Real));
    assert!(st_pw.has_passphrase);
}

#[test]
fn auth_03_password_first_create_plus_touchid_wrap_and_lockdown_recovery() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("vault.db");
    let mut v = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();

    assert!(v.create_sanctuary("12345", None).is_err());
    let st = v.create_sanctuary("amber-forest-glass", None).unwrap();
    assert!(st.initialized && st.unlocked && st.has_passphrase);

    // Wrong password cannot prepare Touch ID wrap
    assert!(v.prepare_touchid_kek_wrap("wrong-password").is_err());

    // Valid password prepares Touch ID wrap
    let kek = v.prepare_touchid_kek_wrap("amber-forest-glass").unwrap();
    assert!(v.has_touchid_wrap());

    v.lock().unwrap();
    assert!(v.unlock_with_touchid_kek(&kek).unwrap().unlocked);

    // Simulate Emergency Lockdown: delete Touch ID wrap and lock
    v.delete_touchid_wrap().unwrap();
    v.lock().unwrap();
    assert!(!v.has_touchid_wrap());
    assert!(v.unlock_with_touchid_kek(&kek).is_err());

    // Password unlock still works after Lockdown
    assert!(v.unlock("amber-forest-glass").unwrap().unlocked);

    // Re-enabling Touch ID from unlocked restores Touch ID unlock cleanly
    let kek2 = random_touchid_kek();
    v.seal_touchid_wrap_from_unlocked(&kek2).unwrap();
    v.lock().unwrap();
    assert!(v.unlock_with_touchid_kek(&kek).is_err());
    assert!(v.unlock_with_touchid_kek(&kek2).unwrap().unlocked);
}

#[test]
fn auth_04_change_passphrase_invalidates_old_password_and_touchid_preserves_notes() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("vault.db");
    let mut v = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();

    v.create_sanctuary("old-pass-2026", None).unwrap();
    let kek = v.prepare_touchid_kek_wrap("old-pass-2026").unwrap();
    v.save_entry(CHAMBER_INNER_HEARTH, None, "Kept".into(), "Intact body".into(), false)
        .unwrap();

    assert!(v.change_passphrase("wrong-current", "new-pass-2027").is_err());
    assert!(v.change_passphrase("old-pass-2026", "tiny").is_err());
    v.change_passphrase("old-pass-2026", "new-pass-2027").unwrap();
    assert!(!v.has_touchid_wrap());

    v.lock().unwrap();
    assert!(v.unlock("old-pass-2026").is_err());
    assert!(v.unlock_with_touchid_kek(&kek).is_err());

    v.unlock("new-pass-2027").unwrap();
    let listed = v.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
    assert_eq!(listed.records.len(), 1);
    assert_eq!(listed.records[0].body, "Intact body");
}

#[test]
fn auth_05_travel_decoy_full_roundtrip_and_strict_mode_isolation() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("vault.db");
    let mut v = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();

    // Real and Decoy passwords must differ
    assert!(v.create_sanctuary("same-pass-123", Some("same-pass-123")).is_err());
    v.create_sanctuary("real-pass-99", Some("decoy-pass-44")).unwrap();
    let kek = v.prepare_touchid_kek_wrap("real-pass-99").unwrap();
    v.save_entry(CHAMBER_INNER_HEARTH, None, "Real Secret".into(), "Real body".into(), false)
        .unwrap();

    // Decoy password cannot create a Touch ID wrap
    assert!(v.prepare_touchid_kek_wrap("decoy-pass-44").is_err());

    // Lock -> Unlock Decoy
    v.lock().unwrap();
    let decoy_st = v.unlock("decoy-pass-44").unwrap();
    assert_eq!(decoy_st.mode, Some(VaultMode::Decoy));

    // Decoy sees its own benign notes, cannot read Real chamber or enable Touch ID from unlocked
    let decoy_notes = v.list_chamber(CHAMBER_DECOY_NOTES).unwrap();
    assert!(!decoy_notes.records.is_empty());
    assert!(v.list_chamber(CHAMBER_INNER_HEARTH).is_err());
    assert!(v.seal_touchid_wrap_from_unlocked(&random_touchid_kek()).is_err());
    assert!(v.set_initial_passphrase("override-123").is_err());
    assert!(v.generate_recovery_kit(None).is_err());

    // Lock -> Unlock Real via Touch ID -> Lock -> Unlock Real via Password
    v.lock().unwrap();
    let real_tid = v.unlock_with_touchid_kek(&kek).unwrap();
    assert_eq!(real_tid.mode, Some(VaultMode::Real));
    assert_eq!(v.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records.len(), 1);

    // Changing real passphrase to match Decoy passphrase is rejected
    assert!(v.change_passphrase("real-pass-99", "decoy-pass-44").is_err());

    // Rotating Decoy password preserves Decoy notes and Real vault
    v.configure_decoy_passphrase("real-pass-99", Some("decoy-pass-44"), "decoy-pass-55")
        .unwrap();
    v.lock().unwrap();
    assert!(v.unlock("decoy-pass-44").is_err());
    assert_eq!(v.unlock("decoy-pass-55").unwrap().mode, Some(VaultMode::Decoy));
    v.lock().unwrap();
    assert_eq!(v.unlock("real-pass-99").unwrap().mode, Some(VaultMode::Real));
}

#[test]
fn auth_06_recovery_24_word_mnemonic_on_touchid_first_vault_and_decoy_collision_guard() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("vault.db");
    let mut v = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();

    // Touch-ID-first passwordless vault generates 24-word Backup Key
    let kek = random_touchid_kek();
    v.create_sanctuary_with_touchid_kek(&kek).unwrap();
    v.save_entry(CHAMBER_INNER_HEARTH, None, "Anchored".into(), "Safe forever".into(), false)
        .unwrap();
    let kit = v.generate_recovery_kit(None).unwrap();
    assert_eq!(kit.words.len(), 24);
    assert!(v.status().unwrap().has_recovery_kit);

    // Lock and simulate lost Touch ID
    v.delete_touchid_wrap().unwrap();
    v.lock().unwrap();

    // Typo in mnemonic rejected
    let mut bad_words = kit.words.clone();
    bad_words[0] = "notaword".into();
    assert!(v.recover_with_mnemonic(&bad_words.join(" "), "recovered-pass-1").is_err());

    // Valid mnemonic recovers & sets Slot 0 password & unlocks in Real mode
    let phrase = kit.words.join(" ");
    let rec_st = v.recover_with_mnemonic(&phrase, "recovered-pass-1").unwrap();
    assert!(rec_st.unlocked);
    assert!(rec_st.has_passphrase);
    assert_eq!(rec_st.mode, Some(VaultMode::Real));
    assert_eq!(v.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records[0].title, "Anchored");

    // Configure Decoy and verify recovery rejects colliding with Decoy password
    v.configure_decoy_passphrase("recovered-pass-1", None, "travel-decoy-77")
        .unwrap();
    v.lock().unwrap();
    assert!(v.recover_with_mnemonic(&phrase, "travel-decoy-77").is_err());

    // Lock and unlock cleanly with recovered password
    assert!(v.unlock("recovered-pass-1").unwrap().unlocked);
}

#[test]
fn auth_07_rekey_compact_invalidates_stale_touchid_and_recovery_kit_keeps_decoy() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("vault.db");
    let mut v = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();

    v.create_sanctuary("rekey-real-pass", Some("rekey-decoy-pass")).unwrap();
    let kek = v.prepare_touchid_kek_wrap("rekey-real-pass").unwrap();
    let stale_wrap = std::fs::read(v.touchid_wrap_path()).unwrap();
    let kit = v.generate_recovery_kit(None).unwrap();
    v.save_entry(CHAMBER_INNER_HEARTH, None, "Survivor".into(), "Kept".into(), false)
        .unwrap();

    let summary = v.rotate_vault_roots("rekey-real-pass").unwrap();
    assert_eq!(summary.rotated_records, 1);
    assert!(summary.invalidated_recovery_kit);
    assert!(!v.has_touchid_wrap());

    // Even restoring the old .touchid-wrap file on disk is rejected by strict config verification
    std::fs::write(v.touchid_wrap_path(), &stale_wrap).unwrap();
    v.lock().unwrap();
    assert!(v.unlock_with_touchid_kek(&kek).is_err());

    // Old 24-word recovery kit is invalidated
    assert!(v.recover_with_mnemonic(&kit.words.join(" "), "new-pass-999").is_err());

    // Decoy still works untouched
    assert_eq!(v.unlock("rekey-decoy-pass").unwrap().mode, Some(VaultMode::Decoy));

    // Real password still unlocks rotated vault with surviving note
    v.lock().unwrap();
    v.unlock("rekey-real-pass").unwrap();
    assert_eq!(v.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records[0].title, "Survivor");
}

#[test]
fn auth_08_verified_roots_bootstrap_unlock_and_destroy_recreate_lifecycle() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("vault.db");
    let mut v = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();

    let primary = [0x42u8; 32];
    let secondary = [0x84u8; 32];
    let st = v.initialize_from_verified_roots(primary, secondary).unwrap();
    assert!(st.initialized && st.unlocked && !st.has_passphrase);
    v.save_entry(CHAMBER_INNER_HEARTH, None, "Bootstrapped".into(), "Body".into(), false)
        .unwrap();

    // Seal Touch ID directly from unlocked passwordless vault
    let kek = random_touchid_kek();
    v.seal_touchid_wrap_from_unlocked(&kek).unwrap();

    // Lock -> wrong verified roots rejected -> exact verified roots unlock
    v.lock().unwrap();
    assert!(v.unlock_with_verified_roots([0x11u8; 32], secondary).is_err());
    assert!(v.unlock_with_verified_roots(primary, secondary).unwrap().unlocked);
    assert_eq!(v.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records[0].title, "Bootstrapped");

    // Encrypted snapshot backup & restore to a fresh path unlocks with verified roots
    let snap = dir.path().join("snapshot.db");
    let bytes = v.backup_encrypted_vault(&snap).unwrap();
    assert!(bytes > 0);
    let mut restored = SanctuaryVault::open_with_kdf(&snap, KdfParams::fast_for_tests()).unwrap();
    assert!(restored.unlock_with_verified_roots(primary, secondary).unwrap().unlocked);
    assert_eq!(restored.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records[0].title, "Bootstrapped");

    // Destroy permanently wipes everything and allows immediate clean re-initialization
    let destroyed = v.destroy_vault_permanently().unwrap();
    assert!(!destroyed.initialized);
    assert!(!destroyed.unlocked);
    assert!(!v.has_touchid_wrap());

    let fresh_kek = random_touchid_kek();
    let fresh = v.create_sanctuary_with_touchid_kek(&fresh_kek).unwrap();
    assert!(fresh.initialized && fresh.unlocked);
    assert_eq!(v.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records.len(), 0);
}
