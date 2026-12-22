//! Vahren `v0.17.2` Sovereign Native Desktop Application (Tauri v2 + `vahren-vault` + `vahren-core`).
//!
//! Zero Node/npm, zero telemetry, CSP `connect-src 'none'`, zero RSA, bundled offline local AI +
//! RAM-only Ephemeral Chat, encrypted attachments & voice memos, Local Auto-Backup, and native Touch ID.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Write;
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, RunEvent, State, WebviewWindow,
    WindowEvent,
};
use vahren_macos_keychain::KeychainAuthError;
use vahren_sync::backup_key::{
    BACKUP_KEY_FILENAME, TRUST_CARD_FILENAME, open_keychain_backup_key, open_split_backup_key,
    read_backup_key_envelope, remove_backup_key_and_trust_card, seal_keychain_backup_key,
    seal_split_backup_key, write_backup_key_and_trust_card,
};
use vahren_sync::client::{
    BackupUploadReceipt, LiveSyncReport, RelayHealth, backup_vault_to_relay, check_relay_health,
    derive_estate_backup_id_hex, sync_vault_with_relay,
};
use vahren_sync::folder::{
    FolderSyncReport, ICLOUD_DEFAULT_SENTINEL, ICloudDriveProbe, SNAPSHOT_FILENAME,
    probe_icloud_drive, resolve_sync_folder_path, restore_snapshot_to_local,
    sync_vault_with_folder,
};
use vahren_vault::chat::{ChatInferenceTier, ChatThreadSummary, ChatThreadView, ChatTurnResult};
use vahren_vault::counsel::{
    CounselExportSummary, CounselOpenReport, CounselPqIdentityCard, CounselRecipientRole,
};
use vahren_vault::crypto::VaultMode;
use vahren_vault::export::SovereignExportSummary;
use vahren_vault::heirloom::{
    ExportedShardSummary, HeirPackExportSummary, HeirRecoveryReport, ShardInput,
    ShardVerificationReport, verify_paper_envelope_code, verify_shard_file,
};
use vahren_vault::import::ImportSummary;
use vahren_vault::local_ai::{
    ChatTurn, LocalAiStatus, ReflectionLens, WeeklyThreadSummary, probe_home_box_ai,
    probe_macos_apple_foundation, stream_home_box_chat_messages, stream_local_chat_messages,
    stream_macos_apple_foundation_chat,
};
use vahren_vault::local_models::{
    DownloadProgressInfo, LocalRuntimeStatus, MANAGED_LLAMA_PORT, ModelKind, delete_model_files,
    detect_system_ram_gb, discard_partial_download, download_curated_model_parallel_resumable,
    find_helper_binary, find_model_spec, list_models_in_dir, recommended_chat_model_id,
    recommended_ctx_size, scan_existing_local_ggufs, verify_custom_gguf_file,
    verify_installed_model_integrity,
};
use vahren_vault::memory::{MemoryMatch, MemoryOverview};
use vahren_vault::pbee_remote::{
    DiscoveredCompanion, discover_bonjour_companions, is_presence_probe_cached,
    probe_remote_presence_with_auth, resolve_companion_endpoint,
};
use vahren_vault::recovery_kit::GeneratedRecoveryKit;
use vahren_vault::transfer::{
    DeviceTransferOffer, DeviceTransferStatus, LocalTransferServerHandle,
    start_local_transfer_server, start_onboarding_phone_link_server,
};
use vahren_vault::ur_qr::{
    AirGapQrStream, AnimatedUrDecoder, OpticalPayloadKind, detect_optical_payload_kind,
    extract_qr_strings_from_luma_b64,
};
use vahren_vault::store::{
    AttachmentMeta, CloudBackupKeyMode, JournalRecord, ListRecordsResult, RawDiskProof,
    ReKeySummary, SanctuaryPulse, SearchHit,
};
use vahren_vault::{
    EphemeralChatTurnResult, LocalAutoBackupReport, ReflectResult, SanctuaryVault, VaultStatus,
};
use zeroize::Zeroizing;

fn managed_llama_pid_path() -> PathBuf {
    default_models_dir().join("llama-server.pid")
}

#[cfg(unix)]
fn is_vahren_managed_llama_pid(pid: u32) -> bool {
    if pid == 0 || pid == std::process::id() {
        return false;
    }
    let Ok(out) = Command::new("/bin/ps")
        .args(["-p", &pid.to_string(), "-o", "command="])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
    else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let cmd = String::from_utf8_lossy(&out.stdout);
    let port_flag = format!("--port {MANAGED_LLAMA_PORT}");
    cmd.contains("llama-server") && cmd.contains(&port_flag)
}

#[cfg(unix)]
fn terminate_pid_cleanly(pid: u32) {
    let pid_str = pid.to_string();
    let _ = Command::new("/bin/kill")
        .args(["-TERM", &pid_str])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    for _ in 0..8 {
        std::thread::sleep(Duration::from_millis(50));
        let alive = Command::new("/bin/kill")
            .args(["-0", &pid_str])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !alive {
            return;
        }
    }
    let _ = Command::new("/bin/kill")
        .args(["-KILL", &pid_str])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Cleans up any orphaned Vahren-managed `llama-server` holding `MANAGED_LLAMA_PORT` (18434),
/// e.g. from a prior app session or abnormal termination. Never touches unrelated processes.
fn cleanup_orphaned_vahren_llama_server() {
    let pid_path = managed_llama_pid_path();
    #[cfg(unix)]
    {
        let mut candidates: Vec<u32> = Vec::new();
        if let Ok(raw) = fs::read_to_string(&pid_path)
            && let Ok(pid) = raw.trim().parse::<u32>()
        {
            candidates.push(pid);
        }
        let pattern = format!("llama-server.*--port {MANAGED_LLAMA_PORT}");
        if let Ok(out) = Command::new("/usr/bin/pgrep")
            .args(["-f", &pattern])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            && out.status.success()
        {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                if let Ok(pid) = line.trim().parse::<u32>()
                    && !candidates.contains(&pid)
                {
                    candidates.push(pid);
                }
            }
        }
        for pid in candidates {
            if is_vahren_managed_llama_pid(pid) {
                terminate_pid_cleanly(pid);
            }
        }
    }
    let _ = fs::remove_file(&pid_path);
}

struct ManagedLlamaState {
    child: Option<Child>,
    model_id: Option<String>,
    custom_model_name: Option<String>,
}

impl ManagedLlamaState {
    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(managed_llama_pid_path());
        } else {
            cleanup_orphaned_vahren_llama_server();
        }
        self.model_id = None;
        self.custom_model_name = None;
    }
}

impl Drop for ManagedLlamaState {
    fn drop(&mut self) {
        self.stop();
    }
}

struct AppState {
    vault: Arc<Mutex<SanctuaryVault>>,
    ai_cancel: Arc<AtomicBool>,
    model_download_cancel: Arc<AtomicBool>,
    managed_llama: Arc<Mutex<ManagedLlamaState>>,
    touchid_epoch: Arc<AtomicU64>,
    picked_shard_paths: Arc<Mutex<HashMap<String, PathBuf>>>,
    scanned_gguf_paths: Arc<Mutex<HashMap<String, PathBuf>>>,
    active_transfer: Arc<Mutex<Option<LocalTransferServerHandle>>>,
    optical_decoder: Arc<Mutex<AnimatedUrDecoder>>,
    icloud_sync_in_flight: Arc<AtomicBool>,
    window_prefs: Arc<WindowPrefsStore>,
}

const MIN_WINDOW_W: f64 = 820.0;
const MIN_WINDOW_H: f64 = 620.0;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct SavedWindowBounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    maximized: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PersistedWindowPrefs {
    #[serde(default)]
    window: Option<SavedWindowBounds>,
    #[serde(default)]
    dark_theme: bool,
    #[serde(default)]
    passphrase_hints: BTreeMap<String, bool>,
}

struct WindowPrefsStore {
    path: PathBuf,
    data: Mutex<PersistedWindowPrefs>,
    dirty: AtomicBool,
    save_gen: AtomicU64,
}

impl WindowPrefsStore {
    fn load(path: PathBuf) -> Arc<Self> {
        let parsed = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<PersistedWindowPrefs>(&bytes).ok())
            .unwrap_or_default();
        Arc::new(Self {
            path,
            data: Mutex::new(parsed),
            dirty: AtomicBool::new(false),
            save_gen: AtomicU64::new(0),
        })
    }

    fn snapshot(&self) -> PersistedWindowPrefs {
        self.data
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    fn flush_now(&self) {
        if !self.dirty.swap(false, Ordering::SeqCst) {
            return;
        }
        let snap = self.snapshot();
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(bytes) = serde_json::to_vec_pretty(&snap) {
            let tmp = self.path.with_extension("json.tmp");
            if fs::write(&tmp, &bytes).is_ok() {
                let _ = fs::rename(&tmp, &self.path);
            }
        }
    }

    fn schedule_save(self: &Arc<Self>) {
        self.dirty.store(true, Ordering::SeqCst);
        let seq_gen = self.save_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let store = Arc::clone(self);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            if store.save_gen.load(Ordering::SeqCst) == seq_gen {
                store.flush_now();
            }
        });
    }

    fn set_dark_theme(self: &Arc<Self>, is_dark: bool) {
        if let Ok(mut g) = self.data.lock() {
            if g.dark_theme == is_dark {
                return;
            }
            g.dark_theme = is_dark;
        }
        self.dirty.store(true, Ordering::SeqCst);
        self.flush_now();
    }

    fn set_passphrase_hint(self: &Arc<Self>, account: &str, has_passphrase: bool) {
        if let Ok(mut g) = self.data.lock() {
            if g.passphrase_hints.get(account) == Some(&has_passphrase) {
                return;
            }
            g.passphrase_hints.insert(account.to_string(), has_passphrase);
        }
        self.dirty.store(true, Ordering::SeqCst);
        self.flush_now();
    }

    fn clear_passphrase_hint(self: &Arc<Self>, account: &str) {
        if let Ok(mut g) = self.data.lock()
            && g.passphrase_hints.remove(account).is_none()
        {
            return;
        }
        self.dirty.store(true, Ordering::SeqCst);
        self.flush_now();
    }

    fn has_passphrase_hint(&self, account: &str) -> bool {
        self.data
            .lock()
            .ok()
            .and_then(|g| g.passphrase_hints.get(account).copied())
            .unwrap_or(true)
    }

    fn update_window_bounds(self: &Arc<Self>, bounds: SavedWindowBounds) {
        if let Ok(mut g) = self.data.lock() {
            if bounds.maximized {
                // Keep last-known normal dimensions when transitioning to maximized
                if let Some(prev) = g.window.as_mut() {
                    prev.maximized = true;
                } else {
                    g.window = Some(bounds);
                }
            } else {
                g.window = Some(bounds);
            }
        }
        self.schedule_save();
    }
}

#[derive(Debug, Clone, Copy)]
struct LogicalRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

fn rect_intersection_area(a: LogicalRect, b: LogicalRect) -> f64 {
    let x1 = a.x.max(b.x);
    let y1 = a.y.max(b.y);
    let x2 = (a.x + a.w).min(b.x + b.w);
    let y2 = (a.y + a.h).min(b.y + b.h);
    if x2 > x1 && y2 > y1 {
        (x2 - x1) * (y2 - y1)
    } else {
        0.0
    }
}

fn compute_restored_window_frame(
    saved: Option<&SavedWindowBounds>,
    work_areas: &[LogicalRect],
    primary_work_area: Option<LogicalRect>,
    titlebar_h: f64,
) -> Option<(f64, f64, f64, f64)> {
    let fill_rect = |wa: LogicalRect| {
        let inner_w = wa.w.max(MIN_WINDOW_W);
        let inner_h = (wa.h - titlebar_h).max(MIN_WINDOW_H);
        (wa.x, wa.y, inner_w, inner_h)
    };

    let Some(saved) = saved else {
        return primary_work_area.or_else(|| work_areas.first().copied()).map(fill_rect);
    };

    let saved_outer = LogicalRect {
        x: saved.x,
        y: saved.y,
        w: saved.width.max(MIN_WINDOW_W),
        h: saved.height.max(MIN_WINDOW_H) + titlebar_h,
    };

    let matched = work_areas
        .iter()
        .copied()
        .filter(|wa| {
            let area = rect_intersection_area(saved_outer, *wa);
            let titlebar_visible =
                saved.y + titlebar_h.max(24.0) > wa.y && saved.y < wa.y + wa.h;
            area >= 120.0 * 80.0 && titlebar_visible
        })
        .max_by(|a, b| {
            rect_intersection_area(saved_outer, *a)
                .total_cmp(&rect_intersection_area(saved_outer, *b))
        });

    let Some(wa) = matched else {
        // Saved monitor was disconnected or moved out of bounds: fall back to clean screen-fill zoom.
        return primary_work_area.or_else(|| work_areas.first().copied()).map(fill_rect);
    };

    if saved.maximized {
        return Some(fill_rect(wa));
    }

    let max_inner_w = wa.w.max(MIN_WINDOW_W);
    let max_inner_h = (wa.h - titlebar_h).max(MIN_WINDOW_H);
    let w = saved.width.clamp(MIN_WINDOW_W, max_inner_w);
    let h = saved.height.clamp(MIN_WINDOW_H, max_inner_h);
    let max_x = (wa.x + wa.w - w).max(wa.x);
    let max_y = (wa.y + wa.h - (h + titlebar_h)).max(wa.y);
    let x = saved.x.clamp(wa.x, max_x);
    let y = saved.y.clamp(wa.y, max_y);
    Some((x, y, w, h))
}

fn restore_or_zoom_window(win: &WebviewWindow, prefs: &WindowPrefsStore) {
    let snap = prefs.snapshot();
    let sf = win.scale_factor().unwrap_or(1.0);
    let titlebar_h = match (win.outer_size(), win.inner_size()) {
        (Ok(outer), Ok(inner)) => {
            let oh = outer.to_logical::<f64>(sf).height;
            let ih = inner.to_logical::<f64>(sf).height;
            (oh - ih).clamp(0.0, 64.0)
        }
        _ => 28.0,
    };

    let monitor_wa = |m: &tauri::Monitor| {
        let msf = m.scale_factor();
        let wa = m.work_area();
        let pos = wa.position.to_logical::<f64>(msf);
        let size = wa.size.to_logical::<f64>(msf);
        LogicalRect {
            x: pos.x,
            y: pos.y,
            w: size.width,
            h: size.height,
        }
    };

    let work_areas: Vec<LogicalRect> = win
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(monitor_wa)
        .collect();
    let primary_wa = win
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| win.primary_monitor().ok().flatten())
        .map(|m| monitor_wa(&m));

    if let Some((x, y, w, h)) =
        compute_restored_window_frame(snap.window.as_ref(), &work_areas, primary_wa, titlebar_h)
    {
        // Always set_size BEFORE set_position on macOS (NSWindow anchors bottom-left on setContentSize).
        let _ = win.set_size(LogicalSize::new(w, h));
        let _ = win.set_position(LogicalPosition::new(x, y));
    } else {
        let _ = win.center();
    }
}

fn capture_window_bounds(win: &WebviewWindow) -> Option<SavedWindowBounds> {
    if win.is_minimized().unwrap_or(false) || win.is_fullscreen().unwrap_or(false) {
        return None;
    }
    let sf = win.scale_factor().ok()?;
    let inner = win.inner_size().ok()?.to_logical::<f64>(sf);
    let pos = win.outer_position().ok()?.to_logical::<f64>(sf);
    if inner.width < MIN_WINDOW_W || inner.height < MIN_WINDOW_H {
        return None;
    }
    let mut maximized = win.is_maximized().unwrap_or(false);
    if !maximized
        && let Ok(Some(m)) = win.current_monitor()
        && let Ok(outer) = win.outer_size()
    {
        let msf = m.scale_factor();
        let wa = m.work_area().size.to_logical::<f64>(msf);
        let out_l = outer.to_logical::<f64>(sf);
        if (out_l.width - wa.width).abs() <= 4.0 && (out_l.height - wa.height).abs() <= 4.0 {
            maximized = true;
        }
    }
    Some(SavedWindowBounds {
        x: pos.x,
        y: pos.y,
        width: inner.width,
        height: inner.height,
        maximized,
    })
}

struct AtomicFlagResetGuard {
    flag: Arc<AtomicBool>,
}

