#![deny(unsafe_code)]

//! In-process macOS Data Protection Keychain (`.biometryCurrentSet`) KEK bridge.
//!
//! Stores ONLY a random 32-byte key-encryption key (KEK) behind macOS's
//! `kSecUseDataProtectionKeychain = true` + `kSecAccessControlBiometryCurrentSet`
//! access control object. Never stores the user's raw memorized passphrase and
//! refuses to fall back to the unguarded legacy login Keychain.

#[derive(Debug, Clone)]
pub struct KeychainTouchIdStatus {
    pub supported: bool,
    pub enrolled: bool,
    pub locked_out: bool,
    pub user_presence: bool,
    pub entitled: bool,
    pub enabled: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeychainAuthError {
    Cancelled,
    UserFallback,
    BiometryLockout(String),
    AuthFailed(String),
    Other(String),
}

impl std::fmt::Display for KeychainAuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cancelled => f.write_str("Touch ID cancelled."),
            Self::UserFallback => f.write_str("Use Password"),
            Self::BiometryLockout(m) | Self::AuthFailed(m) | Self::Other(m) => f.write_str(m),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ICloudKeychainStatus {
    pub entitled: bool,
    pub key_present: bool,
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{CStr, CString};
    use zeroize::Zeroizing;

    use super::{ICloudKeychainStatus, KeychainAuthError, KeychainTouchIdStatus};

    #[allow(unsafe_code)]
    unsafe extern "C" {
        #[allow(clippy::too_many_arguments)]
        fn vahren_dpkc_status(
            account: *const std::ffi::c_char,
            out_supported: *mut i32,
            out_enrolled: *mut i32,
            out_locked_out: *mut i32,
            out_user_presence: *mut i32,
            out_entitled: *mut i32,
            out_enabled: *mut i32,
            detail_buf: *mut std::ffi::c_char,
            detail_cap: usize,
        ) -> i32;

        fn vahren_dpkc_store_kek(
            account: *const std::ffi::c_char,
            kek_32: *const u8,
            reason: *const std::ffi::c_char,
            fallback_title: *const std::ffi::c_char,
            err_buf: *mut std::ffi::c_char,
            err_cap: usize,
        ) -> i32;

        fn vahren_dpkc_read_kek(
            account: *const std::ffi::c_char,
            reason: *const std::ffi::c_char,
            fallback_title: *const std::ffi::c_char,
            out_kek_32: *mut u8,
            err_buf: *mut std::ffi::c_char,
            err_cap: usize,
        ) -> i32;

        fn vahren_dpkc_purge(account: *const std::ffi::c_char) -> i32;

        fn vahren_dpkc_icloud_has_kek(
            key_id: *const std::ffi::c_char,
            out_entitled: *mut i32,
            out_present: *mut i32,
        ) -> i32;

        fn vahren_dpkc_icloud_store_kek(
            key_id: *const std::ffi::c_char,
            kek_32: *const u8,
            reason: *const std::ffi::c_char,
            err_buf: *mut std::ffi::c_char,
            err_cap: usize,
        ) -> i32;

        fn vahren_dpkc_icloud_read_kek(
            key_id: *const std::ffi::c_char,
            reason: *const std::ffi::c_char,
            out_kek_32: *mut u8,
            err_buf: *mut std::ffi::c_char,
            err_cap: usize,
        ) -> i32;

        fn vahren_dpkc_icloud_delete_kek(key_id: *const std::ffi::c_char) -> i32;

        fn vahren_dpkc_icloud_diag_roundtrip(
            detail_buf: *mut std::ffi::c_char,
            detail_cap: usize,
        ) -> i32;

        fn vahren_icloud_ubiquity_documents_path(
            path_buf: *mut std::ffi::c_char,
            path_cap: usize,
        ) -> i32;
    }

    fn read_cstr(buf: &[std::ffi::c_char]) -> String {
        #[allow(unsafe_code)]
        let cstr = unsafe { CStr::from_ptr(buf.as_ptr()) };
        cstr.to_string_lossy().into_owned()
    }

    pub fn status(account: &str) -> KeychainTouchIdStatus {
        let Ok(c_acct) = CString::new(account) else {
            return KeychainTouchIdStatus {
                supported: false,
                enrolled: false,
                locked_out: false,
                user_presence: false,
                entitled: false,
                enabled: false,
                detail: "Invalid vault account identifier.".into(),
            };
        };
        let mut supported = 0i32;
        let mut enrolled = 0i32;
        let mut locked_out = 0i32;
        let mut user_presence = 0i32;
        let mut entitled = 0i32;
        let mut enabled = 0i32;
        let mut detail_buf = [0 as std::ffi::c_char; 512];
        #[allow(unsafe_code)]
        unsafe {
            vahren_dpkc_status(
                c_acct.as_ptr(),
                &mut supported,
                &mut enrolled,
                &mut locked_out,
                &mut user_presence,
                &mut entitled,
                &mut enabled,
                detail_buf.as_mut_ptr(),
                detail_buf.len(),
            );
        }
        KeychainTouchIdStatus {
            supported: supported != 0,
            enrolled: enrolled != 0,
            locked_out: locked_out != 0,
            user_presence: user_presence != 0,
            entitled: entitled != 0,
            enabled: enabled != 0,
            detail: read_cstr(&detail_buf),
        }
    }

    fn classify_auth_rc(rc: i32, msg: String, default_prefix: &str) -> KeychainAuthError {
        match rc {
            1 => KeychainAuthError::Cancelled,
            2 => KeychainAuthError::UserFallback,
            3 => KeychainAuthError::BiometryLockout(if msg.is_empty() {
                "Touch ID is temporarily locked by macOS after too many attempts.".into()
            } else {
                msg
            }),
            4 => KeychainAuthError::AuthFailed(if msg.is_empty() {
                "Touch ID did not recognize your fingerprint.".into()
            } else {
                msg
            }),
            _ => KeychainAuthError::Other(if msg.is_empty() {
                format!("{default_prefix} ({rc})")
            } else {
                msg
            }),
        }
    }

    pub fn store_kek(
        account: &str,
        kek: &[u8; 32],
        reason: &str,
        fallback_title: &str,
    ) -> Result<(), KeychainAuthError> {
        let c_acct =
            CString::new(account).map_err(|_| KeychainAuthError::Other("Invalid account string".into()))?;
        let c_reason =
            CString::new(reason).map_err(|_| KeychainAuthError::Other("Invalid prompt string".into()))?;
        let c_fb = CString::new(fallback_title)
            .map_err(|_| KeychainAuthError::Other("Invalid fallback title".into()))?;
        let mut err_buf = [0 as std::ffi::c_char; 512];
        #[allow(unsafe_code)]
        let rc = unsafe {
            vahren_dpkc_store_kek(
                c_acct.as_ptr(),
                kek.as_ptr(),
                c_reason.as_ptr(),
                c_fb.as_ptr(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if rc == 0 {
            Ok(())
        } else {
            Err(classify_auth_rc(rc, read_cstr(&err_buf), "Keychain store failed"))
        }
    }

    pub fn read_kek(
        account: &str,
        reason: &str,
        fallback_title: &str,
    ) -> Result<Zeroizing<[u8; 32]>, KeychainAuthError> {
        let c_acct =
            CString::new(account).map_err(|_| KeychainAuthError::Other("Invalid account string".into()))?;
        let c_reason =
            CString::new(reason).map_err(|_| KeychainAuthError::Other("Invalid prompt string".into()))?;
        let c_fb = CString::new(fallback_title)
            .map_err(|_| KeychainAuthError::Other("Invalid fallback title".into()))?;
        let mut out_kek = Zeroizing::new([0u8; 32]);
        let mut err_buf = [0 as std::ffi::c_char; 512];
        #[allow(unsafe_code)]
        let rc = unsafe {
            vahren_dpkc_read_kek(
                c_acct.as_ptr(),
                c_reason.as_ptr(),
                c_fb.as_ptr(),
                out_kek.as_mut_ptr(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if rc == 0 {
            Ok(out_kek)
        } else {
            Err(classify_auth_rc(rc, read_cstr(&err_buf), "Touch ID unlock failed"))
        }
    }

    pub fn purge(account: &str) -> Result<(), String> {
        let c_acct = CString::new(account).map_err(|_| "Invalid account string".to_string())?;
        #[allow(unsafe_code)]
        let rc = unsafe { vahren_dpkc_purge(c_acct.as_ptr()) };
        if rc == 0 {
            Ok(())
        } else {
            Err(format!("macOS Data Protection Keychain delete failed (OSStatus {rc})"))
        }
    }

    pub fn icloud_has_kek(key_id: &str) -> ICloudKeychainStatus {
        let Ok(c_id) = CString::new(key_id) else {
            return ICloudKeychainStatus {
                entitled: false,
                key_present: false,
            };
        };
        let mut entitled = 0i32;
        let mut present = 0i32;
        #[allow(unsafe_code)]
        unsafe {
            vahren_dpkc_icloud_has_kek(c_id.as_ptr(), &mut entitled, &mut present);
        }
        ICloudKeychainStatus {
            entitled: entitled != 0,
            key_present: present != 0,
        }
    }

    pub fn icloud_store_kek(key_id: &str, kek: &[u8; 32], reason: &str) -> Result<(), String> {
        let c_id = CString::new(key_id).map_err(|_| "Invalid key ID string".to_string())?;
        let c_reason = CString::new(reason).map_err(|_| "Invalid prompt string".to_string())?;
        let mut err_buf = [0 as std::ffi::c_char; 512];
        #[allow(unsafe_code)]
        let rc = unsafe {
            vahren_dpkc_icloud_store_kek(
                c_id.as_ptr(),
                kek.as_ptr(),
                c_reason.as_ptr(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if rc == 0 {
            Ok(())
        } else {
            let msg = read_cstr(&err_buf);
            Err(if msg.is_empty() {
                format!("iCloud Keychain store failed ({rc})")
            } else {
                msg
            })
        }
    }

    pub fn icloud_read_kek(key_id: &str, reason: &str) -> Result<Zeroizing<[u8; 32]>, String> {
        let c_id = CString::new(key_id).map_err(|_| "Invalid key ID string".to_string())?;
        let c_reason = CString::new(reason).map_err(|_| "Invalid prompt string".to_string())?;
        let mut out_kek = Zeroizing::new([0u8; 32]);
        let mut err_buf = [0 as std::ffi::c_char; 512];
        #[allow(unsafe_code)]
        let rc = unsafe {
            vahren_dpkc_icloud_read_kek(
                c_id.as_ptr(),
                c_reason.as_ptr(),
                out_kek.as_mut_ptr(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if rc == 0 {
            Ok(out_kek)
        } else {
            let msg = read_cstr(&err_buf);
            Err(if msg.is_empty() {
                format!("iCloud Keychain read failed ({rc})")
            } else {
                msg
            })
        }
    }

    pub fn icloud_delete_kek(key_id: &str) -> Result<(), String> {
        let c_id = CString::new(key_id).map_err(|_| "Invalid key ID string".to_string())?;
        #[allow(unsafe_code)]
        let rc = unsafe { vahren_dpkc_icloud_delete_kek(c_id.as_ptr()) };
        if rc == 0 {
            Ok(())
        } else {
            Err(format!("iCloud Keychain delete failed (OSStatus {rc})"))
        }
    }

    pub fn icloud_diag_roundtrip() -> Result<String, String> {
        let mut buf = [0 as std::ffi::c_char; 512];
        #[allow(unsafe_code)]
        let rc = unsafe { vahren_dpkc_icloud_diag_roundtrip(buf.as_mut_ptr(), buf.len()) };
        let msg = read_cstr(&buf);
        if rc == 0 {
            Ok(msg)
        } else {
            Err(msg)
        }
    }

    pub fn icloud_ubiquity_documents_dir() -> Option<std::path::PathBuf> {
        let mut buf = [0 as std::ffi::c_char; 1024];
        #[allow(unsafe_code)]
        let rc = unsafe { vahren_icloud_ubiquity_documents_path(buf.as_mut_ptr(), buf.len()) };
        if rc != 0 {
            return None;
        }
        let path = read_cstr(&buf);
        if path.is_empty() {
            None
        } else {
            Some(std::path::PathBuf::from(path))
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use zeroize::Zeroizing;

    use super::{ICloudKeychainStatus, KeychainAuthError, KeychainTouchIdStatus};

    pub fn status(_account: &str) -> KeychainTouchIdStatus {
        KeychainTouchIdStatus {
            supported: false,
            enrolled: false,
            locked_out: false,
            user_presence: false,
            entitled: false,
            enabled: false,
            detail: "Touch ID is available on macOS only.".into(),
        }
    }

    pub fn store_kek(
        _account: &str,
        _kek: &[u8; 32],
        _reason: &str,
        _fallback_title: &str,
    ) -> Result<(), KeychainAuthError> {
        Err(KeychainAuthError::Other(
            "Touch ID is available on macOS only.".into(),
        ))
    }

    pub fn read_kek(
        _account: &str,
        _reason: &str,
        _fallback_title: &str,
    ) -> Result<Zeroizing<[u8; 32]>, KeychainAuthError> {
        Err(KeychainAuthError::Other(
            "Touch ID is available on macOS only.".into(),
        ))
    }

    pub fn purge(_account: &str) -> Result<(), String> {
        Ok(())
    }

    pub fn icloud_has_kek(_key_id: &str) -> ICloudKeychainStatus {
        ICloudKeychainStatus {
            entitled: false,
            key_present: false,
        }
    }

    pub fn icloud_store_kek(_key_id: &str, _kek: &[u8; 32], _reason: &str) -> Result<(), String> {
        Err("Apple iCloud Keychain is available on macOS only.".into())
    }

    pub fn icloud_read_kek(_key_id: &str, _reason: &str) -> Result<Zeroizing<[u8; 32]>, String> {
        Err("Apple iCloud Keychain is available on macOS only.".into())
    }

    pub fn icloud_delete_kek(_key_id: &str) -> Result<(), String> {
        Ok(())
    }

    pub fn icloud_diag_roundtrip() -> Result<String, String> {
        Err("Apple iCloud Keychain is available on macOS only.".into())
    }

    pub fn icloud_ubiquity_documents_dir() -> Option<std::path::PathBuf> {
        None
    }
}

pub use imp::{
    icloud_delete_kek, icloud_diag_roundtrip, icloud_has_kek, icloud_read_kek, icloud_store_kek,
    icloud_ubiquity_documents_dir, purge, read_kek, status, store_kek,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_probe_is_non_interactive_and_refuses_unentitled_downgrade() {
        let st = status("vahren-unit-test-nonexistent");
        // In an unentitled cargo test binary, Data Protection Keychain MUST NOT report enabled.
        assert!(!st.enabled);
        assert!(!st.detail.is_empty());
    }
}
