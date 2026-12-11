//! Vahren `v0.1.1` Native Desktop Application (Tauri v2 + `vahren-vault` + `vahren-core`).
//!
//! Zero Node/npm, zero telemetry, CSP `connect-src 'none'`, zero RSA, and strict 127.0.0.1-only AI.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use directories::ProjectDirs;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use vahren_vault::crypto::VaultMode;
use vahren_vault::export::SovereignExportSummary;
use vahren_vault::heirloom::{ExportedShardSummary, HeirPackExportSummary, HeirRecoveryReport};
use vahren_vault::import::ImportSummary;
use vahren_vault::local_ai::LocalAiStatus;
use vahren_vault::store::{AttachmentMeta, JournalRecord, ListRecordsResult, RawDiskProof};
use vahren_vault::{ReflectResult, SanctuaryVault, VaultStatus};

struct AppState {
    vault: Arc<Mutex<SanctuaryVault>>,
}

#[derive(Debug, Serialize)]
struct VerifiedRecoveryBundle {
    report: HeirRecoveryReport,
    shard_paths: Vec<String>,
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

fn sync_window_title(app: &AppHandle, status: &VaultStatus) {
    if let Some(win) = app.get_webview_window("main") {
        let title = match status.mode {
            Some(VaultMode::Decoy) => "Personal Notes",
            _ => "Vahren",
        };
        let _ = win.set_title(title);
    }
}

#[tauri::command]
fn vault_status(state: State<'_, AppState>) -> Result<VaultStatus, String> {
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.status()
}

#[tauri::command]
async fn create_sanctuary(
    app: AppHandle,
    state: State<'_, AppState>,
    real_passphrase: String,
    decoy_passphrase: Option<String>,
) -> Result<VaultStatus, String> {
    let vault = state.vault.clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        let decoy_clean = decoy_passphrase
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        guard.create_sanctuary(&real_passphrase, decoy_clean)
    })
    .await
    .map_err(|e| format!("Key derivation task failed: {e}"))??;

    sync_window_title(&app, &status);
    Ok(status)
}

#[tauri::command]
async fn unlock_sanctuary(
    app: AppHandle,
    state: State<'_, AppState>,
    passphrase: String,
) -> Result<VaultStatus, String> {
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
fn lock_sanctuary(app: AppHandle, state: State<'_, AppState>) -> Result<VaultStatus, String> {
    let mut guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let status = guard.lock()?;
    sync_window_title(&app, &status);
    Ok(status)
}

#[tauri::command]
async fn change_passphrase(
    state: State<'_, AppState>,
    current_passphrase: String,
    new_passphrase: String,
) -> Result<(), String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.change_passphrase(&current_passphrase, &new_passphrase)
    })
    .await
    .map_err(|e| format!("Passphrase rotation task failed: {e}"))?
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
fn set_idle_lock_minutes(state: State<'_, AppState>, minutes: u32) -> Result<VaultStatus, String> {
    let mut guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.set_idle_lock_minutes(minutes)
}