impl Drop for AtomicFlagResetGuard {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

#[derive(Debug, Clone, Serialize)]
struct OpticalScanStatus {
    detected_qr: bool,
    resolved_parts: usize,
    total_parts: usize,
    received_frames: usize,
    is_complete: bool,
    payload_kind: Option<OpticalPayloadKind>,
    imported_note: Option<JournalRecord>,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct AttachableVaultNote {
    id: String,
    title: String,
    attachment_count: usize,
    updated_at: u64,
}

#[derive(Debug, Clone, Serialize)]
struct ScannedGgufItem {
    token: String,
    display_name: String,
    source_label: String,
    size_bytes: u64,
}

#[derive(Debug, Serialize)]
struct VerifiedEnvelopeSlot {
    kind: String,
    index: u8,
    label: String,
    value: String,
    checksum_short: String,
}

#[derive(Debug, Clone, Deserialize)]
struct EnvelopeInputArg {
    kind: String,
    value: String,
}

impl EnvelopeInputArg {
    fn into_shard_input(
        self,
        picked: &Arc<Mutex<HashMap<String, PathBuf>>>,
    ) -> Result<ShardInput, String> {
        match self.kind.as_str() {
            "file" => {
                let map = picked
                    .lock()
                    .map_err(|_| "Shard picker state poisoned".to_string())?;
                let path = map.get(&self.value).cloned().ok_or_else(|| {
                    "That envelope file selection expired. Please choose the file again.".to_string()
                })?;
                Ok(ShardInput::FilePath { path })
            }
            "paper_code" => Ok(ShardInput::PaperCode { code: self.value }),
            other => Err(format!("Unknown envelope input kind: {other}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TouchIdStatus {
    supported: bool,
    enrolled: bool,
    locked_out: bool,
    user_presence: bool,
    entitled: bool,
    enabled: bool,
    has_passphrase_hint: bool,
    detail: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
enum TouchIdUnlockOutcome {
    Unlocked {
        status: Box<VaultStatus>,
    },
    Cancelled,
    FallbackToPassword {
        has_passphrase_hint: bool,
    },
    BiometryLockout {
        message: String,
        has_passphrase_hint: bool,
    },
    AuthFailed {
        message: String,
        has_passphrase_hint: bool,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
enum TouchIdCreateOutcome {
    Created { status: Box<VaultStatus> },
    Cancelled,
    FallbackToPassword,
}

#[derive(Debug, Serialize)]
struct VoiceMemoSaved {
    attachment: AttachmentMeta,
    transcript: Option<String>,
}

#[derive(Debug, Serialize)]
struct SyncConfigSnapshot {
    relay_url: Option<String>,
    device_id: Option<String>,
    inner_seq: u64,
    family_seq: u64,
    last_backup_utc: Option<String>,
    estate_backup_id_hex: Option<String>,
}

fn default_models_dir() -> PathBuf {
    let base = default_vault_path()
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("models")
}

/// Attempts 100% offline speech-to-text via bundled/local `whisper-cli` + `ffmpeg` + `ggml-tiny.en.bin`.
/// Performs best-effort zero-overwrite and unlinks temporary audio files immediately after transcription
/// (note: copy-on-write filesystems like APFS do not guarantee physical flash erasure on unlink).
fn try_offline_whisper_transcribe(audio_bytes: &[u8], ext: &str) -> Option<String> {
    let whisper_bin = find_helper_binary("whisper-cli")?;
    let ffmpeg_bin = find_helper_binary("ffmpeg")?;
    let spec = find_model_spec("whisper-tiny-en")?;
    let models_dir = default_models_dir();
    let model_path = verify_installed_model_integrity(&models_dir, spec).ok()?;

    let rand_suffix = vahren_vault::crypto::new_record_id();
    let tmp_root = std::env::temp_dir().join(format!("vahren-voice-{rand_suffix}"));
    fs::create_dir(&tmp_root).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp_root, fs::Permissions::from_mode(0o700));
    }
    let in_path = tmp_root.join(format!("in.{ext}"));
    let wav_path = tmp_root.join("out.wav");

    let mut result = None;
    if vahren_vault::crypto::write_private_file(&in_path, audio_bytes).is_ok() {
        let conv = Command::new(&ffmpeg_bin)
            .args(["-y", "-loglevel", "error", "-i"])
            .arg(&in_path)
            .args(["-ar", "16000", "-ac", "1", "-c:a", "pcm_s16le"])
            .arg(&wav_path)
            .output();
        if let Ok(out) = conv
            && out.status.success()
            && wav_path.exists()
            && let Ok(wout) = Command::new(&whisper_bin)
                .args(["-m"])
                .arg(&model_path)
                .args(["-f"])
                .arg(&wav_path)
                .args(["-nt", "-np"])
                .output()
            && wout.status.success()
        {
            let text = String::from_utf8_lossy(&wout.stdout)
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            if !text.is_empty() {
                result = Some(text);
            }
        }
    }

    // Best-effort zero-overwrite before unlinking temporary audio files
    for p in [&in_path, &wav_path] {
        if let Ok(meta) = fs::metadata(p)
            && let Ok(mut f) = fs::OpenOptions::new().write(true).open(p)
        {
            let _ = f.write_all(&vec![0u8; meta.len() as usize]);
        }
        let _ = fs::remove_file(p);
    }
    let _ = fs::remove_dir_all(&tmp_root);
    result
}

fn default_vault_path() -> PathBuf {
    if let Ok(custom) = std::env::var("VAHREN_VAULT_PATH")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom);
    }
    if let Some(dirs) = ProjectDirs::from("digital", "rall", "Vahren") {
        return dirs.data_dir().join("vault.db");
    }
    PathBuf::from("vahren-vault.db")
}

fn touchid_account_for(vault: &Arc<Mutex<SanctuaryVault>>) -> String {
    vault
        .lock()
        .map(|g| g.db_path_hash())
        .unwrap_or_else(|_| "default".into())
}

fn require_real_unlocked(vault: &Arc<Mutex<SanctuaryVault>>) -> Result<(), String> {
    let guard = vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let st = guard.status()?;
    if !st.unlocked || st.mode != Some(VaultMode::Real) {
        return Err("Unlock your vault to perform this action.".into());
    }
    Ok(())
}

fn purge_touchid_keychain(
    vault: &Arc<Mutex<SanctuaryVault>>,
    account: &str,
) -> Result<(), String> {
    let kc_res = vahren_macos_keychain::purge(account);
    let wrap_res = match vault.lock() {
        Ok(guard) => guard.delete_touchid_wrap(),
        Err(_) => Err("Vault lock poisoned while deleting Touch ID wrap".into()),
    };
    match (kc_res, wrap_res) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(e), Ok(())) | (Ok(()), Err(e)) => Err(e),
        (Err(e1), Err(e2)) => Err(format!("{e1}; {e2}")),
    }
}

fn default_window_prefs_path() -> PathBuf {
    default_vault_path()
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("window-state.json")
}

fn current_touchid_status(
    vault: &Arc<Mutex<SanctuaryVault>>,
    prefs: &WindowPrefsStore,
) -> TouchIdStatus {
    let (account, has_wrap, unlocked_pw_flag) = vault
        .lock()
        .map(|g| {
            let st = g.status_cached().ok();
            let pw_opt = st
                .as_ref()
                .filter(|s| s.unlocked && s.mode == Some(VaultMode::Real))
                .map(|s| s.has_passphrase);
            (g.db_path_hash(), g.has_touchid_wrap(), pw_opt)
        })
        .unwrap_or_else(|_| ("default".into(), false, None));
    let kc = vahren_macos_keychain::status(&account);
    let enabled = kc.enabled && has_wrap;
    let has_passphrase_hint = unlocked_pw_flag.unwrap_or_else(|| prefs.has_passphrase_hint(&account));
    let detail = if kc.enabled && !has_wrap {
        "Touch ID needs to be set up again. Unlock with your password, then turn Touch ID back on in Settings.".into()
    } else {
        kc.detail
    };
    TouchIdStatus {
        supported: kc.supported,
        enrolled: kc.enrolled,
        locked_out: kc.locked_out,
        user_presence: kc.user_presence,
        entitled: kc.entitled,
        enabled,
        has_passphrase_hint,
        detail,
    }
}

async fn run_on_main_dialog<T, F>(app: AppHandle, f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let out = f();
        let _ = tx.send(out);
    })
    .map_err(|e| format!("Failed opening native dialog on main thread: {e}"))?;

    tauri::async_runtime::spawn_blocking(move || {
        rx.recv()
            .map_err(|_| "Native file dialog closed unexpectedly".to_string())
    })
    .await
    .map_err(|e| format!("Dialog task failed: {e}"))?
}

fn apply_window_theme(app: &AppHandle, is_dark: bool) {
    if let Some(win) = app.get_webview_window("main") {
        let theme = if is_dark {
            tauri::Theme::Dark
        } else {
            tauri::Theme::Light
        };
        let bg = if is_dark {
            tauri::window::Color(14, 15, 17, 255) // #0E0F11 Obsidian Dark
        } else {
            tauri::window::Color(250, 248, 245, 255) // #FAF8F5 Warm Alabaster Paper
        };
        let _ = win.set_theme(Some(theme));
        let _ = win.set_background_color(Some(bg));
    }
}

#[tauri::command]
fn set_window_theme(app: AppHandle, state: State<'_, AppState>, theme: String) {
    let is_dark = theme.eq_ignore_ascii_case("dark");
    state.window_prefs.set_dark_theme(is_dark);
    let app_handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        apply_window_theme(&app_handle, is_dark);
    });
}

fn sync_window_title(app: &AppHandle, status: &VaultStatus) {
    static LAST_STATE: std::sync::OnceLock<Mutex<Option<(&'static str, bool)>>> =
        std::sync::OnceLock::new();
    let title = match status.mode {
        Some(VaultMode::Decoy) => "Personal Notes",
        _ => "Vahren",
    };
    // Apply OS-level content protection when Assume-Spyware Mode is active in Real mode.
    // Note: blocks legacy Quartz/CGWindowList capture on macOS and WDA_EXCLUDEFROMCAPTURE on Windows;
    // on macOS 15+, ScreenCaptureKit bypasses NSWindow.sharingType = .none (documented honestly in UI).
    let protect =
        status.unlocked && status.mode == Some(VaultMode::Real) && status.high_isolation_mode;
    let lock = LAST_STATE.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        if *guard == Some((title, protect)) {
            return;
        }
        *guard = Some((title, protect));
    }
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_title(title);
        let _ = win.set_content_protected(protect);
    }
}

#[tauri::command]
async fn vault_status(
    state: State<'_, AppState>,
    force_probe: Option<bool>,
) -> Result<VaultStatus, String> {
    let vault = state.vault.clone();
    let prefs = state.window_prefs.clone();
    let force = force_probe.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        // 1. Peek paired remote target under a <0.1ms lock. Only run a live network probe
        //    outside the vault mutex when `force_probe` is true or the 12s cache expired.
        let remote_target = {
            let guard = vault
                .lock()
                .map_err(|_| "Vahren ran into an unexpected error. Please quit and reopen Vahren.".to_string())?;
            guard.peek_remote_presence_target()?
        };
        if let Some(target) = remote_target
            && (force
                || !is_presence_probe_cached(
                    &target.url,
                    target.auth_key.as_ref(),
                    Duration::from_secs(12),
                ))
        {
            let _ = probe_remote_presence_with_auth(&target.url, target.auth_key.as_ref());
        }
        let (account, status) = {
            let guard = vault
                .lock()
                .map_err(|_| "Vahren ran into an unexpected error. Please quit and reopen Vahren.".to_string())?;
            (guard.db_path_hash(), guard.status_cached()?)
        };
        if status.unlocked && status.mode == Some(VaultMode::Real) {
            prefs.set_passphrase_hint(&account, status.has_passphrase);
        }
        Ok(status)
    })
    .await
    .map_err(|e| format!("Vault status task failed: {e}"))?
}

#[tauri::command]
async fn touchid_status(state: State<'_, AppState>) -> Result<TouchIdStatus, String> {
    let vault = state.vault.clone();
    let prefs = state.window_prefs.clone();
    tauri::async_runtime::spawn_blocking(move || current_touchid_status(&vault, &prefs))
        .await
        .map_err(|e| format!("Touch ID status task failed: {e}"))
}

#[tauri::command]
async fn touchid_enable(
    state: State<'_, AppState>,
    passphrase: String,
) -> Result<TouchIdStatus, String> {
    let passphrase = Zeroizing::new(passphrase);
    let vault = state.vault.clone();
    let prefs = state.window_prefs.clone();
    let epoch_counter = state.touchid_epoch.clone();
    let start_epoch = epoch_counter.load(Ordering::SeqCst);
    let account = touchid_account_for(&vault);

    // 1. Verify password unlocks Slot 0 (Real) and seal 64B root bundle under a fresh 32B KEK.
    //    The raw user password is NEVER written to macOS Keychain or disk.
    let vault_for_prep = vault.clone();
    let (kek, orig_wrap_path) = tauri::async_runtime::spawn_blocking(move || {
        let guard = vault_for_prep
            .lock()
            .map_err(|_| "Vahren ran into an unexpected error. Please quit and reopen Vahren.".to_string())?;
        let wrap_path = guard.touchid_wrap_path();
        let kek = guard.prepare_touchid_kek_wrap(&passphrase)?;
        Ok::<_, String>((kek, wrap_path))
    })
    .await
    .map_err(|e| format!("Could not prepare Touch ID unlock: {e}"))??;

    // 2. Store ONLY the random 32B KEK inside macOS Data Protection Keychain (.biometryCurrentSet).
    let vault_for_store = vault.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let store_res = vahren_macos_keychain::store_kek(
            &account,
            &kek,
            "turn on Touch ID unlock for Vahren",
            "",
        );
        // Guard against race if Lockdown / Password Change / Re-Key / Vault Switch happened mid-prompt!
        if epoch_counter.load(Ordering::SeqCst) != start_epoch {
            let _ = vahren_macos_keychain::purge(&account);
            let _ = fs::remove_file(&orig_wrap_path);
            return Err(
                "Vault state changed while waiting for Touch ID; enrollment was cancelled."
                    .into(),
            );
        }
        if let Err(err) = store_res {
            let _ = fs::remove_file(&orig_wrap_path);
            return Err(err.to_string());
        }
        prefs.set_passphrase_hint(&account, true);
        Ok(current_touchid_status(&vault_for_store, &prefs))
    })
    .await
    .map_err(|e| format!("Could not turn on Touch ID: {e}"))??;

    Ok(res)
}

#[tauri::command]
async fn touchid_enable_from_unlocked(state: State<'_, AppState>) -> Result<TouchIdStatus, String> {
    require_real_unlocked(&state.vault)?;
    let vault = state.vault.clone();
    let prefs = state.window_prefs.clone();
    let epoch_counter = state.touchid_epoch.clone();
    let start_epoch = epoch_counter.load(Ordering::SeqCst);
    let account = touchid_account_for(&vault);

    tauri::async_runtime::spawn_blocking(move || {
        let kek = vahren_vault::crypto::random_touchid_kek();
        vahren_macos_keychain::store_kek(
            &account,
            &kek,
            "turn on Touch ID unlock for Vahren",
            "",
        )
        .map_err(|e| e.to_string())?;
        if epoch_counter.load(Ordering::SeqCst) != start_epoch {
            let _ = vahren_macos_keychain::purge(&account);
            return Err("Vault state changed while enabling Touch ID.".into());
        }
        let guard = vault
            .lock()
            .map_err(|_| "Vahren ran into an unexpected error. Please quit and reopen Vahren.".to_string())?;
        if let Err(err) = guard.seal_touchid_wrap_from_unlocked(&kek) {
            let _ = vahren_macos_keychain::purge(&account);
            return Err(err);
        }
        let has_pw = guard.status().map(|s| s.has_passphrase).unwrap_or(false);
        drop(guard);
        prefs.set_passphrase_hint(&account, has_pw);
        Ok(current_touchid_status(&vault, &prefs))
    })
    .await
    .map_err(|e| format!("Could not turn on Touch ID: {e}"))?
}

#[tauri::command]
async fn touchid_unlock(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<TouchIdUnlockOutcome, String> {
    let vault = state.vault.clone();
    let prefs = state.window_prefs.clone();
    let epoch_counter = state.touchid_epoch.clone();
    let start_epoch = epoch_counter.load(Ordering::SeqCst);
    let account = touchid_account_for(&vault);
    let has_passphrase_hint = prefs.has_passphrase_hint(&account);
    let fallback_title = if has_passphrase_hint {
        "Use Password"
    } else {
        ""
    };

    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let kek = match vahren_macos_keychain::read_kek(
            &account,
            "unlock your Vahren vault",
            fallback_title,
        ) {
            Ok(k) => k,
            Err(KeychainAuthError::Cancelled) => return Ok(TouchIdUnlockOutcome::Cancelled),
            Err(KeychainAuthError::UserFallback) => {
                return Ok(TouchIdUnlockOutcome::FallbackToPassword {
                    has_passphrase_hint,
                });
            }
            Err(KeychainAuthError::BiometryLockout(message)) => {
                return Ok(TouchIdUnlockOutcome::BiometryLockout {
                    message,
                    has_passphrase_hint,
                });
            }
            Err(KeychainAuthError::AuthFailed(message)) => {
                return Ok(TouchIdUnlockOutcome::AuthFailed {
                    message,
                    has_passphrase_hint,
                });
            }
            Err(KeychainAuthError::Other(msg)) => return Err(msg),
        };

        if epoch_counter.load(Ordering::SeqCst) != start_epoch {
            return Ok(TouchIdUnlockOutcome::Cancelled);
        }

        let mut guard = vault
            .lock()
            .map_err(|_| "Vahren ran into an unexpected error. Please quit and reopen Vahren.".to_string())?;
        match guard.unlock_with_touchid_kek(&kek) {
            Ok(st) => {
                prefs.set_passphrase_hint(&account, st.has_passphrase);
                Ok(TouchIdUnlockOutcome::Unlocked {
                    status: Box::new(st),
                })
            }
            Err(err) => {
                if err.contains("does not match this vault") || err.contains("wrap file missing") {
                    let _ = vahren_macos_keychain::purge(&account);
                    let _ = guard.delete_touchid_wrap();
                }
                Err(err)
            }
        }
    })
    .await
    .map_err(|e| format!("Touch ID unlock could not complete: {e}"))??;

    if let TouchIdUnlockOutcome::Unlocked { ref status } = outcome {
        sync_window_title(&app, status);
    }
    Ok(outcome)
}

#[tauri::command]
fn touchid_disable(state: State<'_, AppState>) -> Result<TouchIdStatus, String> {
    {
        let guard = state
            .vault
            .lock()
            .map_err(|_| "Vahren ran into an unexpected error. Please quit and reopen Vahren.".to_string())?;
        let st = guard.status()?;
        if st.unlocked
            && st.mode == Some(VaultMode::Real)
            && !st.has_passphrase
            && !st.has_recovery_kit
            && st.cloud_backup_key_mode.is_none()
        {
            return Err(
                "Add a Backup Password, 24-word Backup Key, or iCloud Backup Key before turning off Touch ID so you cannot lock yourself out."
                    .into(),
            );
        }
    }
    state.touchid_epoch.fetch_add(1, Ordering::SeqCst);
    let account = touchid_account_for(&state.vault);
    purge_touchid_keychain(&state.vault, &account)?;
    Ok(current_touchid_status(&state.vault, &state.window_prefs))
}

