//! `vahren-ffi` — Minimal, audited C-ABI boundary exposing `vahren-vault` and `vahren-sync`
//! to Swift (iOS / iPadOS Companion App) with zero third-party FFI generator bloat and zero RSA.
//!
//! Security hardening:
//! - Opaque handle table (`OnceLock<RwLock<HashMap<usize, Arc<Mutex<SanctuaryVault>>>>>`)
//!   prevents Use-After-Free and double-free even under concurrent `vahren_close` calls.
//! - Every `extern "C"` entrypoint wraps execution in `std::panic::catch_unwind`.
//! - `vahren_free_string` zeroizes returned heap JSON strings before deallocation.

use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use serde::Serialize;
use vahren_vault::SanctuaryVault;
use vahren_vault::crypto::KdfParams;
use zeroize::Zeroize;

const MAX_FFI_DELTAS_JSON_BYTES: usize = 16 * 1024 * 1024;
const MAX_FFI_DELTAS_COUNT: usize = 5_000;

/// Opaque marker type for the C ABI (`*mut VahrenHandle` holds a non-dereferenced handle token).
pub struct VahrenHandle {
    _private: [u8; 0],
}

type HandleMap = RwLock<HashMap<usize, Arc<Mutex<SanctuaryVault>>>>;

fn handle_registry() -> &'static HandleMap {
    static REGISTRY: OnceLock<HandleMap> = OnceLock::new();
    REGISTRY.get_or_init(|| RwLock::new(HashMap::new()))
}

fn next_handle_id() -> usize {
    static NEXT_ID: AtomicUsize = AtomicUsize::new(1);
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

fn lookup_handle(handle: *mut VahrenHandle) -> Result<Arc<Mutex<SanctuaryVault>>, String> {
    let id = handle as usize;
    if id == 0 {
        return Err("Null VahrenHandle".into());
    }
    let reg = handle_registry()
        .read()
        .unwrap_or_else(|e| e.into_inner());
    reg.get(&id)
        .cloned()
        .ok_or_else(|| "Invalid or closed VahrenHandle".to_string())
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
    match serde_json::to_string(&FfiOk { ok: true, data }) {
        Ok(json) => into_c_string(json),
        Err(e) => err_json(format!("JSON serialization failed: {e}")),
    }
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

fn ffi_guard_json<F: FnOnce() -> *mut c_char>(f: F) -> *mut c_char {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(ptr) => ptr,
        Err(_) => err_json("Internal Rust panic across FFI boundary"),
    }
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
    let id = next_handle_id();
    let mut reg = handle_registry()
        .write()
        .unwrap_or_else(|e| e.into_inner());
    reg.insert(id, Arc::new(Mutex::new(vault)));
    id as *mut VahrenHandle
}

/// Opens or initializes a Vahren SQLite sanctuary at `db_path` with production Argon2id parameters.
///
/// # Safety
/// `db_path` must be a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_open(db_path: *const c_char) -> *mut VahrenHandle {
    catch_unwind(AssertUnwindSafe(|| {
        open_internal(db_path, KdfParams::production())
    }))
    .unwrap_or(ptr::null_mut())
}

/// Locks (zeroizing all in-RAM keys & scrubbing WAL) and closes `handle` safely even under concurrency.
///
/// # Safety
/// `handle` must be NULL or a handle returned by [`vahren_open`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_close(handle: *mut VahrenHandle) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let id = handle as usize;
        if id == 0 {
            return;
        }
        let removed = {
            let mut reg = handle_registry()
                .write()
                .unwrap_or_else(|e| e.into_inner());
            reg.remove(&id)
        };
        if let Some(vault_arc) = removed {
            let mut guard = vault_arc.lock().unwrap_or_else(|e| e.into_inner());
            let _ = guard.lock();
        }
    }));
}

/// Zeroizes and frees a JSON string previously returned by any `vahren_*_json` function.
///
/// # Safety
/// `ptr` must be NULL or a pointer previously returned by this library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_free_string(ptr: *mut c_char) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if !ptr.is_null() {
            let mut bytes = unsafe { CString::from_raw(ptr) }.into_bytes_with_nul();
            bytes.zeroize();
        }
    }));
}

/// # Safety
/// `handle` must be a valid handle returned by [`vahren_open`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_status_json(handle: *mut VahrenHandle) -> *mut c_char {
    ffi_guard_json(|| {
        let vault_arc = match lookup_handle(handle) {
            Ok(v) => v,
            Err(e) => return err_json(e),
        };
        let guard = vault_arc.lock().unwrap_or_else(|e| e.into_inner());
        match guard.status() {
            Ok(st) => ok_json(st),
            Err(e) => err_json(e),
        }
    })
}

/// # Safety
/// `handle` and `real_passphrase` must be valid pointers; `decoy_passphrase` may be NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_create_sanctuary_json(
    handle: *mut VahrenHandle,
    real_passphrase: *const c_char,
    decoy_passphrase: *const c_char,
) -> *mut c_char {
    ffi_guard_json(|| {
        let vault_arc = match lookup_handle(handle) {
            Ok(v) => v,
            Err(e) => return err_json(e),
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
        let mut guard = vault_arc.lock().unwrap_or_else(|e| e.into_inner());
        match guard.create_sanctuary(real_pw, decoy_pw) {
            Ok(st) => ok_json(st),
            Err(e) => err_json(e),
        }
    })
}

/// # Safety
/// `handle` and `passphrase` must be valid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_unlock_json(
    handle: *mut VahrenHandle,
    passphrase: *const c_char,
) -> *mut c_char {
    ffi_guard_json(|| {
        let vault_arc = match lookup_handle(handle) {
            Ok(v) => v,
            Err(e) => return err_json(e),
        };
        let pw = match unsafe { cstr_to_opt_str(passphrase) } {
            Ok(Some(s)) => s,
            Ok(None) => return err_json("Missing passphrase"),
            Err(e) => return err_json(e),
        };
        let mut guard = vault_arc.lock().unwrap_or_else(|e| e.into_inner());
        match guard.unlock(pw) {
            Ok(st) => ok_json(st),
            Err(e) => err_json(e),
        }
    })
}

