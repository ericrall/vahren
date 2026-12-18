//! 1-Click On-Device AI & Offline Voice Model Registry (`Track B`).
//!
//! Manages curated open-weight GGUF chat models (`llama-server`) and GGML voice models
//! (`whisper-cli`) strictly inside the user's local application models directory:
//! - Verifies binary format magic headers (`GGUF` / `ggml`) and SHA-256 digests on disk.
//! - Zero outbound network calls unless the user explicitly clicks "Download" on a model.
//! - Zero journal content ever leaves `127.0.0.1` loopback (`MANAGED_LLAMA_PORT = 18434`).

use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Default chunk size for parallel HTTP Range downloads (32 MiB per atomic chunk).
pub const PARALLEL_CHUNK_BYTES: u64 = 32 * 1024 * 1024;
/// Default parallel worker count for Range-capable CDNs (measured 3.5x faster on HF CloudFront).
pub const PARALLEL_DOWNLOAD_WORKERS: usize = 8;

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
    pub partial_bytes: u64,
    pub sha256_short: Option<String>,
    pub file_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgressInfo {
    pub model_id: String,
    pub phase: String, // "resolving" | "downloading" | "verifying" | "starting"
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub pct: u8,
    pub bytes_per_sec: u64,
    pub eta_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalGgufCandidate {
    pub display_name: String,
    pub source_label: String,
    pub size_bytes: u64,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalRuntimeStatus {
    pub models_dir: String,
    pub llama_server_path: Option<String>,
    pub whisper_cli_path: Option<String>,
    pub ffmpeg_path: Option<String>,
    pub apple_foundation_available: bool,
    pub apple_foundation_detail: String,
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
        id: "qwen3-1.7b-q4",
        display_name: "Qwen 3 1.7B Fast Starter (1.3 GB)",
        tagline: "Fastest download (~15 seconds). Great for quick offline chat on any Mac.",
        kind: ModelKind::ChatLlm,
        filename: "Qwen_Qwen3-1.7B-Q4_K_M.gguf",
        download_url: "https://huggingface.co/bartowski/Qwen_Qwen3-1.7B-GGUF/resolve/dcb19155b962dbb6389f4691a982043a8e651022/Qwen_Qwen3-1.7B-Q4_K_M.gguf",
        expected_sha256: "72c5c3cb38fa32d5256e2fe30d03e7a64c6c79e668ad84057e3bd66e250b24fb",
        min_ram_gb: 8,
        approx_bytes: 1_282_439_584,
        min_valid_bytes: 200_000_000,
        recommended: false,
    },
    CuratedModelSpec {
        id: "qwen3-4b-q4",
        display_name: "Qwen 3 4B Fast (2.5 GB)",
        tagline: "Fast everyday offline chat (~30 seconds download) on any 8 GB+ Mac.",
        kind: ModelKind::ChatLlm,
        filename: "Qwen3-4B-Q4_K_M.gguf",
        download_url: "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/bc640142c66e1fdd12af0bd68f40445458f3869b/Qwen3-4B-Q4_K_M.gguf",
        expected_sha256: "7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5",
        min_ram_gb: 8,
        approx_bytes: 2_497_280_256,
        min_valid_bytes: 500_000_000,
        recommended: false,
    },
    CuratedModelSpec {
        id: "qwen3-8b-q4",
        display_name: "Qwen 3 8B Everyday (5.0 GB)",
        tagline: "Strong reasoning and speed for Macs with 16 GB+ memory. Works completely offline.",
        kind: ModelKind::ChatLlm,
        filename: "Qwen3-8B-Q4_K_M.gguf",
        download_url: "https://huggingface.co/Qwen/Qwen3-8B-GGUF/resolve/7c41481f57cb95916b40956ab2f0b139b296d974/Qwen3-8B-Q4_K_M.gguf",
        expected_sha256: "d98cdcbd03e17ce47681435b5150e34c1417f50b5c0019dd560e4882c5745785",
        min_ram_gb: 16,
        approx_bytes: 5_027_783_488,
        min_valid_bytes: 1_000_000_000,
        recommended: true,
    },
    CuratedModelSpec {
        id: "qwen3-14b-q4",
        display_name: "Qwen 3 14B Deep Reasoning (9.0 GB)",
        tagline: "Optional power upgrade for complex writing, contracts, and PDFs on 24 GB+ Macs.",
        kind: ModelKind::ChatLlm,
        filename: "Qwen3-14B-Q4_K_M.gguf",
        download_url: "https://huggingface.co/Qwen/Qwen3-14B-GGUF/resolve/530227a7d994db8eca5ab5ced2fb692b614357fd/Qwen3-14B-Q4_K_M.gguf",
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
        download_url: "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/91cad51170dc346986eccefdc2dd33a9da36ead9/qwen2.5-1.5b-instruct-q4_k_m.gguf",
        expected_sha256: "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e",
        min_ram_gb: 8,
        approx_bytes: 1_117_320_736,
        min_valid_bytes: 100_000_000,
        recommended: false,
    },
    CuratedModelSpec {
        id: "llama-3.2-3b-q4",
        display_name: "Llama 3.2 3B Compact (2.0 GB)",
        tagline: "Fast alternative offline model for 8 GB+ Macs.",
        kind: ModelKind::ChatLlm,
        filename: "Llama-3.2-3B-Instruct-Q4_K_M.gguf",
        download_url: "https://huggingface.co/bartowski/Llama-3.2-3B-Instruct-GGUF/resolve/5ab33fa94d1d04e903623ae72c95d1696f09f9e8/Llama-3.2-3B-Instruct-Q4_K_M.gguf",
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
        download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-tiny.en.bin",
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
    // Keep first-run 1-click download fast everywhere (2.5 GB on <=16 GB, 5.0 GB on 24 GB+;
    // Qwen 3 14B 9.0 GB remains a 1-click Deep Reasoning upgrade rather than blocking first launch).
    if ram_gb >= 24 {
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

pub fn model_parts_dir(models_dir: &Path, model_id: &str) -> PathBuf {
    models_dir.join(".parts").join(model_id)
}

pub fn partial_downloaded_bytes(models_dir: &Path, spec: &CuratedModelSpec) -> u64 {
    let mut sum = 0u64;
    let pdir = model_parts_dir(models_dir, spec.id);
    if let Ok(entries) = fs::read_dir(&pdir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if s.starts_with("chunk-") && s.ends_with(".part") {
                sum = sum.saturating_add(entry.metadata().map(|m| m.len()).unwrap_or(0));
            }
        }
    }
    let single_part = models_dir.join(format!("{}.part", spec.filename));
    if let Ok(meta) = fs::metadata(&single_part) {
        sum = sum.max(meta.len());
    }
    sum
}

pub fn discard_partial_download(models_dir: &Path, spec: &CuratedModelSpec) -> Result<(), String> {
    let pdir = model_parts_dir(models_dir, spec.id);
    if pdir.exists() {
        fs::remove_dir_all(&pdir)
            .map_err(|e| format!("Failed removing partial download chunks: {e}"))?;
    }
    let single_part = models_dir.join(format!("{}.part", spec.filename));
    if single_part.exists() {
        let _ = fs::remove_file(&single_part);
    }
    let assembling = models_dir.join(format!("{}.assembling", spec.filename));
    if assembling.exists() {
        let _ = fs::remove_file(&assembling);
    }
    Ok(())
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
            let partial_bytes = if installed {
                0
            } else {
                partial_downloaded_bytes(models_dir, spec)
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
                partial_bytes,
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
    let _ = discard_partial_download(models_dir, spec);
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

/// Opt-in read-only scan of common local GGUF folders (LM Studio, Hugging Face cache, Downloads)
/// so users who already have `.gguf` models on disk can load them in 1 click without re-downloading.
pub fn scan_existing_local_ggufs(home_dir: &Path) -> Vec<LocalGgufCandidate> {
    let roots: [(&str, PathBuf); 4] = [
        ("LM Studio", home_dir.join(".lmstudio/models")),
        ("LM Studio Cache", home_dir.join(".cache/lm-studio/models")),
        ("Hugging Face Cache", home_dir.join(".cache/huggingface/hub")),
        ("Downloads", home_dir.join("Downloads")),
    ];
    let mut found = Vec::new();
    for (label, dir) in roots {
        if dir.is_dir() {
            collect_ggufs_recursive(&dir, label, 0, 5, &mut found);
        }
    }
    found.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    found.truncate(24);
    found
}

fn collect_ggufs_recursive(
    dir: &Path,
    label: &str,
    depth: usize,
    max_depth: usize,
    out: &mut Vec<LocalGgufCandidate>,
) {
    if depth > max_depth || out.len() >= 40 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            collect_ggufs_recursive(&path, label, depth + 1, max_depth, out);
        } else if meta.is_file()
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("gguf"))
            && let Ok((name, size)) = verify_custom_gguf_file(&path)
        {
            out.push(LocalGgufCandidate {
                display_name: name,
                source_label: label.to_string(),
                size_bytes: size,
                path: path.display().to_string(),
            });
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ParallelPartsMeta {
    total_bytes: u64,
    chunk_size: u64,
    chunk_count: usize,
}

#[derive(Debug, Clone)]
struct HeadProbeResult {
    effective_url: String,
    content_length: Option<u64>,
    accepts_ranges: bool,
}

fn curl_binary_path() -> &'static str {
    if Path::new("/usr/bin/curl").exists() {
        "/usr/bin/curl"
    } else {
        "curl"
    }
}

fn probe_download_headers(url: &str, require_https: bool) -> Result<HeadProbeResult, String> {
    let mut cmd = Command::new(curl_binary_path());
    cmd.args(["-sS", "-I", "-L", "--connect-timeout", "15", "--max-time", "30"]);
    if require_https {
        cmd.args(["--proto", "=https", "--proto-redir", "=https"]);
    }
    cmd.args(["-w", "\n__VAHREN_EFF_URL__=%{url_effective}\n"])
        .arg(url);
    let out = cmd
        .output()
        .map_err(|e| format!("Failed probing download headers with curl: {e}"))?;
    if !out.status.success() {
        return Err("Could not reach the model download server. Check your internet connection and try again.".into());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut effective_url = url.to_string();
    let mut content_length: Option<u64> = None;
    let mut accepts_ranges = false;
    let mut saw_status = false;

    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(u) = trimmed.strip_prefix("__VAHREN_EFF_URL__=") {
            if !u.is_empty() {
                effective_url = u.to_string();
            }
            continue;
        }
        if trimmed.starts_with("HTTP/") {
            // Reset per redirect hop so we inspect ONLY the final CDN response headers
            content_length = None;
            accepts_ranges = false;
            saw_status = true;
            continue;
        }
        if !saw_status {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if key == "content-length"
                && let Ok(n) = val.parse::<u64>()
            {
                content_length = Some(n);
            } else if key == "accept-ranges" && val.to_ascii_lowercase().contains("bytes") {
                accepts_ranges = true;
            }
        }
    }
    if require_https && !effective_url.starts_with("https://") {
        return Err("Refused non-HTTPS redirect during model download.".into());
    }
    Ok(HeadProbeResult {
        effective_url,
        content_length,
        accepts_ranges,
    })
}

fn measure_parts_dir_bytes(pdir: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(pdir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if s.starts_with("chunk-") && (s.ends_with(".part") || s.ends_with(".tmp")) {
                total = total.saturating_add(entry.metadata().map(|m| m.len()).unwrap_or(0));
            }
        }
    }
    total
}

/// Downloads a curated model using 8-way parallel resumable HTTP Range chunks (falling back cleanly
/// to resumable single-stream `curl -C -` if Range is unsupported), then assembles & hashes SHA-256
/// in a single streaming pass with live `MB/s`, `eta_secs`, and `verifying` progress callbacks.
///
/// Cancelling preserves completed 32 MiB `.part` chunks on disk so clicking Resume picks up cleanly.
#[allow(clippy::too_many_arguments)]
pub fn download_curated_model_parallel_resumable(
    models_dir: &Path,
    spec: &CuratedModelSpec,
    cancel: &AtomicBool,
    on_progress: impl Fn(DownloadProgressInfo) + Send + Sync,
) -> Result<String, String> {
    download_model_parallel_resumable_inner(
        models_dir,
        spec,
        spec.download_url,
        true,
        PARALLEL_CHUNK_BYTES,
        PARALLEL_DOWNLOAD_WORKERS,
        cancel,
        &on_progress,
    )
}

#[allow(clippy::too_many_arguments)]
fn download_model_parallel_resumable_inner(
    models_dir: &Path,
    spec: &CuratedModelSpec,
    url: &str,
    require_https: bool,
    chunk_size: u64,
    max_workers: usize,
    cancel: &AtomicBool,
    on_progress: &(impl Fn(DownloadProgressInfo) + Send + Sync),
) -> Result<String, String> {
    fs::create_dir_all(models_dir)
        .map_err(|e| format!("Failed creating local models directory: {e}"))?;

    on_progress(DownloadProgressInfo {
        model_id: spec.id.to_string(),
        phase: "resolving".into(),
        downloaded_bytes: partial_downloaded_bytes(models_dir, spec),
        total_bytes: spec.approx_bytes,
        pct: 0,
        bytes_per_sec: 0,
        eta_secs: None,
    });

    let probe = probe_download_headers(url, require_https)?;
    let total_bytes = probe.content_length.unwrap_or(spec.approx_bytes);
    let use_parallel = probe.accepts_ranges && probe.content_length.is_some() && total_bytes > chunk_size;

    let final_path = model_file_path(models_dir, spec);

    if use_parallel {
        let pdir = model_parts_dir(models_dir, spec.id);
        let chunk_count = total_bytes.div_ceil(chunk_size) as usize;
        let meta_path = pdir.join("meta.json");
        let meta_matches = fs::read_to_string(&meta_path)
            .ok()
            .and_then(|s| serde_json::from_str::<ParallelPartsMeta>(&s).ok())
            .is_some_and(|m| {
                m.total_bytes == total_bytes
                    && m.chunk_size == chunk_size
                    && m.chunk_count == chunk_count
            });
        if !meta_matches {
            if pdir.exists() {
                let _ = fs::remove_dir_all(&pdir);
            }
            fs::create_dir_all(&pdir)
                .map_err(|e| format!("Failed creating chunk staging dir: {e}"))?;
            let meta_json = serde_json::to_string(&ParallelPartsMeta {
                total_bytes,
                chunk_size,
                chunk_count,
            })
            .map_err(|e| format!("Failed encoding chunk meta: {e}"))?;
            fs::write(&meta_path, meta_json)
                .map_err(|e| format!("Failed writing chunk meta: {e}"))?;
        } else {
            // Remove any leftover incomplete .tmp files from a prior interrupted run while keeping .part chunks
            if let Ok(entries) = fs::read_dir(&pdir) {
                for entry in entries.flatten() {
                    if entry.file_name().to_string_lossy().ends_with(".tmp") {
                        let _ = fs::remove_file(entry.path());
                    }
                }
            }
        }

        let initial_saved = measure_parts_dir_bytes(&pdir);
        let next_idx = AtomicUsize::new(0);
        let workers_done = AtomicBool::new(false);
        let first_err: Mutex<Option<String>> = Mutex::new(None);
        let worker_count = max_workers.min(chunk_count).max(1);
        let started_at = Instant::now();

        std::thread::scope(|outer| {
            // Live speed & ETA monitor thread (exits cleanly when inner worker scope finishes)
            let pdir_mon = &pdir;
            let done_ref = &workers_done;
            outer.spawn(move || {
                while !done_ref.load(Ordering::Relaxed) {
                    let cur = measure_parts_dir_bytes(pdir_mon).min(total_bytes);
                    let elapsed_secs = started_at.elapsed().as_secs_f64().max(0.2);
                    let session_bytes = cur.saturating_sub(initial_saved);
                    let bps = (session_bytes as f64 / elapsed_secs) as u64;
                    let remaining = total_bytes.saturating_sub(cur);
                    let eta_secs = remaining.checked_div(bps);
                    let pct = cur
                        .saturating_mul(100)
                        .checked_div(total_bytes)
                        .unwrap_or(0)
                        .min(99) as u8;
                    on_progress(DownloadProgressInfo {
                        model_id: spec.id.to_string(),
                        phase: "downloading".into(),
                        downloaded_bytes: cur,
                        total_bytes,
                        pct,
                        bytes_per_sec: bps,
                        eta_secs,
                    });
                    std::thread::sleep(Duration::from_millis(250));
                }
            });

            std::thread::scope(|workers| {
                for _ in 0..worker_count {
                    let pdir_w = &pdir;
                    let idx_ref = &next_idx;
                    let err_ref = &first_err;
                    let eff_url = probe.effective_url.as_str();
                    workers.spawn(move || {
                        loop {
                            if cancel.load(Ordering::Relaxed) {
                                break;
                            }
                            if err_ref.lock().ok().is_some_and(|g| g.is_some()) {
                                break;
                            }
                            let idx = idx_ref.fetch_add(1, Ordering::Relaxed);
                            if idx >= chunk_count {
                                break;
                            }
                            let start = (idx as u64) * chunk_size;
                            let end = (start + chunk_size - 1).min(total_bytes - 1);
                            let expected_len = end - start + 1;
                            let part_file = pdir_w.join(format!("chunk-{idx:04}.part"));
                            if fs::metadata(&part_file).is_ok_and(|m| m.len() == expected_len) {
                                continue;
                            }
                            let tmp_file = pdir_w.join(format!("chunk-{idx:04}.tmp"));
                            let range_arg = format!("{start}-{end}");
                            let mut ok = false;
                            for _attempt in 0..3 {
                                if cancel.load(Ordering::Relaxed) {
                                    break;
                                }
                                let _ = fs::remove_file(&tmp_file);
                                let mut cmd = Command::new(curl_binary_path());
                                cmd.args([
                                    "-fsS",
                                    "--connect-timeout",
                                    "15",
                                    "--speed-limit",
                                    "1024",
                                    "--speed-time",
                                    "30",
                                    "-r",
                                    &range_arg,
                                    "-o",
                                ])
                                .arg(&tmp_file);
                                if require_https {
                                    cmd.args(["--proto", "=https", "--proto-redir", "=https"]);
                                }
                                cmd.arg(eff_url).stdout(Stdio::null()).stderr(Stdio::null());

                                let Ok(mut child) = cmd.spawn() else {
                                    break;
                                };
                                loop {
                                    if cancel.load(Ordering::Relaxed) {
                                        let _ = child.kill();
                                        let _ = child.wait();
                                        let _ = fs::remove_file(&tmp_file);
                                        return;
                                    }
                                    match child.try_wait() {
                                        Ok(Some(st)) => {
                                            if st.success()
                                                && fs::metadata(&tmp_file)
                                                    .is_ok_and(|m| m.len() == expected_len)
                                                && fs::rename(&tmp_file, &part_file).is_ok()
                                            {
                                                ok = true;
                                            }
                                            break;
                                        }
                                        Ok(None) => std::thread::sleep(Duration::from_millis(80)),
                                        Err(_) => {
                                            let _ = child.kill();
                                            let _ = child.wait();
                                            break;
                                        }
                                    }
                                }
                                if ok {
                                    break;
                                }
                                let _ = fs::remove_file(&tmp_file);
                            }
                            if !ok && !cancel.load(Ordering::Relaxed) {
                                if let Ok(mut g) = err_ref.lock()
                                    && g.is_none()
                                {
                                    *g = Some(format!(
                                        "Chunk {idx} did not finish after retries. Click Resume to continue from saved progress."
                                    ));
                                }
                                break;
                            }
                        }
                    });
                }
            });
            workers_done.store(true, Ordering::Relaxed);
        });

        if cancel.load(Ordering::Relaxed) {
            return Err("Download paused. Your completed chunks are saved on disk for instant resume.".into());
        }
        if let Ok(mut g) = first_err.lock()
            && let Some(err) = g.take()
        {
            return Err(err);
        }

        // Single-pass streaming assembly + format magic check + pinned SHA-256 verification
        let assembling_path = models_dir.join(format!("{}.assembling", spec.filename));
        let _ = fs::remove_file(&assembling_path);
        let out_file = File::create(&assembling_path)
            .map_err(|e| format!("Failed creating model output file: {e}"))?;
        let mut writer = BufWriter::with_capacity(512 * 1024, out_file);
        let mut hasher = Sha256::new();
        let mut written_total = 0u64;
        let mut magic = [0u8; 4];
        let mut magic_filled = 0usize;
        let mut buf = [0u8; 256 * 1024];

        for idx in 0..chunk_count {
            let part_file = pdir.join(format!("chunk-{idx:04}.part"));
            let mut reader = File::open(&part_file)
                .map_err(|e| format!("Missing downloaded chunk {idx}: {e}"))?;
            loop {
                let n = reader
                    .read(&mut buf)
                    .map_err(|e| format!("Error reading chunk {idx}: {e}"))?;
                if n == 0 {
                    break;
                }
                if magic_filled < 4 {
                    let take = (4 - magic_filled).min(n);
                    magic[magic_filled..magic_filled + take].copy_from_slice(&buf[..take]);
                    magic_filled += take;
                }
                hasher.update(&buf[..n]);
                writer
                    .write_all(&buf[..n])
                    .map_err(|e| format!("Error writing assembled model: {e}"))?;
                written_total = written_total.saturating_add(n as u64);
            }
            let pct = written_total
                .saturating_mul(100)
                .checked_div(total_bytes)
                .unwrap_or(100)
                .min(100) as u8;
            on_progress(DownloadProgressInfo {
                model_id: spec.id.to_string(),
                phase: "verifying".into(),
                downloaded_bytes: written_total,
                total_bytes,
                pct,
                bytes_per_sec: 0,
                eta_secs: None,
            });
        }
        writer
            .flush()
            .map_err(|e| format!("Error flushing assembled model: {e}"))?;
        drop(writer);

        if let Err(err) = validate_magic_and_size(&magic, magic_filled, written_total, spec) {
            let _ = fs::remove_file(&assembling_path);
            let _ = fs::remove_dir_all(&pdir);
            return Err(err);
        }
        let sha = hex::encode(hasher.finalize());
        if !spec.expected_sha256.is_empty() && !sha.eq_ignore_ascii_case(spec.expected_sha256) {
            let _ = fs::remove_file(&assembling_path);
            let _ = fs::remove_dir_all(&pdir);
            return Err(format!(
                "Pinned SHA-256 verification failed for {} (expected {}, got {}). Refusing to load untrusted weights.",
                spec.display_name,
                &spec.expected_sha256[..12.min(spec.expected_sha256.len())],
                &sha[..12.min(sha.len())]
            ));
        }

        fs::rename(&assembling_path, &final_path)
            .map_err(|e| format!("Failed finalizing verified model file: {e}"))?;
        write_model_sha_sidecar(models_dir, spec, &sha)?;
        let _ = fs::remove_dir_all(&pdir);
        return Ok(sha);
    }

    // Resumable single-stream fallback when a server does not advertise Accept-Ranges: bytes
    let part_path = models_dir.join(format!("{}.part", spec.filename));
    let initial_saved = fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
    let started_at = Instant::now();
    let mut cmd = Command::new(curl_binary_path());
    cmd.args(["-fsSL", "-C", "-", "--retry", "2", "--connect-timeout", "20", "-o"])
        .arg(&part_path);
    if require_https {
        cmd.args(["--proto", "=https", "--proto-redir", "=https"]);
    }
    cmd.arg(&probe.effective_url)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Could not start download helper (curl): {e}"))?;

    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Download paused. Partial file saved on disk for resume.".into());
        }
        let downloaded = fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
        let elapsed_secs = started_at.elapsed().as_secs_f64().max(0.2);
        let session_bytes = downloaded.saturating_sub(initial_saved);
        let bps = (session_bytes as f64 / elapsed_secs) as u64;
        let remaining = total_bytes.saturating_sub(downloaded);
        let eta_secs = remaining.checked_div(bps);
        let pct = downloaded
            .saturating_mul(100)
            .checked_div(total_bytes)
            .unwrap_or(0)
            .min(99) as u8;
        on_progress(DownloadProgressInfo {
            model_id: spec.id.to_string(),
            phase: "downloading".into(),
            downloaded_bytes: downloaded,
            total_bytes,
            pct,
            bytes_per_sec: bps,
            eta_secs,
        });
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return Err(
                        "Download did not finish. Partial progress was kept; click Resume to try again."
                            .into(),
                    );
                }
                break;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(250)),
            Err(e) => {
                let _ = child.kill();
                return Err(format!("Download monitor failed: {e}"));
            }
        }
    }

    on_progress(DownloadProgressInfo {
        model_id: spec.id.to_string(),
        phase: "verifying".into(),
        downloaded_bytes: total_bytes,
        total_bytes,
        pct: 50,
        bytes_per_sec: 0,
        eta_secs: None,
    });
    let sha = verify_downloaded_model_against_pin(&part_path, spec).inspect_err(|_| {
        let _ = fs::remove_file(&part_path);
    })?;
    fs::rename(&part_path, &final_path)
        .map_err(|e| format!("Failed finalizing model file: {e}"))?;
    write_model_sha_sidecar(models_dir, spec, &sha)?;
    Ok(sha)
}