#[tauri::command]
async fn create_sanctuary_with_touchid(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<TouchIdCreateOutcome, String> {
    let vault = state.vault.clone();
    let prefs = state.window_prefs.clone();
    let epoch_counter = state.touchid_epoch.clone();
    let start_epoch = epoch_counter.load(Ordering::SeqCst);
    let account = touchid_account_for(&vault);

    {
        let guard = vault
            .lock()
            .map_err(|_| "Vahren ran into an unexpected error. Please quit and reopen Vahren.".to_string())?;
        if guard.status()?.initialized {
            return Err("Vault is already initialized at this location".into());
        }
    }

    let outcome = tauri::async_runtime::spawn_blocking(move || {
        // 1. Prompt Touch ID and store the random 32-byte KEK behind .biometryCurrentSet FIRST.
        //    If the user cancels Touch ID, vault.db is never created or mutated.
        let kek = vahren_vault::crypto::random_touchid_kek();
        match vahren_macos_keychain::store_kek(
            &account,
            &kek,
            "create your private Vahren vault with Touch ID",
            "Use Password",
        ) {
            Ok(()) => {}
            Err(KeychainAuthError::Cancelled) => return Ok(TouchIdCreateOutcome::Cancelled),
            Err(KeychainAuthError::UserFallback) => {
                return Ok(TouchIdCreateOutcome::FallbackToPassword);
            }
            Err(err) => return Err(err.to_string()),
        }

        if epoch_counter.load(Ordering::SeqCst) != start_epoch {
            let _ = vahren_macos_keychain::purge(&account);
            return Ok(TouchIdCreateOutcome::Cancelled);
        }

        // 2. Atomically initialize vault.db with CSPRNG roots and seal <vault>.touchid-wrap under kek.
        let mut guard = vault
            .lock()
            .map_err(|_| "Vahren ran into an unexpected error. Please quit and reopen Vahren.".to_string())?;
        match guard.create_sanctuary_with_touchid_kek(&kek) {
            Ok(st) => {
                prefs.set_passphrase_hint(&account, false);
                Ok(TouchIdCreateOutcome::Created {
                    status: Box::new(st),
                })
            }
            Err(err) => {
                let _ = vahren_macos_keychain::purge(&account);
                let _ = guard.delete_touchid_wrap();
                Err(err)
            }
        }
    })
    .await
    .map_err(|e| format!("Could not create your vault with Touch ID: {e}"))??;

    if let TouchIdCreateOutcome::Created { ref status } = outcome {
        sync_window_title(&app, status);
    }
    Ok(outcome)
}

#[tauri::command]
async fn set_initial_passphrase(
    state: State<'_, AppState>,
    new_passphrase: String,
) -> Result<VaultStatus, String> {
    let new_passphrase = Zeroizing::new(new_passphrase);
    let vault = state.vault.clone();
    let prefs = state.window_prefs.clone();
    let account = touchid_account_for(&vault);
    let st = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vahren ran into an unexpected error. Please quit and reopen Vahren.".to_string())?;
        guard.set_initial_passphrase(&new_passphrase)
    })
    .await
    .map_err(|e| format!("Could not save backup password: {e}"))??;
    prefs.set_passphrase_hint(&account, true);
    Ok(st)
}

#[tauri::command]
fn open_touchid_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg("x-apple.systempreferences:com.apple.Touch-ID-Settings.extension")
            .spawn()
            .map_err(|e| format!("Could not open Touch ID Settings: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("Touch ID Settings is available on macOS only.".into())
    }
}

#[tauri::command]
async fn updater_status(app: AppHandle) -> Result<vahren_macos_updater::UpdaterStatus, String> {
    run_on_main_dialog(app, vahren_macos_updater::status).await
}

#[tauri::command]
async fn check_for_updates(app: AppHandle) -> Result<(), String> {
    run_on_main_dialog(app, vahren_macos_updater::check_for_updates).await?
}

#[tauri::command]
async fn set_auto_updates(
    app: AppHandle,
    automatic_checks: bool,
    automatic_downloads: bool,
) -> Result<vahren_macos_updater::UpdaterStatus, String> {
    run_on_main_dialog(app, move || {
        vahren_macos_updater::set_auto_updates(automatic_checks, automatic_downloads)
    })
    .await?
}

#[tauri::command]
async fn create_sanctuary(
    app: AppHandle,
    state: State<'_, AppState>,
    real_passphrase: String,
    decoy_passphrase: Option<String>,
) -> Result<VaultStatus, String> {
    let real_passphrase = Zeroizing::new(real_passphrase);
    let decoy_passphrase = decoy_passphrase.map(Zeroizing::new);
    let vault = state.vault.clone();
    let account = touchid_account_for(&vault);
    let status = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vahren ran into an unexpected error. Please quit and reopen Vahren.".to_string())?;
        let decoy_clean = decoy_passphrase
            .as_deref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty());
        guard.create_sanctuary(&real_passphrase, decoy_clean)
    })
    .await
    .map_err(|e| format!("Could not create your vault: {e}"))??;

    state.window_prefs.set_passphrase_hint(&account, true);
    sync_window_title(&app, &status);
    Ok(status)
}

#[tauri::command]
async fn unlock_sanctuary(
    app: AppHandle,
    state: State<'_, AppState>,
    passphrase: String,
) -> Result<VaultStatus, String> {
    let passphrase = Zeroizing::new(passphrase);
    let vault = state.vault.clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.unlock(&passphrase)
    })
    .await
    .map_err(|e| format!("Unlock task failed: {e}"))??;

    sync_window_title(&app, &status);
    Ok(status)
}

#[tauri::command]
fn destroy_vault(app: AppHandle, state: State<'_, AppState>) -> Result<VaultStatus, String> {
    state.touchid_epoch.fetch_add(1, Ordering::SeqCst);
    state.ai_cancel.store(true, Ordering::Relaxed);
    if let Ok(mut managed) = state.managed_llama.lock() {
        managed.stop();
    }
    if let Ok(mut tx) = state.active_transfer.lock()
        && let Some(handle) = tx.take()
    {
        handle.stop();
    }
    if let Ok(mut dec) = state.optical_decoder.lock() {
        dec.reset();
    }
    let account = touchid_account_for(&state.vault);
    let _ = vahren_macos_keychain::purge(&account);
    state.window_prefs.clear_passphrase_hint(&account);
    if let Ok(mut shards) = state.picked_shard_paths.lock() {
        shards.clear();
    }
    if let Ok(mut ggufs) = state.scanned_gguf_paths.lock() {
        ggufs.clear();
    }

    let mut guard = state
        .vault
        .lock()
        .map_err(|_| "Vahren ran into an unexpected error. Please quit and reopen Vahren.".to_string())?;
    let status = guard.destroy_vault_permanently()?;
    sync_window_title(&app, &status);
    Ok(status)
}

#[tauri::command]
fn lock_sanctuary(
    app: AppHandle,
    state: State<'_, AppState>,
    constitutional_lockdown: Option<bool>,
) -> Result<VaultStatus, String> {
    if constitutional_lockdown.unwrap_or(false) {
        let guard = state
            .vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        let st = guard.status()?;
        if st.unlocked
            && st.mode == Some(VaultMode::Real)
            && !st.has_passphrase
            && !st.has_recovery_kit
            && st.cloud_backup_key_mode.is_none()
        {
            return Err(
                "Add a Backup Password, 24-word Backup Key, or iCloud Backup Key before running Lockdown (⌘⇧L) so you cannot lock yourself out."
                    .into(),
            );
        }
    }
    state.touchid_epoch.fetch_add(1, Ordering::SeqCst);
    state.ai_cancel.store(true, Ordering::Relaxed);
    if let Ok(mut managed) = state.managed_llama.lock() {
        managed.stop();
    }
    if let Ok(mut tx) = state.active_transfer.lock()
        && let Some(handle) = tx.take()
    {
        handle.stop();
    }
    if let Ok(mut dec) = state.optical_decoder.lock() {
        dec.reset();
    }
    let lockdown_err = if constitutional_lockdown.unwrap_or(false) {
        let account = touchid_account_for(&state.vault);
        purge_touchid_keychain(&state.vault, &account).err()
    } else {
        None
    };
    let mut guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let status = guard.lock()?;
    sync_window_title(&app, &status);
    if let Some(err) = lockdown_err {
        return Err(format!(
            "Vault locked, but Touch ID key removal reported an error: {err}"
        ));
    }
    Ok(status)
}

#[tauri::command]
async fn change_passphrase(
    state: State<'_, AppState>,
    current_passphrase: String,
    new_passphrase: String,
) -> Result<(), String> {
    let current_passphrase = Zeroizing::new(current_passphrase);
    let new_passphrase = Zeroizing::new(new_passphrase);
    state.touchid_epoch.fetch_add(1, Ordering::SeqCst);
    let account = touchid_account_for(&state.vault);
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.change_passphrase(&current_passphrase, &new_passphrase)
    })
    .await
    .map_err(|e| format!("Passphrase rotation task failed: {e}"))??;
    let _ = purge_touchid_keychain(&state.vault, &account);
    Ok(())
}

#[tauri::command]
async fn rotate_vault_roots(
    state: State<'_, AppState>,
    current_passphrase: String,
) -> Result<ReKeySummary, String> {
    let current_passphrase = Zeroizing::new(current_passphrase);
    state.touchid_epoch.fetch_add(1, Ordering::SeqCst);
    let account = touchid_account_for(&state.vault);
    let (old_cloud_key_id, old_cloud_folder) = state
        .vault
        .lock()
        .ok()
        .and_then(|g| g.load_real_config().ok())
        .map(|c| (c.cloud_backup_key_id, c.icloud_folder_path))
        .unwrap_or((None, None));
    let vault = state.vault.clone();
    let summary = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.rotate_vault_roots(&current_passphrase)
    })
    .await
    .map_err(|e| format!("Re-key task failed: {e}"))??;
    let _ = purge_touchid_keychain(&state.vault, &account);
    if let Some(kid) = old_cloud_key_id {
        let _ = vahren_macos_keychain::icloud_delete_kek(&kid);
    }
    if let Some(spec) = old_cloud_folder
        && let Ok(dir) = resolve_sync_folder_path(&spec)
    {
        let _ = remove_backup_key_and_trust_card(&dir);
    }
    Ok(summary)
}

#[tauri::command]
async fn generate_recovery_kit_inline(
    state: State<'_, AppState>,
) -> Result<GeneratedRecoveryKit, String> {
    let mut guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.generate_recovery_kit(None)
}

#[tauri::command]
async fn generate_recovery_kit_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<GeneratedRecoveryKit>, String> {
    require_real_unlocked(&state.vault)?;
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Save Printable 24-Word Personal Recovery Sheet (HTML)")
            .set_file_name("vahren-emergency-recovery-sheet.html")
            .add_filter("Printable HTML", &["html"])
            .save_file()
    })
    .await?;

    let Some(dest) = picked else {
        return Ok(None);
    };

    let mut guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let kit = guard.generate_recovery_kit(Some(&dest))?;
    Ok(Some(kit))
}

#[tauri::command]
async fn recover_with_mnemonic(
    app: AppHandle,
    state: State<'_, AppState>,
    mnemonic: String,
    new_passphrase: String,
) -> Result<VaultStatus, String> {
    let mnemonic = Zeroizing::new(mnemonic);
    let new_passphrase = Zeroizing::new(new_passphrase);
    state.touchid_epoch.fetch_add(1, Ordering::SeqCst);
    let account = touchid_account_for(&state.vault);
    let vault = state.vault.clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.recover_with_mnemonic(&mnemonic, &new_passphrase)
    })
    .await
    .map_err(|e| format!("Recovery task failed: {e}"))??;
    let _ = purge_touchid_keychain(&state.vault, &account);
    state.window_prefs.set_passphrase_hint(&account, true);
    sync_window_title(&app, &status);
    Ok(status)
}

#[tauri::command]
async fn backup_encrypted_vault_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<(String, u64)>, String> {
    require_real_unlocked(&state.vault)?;
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Save Encrypted Vault Backup")
            .set_file_name("vahren-vault-backup.db")
            .add_filter("Vahren Vault Backup", &["db"])
            .save_file()
    })
    .await?;

    let Some(dest) = picked else {
        return Ok(None);
    };

    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let bytes = guard.backup_encrypted_vault(&dest)?;
    Ok(Some((dest.display().to_string(), bytes)))
}

#[tauri::command]
async fn configure_decoy(
    state: State<'_, AppState>,
    current_real_passphrase: String,
    current_decoy_passphrase: Option<String>,
    new_decoy_passphrase: String,
) -> Result<bool, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.configure_decoy_passphrase(
            &current_real_passphrase,
            current_decoy_passphrase.as_deref(),
            &new_decoy_passphrase,
        )
    })
    .await
    .map_err(|e| format!("Decoy setup task failed: {e}"))?
}

#[tauri::command]
async fn set_idle_lock_minutes(state: State<'_, AppState>, minutes: u32) -> Result<VaultStatus, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.set_idle_lock_minutes(minutes)
    })
    .await
    .map_err(|e| format!("Idle lock update failed: {e}"))?
}

#[tauri::command]
async fn set_high_isolation_mode(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<VaultStatus, String> {
    let vault = state.vault.clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.set_high_isolation_mode(enabled)
    })
    .await
    .map_err(|e| format!("High isolation mode update failed: {e}"))??;
    sync_window_title(&app, &status);
    Ok(status)
}

#[tauri::command]
async fn set_preferred_ai_model(
    state: State<'_, AppState>,
    model: Option<String>,
) -> Result<VaultStatus, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.set_preferred_ai_model(model)
    })
    .await
    .map_err(|e| format!("Preferred AI model update failed: {e}"))?
}

#[tauri::command]
async fn choose_and_pair_token_dir(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<VaultStatus>, String> {
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Choose USB Safety Key or Token Folder")
            .pick_folder()
    })
    .await?;

    let Some(dir) = picked else {
        return Ok(None);
    };

    let mut guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let status = guard.pair_token_dir(dir)?;
    Ok(Some(status))
}

#[tauri::command]
async fn pair_remote_presence(
    state: State<'_, AppState>,
    endpoint_url: String,
) -> Result<VaultStatus, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.pair_remote_presence(&endpoint_url)
    })
    .await
    .map_err(|e| format!("Pair remote presence task failed: {e}"))?
}

#[tauri::command]
async fn discover_presence_companions() -> Result<Vec<DiscoveredCompanion>, String> {
    tauri::async_runtime::spawn_blocking(discover_bonjour_companions)
        .await
        .map_err(|e| format!("Bonjour scan worker failed: {e}"))
}

#[tauri::command]
fn start_device_transfer(state: State<'_, AppState>) -> Result<DeviceTransferOffer, String> {
    let bundle = {
        let guard = state
            .vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.build_local_transfer_bundle()?
    };
    let handle = start_local_transfer_server(bundle, 120, None)?;
    let offer = handle.offer.clone();
    let mut slot = state
        .active_transfer
        .lock()
        .map_err(|_| "Transfer state lock poisoned".to_string())?;
    if let Some(prev) = slot.take() {
        prev.stop();
    }
    *slot = Some(handle);
    Ok(offer)
}

