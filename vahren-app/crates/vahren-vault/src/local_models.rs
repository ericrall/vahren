//! 1-Click On-Device AI & Offline Voice Model Registry (`Track B`).
//!
//! Manages curated open-weight GGUF chat models (`llama-server`) and GGML voice models
//! (`whisper-cli`) strictly inside the user's local application models directory:
//! - Verifies binary format magic headers (`GGUF` / `ggml`) and SHA-256 digests on disk.
//! - Zero outbound network calls unless the user explicitly clicks "Download" on a model.
//! - Zero journal content ever leaves `127.0.0.1` loopback (`MANAGED_LLAMA_PORT = 18434`).

use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Dedicated loopback port for Vahren's managed `llama-server` sidecar (`127.0.0.1:18434`).
pub const MANAGED_LLAMA_PORT: u16 = 18434;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelKind {
    ChatLlm,
    SpeechToText,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuratedModelSpec {
    pub id: &'static str,
    pub display_name: &'static str,
    pub tagline: &'static str,
    pub kind: ModelKind,
    pub filename: &'static str,
    pub download_url: &'static str,
    pub expected_sha256: &'static str,
    pub min_ram_gb: u64,
    pub approx_bytes: u64,
    pub min_valid_bytes: u64,
    pub recommended: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledModelInfo {
    pub id: String,
    pub display_name: String,
    pub tagline: String,
    pub kind: ModelKind,
    pub filename: String,
    pub min_ram_gb: u64,
    pub approx_bytes: u64,
    pub recommended: bool,
    pub installed: bool,
    pub disk_bytes: u64,
    pub sha256_short: Option<String>,
    pub file_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalRuntimeStatus {
    pub models_dir: String,
    pub llama_server_path: Option<String>,
    pub whisper_cli_path: Option<String>,
    pub ffmpeg_path: Option<String>,
    pub running_model_id: Option<String>,
    pub running_custom_model_name: Option<String>,
    pub system_ram_gb: u64,
    pub recommended_model_id: String,
    pub recommended_ctx_size: u32,
    pub models: Vec<InstalledModelInfo>,
}

/// Curated, zero-account, Apache-2.0 / Llama-Community open-weight models with upstream-pinned
/// SHA-256 digests verified before execution (eliminates Trust-On-First-Use downloads).
pub const CURATED_MODELS: &[CuratedModelSpec] = &[
    CuratedModelSpec {
        id: "qwen3-4b-q4",
        display_name: "Qwen 3 4B Fast (2.5 GB)",
        tagline: "Fast private chat on any 8 GB+ Apple Silicon Mac. Works 100% offline.",
        kind: ModelKind::ChatLlm,
        filename: "Qwen3-4B-Q4_K_M.gguf",
        download_url: "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/main/Qwen3-4B-Q4_K_M.gguf",
        expected_sha256: "7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5",
        min_ram_gb: 8,
        approx_bytes: 2_497_280_256,
        min_valid_bytes: 500_000_000,
        recommended: false,
    },
    CuratedModelSpec {
        id: "qwen3-8b-q4",
        display_name: "Qwen 3 8B Everyday (5.0 GB)",
        tagline: "Recommended balance of strong reasoning and speed for 16 GB+ Macs. Apache-2.0, 100% offline.",
        kind: ModelKind::ChatLlm,
        filename: "Qwen3-8B-Q4_K_M.gguf",
        download_url: "https://huggingface.co/Qwen/Qwen3-8B-GGUF/resolve/main/Qwen3-8B-Q4_K_M.gguf",
        expected_sha256: "d98cdcbd03e17ce47681435b5150e34c1417f50b5c0019dd560e4882c5745785",
        min_ram_gb: 16,
        approx_bytes: 5_027_783_488,
        min_valid_bytes: 1_000_000_000,
        recommended: true,
    },
    CuratedModelSpec {
        id: "qwen3-14b-q4",
        display_name: "Qwen 3 14B Deep Reasoning (9.0 GB)",
        tagline: "High-accuracy local analysis for complex writing, contracts, and PDFs on 24 GB+ Macs.",
        kind: ModelKind::ChatLlm,
        filename: "Qwen3-14B-Q4_K_M.gguf",
        download_url: "https://huggingface.co/Qwen/Qwen3-14B-GGUF/resolve/main/Qwen3-14B-Q4_K_M.gguf",
        expected_sha256: "500a8806e85ee9c83f3ae08420295592451379b4f8cf2d0f41c15dffeb6b81f0",
        min_ram_gb: 24,
        approx_bytes: 9_001_752_960,
        min_valid_bytes: 2_000_000_000,
        recommended: false,
    },
    CuratedModelSpec {
        id: "qwen2.5-1.5b-q4",
        display_name: "Qwen 2.5 1.5B Compact (1.1 GB)",
        tagline: "Ultra-lightweight offline fallback for constrained storage or older Macs.",
        kind: ModelKind::ChatLlm,
        filename: "qwen2.5-1.5b-instruct-q4_k_m.gguf",
        download_url: "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf",
        expected_sha256: "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e",
        min_ram_gb: 8,
        approx_bytes: 1_117_320_736,
        min_valid_bytes: 100_000_000,
        recommended: false,
    },
    CuratedModelSpec {
        id: "llama-3.2-3b-q4",
        display_name: "Llama 3.2 3B Compact (2.0 GB)",
        tagline: "Fast alternative 3B open-weight model for 8 GB+ Macs.",
        kind: ModelKind::ChatLlm,
        filename: "Llama-3.2-3B-Instruct-Q4_K_M.gguf",
        download_url: "https://huggingface.co/bartowski/Llama-3.2-3B-Instruct-GGUF/resolve/main/Llama-3.2-3B-Instruct-Q4_K_M.gguf",
        expected_sha256: "6c1a2b41161032677be168d354123594c0e6e67d2b9227c84f296ad037c728ff",
        min_ram_gb: 8,
        approx_bytes: 2_019_377_696,
        min_valid_bytes: 100_000_000,
        recommended: false,
    },
    CuratedModelSpec {
        id: "whisper-tiny-en",
        display_name: "Offline Voice-to-Text (78 MB)",
        tagline: "Transcribes spoken voice notes strictly on your Mac with zero cloud upload.",
        kind: ModelKind::SpeechToText,
        filename: "ggml-tiny.en.bin",
        download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.en.bin",
        expected_sha256: "921e4cf8686fdd993dcd081a5da5b6c365bfde1162e72b08d75ac75289920b1f",
        min_ram_gb: 8,
        approx_bytes: 77_704_715,
        min_valid_bytes: 20_000_000,
        recommended: true,
    },
];

/// Detects physical system RAM in GiB (strictly local OS query, zero telemetry).
pub fn detect_system_ram_gb() -> u64 {
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("/usr/sbin/sysctl")
            .args(["-n", "hw.memsize"])
            .output()
            && out.status.success()
            && let Ok(s) = std::str::from_utf8(&out.stdout)
            && let Ok(bytes) = s.trim().parse::<u64>()
        {
            return (bytes / (1024 * 1024 * 1024)).max(8);
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(meminfo) = fs::read_to_string("/proc/meminfo") {
            for line in meminfo.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:")
                    && let Some(kb_str) = rest.split_whitespace().next()
                    && let Ok(kb) = kb_str.parse::<u64>()
                {
                    return (kb / (1024 * 1024)).max(8);
                }
            }
        }
    }
    16
}

pub fn recommended_chat_model_id(ram_gb: u64) -> &'static str {
    if ram_gb >= 24 {
        "qwen3-14b-q4"
    } else if ram_gb >= 16 {
        "qwen3-8b-q4"
    } else {
        "qwen3-4b-q4"
    }
}

pub fn recommended_ctx_size(ram_gb: u64) -> u32 {
    if ram_gb >= 24 {
        32768
    } else {
        16384
    }
}

pub fn find_model_spec(model_id: &str) -> Option<&'static CuratedModelSpec> {
    CURATED_MODELS.iter().find(|m| m.id == model_id)
}