#[tauri::command]
fn set_preferred_ai_model(
    state: State<'_, AppState>,
    model: Option<String>,
) -> Result<VaultStatus, String> {
    let mut guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.set_preferred_ai_model(model)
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
fn detach_token_dir(
    state: State<'_, AppState>,
    convert_to_standard_first: bool,
) -> Result<VaultStatus, String> {
    let mut guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.detach_token_dir(convert_to_standard_first)
}

#[tauri::command]
fn list_chamber(state: State<'_, AppState>, chamber: String) -> Result<ListRecordsResult, String> {
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.list_chamber(&chamber)
}

#[tauri::command]
fn save_entry(
    state: State<'_, AppState>,
    chamber: String,
    existing_id: Option<String>,
    title: String,
    body: String,
    use_pbee: bool,
) -> Result<JournalRecord, String> {
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.save_entry(&chamber, existing_id.as_deref(), title, body, use_pbee)
}

#[tauri::command]
fn trash_entry(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
) -> Result<JournalRecord, String> {
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.trash_entry(&chamber, &record_id)
}

#[tauri::command]
fn restore_entry(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
) -> Result<JournalRecord, String> {
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.restore_entry(&chamber, &record_id)
}

#[tauri::command]
fn permanently_shred_entry(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
) -> Result<bool, String> {
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.permanently_shred_entry(&chamber, &record_id)
}

#[tauri::command]
fn delete_reflection(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
    index: usize,
) -> Result<JournalRecord, String> {
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.delete_reflection(&chamber, &record_id, index)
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
fn list_attachments(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
) -> Result<Vec<AttachmentMeta>, String> {
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.list_attachments(&chamber, &record_id)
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
fn delete_attachment(
    state: State<'_, AppState>,
    chamber: String,
    attachment_id: String,
) -> Result<bool, String> {
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.delete_attachment(&chamber, &attachment_id)
}

#[tauri::command]
fn inspect_disk_proof(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
) -> Result<RawDiskProof, String> {
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.inspect_disk_proof(&chamber, &record_id)
}

#[tauri::command]
async fn probe_local_ai(state: State<'_, AppState>) -> Result<LocalAiStatus, String> {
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
async fn reflect_on_entry(
    state: State<'_, AppState>,
    chamber: String,
    record_id: String,
) -> Result<ReflectResult, String> {
    let vault = state.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let guard = vault
            .lock()
            .map_err(|_| "Vault lock poisoned".to_string())?;
        guard.reflect_on_entry(&chamber, &record_id)
    })
    .await
    .map_err(|e| format!("Local AI reflection failed: {e}"))?
}

#[tauri::command]
async fn export_heirloom_shards_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<Vec<ExportedShardSummary>>, String> {
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Choose Folder to Export 5 Recovery Shards (Distribute Separately)")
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
    let shards = guard.generate_heirloom_shards(dir)?;
    Ok(Some(shards))
}

#[tauri::command]
async fn verify_heir_recovery_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<VerifiedRecoveryBundle>, String> {
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Select 3 or More .vahren-shard Recovery Files")
            .add_filter("Vahren Recovery Shards", &["vahren-shard"])
            .pick_files()
    })
    .await?;

    let Some(files) = picked else {
        return Ok(None);
    };

    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let report = guard.verify_heir_recovery(&files)?;
    let shard_paths = files.iter().map(|p| p.display().to_string()).collect();
    Ok(Some(VerifiedRecoveryBundle {
        report,
        shard_paths,
    }))
}

#[tauri::command]
async fn export_heir_recovery_pack_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
    shard_paths: Vec<String>,
) -> Result<Option<HeirPackExportSummary>, String> {
    let picked = run_on_main_dialog(app, || {
        rfd::FileDialog::new()
            .set_title("Choose Folder to Save Recovered Family Pack (.md + Attachments)")
            .pick_folder()
    })
    .await?;

    let Some(dest_dir) = picked else {
        return Ok(None);
    };

    let paths: Vec<PathBuf> = shard_paths.into_iter().map(PathBuf::from).collect();
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    let summary = guard.export_heir_recovery_pack(&paths, dest_dir)?;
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
            .set_title("Save Sovereign Export")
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
fn create_estate_template(
    state: State<'_, AppState>,
    template_id: String,
) -> Result<JournalRecord, String> {
    let guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    guard.create_estate_template(&template_id)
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
                "Create New Sanctuary Vault File"
            } else {
                "Open Existing Sanctuary Vault File"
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
    let mut guard = state
        .vault
        .lock()
        .map_err(|_| "Vault lock poisoned".to_string())?;
    *guard = new_vault;
    sync_window_title(&app, &status);
    Ok(Some(status))
}

fn main() {
    let path = default_vault_path();
    let vault = SanctuaryVault::open(&path).expect("failed to open Vahren SQLite sanctuary");
    let state = AppState {
        vault: Arc::new(Mutex::new(vault)),
    };

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            vault_status,
            create_sanctuary,
            unlock_sanctuary,
            lock_sanctuary,
            change_passphrase,
            configure_decoy,
            set_idle_lock_minutes,
            set_preferred_ai_model,
            choose_and_pair_token_dir,
            detach_token_dir,
            list_chamber,
            save_entry,
            trash_entry,
            restore_entry,
            permanently_shred_entry,
            delete_reflection,
            attach_file_dialog,
            list_attachments,
            save_attachment_dialog,
            delete_attachment,
            inspect_disk_proof,
            probe_local_ai,
            reflect_on_entry,
            export_heirloom_shards_dialog,
            verify_heir_recovery_dialog,
            export_heir_recovery_pack_dialog,
            export_sanctuary_dialog,
            import_vahren_json_dialog,
            import_markdown_folder_dialog,
            import_chatgpt_dialog,
            create_estate_template,
            switch_vault_dialog,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Vahren desktop sanctuary");
}