#[tauri::command]
fn stop_device_transfer(state: State<'_, AppState>) -> Result<(), String> {
    if let Ok(mut slot) = state.active_transfer.lock()
        && let Some(prev) = slot.take()
    {
        prev.stop();
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
struct OnboardingPhoneLinkStatus {
    active: bool,
    claimed: bool,
    completed: bool,
    companion_name: Option<String>,
    vault_status: Option<VaultStatus>,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct UpgradePendingPbeeResult {
    upgraded_count: usize,
    status: VaultStatus,
}

#[tauri::command]
fn start_onboarding_phone_link(state: State<'_, AppState>) -> Result<DeviceTransferOffer, String> {
    let bundle = {
        let guard = state
            .vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.build_local_transfer_bundle()?
    };
    let handle = start_onboarding_phone_link_server(bundle, 180, None)?;
    let offer = handle.offer.clone();
    let mut slot = state
        .active_transfer
        .lock()
        .map_err(|_| "Transfer state lock poisoned".to_string())?;
    if let Some(prev) = slot.take() {
        prev.stop();
    }
    *slot = Some(handle);
    Ok(offer)
}

#[tauri::command]
fn stop_onboarding_phone_link(state: State<'_, AppState>) -> Result<(), String> {
    if let Ok(mut slot) = state.active_transfer.lock()
        && let Some(prev) = slot.take()
    {
        prev.stop();
    }
    Ok(())
}

#[tauri::command]
async fn onboarding_phone_link_status(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<OnboardingPhoneLinkStatus, String> {
    let claimed_payload = {
        let mut slot = state
            .active_transfer
            .lock()
            .map_err(|_| "Transfer state lock poisoned".to_string())?;
        let Some(handle) = slot.as_ref() else {
            return Ok(OnboardingPhoneLinkStatus {
                active: false,
                claimed: false,
                completed: false,
                companion_name: None,
                vault_status: None,
                error: None,
            });
        };
        let status = handle.status();
        if !status.claimed {
            return Ok(OnboardingPhoneLinkStatus {
                active: status.active,
                claimed: false,
                completed: false,
                companion_name: None,
                vault_status: None,
                error: None,
            });
        }
        let claimed_info = status.claimed_companion;
        let auth_key_hex = handle.pairing_auth_key_hex().map(|s| s.to_string());
        if let Some(prev) = slot.take() {
            prev.stop();
        }
        (claimed_info, auth_key_hex)
    };

    let (Some(companion), Some(auth_key_hex)) = claimed_payload else {
        return Ok(OnboardingPhoneLinkStatus {
            active: false,
            claimed: true,
            completed: false,
            companion_name: None,
            vault_status: None,
            error: Some("iPhone claimed the vault transfer without returning a presence endpoint. Open Vahren on your iPhone and tap Reconnect.".into()),
        });
    };

    let companion_name = companion.companion_name.clone();
    let vault = state.vault.clone();
    let finalized = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.complete_onboarding_phone_link(
            &companion.companion_id,
            &companion.companion_name,
            &companion.presence_url,
            &auth_key_hex,
        )
    })
    .await
    .map_err(|e| format!("Onboarding phone link finalization failed: {e}"))?;

    match finalized {
        Ok(vault_status) => {
            sync_window_title(&app, &vault_status);
            Ok(OnboardingPhoneLinkStatus {
                active: false,
                claimed: true,
                completed: true,
                companion_name: Some(companion_name),
                vault_status: Some(vault_status),
                error: None,
            })
        }
        Err(err) => Ok(OnboardingPhoneLinkStatus {
            active: false,
            claimed: true,
            completed: false,
            companion_name: Some(companion_name),
            vault_status: None,
            error: Some(err),
        }),
    }
}

#[tauri::command]
fn get_connection_diagnostics(
    state: State<'_, AppState>,
) -> Result<(Vec<vahren_vault::diagnostics::ConnectionDiagnosticEvent>, String), String> {
    let summary = state
        .vault
        .lock()
        .ok()
        .and_then(|g| g.status().ok())
        .map(|s| {
            format!(
                "unlocked={} mode={:?} paired={} connected={} default_split={} high_isolation={} pbee_records={} auth={}",
                s.unlocked,
                s.mode,
                s.paired_token_dir.as_deref().unwrap_or("none"),
                s.token_dir_connected,
                s.default_pbee_split,
                s.high_isolation_mode,
                s.pbee_record_count,
                s.pairing_authenticated
            )
        });
    let events = vahren_vault::diagnostics::snapshot();
    let report = vahren_vault::diagnostics::format_safe_report(summary.as_deref());
    Ok((events, report))
}

#[tauri::command]
fn clear_connection_diagnostics() -> Result<(), String> {
    vahren_vault::diagnostics::clear();
    Ok(())
}

#[tauri::command]
async fn reconnect_paired_phone(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<VaultStatus, String> {
    let vault = state.vault.clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        // 1. Read paired endpoint under a <0.1ms lock, then run network + Bonjour discovery
        //    strictly OUTSIDE the vault mutex so typing/saving/UI never stall during reconnect.
        let target = {
            let guard = vault
                .lock()
                .map_err(|_| "Vault lock poisoned".to_string())?;
            guard.peek_remote_presence_target()?
        };
        let target = target.ok_or_else(|| "No paired iPhone configured yet.".to_string())?;
        let resolved = resolve_companion_endpoint(
            target.companion_name.as_deref(),
            &target.url,
            target.auth_key.as_ref(),
        )?;
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.apply_reconnected_remote_url(resolved)
    })
    .await
    .map_err(|e| format!("Phone reconnect task failed: {e}"))??;
    sync_window_title(&app, &status);
    Ok(status)
}

#[tauri::command]
async fn upgrade_pending_pbee_records(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<UpgradePendingPbeeResult, String> {
    let vault = state.vault.clone();
    let (upgraded_count, status) = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        let count = guard.upgrade_pending_pbee_records()?;
        let st = guard.status()?;
        Ok::<(usize, VaultStatus), String>((count, st))
    })
    .await
    .map_err(|e| format!("Pending 2-of-2 upgrade task failed: {e}"))??;
    sync_window_title(&app, &status);
    Ok(UpgradePendingPbeeResult {
        upgraded_count,
        status,
    })
}

#[tauri::command]
fn clear_chat_leases(state: State<'_, AppState>) -> Result<(), String> {
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.clear_chat_leases();
    Ok(())
}

#[tauri::command]
fn device_transfer_status(state: State<'_, AppState>) -> Result<DeviceTransferStatus, String> {
    let slot = state
        .active_transfer
        .lock()
        .map_err(|_| "Transfer state lock poisoned".to_string())?;
    Ok(match slot.as_ref() {
        Some(h) => h.status(),
        None => DeviceTransferStatus {
            active: false,
            claimed: false,
            claimed_companion: None,
            negotiated_kem_alg: None,
        },
    })
}

#[tauri::command]
async fn generate_airgap_qr_frames(
    state: State<'_, AppState>,
    passphrase: String,
    extra_fountain_frames: Option<usize>,
) -> Result<AirGapQrStream, String> {
    let passphrase = Zeroizing::new(passphrase);
    let extra = extra_fountain_frames.unwrap_or(14);
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.generate_airgap_qr_stream(&passphrase, extra)
    })
    .await
    .map_err(|e| format!("Optical QR generation task failed: {e}"))?
}

#[tauri::command]
async fn generate_note_airgap_qr(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
) -> Result<AirGapQrStream, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.generate_single_note_airgap_qr(&chamber, &record_id, 10)
    })
    .await
    .map_err(|e| format!("Optical note QR generation failed: {e}"))?
}

#[tauri::command]
fn reset_optical_scanner(state: State<'_, AppState>) -> Result<(), String> {
    let mut dec = state
        .optical_decoder
        .lock()
        .map_err(|_| "Optical scanner lock poisoned".to_string())?;
    dec.reset();
    Ok(())
}

fn process_optical_frame_strings(
    vault: &Arc<Mutex<SanctuaryVault>>,
    optical_decoder: &Arc<Mutex<AnimatedUrDecoder>>,
    qr_strings: Vec<String>,
) -> Result<OpticalScanStatus, String> {
    let mut detected_qr = false;
    let mut last_err: Option<String> = None;

    for raw in qr_strings {
        let trimmed = raw.trim();
        if !trimmed.to_ascii_uppercase().starts_with("VUR1/") {
            continue;
        }
        detected_qr = true;
        let maybe_complete_payload = {
            let mut dec = optical_decoder
                .lock()
                .map_err(|_| "Optical scanner lock poisoned".to_string())?;
            match dec.receive_frame(trimmed) {
                Ok(prog) => {
                    if prog.is_complete {
                        dec.reconstructed_payload().map(|b| b.to_vec())
                    } else {
                        None
                    }
                }
                Err(e) => {
                    last_err = Some(e);
                    None
                }
            }
        };

        if let Some(payload) = maybe_complete_payload {
            let kind = detect_optical_payload_kind(&payload);
            match kind {
                OpticalPayloadKind::SingleNote => {
                    let imported = {
                        let guard = vault
                            .lock()
                            .map_err(|_| "Vault lock poisoned".to_string())?;
                        guard.import_optical_note_payload(&payload)
                    };
                    if let Ok(mut dec) = optical_decoder.lock() {
                        dec.reset();
                    }
                    match imported {
                        Ok(rec) => {
                            return Ok(OpticalScanStatus {
                                detected_qr: true,
                                resolved_parts: 1,
                                total_parts: 1,
                                received_frames: 1,
                                is_complete: true,
                                payload_kind: Some(OpticalPayloadKind::SingleNote),
                                imported_note: Some(rec),
                                error: None,
                            });
                        }
                        Err(e) => {
                            return Ok(OpticalScanStatus {
                                detected_qr: true,
                                resolved_parts: 0,
                                total_parts: 0,
                                received_frames: 0,
                                is_complete: false,
                                payload_kind: Some(OpticalPayloadKind::SingleNote),
                                imported_note: None,
                                error: Some(e),
                            });
                        }
                    }
                }
                OpticalPayloadKind::FullBackup => {
                    let p = optical_decoder
                        .lock()
                        .map(|d| d.progress())
                        .unwrap_or(vahren_vault::ur_qr::AnimatedUrProgress {
                            resolved_parts: 1,
                            total_parts: 1,
                            received_frames: 1,
                            is_complete: true,
                        });
                    return Ok(OpticalScanStatus {
                        detected_qr: true,
                        resolved_parts: p.resolved_parts,
                        total_parts: p.total_parts,
                        received_frames: p.received_frames,
                        is_complete: true,
                        payload_kind: Some(OpticalPayloadKind::FullBackup),
                        imported_note: None,
                        error: None,
                    });
                }
                OpticalPayloadKind::Unknown => {
                    if let Ok(mut dec) = optical_decoder.lock() {
                        dec.reset();
                    }
                    return Ok(OpticalScanStatus {
                        detected_qr: true,
                        resolved_parts: 0,
                        total_parts: 0,
                        received_frames: 0,
                        is_complete: false,
                        payload_kind: Some(OpticalPayloadKind::Unknown),
                        imported_note: None,
                        error: Some(
                            "Scanned optical payload is neither a Vahren note (VHRNNT01) nor a backup (VHRNBK01)."
                                .into(),
                        ),
                    });
                }
            }
        }
    }

    let p = optical_decoder
        .lock()
        .map_err(|_| "Optical scanner lock poisoned".to_string())?
        .progress();
    Ok(OpticalScanStatus {
        detected_qr,
        resolved_parts: p.resolved_parts,
        total_parts: p.total_parts,
        received_frames: p.received_frames,
        is_complete: p.is_complete,
        payload_kind: None,
        imported_note: None,
        error: last_err,
    })
}

#[tauri::command]
async fn scan_optical_luma_frame(
    state: State<'_, AppState>,
    width: usize,
    height: usize,
    luma_b64: String,
) -> Result<OpticalScanStatus, String> {
    require_real_unlocked(&state.vault)?;
    let vault = state.vault.clone();
    let decoder = state.optical_decoder.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let strings = extract_qr_strings_from_luma_b64(width, height, &luma_b64);
        process_optical_frame_strings(&vault, &decoder, strings)
    })
    .await
    .map_err(|e| format!("Webcam QR scan worker failed: {e}"))?
}

#[tauri::command]
fn scan_optical_text_frame(
    state: State<'_, AppState>,
    frame: String,
) -> Result<OpticalScanStatus, String> {
    require_real_unlocked(&state.vault)?;
    let lines: Vec<String> = frame
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    process_optical_frame_strings(&state.vault, &state.optical_decoder, lines)
}

#[tauri::command]
async fn import_completed_optical_backup(
    state: State<'_, AppState>,
    passphrase: String,
) -> Result<usize, String> {
    require_real_unlocked(&state.vault)?;
    let passphrase = Zeroizing::new(passphrase);
    let payload = {
        let dec = state
            .optical_decoder
            .lock()
            .map_err(|_| "Optical scanner lock poisoned".to_string())?;
        dec.reconstructed_payload()
            .map(|b| b.to_vec())
            .ok_or_else(|| "No completed optical backup is waiting to be decrypted.".to_string())?
    };
    let vault = state.vault.clone();
    let decoder = state.optical_decoder.clone();
    let count = tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        let res = guard.import_optical_backup_payload(&payload, &passphrase);
        if res.is_ok()
            && let Ok(mut dec) = decoder.lock()
        {
            dec.reset();
        }
        res
    })
    .await
    .map_err(|e| format!("Optical backup import failed: {e}"))??;
    Ok(count)
}

#[tauri::command]
async fn detach_token_dir(
    state: State<'_, AppState>,
    convert_to_standard_first: bool,
) -> Result<VaultStatus, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.detach_token_dir(convert_to_standard_first)
    })
    .await
    .map_err(|e| format!("Detach presence task failed: {e}"))?
}

#[tauri::command]
async fn list_chamber(state: State<'_, AppState>, chamber: String) -> Result<ListRecordsResult, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.list_chamber_for_ui(&chamber)
    })
    .await
    .map_err(|e| format!("List chamber task failed: {e}"))?
}

#[tauri::command]
async fn open_record(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
) -> Result<JournalRecord, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.open_record(&chamber, &record_id)
    })
    .await
    .map_err(|e| format!("Open record task failed: {e}"))?
}

#[tauri::command]
async fn search_all_chambers(state: State<'_, AppState>, query: String) -> Result<Vec<SearchHit>, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.search_all_chambers(&query)
    })
    .await
    .map_err(|e| format!("Search task failed: {e}"))?
}

#[tauri::command]
async fn sanctuary_pulse(state: State<'_, AppState>) -> Result<SanctuaryPulse, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.sanctuary_pulse()
    })
    .await
    .map_err(|e| format!("Pulse task failed: {e}"))?
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn save_entry(
    state: State<'_, AppState>,
    chamber: String,
    existing_id: Option<String>,
    title: String,
    body: String,
    use_pbee: bool,
    tags: Option<Vec<String>>,
    created_at_override: Option<u64>,
) -> Result<JournalRecord, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.save_entry_full(
            &chamber,
            existing_id.as_deref(),
            title,
            body,
            use_pbee,
            tags,
            created_at_override,
        )
    })
    .await
    .map_err(|e| format!("Save entry task failed: {e}"))?
}

#[tauri::command]
async fn trash_entry(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
) -> Result<JournalRecord, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.trash_entry(&chamber, &record_id)
    })
    .await
    .map_err(|e| format!("Trash entry task failed: {e}"))?
}

#[tauri::command]
async fn restore_entry(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
) -> Result<JournalRecord, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.restore_entry(&chamber, &record_id)
    })
    .await
    .map_err(|e| format!("Restore entry task failed: {e}"))?
}

#[tauri::command]
async fn permanently_shred_entry(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
) -> Result<bool, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.permanently_shred_entry(&chamber, &record_id)
    })
    .await
    .map_err(|e| format!("Shred entry task failed: {e}"))?
}

#[tauri::command]
async fn delete_reflection(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
    index: usize,
) -> Result<JournalRecord, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.delete_reflection(&chamber, &record_id, index)
    })
    .await
    .map_err(|e| format!("Delete reflection task failed: {e}"))?
}

#[tauri::command]
async fn attach_file_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
) -> Result<Option<AttachmentMeta>, String> {
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Attach Encrypted File (PDF, Image, Document)")
            .pick_file()
    })
    .await?;

    let Some(path) = picked else {
        return Ok(None);
    };

    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let meta = guard.add_attachment(&chamber, &record_id, path)?;
    Ok(Some(meta))
}

#[tauri::command]
async fn save_voice_memo(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
    audio_bytes: Vec<u8>,
    mime_type: String,
) -> Result<VoiceMemoSaved, String> {
    if audio_bytes.len() > vahren_vault::crypto::MAX_ATTACHMENT_BYTES {
        return Err("Voice memo exceeds 25 MiB limit.".into());
    }
    let ext = if mime_type.contains("mp4") || mime_type.contains("m4a") {
        "m4a"
    } else if mime_type.contains("wav") {
        "wav"
    } else {
        "webm"
    };
    let ts = vahren_vault::store::unix_timestamp_secs();
    let filename = format!("voice-memo-{ts}.{ext}");
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Verify vault is unlocked and save attachment BEFORE spawning offline whisper-cli
        let attachment = {
            let guard = vault
                .lock()
                .map_err(|_| "Vault lock poisoned".to_string())?;
            guard.add_attachment_bytes(
                &chamber,
                &record_id,
                filename,
                mime_type,
                audio_bytes.clone(),
            )?
        };
        let transcript = try_offline_whisper_transcribe(&audio_bytes, ext);
        Ok(VoiceMemoSaved {
            attachment,
            transcript,
        })
    })
    .await
    .map_err(|e| format!("Voice memo task failed: {e}"))?
}

#[tauri::command]
async fn local_models_status(state: State<'_, AppState>) -> Result<LocalRuntimeStatus, String> {
    let vault = state.vault.clone();
    let managed = state.managed_llama.clone();
    tauri::async_runtime::spawn_blocking(move || {
        require_real_unlocked(&vault)?;
        let models_dir = default_models_dir();
        let _ = fs::create_dir_all(&models_dir);
        let (running_model_id, running_custom_model_name) = managed
            .lock()
            .ok()
            .map(|mut m| {
                if let Some(child) = m.child.as_mut()
                    && let Ok(Some(_)) = child.try_wait()
                {
                    m.child = None;
                    m.model_id = None;
                    m.custom_model_name = None;
                }
                (m.model_id.clone(), m.custom_model_name.clone())
            })
            .unwrap_or((None, None));
        let ram_gb = detect_system_ram_gb();
        let af = probe_macos_apple_foundation();
        Ok(LocalRuntimeStatus {
            models_dir: models_dir.display().to_string(),
            llama_server_path: find_helper_binary("llama-server").map(|p| p.display().to_string()),
            whisper_cli_path: find_helper_binary("whisper-cli").map(|p| p.display().to_string()),
            ffmpeg_path: find_helper_binary("ffmpeg").map(|p| p.display().to_string()),
            apple_foundation_available: af.available,
            apple_foundation_detail: af.detail,
            running_model_id,
            running_custom_model_name,
            system_ram_gb: ram_gb,
            recommended_model_id: recommended_chat_model_id(ram_gb).to_string(),
            recommended_ctx_size: recommended_ctx_size(ram_gb),
            models: list_models_in_dir(&models_dir),
        })
    })
    .await
    .map_err(|e| format!("Local models status task failed: {e}"))?
}

#[tauri::command]
fn cancel_model_download(state: State<'_, AppState>) {
    state.model_download_cancel.store(true, Ordering::Relaxed);
}

