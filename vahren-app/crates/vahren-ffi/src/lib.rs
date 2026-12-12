//! `vahren-ffi` — Minimal, audited C-ABI boundary exposing `vahren-vault` and `vahren-sync`
//! to Swift (iOS / iPadOS Companion App) with zero third-party FFI generator bloat and zero RSA.
//!
//! Every exported function returns a UTF-8 JSON envelope (`{"ok":true,"data":...}` or
//! `{"ok":false,"error":"..."}`) allocated via `CString::into_raw` and freed via
//! [`vahren_free_string`].

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::ptr;
use std::sync::Mutex;

use serde::Serialize;
use vahren_vault::SanctuaryVault;
use vahren_vault::crypto::KdfParams;

/// Opaque handle owning a thread-safe [`SanctuaryVault`].
pub struct VahrenHandle {
    vault: Mutex<SanctuaryVault>,
}

#[derive(Serialize)]
struct FfiOk<T: Serialize> {
    ok: bool,
    data: T,
}

#[derive(Serialize)]
struct FfiErr {
    ok: bool,
    error: String,
}

fn ok_json<T: Serialize>(data: T) -> *mut c_char {
    let json = serde_json::to_string(&FfiOk { ok: true, data })
        .unwrap_or_else(|e| format!("{{\"ok\":false,\"error\":\"{}\"}}", e));
    into_c_string(json)
}

fn err_json(msg: impl Into<String>) -> *mut c_char {
    let json = serde_json::to_string(&FfiErr {
        ok: false,
        error: msg.into(),
    })
    .unwrap_or_else(|_| "{\"ok\":false,\"error\":\"serialization failure\"}".into());
    into_c_string(json)
}

fn into_c_string(s: String) -> *mut c_char {
    CString::new(s)
        .unwrap_or_else(|_| CString::new("{\"ok\":false,\"error\":\"interior nul\"}").unwrap())
        .into_raw()
}

/// # Safety
/// Caller must pass a valid NUL-terminated UTF-8 C string or NULL.
unsafe fn cstr_to_opt_str<'a>(ptr: *const c_char) -> Result<Option<&'a str>, String> {
    if ptr.is_null() {
        return Ok(None);
    }
    let s = unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .map_err(|_| "Invalid UTF-8 string across FFI boundary".to_string())?;
    Ok(Some(s))
}

fn open_internal(db_path: *const c_char, kdf: KdfParams) -> *mut VahrenHandle {
    let Ok(Some(path_str)) = (unsafe { cstr_to_opt_str(db_path) }) else {
        return ptr::null_mut();
    };
    let Ok(vault) = SanctuaryVault::open_with_kdf(path_str, kdf) else {
        return ptr::null_mut();
    };
    Box::into_raw(Box::new(VahrenHandle {
        vault: Mutex::new(vault),
    }))
}

/// Opens or initializes a Vahren SQLite sanctuary at `db_path` with production Argon2id parameters.
///
/// # Safety
/// `db_path` must be a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_open(db_path: *const c_char) -> *mut VahrenHandle {
    open_internal(db_path, KdfParams::production())
}

/// Locks (zeroizing all in-RAM keys) and frees `handle`.
///
/// # Safety
/// `handle` must have been returned by [`vahren_open`] and must not be used after freeing.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_close(handle: *mut VahrenHandle) {
    if handle.is_null() {
        return;
    }
    let boxed = unsafe { Box::from_raw(handle) };
    if let Ok(mut guard) = boxed.vault.lock() {
        let _ = guard.lock();
    }
}

/// Frees a JSON string previously returned by any `vahren_*_json` function.
///
/// # Safety
/// `ptr` must be NULL or a pointer previously returned by this library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        let _ = unsafe { CString::from_raw(ptr) };
    }
}

/// # Safety
/// `handle` must be a valid pointer returned by [`vahren_open`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_status_json(handle: *mut VahrenHandle) -> *mut c_char {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return err_json("Null VahrenHandle");
    };
    let Ok(guard) = h.vault.lock() else {
        return err_json("Vault mutex poisoned");
    };
    match guard.status() {
        Ok(st) => ok_json(st),
        Err(e) => err_json(e),
    }
}