pub fn model_file_path(models_dir: &Path, spec: &CuratedModelSpec) -> PathBuf {
    models_dir.join(spec.filename)
}

pub fn model_sha_sidecar_path(models_dir: &Path, spec: &CuratedModelSpec) -> PathBuf {
    models_dir.join(format!("{}.sha256", spec.filename))
}

/// Validates binary container magic header (`GGUF` for chat models, `ggml` for Whisper)
/// and returns its streaming SHA-256 hex digest.
pub fn verify_model_file_format_and_sha256(
    path: &Path,
    kind: ModelKind,
    min_bytes: u64,
) -> Result<String, String> {
    let meta = fs::metadata(path)
        .map_err(|e| format!("Could not read downloaded model {}: {e}", path.display()))?;
    if meta.len() < min_bytes {
        return Err(format!(
            "Downloaded model file is unexpectedly small ({} bytes; expected >= {} bytes).",
            meta.len(),
            min_bytes
        ));
    }

    let file = File::open(path).map_err(|e| format!("Failed opening model file: {e}"))?;
    let mut reader = BufReader::with_capacity(256 * 1024, file);
    let mut header = [0u8; 4];
    reader
        .read_exact(&mut header)
        .map_err(|e| format!("Failed reading model header: {e}"))?;

    match kind {
        ModelKind::ChatLlm => {
            if &header != b"GGUF" {
                return Err(
                    "File is not a valid GGUF model (header mismatch; download may have been interrupted)."
                        .into(),
                );
            }
        }
        ModelKind::SpeechToText => {
            // whisper.cpp GGML magic is 0x67676d6c ("lmgg" little-endian or "ggml" big-endian)
            if &header != b"lmgg" && &header != b"ggml" {
                return Err(
                    "File is not a valid Whisper GGML model (header mismatch; download may have been interrupted)."
                        .into(),
                );
            }
        }
    }

    let mut hasher = Sha256::new();
    hasher.update(header);
    let mut buf = [0u8; 256 * 1024];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Error hashing model file: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Persists verified SHA-256 digest next to the model file.
pub fn write_model_sha_sidecar(
    models_dir: &Path,
    spec: &CuratedModelSpec,
    sha256_hex: &str,
) -> Result<(), String> {
    let sidecar = model_sha_sidecar_path(models_dir, spec);
    fs::write(&sidecar, format!("{sha256_hex}  {}\n", spec.filename))
        .map_err(|e| format!("Failed writing model SHA-256 record: {e}"))
}

/// Verifies a freshly downloaded model file against its format header AND pinned upstream SHA-256.
pub fn verify_downloaded_model_against_pin(
    path: &Path,
    spec: &CuratedModelSpec,
) -> Result<String, String> {
    let computed = verify_model_file_format_and_sha256(path, spec.kind, spec.min_valid_bytes)?;
    if !spec.expected_sha256.is_empty() && !computed.eq_ignore_ascii_case(spec.expected_sha256) {
        return Err(format!(
            "Pinned SHA-256 verification failed for {} (expected {}, got {}). Refusing to load untrusted weights.",
            spec.display_name,
            &spec.expected_sha256[..12.min(spec.expected_sha256.len())],
            &computed[..12.min(computed.len())]
        ));
    }
    Ok(computed)
}

/// Re-verifies an already-installed model file against BOTH its pinned upstream SHA-256 and its
/// recorded `.sha256` sidecar before execution.
pub fn verify_installed_model_integrity(
    models_dir: &Path,
    spec: &CuratedModelSpec,
) -> Result<PathBuf, String> {
    let path = model_file_path(models_dir, spec);
    if !path.exists() {
        return Err(format!("{} is not downloaded yet.", spec.display_name));
    }
    let computed = verify_downloaded_model_against_pin(&path, spec)?;
    let sidecar = model_sha_sidecar_path(models_dir, spec);
    let raw = fs::read_to_string(&sidecar).map_err(|_| {
        format!(
            "Missing SHA-256 verification sidecar for {} (please delete and re-download).",
            spec.display_name
        )
    })?;
    let recorded = raw.split_whitespace().next().ok_or_else(|| {
        format!(
            "Empty SHA-256 verification sidecar for {} (please delete and re-download).",
            spec.display_name
        )
    })?;
    if !recorded.eq_ignore_ascii_case(&computed) {
        return Err(format!(
            "Integrity check failed for {} (SHA-256 mismatch; please delete and re-download).",
            spec.display_name
        ));
    }
    Ok(path)
}

/// Lists all curated models alongside their current local installation state.
pub fn list_models_in_dir(models_dir: &Path) -> Vec<InstalledModelInfo> {
    let ram_gb = detect_system_ram_gb();
    let rec_chat_id = recommended_chat_model_id(ram_gb);
    CURATED_MODELS
        .iter()
        .map(|spec| {
            let path = model_file_path(models_dir, spec);
            let installed = path.exists();
            let disk_bytes = if installed {
                fs::metadata(&path).map(|m| m.len()).unwrap_or(0)
            } else {
                0
            };
            let sha256_short = if installed {
                fs::read_to_string(model_sha_sidecar_path(models_dir, spec))
                    .ok()
                    .and_then(|s| {
                        s.split_whitespace()
                            .next()
                            .map(|h| h.chars().take(12).collect::<String>())
                    })
            } else {
                None
            };
            let is_recommended = match spec.kind {
                ModelKind::ChatLlm => spec.id == rec_chat_id,
                ModelKind::SpeechToText => spec.recommended,
            };
            InstalledModelInfo {
                id: spec.id.to_string(),
                display_name: spec.display_name.to_string(),
                tagline: spec.tagline.to_string(),
                kind: spec.kind,
                filename: spec.filename.to_string(),
                min_ram_gb: spec.min_ram_gb,
                approx_bytes: spec.approx_bytes,
                recommended: is_recommended,
                installed,
                disk_bytes,
                sha256_short,
                file_path: if installed {
                    Some(path.display().to_string())
                } else {
                    None
                },
            }
        })
        .collect()
}

/// Deletes a downloaded model and its `.sha256` sidecar cleanly.
pub fn delete_model_files(models_dir: &Path, spec: &CuratedModelSpec) -> Result<(), String> {
    let path = model_file_path(models_dir, spec);
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("Failed deleting model file: {e}"))?;
    }
    let sidecar = model_sha_sidecar_path(models_dir, spec);
    if sidecar.exists() {
        let _ = fs::remove_file(&sidecar);
    }
    let part = models_dir.join(format!("{}.part", spec.filename));
    if part.exists() {
        let _ = fs::remove_file(&part);
    }
    Ok(())
}