#[tauri::command]
async fn discard_partial_model_download(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<LocalRuntimeStatus, String> {
    require_real_unlocked(&state.vault)?;
    let spec = find_model_spec(&model_id)
        .ok_or_else(|| format!("Unknown model id: {model_id}"))?;
    let models_dir = default_models_dir();
    tauri::async_runtime::spawn_blocking(move || discard_partial_download(&models_dir, spec))
        .await
        .map_err(|e| format!("Discard download task failed: {e}"))??;
    local_models_status(state).await
}

#[tauri::command]
async fn download_on_device_model(
    app: AppHandle,
    state: State<'_, AppState>,
    model_id: String,
) -> Result<LocalRuntimeStatus, String> {
    require_real_unlocked(&state.vault)?;
    let spec = find_model_spec(&model_id)
        .ok_or_else(|| format!("Unknown model id: {model_id}"))?;
    let models_dir = default_models_dir();
    let cancel = state.model_download_cancel.clone();
    cancel.store(false, Ordering::Relaxed);
    let app_for_task = app.clone();

    tauri::async_runtime::spawn_blocking(move || {
        download_curated_model_parallel_resumable(&models_dir, spec, &cancel, |ev| {
            let _ = app_for_task.emit("model-download-progress", ev);
        })?;
        let _ = app_for_task.emit(
            "model-download-progress",
            DownloadProgressInfo {
                model_id: spec.id.to_string(),
                phase: "starting".into(),
                downloaded_bytes: spec.approx_bytes,
                total_bytes: spec.approx_bytes,
                pct: 100,
                bytes_per_sec: 0,
                eta_secs: Some(0),
            },
        );
        Ok::<(), String>(())
    })
    .await
    .map_err(|e| format!("Model download task failed: {e}"))??;

    local_models_status(state).await
}

#[tauri::command]
async fn scan_existing_local_ggufs_cmd(
    state: State<'_, AppState>,
) -> Result<Vec<ScannedGgufItem>, String> {
    require_real_unlocked(&state.vault)?;
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "Home directory unavailable.".to_string())?;
    let scanned_map = state.scanned_gguf_paths.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let candidates = scan_existing_local_ggufs(&home);
        let mut items = Vec::with_capacity(candidates.len());
        let mut map = scanned_map
            .lock()
            .map_err(|_| "Scanned GGUF map lock poisoned".to_string())?;
        map.clear();
        for cand in candidates {
            let token = vahren_vault::crypto::new_record_id();
            map.insert(token.clone(), PathBuf::from(&cand.path));
            items.push(ScannedGgufItem {
                token,
                display_name: cand.display_name,
                source_label: cand.source_label,
                size_bytes: cand.size_bytes,
            });
        }
        Ok(items)
    })
    .await
    .map_err(|e| format!("Local GGUF scan failed: {e}"))?
}

#[tauri::command]
async fn start_scanned_local_gguf(
    state: State<'_, AppState>,
    token: String,
) -> Result<LocalRuntimeStatus, String> {
    require_real_unlocked(&state.vault)?;
    let llama_bin = find_helper_binary("llama-server").ok_or_else(|| {
        "The built-in offline AI engine is missing from this copy of Vahren. Reinstall Vahren from the official download to restore it.".to_string()
    })?;
    let model_path = state
        .scanned_gguf_paths
        .lock()
        .map_err(|_| "Scanned GGUF map lock poisoned".to_string())?
        .get(&token)
        .cloned()
        .ok_or_else(|| "Scanned model reference expired. Click Scan Existing Models again.".to_string())?;
    let managed = state.managed_llama.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (display_name, _) = verify_custom_gguf_file(&model_path)?;
        spawn_managed_llama_blocking(
            &managed,
            &llama_bin,
            &model_path,
            Some("custom-gguf".to_string()),
            Some(display_name),
        )
    })
    .await
    .map_err(|e| format!("Failed launching scanned GGUF model: {e}"))??;

    local_models_status(state).await
}

#[tauri::command]
async fn delete_on_device_model(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<LocalRuntimeStatus, String> {
    require_real_unlocked(&state.vault)?;
    let spec = find_model_spec(&model_id)
        .ok_or_else(|| format!("Unknown model id: {model_id}"))?;
    let managed = state.managed_llama.clone();
    let models_dir = default_models_dir();
    tauri::async_runtime::spawn_blocking(move || {
        if let Ok(mut guard) = managed.lock()
            && guard.model_id.as_deref() == Some(model_id.as_str())
        {
            guard.stop();
        }
        delete_model_files(&models_dir, spec)
    })
    .await
    .map_err(|e| format!("Delete model task failed: {e}"))??;
    local_models_status(state).await
}

fn build_managed_llama_args(
    model_path: &std::path::Path,
    ctx_size: u32,
    alias: Option<&str>,
) -> Vec<std::ffi::OsString> {
    let mut args = vec![
        std::ffi::OsString::from("-m"),
        model_path.as_os_str().to_os_string(),
        std::ffi::OsString::from("--host"),
        std::ffi::OsString::from("127.0.0.1"),
        std::ffi::OsString::from("--port"),
        std::ffi::OsString::from(MANAGED_LLAMA_PORT.to_string()),
        std::ffi::OsString::from("--ctx-size"),
        std::ffi::OsString::from(ctx_size.to_string()),
        std::ffi::OsString::from("--gpu-layers"),
        std::ffi::OsString::from("99"),
        std::ffi::OsString::from("--no-ui"),
    ];
    if let Some(a) = alias.map(str::trim).filter(|s| !s.is_empty()) {
        args.push(std::ffi::OsString::from("--alias"));
        args.push(std::ffi::OsString::from(a));
    }
    args
}

fn llama_server_http_ready(addr: &std::net::SocketAddr) -> bool {
    let Ok(mut stream) = TcpStream::connect_timeout(addr, Duration::from_millis(200)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(300)));
    if std::io::Write::write_all(
        &mut stream,
        b"GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
    )
    .is_err()
    {
        return false;
    }
    let mut buf = [0u8; 256];
    let n = std::io::Read::read(&mut stream, &mut buf).unwrap_or(0);
    let head = String::from_utf8_lossy(&buf[..n]);
    head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200")
}

fn spawn_managed_llama_blocking(
    managed: &Arc<Mutex<ManagedLlamaState>>,
    llama_bin: &std::path::Path,
    model_path: &std::path::Path,
    model_id: Option<String>,
    custom_model_name: Option<String>,
) -> Result<(), String> {
    let ctx_size = recommended_ctx_size(detect_system_ram_gb());
    let clean_alias = custom_model_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            model_id
                .as_deref()
                .and_then(find_model_spec)
                .map(|spec| {
                    spec.display_name
                        .split(" (")
                        .next()
                        .unwrap_or(spec.display_name)
                        .trim()
                        .to_string()
                })
        })
        .or_else(|| {
            model_path
                .file_stem()
                .and_then(|s| s.to_str())
                .map(str::to_string)
        });
    let args = build_managed_llama_args(model_path, ctx_size, clean_alias.as_deref());
    let stderr_tail: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
    {
        let mut guard = managed
            .lock()
            .map_err(|_| "Managed AI lock poisoned".to_string())?;
        guard.stop();
        let mut child = Command::new(llama_bin)
            .args(&args)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed starting on-device AI engine: {e}"))?;
        if let Some(mut err_pipe) = child.stderr.take() {
            let tail_ref = Arc::clone(&stderr_tail);
            std::thread::spawn(move || {
                let mut buf = [0u8; 1024];
                while let Ok(n) = std::io::Read::read(&mut err_pipe, &mut buf) {
                    if n == 0 {
                        break;
                    }
                    let chunk = String::from_utf8_lossy(&buf[..n]);
                    if let Ok(mut s) = tail_ref.lock() {
                        s.push_str(&chunk);
                        if s.len() > 800 {
                            let trim_at = s.len() - 600;
                            let safe_at = s.ceil_char_boundary(trim_at);
                            s.drain(..safe_at);
                        }
                    }
                }
            });
        }
        let pid = child.id();
        let pid_path = managed_llama_pid_path();
        if let Some(parent) = pid_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&pid_path, pid.to_string());
        guard.child = Some(child);
        guard.model_id = model_id;
        guard.custom_model_name = custom_model_name;
    }

    // Wait cleanly up to 45 seconds for 127.0.0.1:18434 /health == 200 OK (model loaded into Metal VRAM)
    let deadline = Instant::now() + Duration::from_secs(45);
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], MANAGED_LLAMA_PORT));
    while Instant::now() < deadline {
        if let Ok(mut guard) = managed.lock()
            && let Some(child) = guard.child.as_mut()
            && let Ok(Some(_exit_status)) = child.try_wait()
        {
            guard.child = None;
            guard.model_id = None;
            guard.custom_model_name = None;
            std::thread::sleep(Duration::from_millis(40));
            let detail = stderr_tail
                .lock()
                .ok()
                .map(|s| s.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string())
                .unwrap_or_default();
            if detail.is_empty() {
                return Err(
                    "Could not start this AI model. It may be too large for your Mac's memory or incompatible with Vahren."
                        .into(),
                );
            }
            return Err(format!(
                "Could not start this AI model ({detail}). Try a smaller model or check available memory."
            ));
        }
        if llama_server_http_ready(&addr) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err("On-device AI engine did not become ready in time.".into())
}

#[tauri::command]
async fn start_managed_local_ai(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<LocalRuntimeStatus, String> {
    require_real_unlocked(&state.vault)?;
    let spec = find_model_spec(&model_id)
        .ok_or_else(|| format!("Unknown model id: {model_id}"))?;
    if spec.kind != ModelKind::ChatLlm {
        return Err("Selected model is for voice transcription, not chat reflections.".into());
    }
    let llama_bin = find_helper_binary("llama-server").ok_or_else(|| {
        "The built-in offline AI engine is missing from this copy of Vahren. Reinstall Vahren from the official download to restore it.".to_string()
    })?;
    let models_dir = default_models_dir();
    let managed = state.managed_llama.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let model_path = verify_installed_model_integrity(&models_dir, spec)?;
        spawn_managed_llama_blocking(
            &managed,
            &llama_bin,
            &model_path,
            Some(spec.id.to_string()),
            None,
        )
    })
    .await
    .map_err(|e| format!("Failed launching on-device AI: {e}"))??;

    local_models_status(state).await
}

#[tauri::command]
async fn load_custom_gguf_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<LocalRuntimeStatus>, String> {
    require_real_unlocked(&state.vault)?;
    let llama_bin = find_helper_binary("llama-server").ok_or_else(|| {
        "The built-in offline AI engine is missing from this copy of Vahren. Reinstall Vahren from the official download to restore it.".to_string()
    })?;
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Choose Any Local GGUF Model (.gguf)")
            .add_filter("GGUF Model", &["gguf"])
            .pick_file()
    })
    .await?;
    let Some(model_path) = picked else {
        return Ok(None);
    };
    let managed = state.managed_llama.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (display_name, _) = verify_custom_gguf_file(&model_path)?;
        spawn_managed_llama_blocking(
            &managed,
            &llama_bin,
            &model_path,
            Some("custom-gguf".to_string()),
            Some(display_name),
        )
    })
    .await
    .map_err(|e| format!("Failed launching custom GGUF model: {e}"))??;

    Ok(Some(local_models_status(state).await?))
}

#[tauri::command]
async fn stop_managed_local_ai(state: State<'_, AppState>) -> Result<LocalRuntimeStatus, String> {
    require_real_unlocked(&state.vault)?;
    let managed = state.managed_llama.clone();
    let active_transfer = state.active_transfer.clone();
    let optical_decoder = state.optical_decoder.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Ok(mut guard) = managed.lock() {
            guard.stop();
        }
        if let Ok(mut tx) = active_transfer.lock()
            && let Some(handle) = tx.take()
        {
            handle.stop();
        }
        if let Ok(mut dec) = optical_decoder.lock() {
            dec.reset();
        }
    })
    .await
    .map_err(|e| format!("Stop local AI task failed: {e}"))?;
    local_models_status(state).await
}

#[tauri::command]
async fn list_attachments(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
) -> Result<Vec<AttachmentMeta>, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.list_attachments(&chamber, &record_id)
    })
    .await
    .map_err(|e| format!("List attachments task failed: {e}"))?
}

#[tauri::command]
async fn read_attachment_bytes(
    state: State<'_, AppState>,
    chamber: String,
    attachment_id: String,
) -> Result<(AttachmentMeta, Vec<u8>), String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.read_attachment_bytes(&chamber, &attachment_id)
    })
    .await
    .map_err(|e| format!("Read attachment task failed: {e}"))?
}

#[tauri::command]
async fn save_attachment_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
    chamber: String,
    attachment_id: String,
    default_filename: String,
) -> Result<Option<String>, String> {
    let picked = run_on_main_dialog(app, move || {
        rfd::FileDialog::new()
            .set_title("Save Decrypted Attachment")
            .set_file_name(&default_filename)
            .save_file()
    })
    .await?;

    let Some(dest) = picked else {
        return Ok(None);
    };

    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.export_attachment(&chamber, &attachment_id, &dest)?;
    Ok(Some(dest.display().to_string()))
}

#[tauri::command]
async fn delete_attachment(
    state: State<'_, AppState>,
    chamber: String,
    attachment_id: String,
) -> Result<bool, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.delete_attachment(&chamber, &attachment_id)
    })
    .await
    .map_err(|e| format!("Delete attachment task failed: {e}"))?
}

#[tauri::command]
async fn inspect_disk_proof(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
) -> Result<RawDiskProof, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.inspect_disk_proof(&chamber, &record_id)
    })
    .await
    .map_err(|e| format!("Inspect disk proof task failed: {e}"))?
}

#[tauri::command]
async fn probe_local_ai(state: State<'_, AppState>) -> Result<LocalAiStatus, String> {
    require_real_unlocked(&state.vault)?;
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        Ok(guard.probe_local_ai())
    })
    .await
    .map_err(|e| format!("Local AI probe failed: {e}"))?
}

#[tauri::command]
fn cancel_local_ai(state: State<'_, AppState>) {
    state.ai_cancel.store(true, Ordering::Relaxed);
}

#[tauri::command]
async fn list_chat_threads(
    state: State<'_, AppState>,
) -> Result<(Vec<ChatThreadSummary>, Vec<ChatThreadSummary>), String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.list_chat_threads()
    })
    .await
    .map_err(|e| format!("List chat threads task failed: {e}"))?
}

#[tauri::command]
async fn open_chat_thread(
    state: State<'_, AppState>,
    thread_id: String,
) -> Result<ChatThreadView, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.open_chat_thread(&thread_id)
    })
    .await
    .map_err(|e| format!("Open chat thread task failed: {e}"))?
}

#[tauri::command]
async fn create_chat_thread(
    state: State<'_, AppState>,
    title: Option<String>,
    model_hint: Option<String>,
    use_vault_memory: Option<bool>,
    allow_local_fallback: Option<bool>,
) -> Result<ChatThreadView, String> {
    let vault = state.vault.clone();
    let use_mem = use_vault_memory.unwrap_or(false);
    let fallback = allow_local_fallback.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.create_chat_thread_with_fallback(title, model_hint, use_mem, fallback)
    })
    .await
    .map_err(|e| format!("Create chat thread task failed: {e}"))?
}

#[tauri::command]
async fn update_chat_thread_settings(
    state: State<'_, AppState>,
    thread_id: String,
    title: Option<String>,
    use_vault_memory: Option<bool>,
    pinned_record_ids: Option<Vec<String>>,
    model_hint: Option<String>,
) -> Result<ChatThreadView, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.update_chat_thread_settings(
            &thread_id,
            title,
            use_vault_memory,
            pinned_record_ids,
            model_hint,
        )
    })
    .await
    .map_err(|e| format!("Update chat settings task failed: {e}"))?
}

#[tauri::command]
async fn delete_chat_thread(
    state: State<'_, AppState>,
    thread_id: String,
    permanent: Option<bool>,
) -> Result<(), String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.delete_chat_thread(&thread_id, permanent.unwrap_or(false))
    })
    .await
    .map_err(|e| format!("Delete chat thread task failed: {e}"))?
}

#[tauri::command]
async fn promote_chat_message_to_note(
    state: State<'_, AppState>,
    thread_id: String,
    message_id: String,
) -> Result<JournalRecord, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.promote_chat_message_to_note(&thread_id, &message_id)
    })
    .await
    .map_err(|e| format!("Promote chat message task failed: {e}"))?
}

#[tauri::command]
async fn list_attachable_vault_notes(
    state: State<'_, AppState>,
) -> Result<Vec<AttachableVaultNote>, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        let rows = guard.list_attachable_vault_notes()?;
        Ok(rows
            .into_iter()
            .map(|(id, title, attachment_count, updated_at)| AttachableVaultNote {
                id,
                title,
                attachment_count,
                updated_at,
            })
            .collect())
    })
    .await
    .map_err(|e| format!("List attachable notes task failed: {e}"))?
}