/// # Safety
/// `handle` and `real_passphrase` must be valid pointers; `decoy_passphrase` may be NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_create_sanctuary_json(
    handle: *mut VahrenHandle,
    real_passphrase: *const c_char,
    decoy_passphrase: *const c_char,
) -> *mut c_char {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return err_json("Null VahrenHandle");
    };
    let real_pw = match unsafe { cstr_to_opt_str(real_passphrase) } {
        Ok(Some(s)) => s,
        Ok(None) => return err_json("Missing passphrase"),
        Err(e) => return err_json(e),
    };
    let decoy_pw = match unsafe { cstr_to_opt_str(decoy_passphrase) } {
        Ok(opt) => opt.filter(|s| !s.trim().is_empty()),
        Err(e) => return err_json(e),
    };
    let Ok(mut guard) = h.vault.lock() else {
        return err_json("Vault mutex poisoned");
    };
    match guard.create_sanctuary(real_pw, decoy_pw) {
        Ok(st) => ok_json(st),
        Err(e) => err_json(e),
    }
}

/// # Safety
/// `handle` and `passphrase` must be valid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_unlock_json(
    handle: *mut VahrenHandle,
    passphrase: *const c_char,
) -> *mut c_char {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return err_json("Null VahrenHandle");
    };
    let pw = match unsafe { cstr_to_opt_str(passphrase) } {
        Ok(Some(s)) => s,
        Ok(None) => return err_json("Missing passphrase"),
        Err(e) => return err_json(e),
    };
    let Ok(mut guard) = h.vault.lock() else {
        return err_json("Vault mutex poisoned");
    };
    match guard.unlock(pw) {
        Ok(st) => ok_json(st),
        Err(e) => err_json(e),
    }
}

/// # Safety
/// `handle` must be a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_lock_json(handle: *mut VahrenHandle) -> *mut c_char {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return err_json("Null VahrenHandle");
    };
    let Ok(mut guard) = h.vault.lock() else {
        return err_json("Vault mutex poisoned");
    };
    match guard.lock() {
        Ok(st) => ok_json(st),
        Err(e) => err_json(e),
    }
}

/// # Safety
/// `handle` and `chamber` must be valid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_list_chamber_json(
    handle: *mut VahrenHandle,
    chamber: *const c_char,
) -> *mut c_char {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return err_json("Null VahrenHandle");
    };
    let ch = match unsafe { cstr_to_opt_str(chamber) } {
        Ok(Some(s)) => s,
        Ok(None) => return err_json("Missing chamber"),
        Err(e) => return err_json(e),
    };
    let Ok(guard) = h.vault.lock() else {
        return err_json("Vault mutex poisoned");
    };
    match guard.list_chamber(ch) {
        Ok(res) => ok_json(res),
        Err(e) => err_json(e),
    }
}

/// # Safety
/// `handle`, `chamber`, `title`, and `body` must be valid pointers; `existing_id` and `tags_csv` may be NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_save_entry_json(
    handle: *mut VahrenHandle,
    chamber: *const c_char,
    existing_id: *const c_char,
    title: *const c_char,
    body: *const c_char,
    tags_csv: *const c_char,
) -> *mut c_char {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return err_json("Null VahrenHandle");
    };
    let ch = match unsafe { cstr_to_opt_str(chamber) } {
        Ok(Some(s)) => s,
        Ok(None) => return err_json("Missing chamber"),
        Err(e) => return err_json(e),
    };
    let existing = match unsafe { cstr_to_opt_str(existing_id) } {
        Ok(opt) => opt.filter(|s| !s.trim().is_empty()),
        Err(e) => return err_json(e),
    };
    let title_str = match unsafe { cstr_to_opt_str(title) } {
        Ok(Some(s)) => s.to_string(),
        Ok(None) => String::new(),
        Err(e) => return err_json(e),
    };
    let body_str = match unsafe { cstr_to_opt_str(body) } {
        Ok(Some(s)) => s.to_string(),
        Ok(None) => String::new(),
        Err(e) => return err_json(e),
    };
    let tags = match unsafe { cstr_to_opt_str(tags_csv) } {
        Ok(Some(csv)) => {
            let parsed: Vec<String> = csv
                .split(',')
                .map(|t| t.trim().trim_start_matches('#').to_ascii_lowercase())
                .filter(|t| !t.is_empty())
                .collect();
            Some(parsed)
        }
        Ok(None) => None,
        Err(e) => return err_json(e),
    };

    let Ok(guard) = h.vault.lock() else {
        return err_json("Vault mutex poisoned");
    };
    match guard.save_entry_full(ch, existing, title_str, body_str, false, tags, None) {
        Ok(rec) => ok_json(rec),
        Err(e) => err_json(e),
    }
}