/// Minimum size (16 MiB) for a user-supplied custom `.gguf` model file so tiny corrupt files
/// or text files are rejected before launching `llama-server`.
pub const MIN_CUSTOM_GGUF_BYTES: u64 = 16 * 1024 * 1024;

/// Verifies a user-selected custom `.gguf` file on disk (checks regular file, minimum size,
/// and exact 4-byte `GGUF` magic header without executing or copying the file).
pub fn verify_custom_gguf_file(path: &Path) -> Result<(String, u64), String> {
    verify_custom_gguf_file_with_min(path, MIN_CUSTOM_GGUF_BYTES)
}

pub fn verify_custom_gguf_file_with_min(path: &Path, min_bytes: u64) -> Result<(String, u64), String> {
    let meta = fs::metadata(path)
        .map_err(|e| format!("Could not read selected GGUF file: {e}"))?;
    if !meta.is_file() {
        return Err("Selected path is not a regular file.".into());
    }
    let size = meta.len();
    if size < min_bytes {
        return Err(format!(
            "Selected file is too small ({size} bytes) to be a valid GGUF model."
        ));
    }
    let mut file = File::open(path)
        .map_err(|e| format!("Could not open selected GGUF file: {e}"))?;
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)
        .map_err(|e| format!("Could not read GGUF header: {e}"))?;
    if &magic != b"GGUF" {
        return Err(
            "Selected file does not have a valid GGUF binary header (expected magic 'GGUF').".into(),
        );
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Custom Local Model.gguf".to_string());
    Ok((name, size))
}