#[tauri::command]
async fn probe_home_box_ai_cmd(
    state: State<'_, AppState>,
    relay_url: String,
) -> Result<LocalAiStatus, String> {
    require_real_unlocked(&state.vault)?;
    tauri::async_runtime::spawn_blocking(move || probe_home_box_ai(&relay_url))
        .await
        .map_err(|e| format!("Home Box AI probe failed: {e}"))?
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
async fn send_chat_message_streaming(
    app: AppHandle,
    state: State<'_, AppState>,
    thread_id: String,
    prompt: String,
    use_vault_memory: Option<bool>,
    pinned_record_ids: Option<Vec<String>>,
    inference_tier: Option<String>,
    home_box_url: Option<String>,
    preferred_model: Option<String>,
    allow_local_fallback: Option<bool>,
) -> Result<ChatTurnResult, String> {
    require_real_unlocked(&state.vault)?;
    let vault = state.vault.clone();
    let cancel = state.ai_cancel.clone();
    cancel.store(false, Ordering::Relaxed);
    let tier = match inference_tier.as_deref() {
        Some("home_box_lan") => ChatInferenceTier::HomeBoxLan,
        Some("apple_foundation") => ChatInferenceTier::AppleFoundation,
        _ => ChatInferenceTier::OnDeviceSilicon,
    };
    let use_mem = use_vault_memory.unwrap_or(false);
    let pins = pinned_record_ids.unwrap_or_default();
    let fallback = allow_local_fallback.unwrap_or(false);

    tauri::async_runtime::spawn_blocking(move || {
        // 1. Persist user message + build volatile-RAM RAG context, then release the vault lock
        //    so UI operations and auto-lock are never blocked while the LLM streams tokens.
        let (system_prompt, turns, citations, mut ai_cfg, saved_relay_url) = {
            let guard = vault
                .lock()
                .map_err(|_| "Vault lock poisoned".to_string())?;
            let (_, sys, turns, cites) =
                guard.prepare_chat_turn_with_fallback(&thread_id, &prompt, use_mem, &pins, fallback)?;
            let cfg = guard.local_ai_config();
            let relay_url = guard
                .load_real_config()
                .ok()
                .and_then(|c| c.sync_relay_url);
            (sys, turns, cites, cfg, relay_url)
        };

        if let Some(ref m) = preferred_model
            && !m.trim().is_empty()
        {
            ai_cfg.preferred_model = Some(m.trim().to_string());
        }

        // 2. Stream tokens strictly from selected local hardware tier
        let completion = match tier {
            ChatInferenceTier::AppleFoundation => stream_macos_apple_foundation_chat(
                &system_prompt,
                &turns,
                &cancel,
                |tok| {
                    let _ = app.emit("chat-token", tok);
                },
            )?,
            ChatInferenceTier::HomeBoxLan => {
                let target_url = home_box_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .or(saved_relay_url.as_deref())
                    .ok_or_else(|| {
                        "Connect your Private Home Server in Settings -> Advanced & High-Security before using it for chat."
                            .to_string()
                    })?;
                stream_home_box_chat_messages(
                    target_url,
                    &system_prompt,
                    &turns,
                    preferred_model.as_deref(),
                    &cancel,
                    |tok| {
                        let _ = app.emit("chat-token", tok);
                    },
                )?
            }
            _ => stream_local_chat_messages(&system_prompt, &turns, &ai_cfg, &cancel, |tok| {
                let _ = app.emit("chat-token", tok);
            })?,
        };

        // 3. Persist completed assistant reply into the encrypted VHRNCHAT1 thread
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.commit_assistant_reply(
            &thread_id,
            completion.response,
            completion.model,
            tier,
            citations,
            completion.cancelled,
            completion.engine,
        )
    })
    .await
    .map_err(|e| format!("Private chat stream failed: {e}"))?
}

#[derive(Debug, Clone, Deserialize)]
struct EphemeralHistoryTurnArg {
    role: String,
    content: String,
}

/// Strictly volatile RAM-only Ephemeral (Ghost) Chat: streams from local Apple AI, Metal
/// `llama-server`, or Private Home Server while guaranteeing ZERO SQLite writes and ZERO sync frames.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
async fn send_ephemeral_chat_streaming(
    app: AppHandle,
    state: State<'_, AppState>,
    history: Vec<EphemeralHistoryTurnArg>,
    prompt: String,
    use_vault_memory: Option<bool>,
    pinned_record_ids: Option<Vec<String>>,
    inference_tier: Option<String>,
    home_box_url: Option<String>,
    preferred_model: Option<String>,
) -> Result<EphemeralChatTurnResult, String> {
    require_real_unlocked(&state.vault)?;
    let vault = state.vault.clone();
    let cancel = state.ai_cancel.clone();
    cancel.store(false, Ordering::Relaxed);
    let tier = match inference_tier.as_deref() {
        Some("home_box_lan") => ChatInferenceTier::HomeBoxLan,
        Some("apple_foundation") => ChatInferenceTier::AppleFoundation,
        _ => ChatInferenceTier::OnDeviceSilicon,
    };
    let use_mem = use_vault_memory.unwrap_or(false);
    let pins = pinned_record_ids.unwrap_or_default();
    let turns_in: Vec<ChatTurn> = history
        .into_iter()
        .map(|h| ChatTurn {
            role: h.role,
            content: h.content,
        })
        .collect();

    tauri::async_runtime::spawn_blocking(move || {
        let (system_prompt, turns, citations, mut ai_cfg, saved_relay_url) = {
            let guard = vault
                .lock()
                .map_err(|_| "Vault lock poisoned".to_string())?;
            let (sys, turns, cites) =
                guard.prepare_ephemeral_chat_turn(&turns_in, &prompt, use_mem, &pins)?;
            let cfg = guard.local_ai_config();
            let relay_url = guard
                .load_real_config()
                .ok()
                .and_then(|c| c.sync_relay_url);
            (sys, turns, cites, cfg, relay_url)
        };

        if let Some(ref m) = preferred_model
            && !m.trim().is_empty()
        {
            ai_cfg.preferred_model = Some(m.trim().to_string());
        }

        let completion = match tier {
            ChatInferenceTier::AppleFoundation => stream_macos_apple_foundation_chat(
                &system_prompt,
                &turns,
                &cancel,
                |tok| {
                    let _ = app.emit("chat-token", tok);
                },
            )?,
            ChatInferenceTier::HomeBoxLan => {
                let target_url = home_box_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .or(saved_relay_url.as_deref())
                    .ok_or_else(|| {
                        "Connect your Private Home Server in Settings -> Advanced & Extra Security before using it for chat."
                            .to_string()
                    })?;
                stream_home_box_chat_messages(
                    target_url,
                    &system_prompt,
                    &turns,
                    preferred_model.as_deref(),
                    &cancel,
                    |tok| {
                        let _ = app.emit("chat-token", tok);
                    },
                )?
            }
            _ => stream_local_chat_messages(&system_prompt, &turns, &ai_cfg, &cancel, |tok| {
                let _ = app.emit("chat-token", tok);
            })?,
        };

        // Never write ephemeral replies to vault.db or sync frames.
        Ok(EphemeralChatTurnResult {
            reply: completion.response,
            model: completion.model,
            citations,
            cancelled: completion.cancelled,
            engine: completion.engine,
        })
    })
    .await
    .map_err(|e| format!("Ephemeral chat stream failed: {e}"))?
}

#[tauri::command]
async fn set_local_backup_dir_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<(VaultStatus, LocalAutoBackupReport)>, String> {
    require_real_unlocked(&state.vault)?;
    let chosen = run_on_main_dialog(app, move || {
        rfd::FileDialog::new()
            .set_title("Choose Local Folder or External Drive for Automatic Encrypted Backups")
            .pick_folder()
    })
    .await?;
    let Some(folder) = chosen else {
        return Ok(None);
    };
    let mut guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let res = guard.set_local_backup_dir(&folder)?;
    Ok(Some(res))
}

#[tauri::command]
async fn run_local_backup_now(
    state: State<'_, AppState>,
) -> Result<(VaultStatus, LocalAutoBackupReport), String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        let st = guard.status_cached()?;
        if !st.unlocked || st.mode != Some(VaultMode::Real) {
            return Err("Unlock your primary vault to run local auto-backup.".into());
        }
        let report = guard.run_local_auto_backup()?;
        let status = guard.status_cached()?;
        Ok((status, report))
    })
    .await
    .map_err(|e| format!("Local backup task failed: {e}"))?
}

#[tauri::command]
async fn clear_local_backup_dir(state: State<'_, AppState>) -> Result<VaultStatus, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.clear_local_backup_dir()
    })
    .await
    .map_err(|e| format!("Clear local backup task failed: {e}"))?
}

#[tauri::command]
fn reveal_local_backup_dir(state: State<'_, AppState>) -> Result<(), String> {
    require_real_unlocked(&state.vault)?;
    let folder = {
        let guard = state
            .vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard
            .status_cached()?
            .local_backup_dir
            .ok_or_else(|| "Local folder auto-backup is not configured.".to_string())?
    };
    let path = PathBuf::from(&folder);
    if !path.exists() {
        return Err("Backup folder is not connected right now.".into());
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("/usr/bin/open")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Could not open Finder: {e}"))?;
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Could not open folder: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
async fn reflect_on_entry(
    app: AppHandle,
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
    lens: Option<ReflectionLens>,
) -> Result<ReflectResult, String> {
    let vault = state.vault.clone();
    let cancel = state.ai_cancel.clone();
    cancel.store(false, Ordering::Relaxed);
    let chosen_lens = lens.unwrap_or(ReflectionLens::QuietMirror);

    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.reflect_on_entry_streaming(&chamber, &record_id, chosen_lens, &cancel, |tok| {
            let _ = app.emit("ai-token", tok);
        })
    })
    .await
    .map_err(|e| format!("Local AI reflection failed: {e}"))?
}

#[tauri::command]
async fn generate_weekly_thread(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<WeeklyThreadSummary, String> {
    let vault = state.vault.clone();
    let cancel = state.ai_cancel.clone();
    cancel.store(false, Ordering::Relaxed);

    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.generate_weekly_thread_streaming(&cancel, |tok| {
            let _ = app.emit("ai-weekly-token", tok);
        })
    })
    .await
    .map_err(|e| format!("Weekly Thread generation failed: {e}"))?
}

#[tauri::command]
async fn export_heirloom_shards_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
    guardian_names: Option<[String; 5]>,
) -> Result<Option<Vec<ExportedShardSummary>>, String> {
    require_real_unlocked(&state.vault)?;
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Choose Folder to Save 5 Recovery Envelopes")
            .pick_folder()
    })
    .await?;

    let Some(dir) = picked else {
        return Ok(None);
    };

    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let shards = guard.generate_heirloom_shards_named(dir, guardian_names)?;
    Ok(Some(shards))
}

#[tauri::command]
async fn pick_single_shard_file(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<VerifiedEnvelopeSlot>, String> {
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Choose One Envelope File (.vahren-shard)")
            .add_filter("Vahren Recovery Shard", &["vahren-shard"])
            .pick_file()
    })
    .await?;

    let Some(path) = picked else {
        return Ok(None);
    };
    let report: ShardVerificationReport = verify_shard_file(&path)?;
    // Store picked path server-side under an opaque token so JS can never supply arbitrary paths
    let token = vahren_vault::crypto::new_record_id();
    state
        .picked_shard_paths
        .lock()
        .map_err(|_| "Shard picker state poisoned".to_string())?
        .insert(token.clone(), path);
    Ok(Some(VerifiedEnvelopeSlot {
        kind: "file".into(),
        index: report.index,
        label: report.label,
        value: token,
        checksum_short: report.checksum_blake3[..12.min(report.checksum_blake3.len())].to_string(),
    }))
}

#[tauri::command]
async fn validate_paper_envelope_code(code: String) -> Result<VerifiedEnvelopeSlot, String> {
    let (index, label, checksum_short) = verify_paper_envelope_code(&code)?;
    Ok(VerifiedEnvelopeSlot {
        kind: "paper_code".into(),
        index,
        label,
        value: code.trim().to_string(),
        checksum_short,
    })
}

#[tauri::command]
async fn verify_heir_recovery_inputs(
    state: State<'_, AppState>,
    inputs: Vec<EnvelopeInputArg>,
) -> Result<HeirRecoveryReport, String> {
    let parsed: Vec<ShardInput> = inputs
        .into_iter()
        .map(|arg| arg.into_shard_input(&state.picked_shard_paths))
        .collect::<Result<_, _>>()?;
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.verify_heir_recovery_inputs(&parsed)
}

#[tauri::command]
async fn export_heir_recovery_pack_inputs_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
    inputs: Vec<EnvelopeInputArg>,
) -> Result<Option<HeirPackExportSummary>, String> {
    let parsed: Vec<ShardInput> = inputs
        .into_iter()
        .map(|arg| arg.into_shard_input(&state.picked_shard_paths))
        .collect::<Result<_, _>>()?;
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Choose Folder to Save Recovered Binder")
            .pick_folder()
    })
    .await?;

    let Some(dest_dir) = picked else {
        return Ok(None);
    };

    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let summary = guard.export_heir_recovery_pack_inputs(&parsed, dest_dir)?;
    Ok(Some(summary))
}

#[tauri::command]
async fn export_sanctuary_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
    format: String,
) -> Result<Option<SovereignExportSummary>, String> {
    let is_json = format.eq_ignore_ascii_case("json");
    let picked = run_on_main_dialog(app, move || {
        let default_name = if is_json {
            "vahren-export.json"
        } else {
            "vahren-export.md"
        };
        let ext = if is_json { "json" } else { "md" };
        rfd::FileDialog::new()
            .set_title("Export Notes")
            .set_file_name(default_name)
            .add_filter(if is_json { "JSON" } else { "Markdown" }, &[ext])
            .save_file()
    })
    .await?;

    let Some(dest) = picked else {
        return Ok(None);
    };

    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let summary = if is_json {
        guard.export_json_to_file(dest)?
    } else {
        guard.export_markdown_to_file(dest)?
    };
    Ok(Some(summary))
}

#[tauri::command]
async fn import_vahren_json_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ImportSummary>, String> {
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Import Vahren JSON Export")
            .add_filter("Vahren JSON", &["json"])
            .pick_file()
    })
    .await?;

    let Some(path) = picked else {
        return Ok(None);
    };
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    Ok(Some(guard.import_vahren_json(path)?))
}

#[tauri::command]
async fn import_markdown_folder_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
    chamber: String,
) -> Result<Option<ImportSummary>, String> {
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Import Markdown / Obsidian Folder")
            .pick_folder()
    })
    .await?;

    let Some(folder) = picked else {
        return Ok(None);
    };
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    Ok(Some(guard.import_markdown_folder(&chamber, folder)?))
}

#[tauri::command]
async fn import_chatgpt_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ImportSummary>, String> {
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Import ChatGPT conversations.json (100% Offline)")
            .add_filter("ChatGPT JSON", &["json"])
            .pick_file()
    })
    .await?;

    let Some(path) = picked else {
        return Ok(None);
    };
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    Ok(Some(guard.import_chatgpt_export(path)?))
}

#[tauri::command]
async fn import_claude_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ImportSummary>, String> {
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Import Anthropic Claude conversations.json (100% Offline)")
            .add_filter("Claude JSON", &["json"])
            .pick_file()
    })
    .await?;

    let Some(path) = picked else {
        return Ok(None);
    };
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    Ok(Some(guard.import_claude_export(path)?))
}

#[tauri::command]
async fn create_estate_template(
    state: State<'_, AppState>,
    template_id: String,
) -> Result<JournalRecord, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.create_estate_template(&template_id)
    })
    .await
    .map_err(|e| format!("Create template task failed: {e}"))?
}

#[tauri::command]
async fn switch_vault_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
    create_new: bool,
) -> Result<Option<VaultStatus>, String> {
    let picked = run_on_main_dialog(app.clone(), move || {
        let dialog = rfd::FileDialog::new()
            .set_title(if create_new {
                "Create New Vahren Vault"
            } else {
                "Open Existing Vahren Vault"
            })
            .add_filter("Vahren Vault", &["db"]);
        if create_new {
            dialog.set_file_name("vault.db").save_file()
        } else {
            dialog.pick_file()
        }
    })
    .await?;

    let Some(path) = picked else {
        return Ok(None);
    };

    let new_vault = SanctuaryVault::open(path)?;
    let status = new_vault.status()?;
    state.touchid_epoch.fetch_add(1, Ordering::SeqCst);
    state.ai_cancel.store(true, Ordering::Relaxed);
    if let Ok(mut managed) = state.managed_llama.lock() {
        managed.stop();
    }
    if let Ok(mut tx) = state.active_transfer.lock()
        && let Some(handle) = tx.take()
    {
        handle.stop();
    }
    if let Ok(mut dec) = state.optical_decoder.lock() {
        dec.reset();
    }
    if let Ok(mut map) = state.picked_shard_paths.lock() {
        map.clear();
    }
    let mut guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let _ = guard.lock();
    *guard = new_vault;
    sync_window_title(&app, &status);
    Ok(Some(status))
}

#[tauri::command]
async fn get_memory_overview(state: State<'_, AppState>) -> Result<MemoryOverview, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.memory_overview()
    })
    .await
    .map_err(|e| format!("Memory overview task failed: {e}"))?
}

#[tauri::command]
async fn get_related_memories(
    state: State<'_, AppState>,
    target_record_id: Option<String>,
    query_text: String,
    query_tags: Option<Vec<String>>,
) -> Result<Vec<MemoryMatch>, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.related_memories(
            target_record_id.as_deref(),
            &query_text,
            &query_tags.unwrap_or_default(),
            4,
        )
    })
    .await
    .map_err(|e| format!("Related memories task failed: {e}"))?
}

#[tauri::command]
async fn export_counsel_handoff_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
    chamber: String,
    record_ids: Vec<String>,
    recipient_role: String,
    sender_note: String,
    handoff_passphrase: String,
) -> Result<Option<CounselExportSummary>, String> {
    require_real_unlocked(&state.vault)?;
    let handoff_passphrase = Zeroizing::new(handoff_passphrase);
    let role = match recipient_role.as_str() {
        "clinician" => CounselRecipientRole::Clinician,
        "advisor" => CounselRecipientRole::Advisor,
        _ => CounselRecipientRole::Attorney,
    };
    let dest = run_on_main_dialog(app, move || {
        rfd::FileDialog::new()
            .set_title("Save Encrypted Counsel / Clinician Handoff Packet")
            .set_file_name("Vahren-Confidential-Handoff.vahren-counsel")
            .add_filter("Vahren Counsel Packet", &["vahren-counsel"])
            .save_file()
    })
    .await?;
    let Some(path) = dest else {
        return Ok(None);
    };
    let vault = state.vault.clone();
    let summary = tauri::async_runtime::spawn_blocking(move || {
        let guard = vault.lock().map_err(|_| "Vault lock poisoned".to_string())?;
        guard.export_counsel_handoff(
            &chamber,
            &record_ids,
            role,
            &sender_note,
            &handoff_passphrase,
            &path,
        )
    })
    .await
    .map_err(|e| format!("Counsel export task failed: {e}"))??;
    Ok(Some(summary))
}

#[tauri::command]
async fn get_or_create_counsel_pq_identity(
    state: State<'_, AppState>,
) -> Result<CounselPqIdentityCard, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.get_or_create_counsel_pq_identity()
    })
    .await
    .map_err(|e| format!("Counsel PQ identity task failed: {e}"))?
}

