#![deny(unsafe_code)]

//! In-process Sparkle 2 macOS auto-updater bridge for Vahren.
//!
//! Dynamically loads `Contents/Frameworks/Sparkle.framework` inside the signed `Vahren.app` bundle,
//! enforces zero system profiling (`sendsSystemProfile = false`), and enables EdDSA-verified
//! background downloads + unskippable `<sparkle:criticalUpdate/>` security alerts.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdaterStatus {
    pub available: bool,
    pub can_check: bool,
    pub automatic_checks: bool,
    pub automatic_downloads: bool,
    pub sends_system_profile: bool,
    pub ready_to_install: bool,
    pub pending_is_critical: bool,
    pub feed_url: String,
    pub last_check_iso: Option<String>,
    pub pending_version: Option<String>,
    pub detail: String,
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::CStr;

    use super::UpdaterStatus;

    #[allow(unsafe_code)]
    unsafe extern "C" {
        fn vahren_sparkle_init() -> i32;
        fn vahren_sparkle_check_for_updates(
            err_buf: *mut std::ffi::c_char,
            err_cap: usize,
        ) -> i32;
        fn vahren_sparkle_set_auto_updates(
            auto_checks: i32,
            auto_downloads: i32,
            err_buf: *mut std::ffi::c_char,
            err_cap: usize,
        ) -> i32;
        #[allow(clippy::too_many_arguments)]
        fn vahren_sparkle_status(
            out_available: *mut i32,
            out_can_check: *mut i32,
            out_auto_checks: *mut i32,
            out_auto_downloads: *mut i32,
            out_sends_profile: *mut i32,
            out_ready_to_install: *mut i32,
            out_pending_critical: *mut i32,
            feed_buf: *mut std::ffi::c_char,
            feed_cap: usize,
            last_check_buf: *mut std::ffi::c_char,
            last_check_cap: usize,
            pending_ver_buf: *mut std::ffi::c_char,
            pending_ver_cap: usize,
            detail_buf: *mut std::ffi::c_char,
            detail_cap: usize,
        ) -> i32;
    }

    fn read_cstr(buf: &[std::ffi::c_char]) -> String {
        #[allow(unsafe_code)]
        let cstr = unsafe { CStr::from_ptr(buf.as_ptr()) };
        cstr.to_string_lossy().into_owned()
    }

    pub fn init() {
        #[allow(unsafe_code)]
        unsafe {
            let _ = vahren_sparkle_init();
        }
    }

    pub fn status() -> UpdaterStatus {
        let mut available = 0i32;
        let mut can_check = 0i32;
        let mut auto_checks = 0i32;
        let mut auto_downloads = 0i32;
        let mut sends_profile = 0i32;
        let mut ready_to_install = 0i32;
        let mut pending_critical = 0i32;
        let mut feed_buf = [0 as std::ffi::c_char; 512];
        let mut last_check_buf = [0 as std::ffi::c_char; 128];
        let mut pending_ver_buf = [0 as std::ffi::c_char; 64];
        let mut detail_buf = [0 as std::ffi::c_char; 512];

        #[allow(unsafe_code)]
        unsafe {
            vahren_sparkle_status(
                &mut available,
                &mut can_check,
                &mut auto_checks,
                &mut auto_downloads,
                &mut sends_profile,
                &mut ready_to_install,
                &mut pending_critical,
                feed_buf.as_mut_ptr(),
                feed_buf.len(),
                last_check_buf.as_mut_ptr(),
                last_check_buf.len(),
                pending_ver_buf.as_mut_ptr(),
                pending_ver_buf.len(),
                detail_buf.as_mut_ptr(),
                detail_buf.len(),
            );
        }

        let last_check_str = read_cstr(&last_check_buf);
        let pending_ver_str = read_cstr(&pending_ver_buf);

        UpdaterStatus {
            available: available != 0,
            can_check: can_check != 0,
            automatic_checks: auto_checks != 0,
            automatic_downloads: auto_downloads != 0,
            sends_system_profile: sends_profile != 0,
            ready_to_install: ready_to_install != 0,
            pending_is_critical: pending_critical != 0,
            feed_url: read_cstr(&feed_buf),
            last_check_iso: (!last_check_str.is_empty()).then_some(last_check_str),
            pending_version: (!pending_ver_str.is_empty()).then_some(pending_ver_str),
            detail: read_cstr(&detail_buf),
        }
    }

    pub fn check_for_updates() -> Result<(), String> {
        let mut err_buf = [0 as std::ffi::c_char; 512];
        #[allow(unsafe_code)]
        let rc = unsafe { vahren_sparkle_check_for_updates(err_buf.as_mut_ptr(), err_buf.len()) };
        if rc == 0 {
            Ok(())
        } else {
            let msg = read_cstr(&err_buf);
            Err(if msg.is_empty() {
                "Sparkle update check unavailable.".into()
            } else {
                msg
            })
        }
    }

    pub fn set_auto_updates(auto_checks: bool, auto_downloads: bool) -> Result<UpdaterStatus, String> {
        let mut err_buf = [0 as std::ffi::c_char; 512];
        #[allow(unsafe_code)]
        let rc = unsafe {
            vahren_sparkle_set_auto_updates(
                i32::from(auto_checks),
                i32::from(auto_downloads),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if rc == 0 {
            Ok(status())
        } else {
            let msg = read_cstr(&err_buf);
            Err(if msg.is_empty() {
                "Could not update Sparkle settings.".into()
            } else {
                msg
            })
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::UpdaterStatus;

    pub fn init() {}

    pub fn status() -> UpdaterStatus {
        UpdaterStatus {
            available: false,
            can_check: false,
            automatic_checks: false,
            automatic_downloads: false,
            sends_system_profile: false,
            ready_to_install: false,
            pending_is_critical: false,
            feed_url: "https://vahren.rall.digital/appcast.xml".into(),
            last_check_iso: None,
            pending_version: None,
            detail: "Sparkle auto-updates are available in the signed macOS Vahren.app bundle."
                .into(),
        }
    }

    pub fn check_for_updates() -> Result<(), String> {
        Err("Sparkle auto-updates are available on macOS only.".into())
    }

    pub fn set_auto_updates(
        _auto_checks: bool,
        _auto_downloads: bool,
    ) -> Result<UpdaterStatus, String> {
        Err("Sparkle auto-updates are available on macOS only.".into())
    }
}

pub use imp::{check_for_updates, init, set_auto_updates, status};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unbundled_status_reports_graceful_unavailable_and_zero_profiling() {
        let st = status();
        assert!(!st.available);
        assert!(!st.sends_system_profile);
        assert_eq!(st.feed_url, "https://vahren.rall.digital/appcast.xml");
        assert!(!st.detail.is_empty());
    }
}