/// Resolves an optional helper binary (`llama-server`, `whisper-cli`, `ffmpeg`) checking
/// the app bundle sibling directory first, then standard macOS/Linux system locations.
pub fn find_helper_binary(name: &str) -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let bundled = dir.join(name);
        if bundled.exists() && bundled.is_file() {
            return Some(bundled);
        }
    }
    for dir in [
        "/opt/homebrew/bin",
        "/usr/local/bin",
        "/usr/bin",
    ] {
        let candidate = Path::new(dir).join(name);
        if candidate.exists() && candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(name);
            if candidate.exists() && candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn gguf_and_ggml_magic_and_sha256_tamper_verification() {
        let dir = tempdir().unwrap();
        let spec_chat = find_model_spec("qwen2.5-1.5b-q4").unwrap();
        let spec_voice = find_model_spec("whisper-tiny-en").unwrap();

        // Valid GGUF header + SHA-256 sidecar verification
        let gguf_path = model_file_path(dir.path(), spec_chat);
        let mut fake_gguf = b"GGUF".to_vec();
        fake_gguf.extend_from_slice(&[0x42u8; 256]);
        fs::write(&gguf_path, &fake_gguf).unwrap();
        let sha = verify_model_file_format_and_sha256(&gguf_path, ModelKind::ChatLlm, 64).unwrap();
        assert_eq!(sha.len(), 64);
        write_model_sha_sidecar(dir.path(), spec_chat, &sha).unwrap();

        // Rejects corrupt non-GGUF payload (e.g. HTML 404 error page)
        let bad_path = dir.path().join("bad.gguf");
        fs::write(&bad_path, b"<html>404 Not Found</html>").unwrap();
        assert!(verify_model_file_format_and_sha256(&bad_path, ModelKind::ChatLlm, 8).is_err());

        // Valid Whisper GGML header ("lmgg")
        let ggml_path = model_file_path(dir.path(), spec_voice);
        let mut fake_ggml = b"lmgg".to_vec();
        fake_ggml.extend_from_slice(&[0x11u8; 256]);
        fs::write(&ggml_path, &fake_ggml).unwrap();
        let wsha =
            verify_model_file_format_and_sha256(&ggml_path, ModelKind::SpeechToText, 64).unwrap();
        assert_eq!(wsha.len(), 64);

        let listed = list_models_in_dir(dir.path());
        assert!(listed.iter().any(|m| m.id == "qwen2.5-1.5b-q4" && m.installed));
        // Pinned SHA-256 rejects a mismatched fake GGUF file before execution
        assert!(verify_downloaded_model_against_pin(&gguf_path, spec_chat).is_err());
        assert_eq!(recommended_chat_model_id(8), "qwen3-4b-q4");
        assert_eq!(recommended_chat_model_id(16), "qwen3-8b-q4");
        assert_eq!(recommended_chat_model_id(24), "qwen3-14b-q4");
        assert_eq!(recommended_ctx_size(16), 16384);
        assert_eq!(recommended_ctx_size(24), 32768);
        // Custom GGUF verification accepts valid GGUF magic & rejects tiny/corrupt files
        let (cname, csize) = verify_custom_gguf_file_with_min(&gguf_path, 64).unwrap();
        assert_eq!(cname, spec_chat.filename);
        assert_eq!(csize, fake_gguf.len() as u64);
        assert!(verify_custom_gguf_file_with_min(&bad_path, 8).is_err());
        assert!(verify_custom_gguf_file(&gguf_path).is_err()); // below 16 MiB minimum
        delete_model_files(dir.path(), spec_chat).unwrap();
        assert!(!gguf_path.exists());
    }
}