#[tauri::command]
async fn export_counsel_handoff_pq_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
    chamber: String,
    record_ids: Vec<String>,
    recipient_role: String,
    sender_note: String,
    recipient_public_key_card: String,
) -> Result<Option<CounselExportSummary>, String> {
    require_real_unlocked(&state.vault)?;
    let role = match recipient_role.as_str() {
        "clinician" => CounselRecipientRole::Clinician,
        "advisor" => CounselRecipientRole::Advisor,
        _ => CounselRecipientRole::Attorney,
    };
    let dest = run_on_main_dialog(app, move || {
        rfd::FileDialog::new()
            .set_title("Save Post-Quantum Public-Key Counsel Handoff Packet (VHRNCNS2)")
            .set_file_name("Vahren-PQ-Confidential-Handoff.vahren-counsel")
            .add_filter("Vahren Counsel Packet", &["vahren-counsel"])
            .save_file()
    })
    .await?;
    let Some(path) = dest else {
        return Ok(None);
    };
    let vault = state.vault.clone();
    let summary = tauri::async_runtime::spawn_blocking(move || {
        let guard = vault.lock().map_err(|_| "Vault lock poisoned".to_string())?;
        guard.export_counsel_handoff_pq(
            &chamber,
            &record_ids,
            role,
            &sender_note,
            &recipient_public_key_card,
            &path,
        )
    })
    .await
    .map_err(|e| format!("PQ counsel export task failed: {e}"))??;
    Ok(Some(summary))
}

#[tauri::command]
async fn open_counsel_handoff_pq_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<CounselOpenReport>, String> {
    require_real_unlocked(&state.vault)?;
    let src = run_on_main_dialog(app.clone(), move || {
        rfd::FileDialog::new()
            .set_title("Select Received Post-Quantum Counsel Packet (.vahren-counsel)")
            .add_filter("Vahren Counsel Packet", &["vahren-counsel"])
            .pick_file()
    })
    .await?;
    let Some(packet_path) = src else {
        return Ok(None);
    };
    let dest_dir = run_on_main_dialog(app, move || {
        rfd::FileDialog::new()
            .set_title("Choose Destination Folder for Opened Counsel Handoff")
            .pick_folder()
    })
    .await?;
    let Some(out_dir) = dest_dir else {
        return Ok(None);
    };
    let vault = state.vault.clone();
    let report = tauri::async_runtime::spawn_blocking(move || {
        let guard = vault.lock().map_err(|_| "Vault lock poisoned".to_string())?;
        guard.open_counsel_handoff_pq_file(&packet_path, &out_dir)
    })
    .await
    .map_err(|e| format!("PQ counsel open task failed: {e}"))??;
    Ok(Some(report))
}

#[tauri::command]
async fn get_sync_config(state: State<'_, AppState>) -> Result<SyncConfigSnapshot, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        let cfg = guard.load_real_config()?;
        let backup_id = guard
            .with_unlocked_keys(|k| Ok(derive_estate_backup_id_hex(&k.secondary_root)))
            .ok();
        Ok(SyncConfigSnapshot {
            relay_url: cfg.sync_relay_url,
            device_id: cfg.sync_device_id,
            inner_seq: cfg.sync_inner_seq,
            family_seq: cfg.sync_family_seq,
            last_backup_utc: cfg.last_backup_utc,
            estate_backup_id_hex: backup_id,
        })
    })
    .await
    .map_err(|e| format!("Sync config task failed: {e}"))?
}

#[tauri::command]
async fn probe_sync_relay(
    state: State<'_, AppState>,
    relay_url: String,
) -> Result<RelayHealth, String> {
    require_real_unlocked(&state.vault)?;
    tauri::async_runtime::spawn_blocking(move || check_relay_health(&relay_url))
        .await
        .map_err(|e| format!("Relay probe failed: {e}"))?
}

#[tauri::command]
async fn run_live_sync(
    state: State<'_, AppState>,
    relay_url: String,
) -> Result<LiveSyncReport, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault.lock().map_err(|_| "Vault lock poisoned".to_string())?;
        sync_vault_with_relay(&mut guard, &relay_url)
    })
    .await
    .map_err(|e| format!("Sync task failed: {e}"))?
}

#[tauri::command]
async fn upload_encrypted_backup_to_relay(
    state: State<'_, AppState>,
    relay_url: String,
) -> Result<BackupUploadReceipt, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault.lock().map_err(|_| "Vault lock poisoned".to_string())?;
        backup_vault_to_relay(&mut guard, &relay_url)
    })
    .await
    .map_err(|e| format!("Backup upload task failed: {e}"))?
}

#[derive(Debug, Clone, Serialize)]
struct ICloudDriveDesktopProbe {
    #[serde(flatten)]
    probe: ICloudDriveProbe,
    keychain_entitled: bool,
    keychain_key_available: bool,
}

#[derive(Debug, Clone, Serialize)]
struct SplitBackupKeyResult {
    status: VaultStatus,
    report: FolderSyncReport,
    personal_half_code: String,
    key_id: String,
    vault_fingerprint: String,
}

fn require_backup_unlock_method_for_icloud(vault: &Arc<Mutex<SanctuaryVault>>) -> Result<(), String> {
    let guard = vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let st = guard.status()?;
    if !st.unlocked || st.mode != Some(VaultMode::Real) {
        return Err("Unlock your vault to configure iCloud Drive backup & sync.".into());
    }
    if !st.has_passphrase && !st.has_recovery_kit && st.cloud_backup_key_mode.is_none() {
        return Err(
            "Add a Backup Password, print your 24-word Backup Key, or create a 2-of-2 Split Backup Key before turning on folder sync so your backup can be unlocked on another Mac."
                .into(),
        );
    }
    Ok(())
}

#[tauri::command]
async fn icloud_drive_probe() -> Result<ICloudDriveDesktopProbe, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let probe = probe_icloud_drive(None);
        let kc = if probe.backup_key_mode == Some(CloudBackupKeyMode::IcloudKeychainE2ee)
            && let Some(ref kid) = probe.backup_key_id
        {
            vahren_macos_keychain::icloud_has_kek(kid)
        } else {
            let p = vahren_macos_keychain::icloud_has_kek("vahren-entitlement-probe");
            vahren_macos_keychain::ICloudKeychainStatus {
                entitled: p.entitled,
                key_present: false,
            }
        };
        ICloudDriveDesktopProbe {
            probe,
            keychain_entitled: kc.entitled,
            keychain_key_available: kc.key_present,
        }
    })
    .await
    .map_err(|e| format!("iCloud Drive probe failed: {e}"))
}

fn activate_keychain_backup_key_for_folder(
    guard: &mut SanctuaryVault,
    folder_spec: &str,
) -> Result<(VaultStatus, FolderSyncReport), String> {
    let resolved_dir = resolve_sync_folder_path(folder_spec)?;
    let old_key_id = guard
        .load_real_config()
        .ok()
        .and_then(|c| c.cloud_backup_key_id);
    let (env, kek) = seal_keychain_backup_key(guard)?;
    vahren_macos_keychain::icloud_store_kek(
        &env.key_id,
        &kek,
        "Save your Vahren Backup Key to Apple iCloud Keychain",
    )?;

    let mut cfg = guard.load_real_config()?;
    cfg.cloud_backup_key_mode = Some(CloudBackupKeyMode::IcloudKeychainE2ee);
    cfg.cloud_backup_key_id = Some(env.key_id.clone());
    cfg.cloud_backup_key_fingerprint = Some(env.vault_fingerprint.clone());
    guard.save_real_config(&cfg)?;

    let report = sync_vault_with_folder(guard, folder_spec, true)?;
    if let Err(err) =
        write_backup_key_and_trust_card(&resolved_dir, &env, &report.synced_at_utc)
    {
        let _ = vahren_macos_keychain::icloud_delete_kek(&env.key_id);
        return Err(err);
    }
    if let Some(old_id) = old_key_id
        && old_id != env.key_id
    {
        let _ = vahren_macos_keychain::icloud_delete_kek(&old_id);
    }
    let status = guard.status()?;
    Ok((status, report))
}

#[tauri::command]
async fn enable_icloud_sync_default(
    state: State<'_, AppState>,
) -> Result<(VaultStatus, FolderSyncReport), String> {
    require_real_unlocked(&state.vault)?;
    if state
        .icloud_sync_in_flight
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("An iCloud Drive sync is already running. Please wait a moment.".into());
    }
    let _reset = AtomicFlagResetGuard {
        flag: state.icloud_sync_in_flight.clone(),
    };
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault.lock().map_err(|_| "Vault lock poisoned".to_string())?;
        let st = guard.status()?;
        let kc_entitled = vahren_macos_keychain::icloud_has_kek("vahren-entitlement-probe").entitled;

        // Default seamless experience on entitled macOS bundles: create the iCloud Keychain E2EE
        // Backup Key + visible Vahren-Backup-Key.html Trust Card in 1 click (unblocks Touch-ID-only vaults!).
        if st.cloud_backup_key_mode.is_none() && kc_entitled {
            return activate_keychain_backup_key_for_folder(&mut guard, ICLOUD_DEFAULT_SENTINEL);
        }

        if !st.has_passphrase && !st.has_recovery_kit && st.cloud_backup_key_mode.is_none() {
            return Err(
                "Add a Backup Password, print your 24-word Backup Key, or use a 2-of-2 Split Backup Key before turning on iCloud Drive sync."
                    .into(),
            );
        }

        let report = sync_vault_with_folder(&mut guard, ICLOUD_DEFAULT_SENTINEL, true)?;
        let status = guard.status()?;
        Ok((status, report))
    })
    .await
    .map_err(|e| format!("iCloud Drive sync setup failed: {e}"))?
}

#[tauri::command]
async fn setup_icloud_backup_key_keychain(
    state: State<'_, AppState>,
) -> Result<(VaultStatus, FolderSyncReport), String> {
    require_real_unlocked(&state.vault)?;
    if state
        .icloud_sync_in_flight
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("An iCloud Drive sync is already running. Please wait a moment.".into());
    }
    let _reset = AtomicFlagResetGuard {
        flag: state.icloud_sync_in_flight.clone(),
    };
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault.lock().map_err(|_| "Vault lock poisoned".to_string())?;
        let folder_spec = guard
            .load_real_config()?
            .icloud_folder_path
            .unwrap_or_else(|| ICLOUD_DEFAULT_SENTINEL.to_string());
        activate_keychain_backup_key_for_folder(&mut guard, &folder_spec)
    })
    .await
    .map_err(|e| format!("iCloud Keychain Backup Key setup failed: {e}"))?
}

#[tauri::command]
async fn setup_icloud_backup_key_split(
    state: State<'_, AppState>,
) -> Result<SplitBackupKeyResult, String> {
    require_real_unlocked(&state.vault)?;
    if state
        .icloud_sync_in_flight
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("An iCloud Drive sync is already running. Please wait a moment.".into());
    }
    let _reset = AtomicFlagResetGuard {
        flag: state.icloud_sync_in_flight.clone(),
    };
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault.lock().map_err(|_| "Vault lock poisoned".to_string())?;
        let mut cfg = guard.load_real_config()?;
        let folder_spec = cfg
            .icloud_folder_path
            .clone()
            .unwrap_or_else(|| ICLOUD_DEFAULT_SENTINEL.to_string());
        let resolved_dir = resolve_sync_folder_path(&folder_spec)?;
        let old_key_id = cfg.cloud_backup_key_id.clone();

        let (env, personal_code) = seal_split_backup_key(&guard)?;
        cfg.cloud_backup_key_mode = Some(CloudBackupKeyMode::Split2Of2ZeroApple);
        cfg.cloud_backup_key_id = Some(env.key_id.clone());
        cfg.cloud_backup_key_fingerprint = Some(env.vault_fingerprint.clone());
        guard.save_real_config(&cfg)?;

        let report = sync_vault_with_folder(&mut guard, &folder_spec, true)?;
        write_backup_key_and_trust_card(&resolved_dir, &env, &report.synced_at_utc)?;

        // Purge any previous Apple iCloud Keychain wrapping key so Apple holds zero unlock keys
        if let Some(old_id) = old_key_id {
            let _ = vahren_macos_keychain::icloud_delete_kek(&old_id);
        }

        let status = guard.status()?;
        Ok(SplitBackupKeyResult {
            status,
            report,
            personal_half_code: personal_code.to_string(),
            key_id: env.key_id,
            vault_fingerprint: env.vault_fingerprint,
        })
    })
    .await
    .map_err(|e| format!("2-of-2 Split Backup Key setup failed: {e}"))?
}

#[tauri::command]
async fn revoke_icloud_backup_key(state: State<'_, AppState>) -> Result<VaultStatus, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        let st = guard.status_cached()?;
        if !st.unlocked || st.mode != Some(VaultMode::Real) {
            return Err("Unlock your primary vault first.".into());
        }
        if !st.has_passphrase && !st.has_recovery_kit {
            return Err(
                "Add a Backup Password or print your 24-word Backup Key before removing your iCloud Backup Key so you cannot lose access to your iCloud backup."
                    .into(),
            );
        }
        let mut cfg = guard.load_real_config()?;
        if let Some(old_id) = cfg.cloud_backup_key_id.take() {
            let _ = vahren_macos_keychain::icloud_delete_kek(&old_id);
        }
        if let Some(ref spec) = cfg.icloud_folder_path
            && let Ok(dir) = resolve_sync_folder_path(spec)
        {
            remove_backup_key_and_trust_card(&dir)?;
        }
        cfg.cloud_backup_key_mode = None;
        cfg.cloud_backup_key_fingerprint = None;
        guard.save_real_config(&cfg)?;
        guard.status_cached()
    })
    .await
    .map_err(|e| format!("Revoke cloud backup key task failed: {e}"))?
}

#[tauri::command]
fn reveal_icloud_backup_card(state: State<'_, AppState>) -> Result<(), String> {
    require_real_unlocked(&state.vault)?;
    let spec = {
        let guard = state
            .vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard
            .load_real_config()?
            .icloud_folder_path
            .ok_or_else(|| "iCloud Drive folder sync is not enabled.".to_string())?
    };
    let card_path = resolve_sync_folder_path(&spec)?.join(TRUST_CARD_FILENAME);
    if !card_path.is_file() {
        return Err("Backup Key Trust Card has not been created yet.".into());
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&card_path)
            .spawn()
            .map_err(|e| format!("Could not open Backup Key card: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err(format!("Backup Key card is located at {}", card_path.display()))
    }
}

#[tauri::command]
fn open_icloud_keychain_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preferences.AppleIDPrefPane")
            .spawn()
            .map_err(|e| format!("Could not open Apple Account / iCloud Settings: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("Apple iCloud Settings is available on macOS only.".into())
    }
}

fn unwrap_cloud_backup_key_roots(
    folder: &std::path::Path,
    personal_half_code: Option<&str>,
) -> Result<Zeroizing<[u8; 64]>, String> {
    let key_path = folder.join(BACKUP_KEY_FILENAME);
    if !key_path.is_file() {
        let stub = folder.join(format!(".{BACKUP_KEY_FILENAME}.icloud"));
        if stub.is_file() {
            #[cfg(target_os = "macos")]
            {
                let _ = Command::new("/usr/bin/brctl")
                    .arg("download")
                    .arg(&key_path)
                    .status();
            }
            if !key_path.is_file() {
                return Err(
                    "Your encrypted Backup Key file is downloading from iCloud Drive now. Wait a moment and try again."
                        .into(),
                );
            }
        }
    }
    let env = read_backup_key_envelope(folder)?
        .ok_or_else(|| "No Vahren-Backup-Key.vahren-key file found in this sync folder.".to_string())?;
    match env.mode {
        CloudBackupKeyMode::IcloudKeychainE2ee => {
            let kek = vahren_macos_keychain::icloud_read_kek(
                &env.key_id,
                "Unlock your Vahren iCloud Backup Key",
            )?;
            open_keychain_backup_key(&env, &kek)
        }
        CloudBackupKeyMode::Split2Of2ZeroApple => {
            let code = personal_half_code
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    "Enter your saved VHRN-K2-... Personal Half code to unlock this 2-of-2 Split Backup Key."
                        .to_string()
                })?;
            open_split_backup_key(&env, code)
        }
    }
}

async fn restore_and_unlock_from_icloud_inner(
    app: &AppHandle,
    state: &State<'_, AppState>,
    personal_half_code: Option<String>,
) -> Result<VaultStatus, String> {
    let dir = resolve_sync_folder_path(ICLOUD_DEFAULT_SENTINEL)?;
    let dir_for_unwrap = dir.clone();
    let code_z = personal_half_code.map(Zeroizing::new);

    // 1. Authenticate & unwrap roots FIRST so cancellation/typo never mutates local disk!
    let (roots, env_meta) = tauri::async_runtime::spawn_blocking(move || {
        let roots =
            unwrap_cloud_backup_key_roots(&dir_for_unwrap, code_z.as_deref().map(String::as_str))?;
        let env = read_backup_key_envelope(&dir_for_unwrap).ok().flatten();
        Ok::<_, String>((roots, env))
    })
    .await
    .map_err(|e| format!("Backup Key unwrap task failed: {e}"))??;

    // 2. Restore snapshot locally if this Mac does not have an initialized vault yet.
    //    If the vault was created on iPhone first (Vahren-Backup-Key + frames/ with zero SQLite
    //    snapshot yet), initialize a fresh local SQLite vault from the verified roots and pull
    //    all encrypted iPhone frames seamlessly!
    let needs_restore = {
        let guard = state
            .vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        !guard.status()?.initialized
    };
    let snap = dir.join(SNAPSHOT_FILENAME);
    let snap_stub = dir.join(format!(".{SNAPSHOT_FILENAME}.icloud"));
    let has_snapshot = snap.is_file() || snap_stub.is_file();
    let mut bootstrap_from_roots = false;
    if needs_restore {
        if has_snapshot {
            install_restored_snapshot_into_app(app, state, snap).await?;
        } else {
            bootstrap_from_roots = true;
        }
    }

    // 3. Unlock (or bootstrap) with verified roots & pull all encrypted sync frames
    let vault = state.vault.clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        let mut p = [0u8; 32];
        let mut s = [0u8; 32];
        p.copy_from_slice(&roots[..32]);
        s.copy_from_slice(&roots[32..]);
        let mut guard = vault.lock().map_err(|_| "Vault lock poisoned".to_string())?;
        if bootstrap_from_roots {
            guard.initialize_from_verified_roots(p, s)?;
        } else {
            guard.unlock_with_verified_roots(p, s)?;
        }
        if let Some(env) = env_meta
            && let Ok(mut cfg) = guard.load_real_config()
            && cfg.cloud_backup_key_mode.is_none()
        {
            cfg.cloud_backup_key_mode = Some(env.mode);
            cfg.cloud_backup_key_id = Some(env.key_id);
            cfg.cloud_backup_key_fingerprint = Some(env.vault_fingerprint);
            let _ = guard.save_real_config(&cfg);
        }
        let _ = sync_vault_with_folder(&mut guard, ICLOUD_DEFAULT_SENTINEL, bootstrap_from_roots);
        guard.status()
    })
    .await
    .map_err(|e| format!("Vault unlock task failed: {e}"))??;

    sync_window_title(app, &status);
    Ok(status)
}

