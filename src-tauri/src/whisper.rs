use crate::model::{parse_srt, CaptionItem};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Instant;
use tokio::process::Command as AsyncCommand;
use uuid::Uuid;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhisperModelInfo {
    pub name: String,
    pub path: String,
    pub size_mb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhisperInfo {
    pub cli_path: Option<String>,
    pub models_dir: String,
    pub models: Vec<WhisperModelInfo>,
    pub ready: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscribeRequest {
    #[serde(alias = "clip_id")]
    pub clip_id: Option<String>,
    #[serde(alias = "asset_id")]
    pub asset_id: Option<String>,
    pub language: Option<String>,
    pub model: Option<String>,
    #[serde(alias = "replace_existing")]
    pub replace_existing: Option<bool>,
    #[serde(alias = "max_len")]
    pub max_len: Option<u32>,
    pub prompt: Option<String>,
}

pub fn whisper_root_dir() -> PathBuf {
    let dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("CutRoom")
        .join("whisper");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn whisper_models_dir() -> PathBuf {
    if let Ok(env_dir) = std::env::var("CUTROOM_WHISPER_MODELS") {
        let p = PathBuf::from(env_dir);
        if p.exists() {
            return p;
        }
    }
    let dir = whisper_root_dir().join("models");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn find_whisper_cli() -> Option<PathBuf> {
    if let Ok(val) = std::env::var("CUTROOM_WHISPER") {
        let p = PathBuf::from(val);
        if p.exists() {
            return Some(p);
        }
    }

    let names: &[&str] = if cfg!(windows) {
        &["whisper-cli.exe", "whisper.exe", "main.exe"]
    } else {
        &["whisper-cli", "whisper", "main"]
    };

    let mut search_dirs: Vec<PathBuf> = Vec::new();
    let root = whisper_root_dir();
    search_dirs.push(root.join("bin"));
    search_dirs.push(root.join("bin").join("Release"));
    search_dirs.push(root.clone());

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            search_dirs.push(dir.join("whisper"));
            search_dirs.push(dir.join("whisper").join("bin"));
            search_dirs.push(dir.join("binaries").join("whisper"));
            search_dirs.push(dir.to_path_buf());
        }
    }

    // Check local directories first
    for dir in &search_dirs {
        for name in names {
            let candidate = dir.join(name);
            if candidate.exists() {
                return Some(candidate);
            }
        }
        // Also scan 1 subfolder deep inside extracted release zip
        if let Ok(entries) = std::fs::read_dir(dir) {
            for ent in entries.flatten() {
                let p = ent.path();
                if p.is_dir() {
                    for name in names {
                        let sub = p.join(name);
                        if sub.exists() {
                            return Some(sub);
                        }
                    }
                }
            }
        }
    }

    // Fallback to PATH (prefer whisper-cli to avoid random main.exe collisions)
    let path_names: &[&str] = if cfg!(windows) {
        &["whisper-cli.exe"]
    } else {
        &["whisper-cli"]
    };
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in path_names {
                let candidate = dir.join(name);
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
    }

    None
}

fn scan_models(models_dir: &Path) -> Vec<WhisperModelInfo> {
    let mut found = Vec::new();
    let mut dirs_to_check = vec![models_dir.to_path_buf()];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            dirs_to_check.push(dir.join("whisper").join("models"));
        }
    }

    let mut seen = std::collections::HashSet::new();
    for d in dirs_to_check {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for ent in entries.flatten() {
            let path = ent.path();
            if !path.is_file() {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase());
            if ext.as_deref() != Some("bin") {
                continue;
            }
            let Ok(meta) = ent.metadata() else {
                continue;
            };
            // Skip tiny non-model stub files (< 10 MB)
            if meta.len() < 10 * 1024 * 1024 {
                continue;
            }
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("model.bin")
                .to_string();
            if !seen.insert(name.clone()) {
                continue;
            }
            found.push(WhisperModelInfo {
                name,
                path: path.to_string_lossy().to_string(),
                size_mb: ((meta.len() as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0,
            });
        }
    }

    // Prefer turbo / small / base / tiny ordering for convenient defaults
    fn model_rank(name: &str) -> u8 {
        let n = name.to_ascii_lowercase();
        if n.contains("turbo") {
            0
        } else if n.contains("small") {
            1
        } else if n.contains("base") {
            2
        } else if n.contains("medium") {
            3
        } else if n.contains("tiny") {
            4
        } else {
            5
        }
    }
    found.sort_by(|a, b| model_rank(&a.name).cmp(&model_rank(&b.name)).then(a.name.cmp(&b.name)));
    found
}

pub fn detect_whisper() -> WhisperInfo {
    let models_dir = whisper_models_dir();
    let cli = find_whisper_cli();
    let models = scan_models(&models_dir);
    let ready = cli.is_some() && !models.is_empty();
    WhisperInfo {
        cli_path: cli.map(|p| p.to_string_lossy().to_string()),
        models_dir: models_dir.to_string_lossy().to_string(),
        models,
        ready,
    }
}

pub fn resolve_model_path(info: &WhisperInfo, hint: Option<&str>) -> Option<WhisperModelInfo> {
    if let Some(h) = hint.filter(|s| !s.trim().is_empty()) {
        let low = h.trim().to_ascii_lowercase();
        let direct = PathBuf::from(h.trim());
        if direct.exists() && direct.is_file() {
            let sz = std::fs::metadata(&direct).map(|m| m.len()).unwrap_or(0);
            return Some(WhisperModelInfo {
                name: direct
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("custom.bin")
                    .to_string(),
                path: direct.to_string_lossy().to_string(),
                size_mb: ((sz as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0,
            });
        }
        if let Some(m) = info.models.iter().find(|m| {
            let mn = m.name.to_ascii_lowercase();
            mn == low || mn.contains(&low)
        }) {
            return Some(m.clone());
        }
    }
    info.models.first().cloned()
}

pub struct TranscribeResult {
    pub captions: Vec<CaptionItem>,
    pub model_name: String,
    pub language: String,
    pub elapsed_secs: f64,
}

/// Extracts 16kHz mono PCM WAV from the given media slice via FFmpeg and runs local `whisper-cli`
/// to generate exact timestamped captions aligned to `timeline_offset`.
pub async fn transcribe_media_local(
    ffmpeg_path: &str,
    media_path: &str,
    source_start: f64,
    clip_duration: Option<f64>,
    timeline_offset: f64,
    language: Option<&str>,
    model_hint: Option<&str>,
    max_len: Option<u32>,
    prompt: Option<&str>,
) -> Result<TranscribeResult, String> {
    let t0 = Instant::now();
    let info = detect_whisper();
    let cli_path = info.cli_path.clone().ok_or_else(|| {
        format!(
            "Local whisper.cpp CLI not found. Run scripts/download-whisper.ps1 or place whisper-cli.exe in {}",
            whisper_root_dir().join("bin").display()
        )
    })?;
    let model = resolve_model_path(&info, model_hint).ok_or_else(|| {
        format!(
            "No GGML Whisper model (.bin) found in {}. Run scripts/download-whisper.ps1 to download one.",
            info.models_dir
        )
    })?;

    if !Path::new(media_path).exists() {
        return Err(format!("Media file not found on disk: {media_path}"));
    }

    let tmp_dir = std::env::temp_dir().join("cutroom_whisper");
    let _ = std::fs::create_dir_all(&tmp_dir);
    let job_uid = Uuid::new_v4().to_string();
    let wav_path = tmp_dir.join(format!("in_{job_uid}.wav"));
    let out_base = tmp_dir.join(format!("out_{job_uid}"));
    let srt_path = tmp_dir.join(format!("out_{job_uid}.srt"));

    // Step 1: Extract clean 16kHz mono PCM WAV via FFmpeg
    let mut ff = AsyncCommand::new(ffmpeg_path);
    #[cfg(windows)]
    ff.creation_flags(CREATE_NO_WINDOW);
    ff.arg("-y").arg("-v").arg("error");
    if source_start > 0.01 {
        ff.arg("-ss").arg(format!("{source_start:.3}"));
    }
    ff.arg("-i").arg(media_path);
    if let Some(d) = clip_duration {
        if d > 0.05 {
            ff.arg("-t").arg(format!("{d:.3}"));
        }
    }
    ff.args(["-vn", "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le"])
        .arg(&wav_path);

    let ff_out = ff
        .output()
        .await
        .map_err(|e| format!("Failed to launch FFmpeg for audio extraction: {e}"))?;
    if !ff_out.status.success() {
        let _ = std::fs::remove_file(&wav_path);
        return Err(format!(
            "FFmpeg audio extraction failed: {}",
            String::from_utf8_lossy(&ff_out.stderr).trim()
        ));
    }

    // Step 2: Run local whisper-cli.exe to generate UTF-8 SRT
    let lang = language
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "auto".to_string());

    let mut wh = AsyncCommand::new(&cli_path);
    #[cfg(windows)]
    wh.creation_flags(CREATE_NO_WINDOW);
    if let Some(cli_parent) = Path::new(&cli_path).parent() {
        wh.current_dir(cli_parent);
    }
    wh.arg("-m")
        .arg(&model.path)
        .arg("-f")
        .arg(&wav_path)
        .arg("-l")
        .arg(&lang)
        .arg("-osrt")
        .arg("-of")
        .arg(&out_base)
        .arg("--no-prints");

    if let Some(ml) = max_len.filter(|&v| v >= 8 && v <= 120) {
        wh.arg("-ml").arg(ml.to_string()).arg("-sow");
    }

    if let Some(p) = prompt.filter(|s| !s.trim().is_empty()) {
        wh.arg("--prompt").arg(p.trim());
    } else if lang == "zh" {
        wh.arg("--prompt")
            .arg("以下是简体中文普通话字幕，句子自然清晰。");
    }

    let wh_out = wh
        .output()
        .await
        .map_err(|e| format!("Failed to launch whisper.cpp CLI: {e}"))?;

    let _ = std::fs::remove_file(&wav_path);

    if !wh_out.status.success() {
        let _ = std::fs::remove_file(&srt_path);
        return Err(format!(
            "whisper.cpp failed: {}",
            String::from_utf8_lossy(&wh_out.stderr).trim()
        ));
    }

    let srt_content = std::fs::read_to_string(&srt_path).map_err(|e| {
        format!("whisper.cpp finished but SRT output was missing ({}): {e}", srt_path.display())
    })?;
    let _ = std::fs::remove_file(&srt_path);

    let mut parsed = parse_srt(&srt_content);
    let offset = timeline_offset.max(0.0);
    for cap in &mut parsed {
        cap.start = ((cap.start + offset) * 1000.0).round() / 1000.0;
        cap.end = ((cap.end + offset) * 1000.0).round() / 1000.0;
        cap.text = cap.text.replace('\n', " ").trim().to_string();
    }
    parsed.retain(|c| !c.text.is_empty() && c.end > c.start);

    Ok(TranscribeResult {
        captions: parsed,
        model_name: model.name,
        language: lang,
        elapsed_secs: t0.elapsed().as_secs_f64(),
    })
}