/// # Safety
/// `handle` must be a valid handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_lock_json(handle: *mut VahrenHandle) -> *mut c_char {
    ffi_guard_json(|| {
        let vault_arc = match lookup_handle(handle) {
            Ok(v) => v,
            Err(e) => return err_json(e),
        };
        let mut guard = vault_arc.lock().unwrap_or_else(|e| e.into_inner());
        match guard.lock() {
            Ok(st) => ok_json(st),
            Err(e) => err_json(e),
        }
    })
}

/// # Safety
/// `handle` and `chamber` must be valid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_list_chamber_json(
    handle: *mut VahrenHandle,
    chamber: *const c_char,
) -> *mut c_char {
    ffi_guard_json(|| {
        let vault_arc = match lookup_handle(handle) {
            Ok(v) => v,
            Err(e) => return err_json(e),
        };
        let ch = match unsafe { cstr_to_opt_str(chamber) } {
            Ok(Some(s)) => s,
            Ok(None) => return err_json("Missing chamber"),
            Err(e) => return err_json(e),
        };
        let guard = vault_arc.lock().unwrap_or_else(|e| e.into_inner());
        match guard.list_chamber(ch) {
            Ok(res) => ok_json(res),
            Err(e) => err_json(e),
        }
    })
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
    ffi_guard_json(|| {
        let vault_arc = match lookup_handle(handle) {
            Ok(v) => v,
            Err(e) => return err_json(e),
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

        let guard = vault_arc.lock().unwrap_or_else(|e| e.into_inner());
        match guard.save_entry_full(ch, existing, title_str, body_str, false, tags, None) {
            Ok(rec) => ok_json(rec),
            Err(e) => err_json(e),
        }
    })
}

/// Deterministically merges a JSON array of `vahren_sync::envelope::SyncDelta` objects using
/// `vahren-sync`'s zero-data-loss fork-preserving journal merger.
///
/// # Safety
/// `deltas_json` must be a valid NUL-terminated UTF-8 JSON string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vahren_merge_sync_deltas_json(deltas_json: *const c_char) -> *mut c_char {
    ffi_guard_json(|| {
        let raw = match unsafe { cstr_to_opt_str(deltas_json) } {
            Ok(Some(s)) => s,
            Ok(None) => return err_json("Missing deltas JSON"),
            Err(e) => return err_json(e),
        };
        if raw.len() > MAX_FFI_DELTAS_JSON_BYTES {
            return err_json("Sync deltas JSON exceeds 16 MiB FFI limit");
        }
        let deltas: Vec<vahren_sync::envelope::SyncDelta> = match serde_json::from_str(raw) {
            Ok(d) => d,
            Err(e) => return err_json(format!("Invalid sync deltas JSON: {e}")),
        };
        if deltas.len() > MAX_FFI_DELTAS_COUNT {
            return err_json("Too many sync deltas in single FFI call");
        }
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
    })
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
        let db = dir.path().join("ios-sanctuary.db");
        let c_db = CString::new(db.to_str().unwrap()).unwrap();
        let handle = open_internal(c_db.as_ptr(), KdfParams::fast_for_tests());
        assert!(!handle.is_null());

        let c_real = CString::new("ios-real-pass-2026").unwrap();
        let c_decoy = CString::new("ios-decoy-pass-2026").unwrap();
        let created = unsafe {
            take_json(vahren_create_sanctuary_json(
                handle,
                c_real.as_ptr(),
                c_decoy.as_ptr(),
            ))
        };
        assert_eq!(created["ok"], true);
        assert_eq!(created["data"]["unlocked"], true);

        let c_ch = CString::new("inner-hearth").unwrap();
        let c_title = CString::new("iPhone Bedtime Note").unwrap();
        let c_body = CString::new("Written offline via vahren-ffi.").unwrap();
        let c_tags = CString::new("mobile,evening").unwrap();
        let saved = unsafe {
            take_json(vahren_save_entry_json(
                handle,
                c_ch.as_ptr(),
                ptr::null(),
                c_title.as_ptr(),
                c_body.as_ptr(),
                c_tags.as_ptr(),
            ))
        };
        assert_eq!(saved["ok"], true);

        let listed = unsafe { take_json(vahren_list_chamber_json(handle, c_ch.as_ptr())) };
        assert_eq!(listed["ok"], true);
        assert_eq!(listed["data"]["records"].as_array().unwrap().len(), 1);

        let locked = unsafe { take_json(vahren_lock_json(handle)) };
        assert_eq!(locked["data"]["unlocked"], false);

        let unlocked = unsafe { take_json(vahren_unlock_json(handle, c_real.as_ptr())) };
        assert_eq!(unlocked["data"]["unlocked"], true);

        unsafe { vahren_close(handle) };
        // Double-close and post-close lookup MUST be safe (zero UAF)
        unsafe { vahren_close(handle) };
        let after_close = unsafe { take_json(vahren_status_json(handle)) };
        assert_eq!(after_close["ok"], false);
    }
}