#[tauri::command]
async fn restore_and_unlock_from_icloud_keychain(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<VaultStatus, String> {
    restore_and_unlock_from_icloud_inner(&app, &state, None).await
}

#[tauri::command]
async fn restore_and_unlock_from_icloud_split(
    app: AppHandle,
    state: State<'_, AppState>,
    personal_half_code: String,
) -> Result<VaultStatus, String> {
    restore_and_unlock_from_icloud_inner(&app, &state, Some(personal_half_code)).await
}

#[tauri::command]
async fn unlock_with_icloud_backup_key(
    app: AppHandle,
    state: State<'_, AppState>,
    personal_half_code: Option<String>,
) -> Result<VaultStatus, String> {
    restore_and_unlock_from_icloud_inner(&app, &state, personal_half_code).await
}

#[tauri::command]
async fn enable_icloud_sync_custom_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<(VaultStatus, FolderSyncReport)>, String> {
    require_backup_unlock_method_for_icloud(&state.vault)?;
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Choose Encrypted Backup & Multi-Mac Sync Folder")
            .pick_folder()
    })
    .await?;
    let Some(folder) = picked else {
        return Ok(None);
    };
    if state
        .icloud_sync_in_flight
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("A folder sync is already running. Please wait a moment.".into());
    }
    let _reset = AtomicFlagResetGuard {
        flag: state.icloud_sync_in_flight.clone(),
    };
    let vault = state.vault.clone();
    let folder_str = folder.to_string_lossy().to_string();
    let out = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault.lock().map_err(|_| "Vault lock poisoned".to_string())?;
        let report = sync_vault_with_folder(&mut guard, &folder_str, true)?;
        let status = guard.status()?;
        Ok::<_, String>((status, report))
    })
    .await
    .map_err(|e| format!("Folder sync setup failed: {e}"))??;
    Ok(Some(out))
}

#[tauri::command]
async fn disable_icloud_sync(state: State<'_, AppState>) -> Result<VaultStatus, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        let st = guard.status_cached()?;
        if !st.unlocked || st.mode != Some(VaultMode::Real) {
            return Err("Unlock your primary vault first.".into());
        }
        let mut cfg = guard.load_real_config()?;
        cfg.icloud_folder_path = None;
        guard.save_real_config(&cfg)?;
        guard.status_cached()
    })
    .await
    .map_err(|e| format!("Disable iCloud sync task failed: {e}"))?
}

#[tauri::command]
async fn sync_icloud_now(
    state: State<'_, AppState>,
    write_snapshot: Option<bool>,
) -> Result<Option<FolderSyncReport>, String> {
    let folder_spec = {
        let guard = state
            .vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        let st = guard.status_cached()?;
        if !st.unlocked || st.mode != Some(VaultMode::Real) {
            return Ok(None);
        }
        match st.icloud_folder_path {
            Some(p) if !p.trim().is_empty() => p,
            _ => return Ok(None),
        }
    };

    if state
        .icloud_sync_in_flight
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(None);
    }
    let _reset = AtomicFlagResetGuard {
        flag: state.icloud_sync_in_flight.clone(),
    };

    let vault = state.vault.clone();
    let snap = write_snapshot.unwrap_or(true);
    let report = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault.lock().map_err(|_| "Vault lock poisoned".to_string())?;
        // Re-check unlocked real mode inside blocking task in case vault locked while queued
        let st = guard.status_cached()?;
        if !st.unlocked || st.mode != Some(VaultMode::Real) {
            return Ok(None);
        }
        sync_vault_with_folder(&mut guard, &folder_spec, snap).map(Some)
    })
    .await
    .map_err(|e| format!("iCloud Drive sync task failed: {e}"))??;
    Ok(report)
}

#[tauri::command]
fn reveal_icloud_folder(state: State<'_, AppState>) -> Result<(), String> {
    require_real_unlocked(&state.vault)?;
    let spec = {
        let guard = state
            .vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard
            .load_real_config()?
            .icloud_folder_path
            .ok_or_else(|| "iCloud Drive folder sync is not enabled.".to_string())?
    };
    let resolved = resolve_sync_folder_path(&spec)?;
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&resolved)
            .spawn()
            .map_err(|e| format!("Could not open folder in Finder: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err(format!("Sync folder is located at {}", resolved.display()))
    }
}

async fn install_restored_snapshot_into_app(
    app: &AppHandle,
    state: &State<'_, AppState>,
    snapshot_path: PathBuf,
) -> Result<VaultStatus, String> {
    let local_db_path = {
        let guard = state
            .vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        if guard.status()?.initialized {
            return Err(
                "This Mac already has an initialized vault. Use More options -> Destroy This Vault or Switch Vault File first."
                    .into(),
            );
        }
        guard.db_path().to_path_buf()
    };

    let dest_for_task = local_db_path.clone();
    let reopened = tauri::async_runtime::spawn_blocking(move || {
        restore_snapshot_to_local(&snapshot_path, &dest_for_task)?;
        SanctuaryVault::open(&dest_for_task)
    })
    .await
    .map_err(|e| format!("Restore snapshot task failed: {e}"))??;

    let status = reopened.status()?;
    state.touchid_epoch.fetch_add(1, Ordering::SeqCst);
    let account = reopened.db_path_hash();
    let _ = vahren_macos_keychain::purge(&account);
    let _ = reopened.delete_touchid_wrap();
    state.window_prefs.clear_passphrase_hint(&account);
    let mut guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let _ = guard.lock();
    *guard = reopened;
    sync_window_title(app, &status);
    Ok(status)
}

#[tauri::command]
async fn restore_vault_from_icloud(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<VaultStatus, String> {
    let dir = resolve_sync_folder_path(ICLOUD_DEFAULT_SENTINEL)?;
    let snap = dir.join(SNAPSHOT_FILENAME);
    install_restored_snapshot_into_app(&app, &state, snap).await
}

#[tauri::command]
async fn restore_vault_from_folder_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<VaultStatus>, String> {
    let picked = run_on_main_dialog(app.clone(), || {
        rfd::FileDialog::new()
            .set_title("Choose Vahren Sync Folder (Containing vahren-vault-snapshot.db)")
            .pick_folder()
    })
    .await?;
    let Some(folder) = picked else {
        return Ok(None);
    };
    let snap = folder.join(SNAPSHOT_FILENAME);
    let st = install_restored_snapshot_into_app(&app, &state, snap).await?;
    Ok(Some(st))
}

fn main() {
    if std::env::var("VAHREN_DIAG_TOUCHID").as_deref() == Ok("1") {
        let kc = vahren_macos_keychain::status("vahren-diag-probe");
        println!(
            "supported={} enrolled={} user_presence={} entitled={} enabled={} detail={}",
            kc.supported, kc.enrolled, kc.user_presence, kc.entitled, kc.enabled, kc.detail
        );
        return;
    }
    if std::env::var("VAHREN_DIAG_ICLOUD_KC").as_deref() == Ok("1") {
        let ubiq = vahren_macos_keychain::icloud_ubiquity_documents_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "NONE".to_string());
        match vahren_macos_keychain::icloud_diag_roundtrip() {
            Ok(msg) => {
                println!("{msg} | ubiquity_docs={ubiq}");
                return;
            }
            Err(err) => {
                eprintln!("ERR: {err} | ubiquity_docs={ubiq}");
                std::process::exit(1);
            }
        }
    }
    let path = default_vault_path();
    let vault = SanctuaryVault::open(&path).expect("failed to open Vahren SQLite sanctuary");
    let window_prefs = WindowPrefsStore::load(default_window_prefs_path());
    let window_prefs_for_setup = Arc::clone(&window_prefs);
    let window_prefs_for_run = Arc::clone(&window_prefs);
    let managed_llama = Arc::new(Mutex::new(ManagedLlamaState {
        child: None,
        model_id: None,
        custom_model_name: None,
    }));
    let active_transfer: Arc<Mutex<Option<LocalTransferServerHandle>>> = Arc::new(Mutex::new(None));
    let managed_llama_for_exit = Arc::clone(&managed_llama);
    let active_transfer_for_exit = Arc::clone(&active_transfer);
    let state = AppState {
        vault: Arc::new(Mutex::new(vault)),
        ai_cancel: Arc::new(AtomicBool::new(false)),
        model_download_cancel: Arc::new(AtomicBool::new(false)),
        managed_llama,
        touchid_epoch: Arc::new(AtomicU64::new(0)),
        picked_shard_paths: Arc::new(Mutex::new(HashMap::new())),
        scanned_gguf_paths: Arc::new(Mutex::new(HashMap::new())),
        active_transfer,
        optical_decoder: Arc::new(Mutex::new(AnimatedUrDecoder::new())),
        icloud_sync_in_flight: Arc::new(AtomicBool::new(false)),
        window_prefs,
    };

    let app = tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            vahren_macos_updater::init();
            let initial_dark = window_prefs_for_setup.snapshot().dark_theme;
            apply_window_theme(app.handle(), initial_dark);
            if let Some(win) = app.get_webview_window("main") {
                restore_or_zoom_window(&win, &window_prefs_for_setup);
                let _ = win.show();
                let win_clone = win.clone();
                let prefs_clone = Arc::clone(&window_prefs_for_setup);
                win.on_window_event(move |event| match event {
                    WindowEvent::Resized(_) | WindowEvent::Moved(_) => {
                        if let Some(bounds) = capture_window_bounds(&win_clone) {
                            prefs_clone.update_window_bounds(bounds);
                        }
                    }
                    WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed => {
                        if let Some(bounds) = capture_window_bounds(&win_clone) {
                            prefs_clone.update_window_bounds(bounds);
                        }
                        prefs_clone.flush_now();
                    }
                    _ => {}
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            vault_status,
            set_window_theme,
            touchid_status,
            touchid_enable,
            touchid_enable_from_unlocked,
            touchid_unlock,
            touchid_disable,
            create_sanctuary,
            create_sanctuary_with_touchid,
            set_initial_passphrase,
            open_touchid_settings,
            updater_status,
            check_for_updates,
            set_auto_updates,
            unlock_sanctuary,
            lock_sanctuary,
            destroy_vault,
            change_passphrase,
            rotate_vault_roots,
            generate_recovery_kit_inline,
            generate_recovery_kit_dialog,
            recover_with_mnemonic,
            backup_encrypted_vault_dialog,
            configure_decoy,
            set_idle_lock_minutes,
            set_high_isolation_mode,
            set_preferred_ai_model,
            choose_and_pair_token_dir,
            pair_remote_presence,
            discover_presence_companions,
            start_device_transfer,
            stop_device_transfer,
            device_transfer_status,
            start_onboarding_phone_link,
            stop_onboarding_phone_link,
            onboarding_phone_link_status,
            reconnect_paired_phone,
            get_connection_diagnostics,
            clear_connection_diagnostics,
            upgrade_pending_pbee_records,
            clear_chat_leases,
            generate_airgap_qr_frames,
            generate_note_airgap_qr,
            reset_optical_scanner,
            scan_optical_luma_frame,
            scan_optical_text_frame,
            import_completed_optical_backup,
            detach_token_dir,
            list_chamber,
            open_record,
            search_all_chambers,
            sanctuary_pulse,
            save_entry,
            trash_entry,
            restore_entry,
            permanently_shred_entry,
            delete_reflection,
            attach_file_dialog,
            save_voice_memo,
            list_attachments,
            read_attachment_bytes,
            save_attachment_dialog,
            delete_attachment,
            inspect_disk_proof,
            probe_local_ai,
            local_models_status,
            download_on_device_model,
            cancel_model_download,
            discard_partial_model_download,
            scan_existing_local_ggufs_cmd,
            start_scanned_local_gguf,
            delete_on_device_model,
            start_managed_local_ai,
            load_custom_gguf_dialog,
            stop_managed_local_ai,
            cancel_local_ai,
            list_chat_threads,
            open_chat_thread,
            create_chat_thread,
            update_chat_thread_settings,
            delete_chat_thread,
            promote_chat_message_to_note,
            list_attachable_vault_notes,
            probe_home_box_ai_cmd,
            send_chat_message_streaming,
            send_ephemeral_chat_streaming,
            set_local_backup_dir_dialog,
            run_local_backup_now,
            clear_local_backup_dir,
            reveal_local_backup_dir,
            reflect_on_entry,
            generate_weekly_thread,
            export_heirloom_shards_dialog,
            pick_single_shard_file,
            validate_paper_envelope_code,
            verify_heir_recovery_inputs,
            export_heir_recovery_pack_inputs_dialog,
            export_sanctuary_dialog,
            import_vahren_json_dialog,
            import_markdown_folder_dialog,
            import_chatgpt_dialog,
            import_claude_dialog,
            create_estate_template,
            switch_vault_dialog,
            get_memory_overview,
            get_related_memories,
            export_counsel_handoff_dialog,
            get_or_create_counsel_pq_identity,
            export_counsel_handoff_pq_dialog,
            open_counsel_handoff_pq_dialog,
            get_sync_config,
            probe_sync_relay,
            run_live_sync,
            upload_encrypted_backup_to_relay,
            icloud_drive_probe,
            enable_icloud_sync_default,
            enable_icloud_sync_custom_dialog,
            setup_icloud_backup_key_keychain,
            setup_icloud_backup_key_split,
            revoke_icloud_backup_key,
            reveal_icloud_backup_card,
            open_icloud_keychain_settings,
            disable_icloud_sync,
            sync_icloud_now,
            reveal_icloud_folder,
            restore_vault_from_icloud,
            restore_vault_from_folder_dialog,
            restore_and_unlock_from_icloud_keychain,
            restore_and_unlock_from_icloud_split,
            unlock_with_icloud_backup_key,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Vahren desktop app");

    app.run(move |app_handle, event| {
        if matches!(event, RunEvent::ExitRequested { .. } | RunEvent::Exit) {
            if let Some(win) = app_handle.get_webview_window("main")
                && let Some(bounds) = capture_window_bounds(&win)
            {
                window_prefs_for_run.update_window_bounds(bounds);
            }
            window_prefs_for_run.flush_now();
            if let Ok(mut managed) = managed_llama_for_exit.lock() {
                managed.stop();
            }
            if let Ok(mut tx) = active_transfer_for_exit.lock()
                && let Some(handle) = tx.take()
            {
                handle.stop();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_geometry_defaults_to_screen_fill_clamps_and_handles_unplugged_monitor() {
        let primary = LogicalRect {
            x: 0.0,
            y: 25.0,
            w: 1512.0,
            h: 920.0,
        };
        let external = LogicalRect {
            x: 1512.0,
            y: 0.0,
            w: 2560.0,
            h: 1415.0,
        };

        // 1. First launch (no saved state): fills primary monitor work area minus titlebar
        let first = compute_restored_window_frame(None, &[primary], Some(primary), 28.0).unwrap();
        assert_eq!(first, (0.0, 25.0, 1512.0, 892.0));

        // 2. Saved normal size on primary monitor restores cleanly
        let saved = SavedWindowBounds {
            x: 100.0,
            y: 80.0,
            width: 1180.0,
            height: 760.0,
            maximized: false,
        };
        let restored =
            compute_restored_window_frame(Some(&saved), &[primary], Some(primary), 28.0).unwrap();
        assert_eq!(restored, (100.0, 80.0, 1180.0, 760.0));

        // 3. Saved maximized on external monitor fills external monitor when connected
        let ext_max = SavedWindowBounds {
            x: 1512.0,
            y: 0.0,
            width: 1200.0,
            height: 800.0,
            maximized: true,
        };
        let on_ext =
            compute_restored_window_frame(Some(&ext_max), &[primary, external], Some(primary), 28.0)
                .unwrap();
        assert_eq!(on_ext, (1512.0, 0.0, 2560.0, 1387.0));

        // 4. External monitor unplugged: falls back cleanly to filling primary monitor
        let unplugged =
            compute_restored_window_frame(Some(&ext_max), &[primary], Some(primary), 28.0).unwrap();
        assert_eq!(unplugged, (0.0, 25.0, 1512.0, 892.0));
    }

    #[test]
    fn managed_llama_cli_args_use_valid_gpu_layers_flag() {
        let args: Vec<String> = build_managed_llama_args(
            std::path::Path::new("/tmp/model.gguf"),
            8192,
            Some("Qwen 3 1.7B Fast Starter"),
        )
            .into_iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        assert!(
            !args.iter().any(|a| a == "--ngl"),
            "llama-server b13385 rejects double-dash --ngl; use --gpu-layers"
        );
        assert!(args.iter().any(|a| a == "--gpu-layers"));
        assert!(args.iter().any(|a| a == "--no-ui"));
        assert!(args.iter().any(|a| a == "--ctx-size"));
        assert!(args.iter().any(|a| a == "--alias"));
        assert!(args.iter().any(|a| a == "Qwen 3 1.7B Fast Starter"));
    }
}