fn validate_magic_and_size(
    magic: &[u8; 4],
    magic_filled: usize,
    written_total: u64,
    spec: &CuratedModelSpec,
) -> Result<(), String> {
    if written_total < spec.min_valid_bytes {
        return Err(format!(
            "Downloaded model file is unexpectedly small ({written_total} bytes; expected >= {} bytes).",
            spec.min_valid_bytes
        ));
    }
    if magic_filled < 4 {
        return Err("Downloaded model header is truncated.".into());
    }
    match spec.kind {
        ModelKind::ChatLlm if magic != b"GGUF" => {
            Err("Downloaded file is not a valid GGUF model (header mismatch).".into())
        }
        ModelKind::SpeechToText if magic != b"lmgg" && magic != b"ggml" => {
            Err("Downloaded file is not a valid Whisper GGML model (header mismatch).".into())
        }
        _ => Ok(()),
    }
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
        assert_eq!(recommended_chat_model_id(16), "qwen3-4b-q4");
        assert_eq!(recommended_chat_model_id(24), "qwen3-8b-q4");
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

    #[test]
    fn parallel_range_downloader_resumes_preserved_chunks_and_verifies_single_pass_sha256() {
        use std::io::BufRead;
        use std::net::TcpListener;
        use std::sync::Arc;

        // Build a synthetic 256 KiB GGUF file across 8 x 32 KiB chunks
        let mut payload = vec![0u8; 256 * 1024];
        payload[..4].copy_from_slice(b"GGUF");
        for (i, b) in payload[4..].iter_mut().enumerate() {
            *b = ((i * 31 + 7) & 0xFF) as u8;
        }
        let expected_sha = hex::encode(Sha256::digest(&payload));
        let expected_sha_static: &'static str = Box::leak(expected_sha.clone().into_boxed_str());

        let payload_arc = Arc::new(payload.clone());
        let range_requests = Arc::new(AtomicUsize::new(0));
        let shutdown = Arc::new(AtomicBool::new(false));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();

        let p_srv = payload_arc.clone();
        let req_cnt = range_requests.clone();
        let sd_srv = shutdown.clone();
        let srv = std::thread::spawn(move || {
            while !sd_srv.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let data = p_srv.clone();
                        let rc = req_cnt.clone();
                        std::thread::spawn(move || {
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                            let mut reader = BufReader::new(stream.try_clone().unwrap());
                            let mut first = String::new();
                            if reader.read_line(&mut first).unwrap_or(0) == 0 {
                                return;
                            }
                            let is_head = first.starts_with("HEAD ");
                            let mut range_hdr: Option<(usize, usize)> = None;
                            loop {
                                let mut line = String::new();
                                if reader.read_line(&mut line).unwrap_or(0) == 0
                                    || line == "\r\n"
                                    || line == "\n"
                                {
                                    break;
                                }
                                if let Some(rest) = line.to_ascii_lowercase().strip_prefix("range: bytes=")
                                    && let Some((a, b)) = rest.trim().split_once('-')
                                    && let (Ok(s), Ok(e)) = (a.parse::<usize>(), b.parse::<usize>())
                                {
                                    range_hdr = Some((s, e.min(data.len() - 1)));
                                }
                            }
                            if is_head {
                                let resp = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                                    data.len()
                                );
                                let _ = stream.write_all(resp.as_bytes());
                            } else if let Some((s, e)) = range_hdr {
                                rc.fetch_add(1, Ordering::Relaxed);
                                let slice = &data[s..=e];
                                let resp = format!(
                                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {s}-{e}/{}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                                    data.len(),
                                    slice.len()
                                );
                                let _ = stream.write_all(resp.as_bytes());
                                let _ = stream.write_all(slice);
                            } else {
                                let resp = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    data.len()
                                );
                                let _ = stream.write_all(resp.as_bytes());
                                let _ = stream.write_all(&data);
                            }
                        });
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });

        let dir = tempdir().unwrap();
        let test_spec = CuratedModelSpec {
            id: "test-parallel-gguf",
            display_name: "Test Parallel GGUF",
            tagline: "test",
            kind: ModelKind::ChatLlm,
            filename: "test-parallel.gguf",
            download_url: "https://example.invalid/unused",
            expected_sha256: expected_sha_static,
            min_ram_gb: 8,
            approx_bytes: payload.len() as u64,
            min_valid_bytes: 1024,
            recommended: false,
        };

        // Pre-seed 3 completed chunks (chunks 0, 1, 2) to prove resume skips already-saved chunks!
        let pdir = model_parts_dir(dir.path(), test_spec.id);
        fs::create_dir_all(&pdir).unwrap();
        fs::write(
            pdir.join("meta.json"),
            serde_json::to_string(&ParallelPartsMeta {
                total_bytes: payload.len() as u64,
                chunk_size: 32 * 1024,
                chunk_count: 8,
            })
            .unwrap(),
        )
        .unwrap();
        for idx in 0..3 {
            fs::write(
                pdir.join(format!("chunk-{idx:04}.part")),
                &payload[idx * 32 * 1024..(idx + 1) * 32 * 1024],
            )
            .unwrap();
        }
        assert_eq!(partial_downloaded_bytes(dir.path(), &test_spec), 3 * 32 * 1024);

        let url = format!("http://127.0.0.1:{port}/test-parallel.gguf");
        let cancel = AtomicBool::new(false);
        let saw_verifying = AtomicBool::new(false);
        let got_sha = download_model_parallel_resumable_inner(
            dir.path(),
            &test_spec,
            &url,
            false,
            32 * 1024,
            4,
            &cancel,
            &|ev| {
                if ev.phase == "verifying" {
                    saw_verifying.store(true, Ordering::Relaxed);
                }
            },
        )
        .unwrap();

        shutdown.store(true, Ordering::Relaxed);
        let _ = srv.join();

        assert_eq!(got_sha, expected_sha);
        assert!(saw_verifying.load(Ordering::Relaxed));
        // Only the 5 missing chunks (3..8) should have been fetched over HTTP!
        assert_eq!(range_requests.load(Ordering::Relaxed), 5);
        assert!(!pdir.exists(), "chunk staging dir should be cleaned after assembly");
        assert_eq!(fs::read(model_file_path(dir.path(), &test_spec)).unwrap(), payload);
    }

    #[test]
    fn curated_models_pin_immutable_commit_shas_and_valid_sha256() {
        assert!(!CURATED_MODELS.is_empty());
        for spec in CURATED_MODELS {
            assert!(
                !spec.download_url.contains("/resolve/main/"),
                "Model {} must pin an immutable commit SHA, not /resolve/main/",
                spec.id
            );
            let after_resolve = spec
                .download_url
                .split("/resolve/")
                .nth(1)
                .expect("expected /resolve/<commit>/ in curated URL");
            let commit_sha = after_resolve
                .split('/')
                .next()
                .expect("expected commit hash segment");
            assert_eq!(
                commit_sha.len(),
                40,
                "Model {} commit SHA must be 40 hex chars, got {}",
                spec.id,
                commit_sha
            );
            assert!(
                commit_sha.chars().all(|c| c.is_ascii_hexdigit()),
                "Model {} commit SHA must be hex: {}",
                spec.id,
                commit_sha
            );
            assert_eq!(
                spec.expected_sha256.len(),
                64,
                "Model {} expected_sha256 must be 64 hex chars",
                spec.id
            );
            assert!(
                spec.expected_sha256.chars().all(|c| c.is_ascii_hexdigit()),
                "Model {} expected_sha256 must be hex",
                spec.id
            );
        }
    }
}