/// Deterministically merges a JSON array of `vahren_sync::envelope::SyncDelta` objects using
/// `vahren-sync`'s zero-data-loss fork-preserving journal merger.
///
/// # Safety
/// `deltas_json` must be a valid NUL-terminated UTF-8 JSON string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_merge_sync_deltas_json(deltas_json: *const c_char) -> *mut c_char {
    let raw = match unsafe { cstr_to_opt_str(deltas_json) } {
        Ok(Some(s)) => s,
        Ok(None) => return err_json("Missing deltas JSON"),
        Err(e) => return err_json(e),
    };
    let deltas: Vec<vahren_sync::envelope::SyncDelta> = match serde_json::from_str(raw) {
        Ok(d) => d,
        Err(e) => return err_json(format!("Invalid sync deltas JSON: {e}")),
    };
    let mut state = vahren_sync::envelope::ReplicatedJournalState::default();
    for d in &deltas {
        state.apply_delta(d);
    }
    let summary: Vec<serde_json::Value> = state
        .entries
        .values()
        .map(|e| {
            serde_json::json!({
                "record_id": e.record_id,
                "rev_hash": e.rev_hash,
                "title": e.title,
                "body": e.body,
                "deleted": e.deleted,
            })
        })
        .collect();
    ok_json(summary)
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    unsafe fn take_json(ptr: *mut c_char) -> serde_json::Value {
        assert!(!ptr.is_null());
        let s = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap().to_string();
        unsafe { vahren_free_string(ptr) };
        serde_json::from_str(&s).unwrap()
    }

    #[test]
    fn ffi_c_abi_full_lifecycle_create_save_list_lock_unlock() {
        let dir = tempdir().unwrap();
        let db = dir.path().join("ios-vault.db");
        let db_c = CString::new(db.to_str().unwrap()).unwrap();
        let handle = open_internal(db_c.as_ptr(), KdfParams::fast_for_tests());
        assert!(!handle.is_null());

        let pw = CString::new("swift-companion-pass").unwrap();
        let ch = CString::new("inner-hearth").unwrap();
        let title = CString::new("Bedtime Thought").unwrap();
        let body = CString::new("Captured seamlessly on iPhone in 3 seconds.").unwrap();
        let tags = CString::new("evening,mobile").unwrap();

        unsafe {
            let st = take_json(vahren_create_sanctuary_json(handle, pw.as_ptr(), ptr::null()));
            assert_eq!(st["ok"], true);
            assert_eq!(st["data"]["unlocked"], true);

            let saved = take_json(vahren_save_entry_json(
                handle,
                ch.as_ptr(),
                ptr::null(),
                title.as_ptr(),
                body.as_ptr(),
                tags.as_ptr(),
            ));
            assert_eq!(saved["ok"], true);
            assert_eq!(saved["data"]["title"], "Bedtime Thought");

            let listed = take_json(vahren_list_chamber_json(handle, ch.as_ptr()));
            assert_eq!(listed["ok"], true);
            assert_eq!(listed["data"]["records"].as_array().unwrap().len(), 1);

            let locked = take_json(vahren_lock_json(handle));
            assert_eq!(locked["data"]["unlocked"], false);

            let unlocked = take_json(vahren_unlock_json(handle, pw.as_ptr()));
            assert_eq!(unlocked["data"]["unlocked"], true);

            vahren_close(handle);
        }
    }
}
