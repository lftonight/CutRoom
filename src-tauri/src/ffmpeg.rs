use crate::fonts::{custom_fonts_dir, resolve_font, FontInfo};
use crate::model::{
    built_in_looks, CaptionItem, CaptionStyle, Clip, ClipKind, ClipMotion, ColorGrade,
    ExportRequest, MaskShape, MediaAsset, MediaKind, MotionPreset, Project, RuntimeInfo,
    TextAnimation, TrackKind, ZoomMove,
};
use anyhow::{anyhow, Context, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command as AsyncCommand;
use uuid::Uuid;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn apply_no_window_sync(cmd: &mut Command) {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
}

fn apply_no_window_async(cmd: &mut AsyncCommand) {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
}

pub fn cache_dir() -> PathBuf {
    let base = crate::model::local_data_root()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("CutRoom")
        .join("cache");
    let _ = std::fs::create_dir_all(&base);
    base
}

pub fn find_binary(name: &str) -> Option<PathBuf> {
    let env_key = format!("CUTROOM_{}", name.to_uppercase());
    if let Ok(val) = std::env::var(&env_key) {
        let p = PathBuf::from(val);
        if p.exists() {
            return Some(p);
        }
    }

    let exe_name = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [
                dir.join(&exe_name),
                dir.join("binaries").join(&exe_name),
                dir.join("ffmpeg").join(&exe_name),
            ] {
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
    }

    if let Some(home) = dirs::home_dir() {
        for candidate in [
            home.join(".workbuddy")
                .join("binaries")
                .join("ffmpeg")
                .join(&exe_name),
            home.join("ffmpeg").join("bin").join(&exe_name),
        ] {
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(&exe_name);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }

    None
}

pub fn detect_runtime(server_port: u16) -> RuntimeInfo {
    let ffmpeg = find_binary("ffmpeg");
    let ffprobe = find_binary("ffprobe").or_else(|| {
        ffmpeg.as_ref().and_then(|f| {
            let sib = f.with_file_name(if cfg!(windows) {
                "ffprobe.exe"
            } else {
                "ffprobe"
            });
            if sib.exists() {
                Some(sib)
            } else {
                None
            }
        })
    });

    let mut nvenc_h264 = false;
    let mut nvenc_hevc = false;
    let mut qsv_h264 = false;

    if let Some(ref ff) = ffmpeg {
        let mut cmd = Command::new(ff);
        apply_no_window_sync(&mut cmd);
        if let Ok(out) = cmd.args(["-hide_banner", "-encoders"]).output() {
            let txt = String::from_utf8_lossy(&out.stdout);
            nvenc_h264 = txt.contains("h264_nvenc");
            nvenc_hevc = txt.contains("hevc_nvenc");
            qsv_h264 = txt.contains("h264_qsv");
        }
    }

    RuntimeInfo {
        ffmpeg_path: ffmpeg.map(|p| p.to_string_lossy().to_string()),
        ffprobe_path: ffprobe.map(|p| p.to_string_lossy().to_string()),
        nvenc_h264,
        nvenc_hevc,
        qsv_h264,
        server_port,
        mcp_endpoint: format!("http://127.0.0.1:{server_port}/mcp"),
        mcp_tool_count: crate::mcp::mcp_tool_definitions().len(),
        media_base_url: format!("http://127.0.0.1:{server_port}"),
    }
}

fn parse_fps(raw: &str) -> f64 {
    if let Some((a, b)) = raw.split_once('/') {
        let num: f64 = a.parse().unwrap_or(0.0);
        let den: f64 = b.parse().unwrap_or(1.0);
        if den > 0.0 && num > 0.0 {
            return (num / den * 1000.0).round() / 1000.0;
        }
    }
    raw.parse::<f64>().unwrap_or(30.0)
}

fn is_image_ext(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "webp" | "bmp" | "tif" | "tiff" | "gif")
    )
}

// FFmpeg autorotates before filtering, as does HTML video. Store display
// dimensions so that subject analysis and the inspector use the same axes.
fn displayed_size(stream: &serde_json::Value) -> (u32, u32) {
    let w = stream["width"].as_u64().unwrap_or(0) as u32;
    let h = stream["height"].as_u64().unwrap_or(0) as u32;
    let rotation = stream["side_data_list"]
        .as_array()
        .and_then(|list| list.iter().find_map(|item| item["rotation"].as_f64()))
        .or_else(|| stream["tags"]["rotate"].as_str()?.parse::<f64>().ok())
        .unwrap_or(0.);
    if (rotation.rem_euclid(180.) - 90.).abs() < 0.01 { (h, w) } else { (w, h) }
}

pub async fn probe_and_index_media(
    ffmpeg: &str,
    ffprobe: &str,
    file_path: &str,
) -> Result<MediaAsset> {
    let path = PathBuf::from(file_path);
    if !path.exists() {
        return Err(anyhow!("File does not exist: {file_path}"));
    }

    let mut cmd = AsyncCommand::new(ffprobe);
    apply_no_window_async(&mut cmd);
    let out = cmd
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            file_path,
        ])
        .output()
        .await
        .context("Failed to execute ffprobe")?;

    if !out.status.success() {
        return Err(anyhow!(
            "ffprobe failed for {}: {}",
            file_path,
            String::from_utf8_lossy(&out.stderr)
        ));
    }

    let parsed: serde_json::Value =
        serde_json::from_slice(&out.stdout).context("Invalid ffprobe JSON")?;
    let streams = parsed["streams"].as_array().cloned().unwrap_or_default();
    let format_dur: f64 = parsed["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);

    let video_stream = streams.iter().find(|s| {
        s["codec_type"].as_str() == Some("video") && s["disposition"]["attached_pic"].as_i64() != Some(1)
    });
    let audio_stream = streams
        .iter()
        .find(|s| s["codec_type"].as_str() == Some("audio"));

    let image_ext = is_image_ext(&path);
    let kind = if image_ext {
        MediaKind::Image
    } else if video_stream.is_some() {
        MediaKind::Video
    } else if audio_stream.is_some() {
        MediaKind::Audio
    } else {
        return Err(anyhow!("Unsupported or empty media file: {file_path}"));
    };

    let (width, height) = video_stream.map(displayed_size).unwrap_or_default();
    let fps = video_stream
        .and_then(|s| {
            s["avg_frame_rate"]
                .as_str()
                .filter(|r| *r != "0/0")
                .or_else(|| s["r_frame_rate"].as_str())
        })
        .map(parse_fps)
        .unwrap_or(30.0);
    let codec = video_stream
        .or(audio_stream)
        .and_then(|s| s["codec_name"].as_str())
        .unwrap_or("unknown")
        .to_string();
    let audio_sample_rate = audio_stream
        .and_then(|s| s["sample_rate"].as_str())
        .and_then(|r| r.parse::<u32>().ok())
        .unwrap_or(48000);
    let duration = if kind == MediaKind::Image {
        5.0
    } else if format_dur > 0.01 {
        format_dur
    } else {
        video_stream
            .or(audio_stream)
            .and_then(|s| s["duration"].as_str())
            .and_then(|d| d.parse::<f64>().ok())
            .unwrap_or(5.0)
    };

    let id = Uuid::new_v4().to_string();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "Media".to_string());

    let thumb_path = if matches!(kind, MediaKind::Video | MediaKind::Image) {
        let thumb_file = cache_dir().join(format!("thumb_{id}.jpg"));
        let seek_t = if kind == MediaKind::Video {
            (duration * 0.15).min(2.0).max(0.0)
        } else {
            0.0
        };
        let mut tcmd = AsyncCommand::new(ffmpeg);
        apply_no_window_async(&mut tcmd);
        let status = tcmd
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-ss",
                &format!("{seek_t:.3}"),
                "-i",
                file_path,
                "-frames:v",
                "1",
                "-vf",
                "scale='min(320,iw)':-2",
                "-q:v",
                "5",
                &thumb_file.to_string_lossy(),
            ])
            .status()
            .await;
        if status.map(|s| s.success()).unwrap_or(false) && thumb_file.exists() {
            Some(thumb_file.to_string_lossy().to_string())
        } else {
            None
        }
    } else {
        None
    };

    let has_audio = audio_stream.is_some();
    let waveform = if has_audio {
        extract_waveform(ffmpeg, file_path, 160)
            .await
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    Ok(MediaAsset {
        id,
        name,
        path: file_path.to_string(),
        kind,
        duration,
        width,
        height,
        fps,
        has_audio,
        audio_sample_rate,
        codec,
        notes: None,
        thumb_path,
        waveform,
    })
}

pub async fn extract_waveform(ffmpeg: &str, file_path: &str, bins: usize) -> Result<Vec<f32>> {
    let mut cmd = AsyncCommand::new(ffmpeg);
    apply_no_window_async(&mut cmd);
    let out = cmd
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            file_path,
            "-vn",
            "-ac",
            "1",
            "-ar",
            "2000",
            "-f",
            "f32le",
            "pipe:1",
        ])
        .output()
        .await?;

    if !out.status.success() || out.stdout.len() < 8 {
        return Ok(Vec::new());
    }

    let sample_count = out.stdout.len() / 4;
    if sample_count == 0 {
        return Ok(Vec::new());
    }
    let samples: Vec<f32> = out
        .stdout
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]).abs())
        .collect();

    let chunk = (samples.len() / bins.max(1)).max(1);
    let mut peaks = Vec::with_capacity(bins);
    let mut global_max = 0.001_f32;
    for i in 0..bins {
        let start = i * chunk;
        if start >= samples.len() {
            peaks.push(0.0);
            continue;
        }
        let end = ((i + 1) * chunk).min(samples.len());
        let p = samples[start..end]
            .iter()
            .copied()
            .fold(0.0_f32, f32::max);
        if p > global_max {
            global_max = p;
        }
        peaks.push(p);
    }
    for p in &mut peaks {
        *p = (*p / global_max).clamp(0.0, 1.0);
    }
    Ok(peaks)
}

pub async fn extract_frame_jpeg(
    ffmpeg: &str,
    file_path: &str,
    time_sec: f64,
    max_dim: u32,
) -> Result<Vec<u8>> {
    let mut cmd = AsyncCommand::new(ffmpeg);
    apply_no_window_async(&mut cmd);
    let scale = format!("scale=w={max_dim}:h={max_dim}:force_original_aspect_ratio=decrease");
    let out = cmd
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &format!("{:.3}", time_sec.max(0.0)),
            "-i",
            file_path,
            "-frames:v",
            "1",
            "-vf",
            &scale,
            "-f",
            "image2pipe",
            "-vcodec",
            "mjpeg",
            "-strict",
            "-1",
            "-q:v",
            "4",
            "pipe:1",
        ])
        .output()
        .await?;

    if !out.status.success() || out.stdout.is_empty() {
        return Err(anyhow!(
            "Failed to extract frame: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(out.stdout)
}

pub async fn build_contact_sheet_jpeg(
    ffmpeg: &str,
    asset: &MediaAsset,
    frames: usize,
) -> Result<Vec<u8>> {
    if asset.kind == MediaKind::Image {
        return extract_frame_jpeg(ffmpeg, &asset.path, 0.0, 768).await;
    }
    let count = frames.clamp(1, 12);
    let cols = if count <= 2 { count } else { 3 };
    let rows = (count + cols - 1) / cols;
    let fps_expr = (count as f64 / asset.duration.max(0.5)).max(0.05);
    let vf = format!(
        "fps={fps_expr:.4},scale=320:-2,drawtext=text='%{{pts\\:hms}}':x=8:y=8:fontsize=18:fontcolor=white:box=1:boxcolor=black@0.65:boxborderw=4,tile={cols}x{rows}"
    );
    let mut cmd = AsyncCommand::new(ffmpeg);
    apply_no_window_async(&mut cmd);
    let out = cmd
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            &asset.path,
            "-frames:v",
            "1",
            "-vf",
            &vf,
            "-f",
            "image2pipe",
            "-vcodec",
            "mjpeg",
            "-strict",
            "-1",
            "-q:v",
            "4",
            "pipe:1",
        ])
        .output()
        .await?;

    if !out.status.success() || out.stdout.is_empty() {
        let vf_plain = format!("fps={fps_expr:.4},scale=320:-2,tile={cols}x{rows}");
        let mut cmd2 = AsyncCommand::new(ffmpeg);
        apply_no_window_async(&mut cmd2);
        let out2 = cmd2
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-i",
                &asset.path,
                "-frames:v",
                "1",
                "-vf",
                &vf_plain,
                "-f",
                "image2pipe",
                "-vcodec",
                "mjpeg",
                "-strict",
                "-1",
                "-q:v",
                "4",
                "pipe:1",
            ])
            .output()
            .await?;
        if !out2.status.success() || out2.stdout.is_empty() {
            return extract_frame_jpeg(ffmpeg, &asset.path, asset.duration * 0.25, 640).await;
        }
        return Ok(out2.stdout);
    }
    Ok(out.stdout)
}

fn resolve_effective_grade(grade: &ColorGrade) -> ColorGrade {
    let mut eff = grade.clone();
    if let Some(ref look_name) = grade.look {
        if let Some((_, _, preset)) = built_in_looks()
            .into_iter()
            .find(|(n, _, _)| n.eq_ignore_ascii_case(look_name))
        {
            let k = grade.look_intensity.clamp(0.0, 1.0);
            eff.exposure += preset.exposure * k;
            eff.contrast += preset.contrast * k;
            eff.saturation += preset.saturation * k;
            eff.temperature += preset.temperature * k;
            eff.tint += preset.tint * k;
        }
    }
    eff
}

fn color_grade_filter(grade: &ColorGrade) -> Option<String> {
    if !grade.enabled {
        return None;
    }
    let g = resolve_effective_grade(grade);
    let mut parts = Vec::new();
    let brightness = (g.exposure * 0.16).clamp(-0.5, 0.5);
    let contrast = (1.0 + g.contrast / 100.0).clamp(0.2, 2.5);
    let saturation = (1.0 + g.saturation / 100.0).clamp(0.0, 3.0);
    if brightness.abs() > 0.002
        || (contrast - 1.0).abs() > 0.002
        || (saturation - 1.0).abs() > 0.002
    {
        parts.push(format!(
            "eq=brightness={brightness:.3}:contrast={contrast:.3}:saturation={saturation:.3}"
        ));
    }
    let temp = (g.temperature / 100.0 * 0.35).clamp(-0.35, 0.35);
    let tint = (g.tint / 100.0 * 0.25).clamp(-0.25, 0.25);
    if temp.abs() > 0.002 || tint.abs() > 0.002 {
        let rs = temp;
        let bs = -temp;
        let gs = -tint;
        parts.push(format!(
            "colorbalance=rm={rs:.3}:gm={gs:.3}:bm={bs:.3}:rh={rs:.3}:bh={bs:.3}"
        ));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(","))
    }
}

/// Builds smooth per-frame dynamic ZoomMove filter using `scale=eval=frame` + `crop`.
/// Evaluated at clip-local time `t` (starting at 0 when `clip_trim_offset` is subtracted).
fn build_zoom_move_filter(
    zooms: &[ZoomMove],
    base_w: u32,
    base_h: u32,
    clip_trim_offset: f64,
) -> Option<String> {
    if zooms.is_empty() {
        return None;
    }

    let mut zoom_terms = Vec::new();
    let mut fx_terms = Vec::new();
    let mut fy_terms = Vec::new();
    let mut active_terms = Vec::new();

    for z in zooms {
        let s = (z.start - clip_trim_offset).max(0.0);
        let e = z.start + z.duration - clip_trim_offset;
        if e <= 0.05 {
            continue;
        }
        let dur = (e - s).max(0.1);
        let ea = z.ease.clamp(0.05, dur * 0.48);
        let hold_s = s + ea;
        let hold_e = (e - ea).max(hold_s);
        let extra = (z.scale - 1.0).max(0.01);

        // Smoothstep ramp-in, flat hold, smoothstep ramp-out
        let k_in = format!(
            "between(t,{s:.3},{hold_s:.3})*(pow((t-{s:.3})/{ea:.3},2)*(3-2*(t-{s:.3})/{ea:.3}))"
        );
        let k_hold = format!("between(t,{hold_s:.3},{hold_e:.3})");
        let k_out = format!(
            "between(t,{hold_e:.3},{e:.3})*(pow(({e:.3}-t)/{ea:.3},2)*(3-2*({e:.3}-t)/{ea:.3}))"
        );
        let k = format!("({k_in}+{k_hold}+{k_out})");
        zoom_terms.push(format!("{extra:.4}*{k}"));

        let act = format!("between(t,{s:.3},{e:.3})");
        fx_terms.push(format!("{act}*{:.4}", z.focus_x.clamp(0.0, 1.0)));
        fy_terms.push(format!("{act}*{:.4}", z.focus_y.clamp(0.0, 1.0)));
        active_terms.push(act);
    }

    if zoom_terms.is_empty() {
        return None;
    }

    let z_expr = format!("(1+{})", zoom_terms.join("+"));
    let active_sum = active_terms.join("+");
    let fx_expr = format!("if(gt({active_sum},0),({}),0.5)", fx_terms.join("+"));
    let fy_expr = format!("if(gt({active_sum},0),({}),0.5)", fy_terms.join("+"));

    Some(format!(
        "format=rgba,scale=w='max({base_w},round({base_w}*{z_expr}))':h='max({base_h},round({base_h}*{z_expr}))':eval=frame:flags=lanczos,crop=w={base_w}:h={base_h}:x='clip((iw-{base_w})*({fx_expr}),0,iw-{base_w})':y='clip((ih-{base_h})*({fy_expr}),0,ih-{base_h})'"
    ))
}

/// Builds per-frame FFmpeg camera motion filter for the 15 active MotionPresets.
/// Matches `evaluateMotionAt()` in `src/types.ts` so live preview and NVENC export stay 1:1.
fn build_motion_filter(
    motion: &ClipMotion,
    base_w: u32,
    base_h: u32,
    clip_dur: f64,
    clip_trim_offset: f64,
) -> Option<String> {
    if motion.preset == MotionPreset::None {
        return None;
    }
    let k = motion.intensity.clamp(0.2, 2.0);
    let spd = motion.speed.clamp(0.5, 2.0);
    let d = clip_dur.max(0.15);
    // Clip-local time accounting for any range-export trim offset
    let t = if clip_trim_offset > 1e-4 {
        format!("(t+{clip_trim_offset:.4})")
    } else {
        "t".to_string()
    };
    let p = format!("min(1,{t}/{d:.4})");

    let make_sc = |z_expr: String, x_frac: String, y_frac: String| -> String {
        format!(
            "format=rgba,scale=w='max({base_w},round({base_w}*max(1,{z_expr})))':h='max({base_h},round({base_h}*max(1,{z_expr})))':eval=frame:flags=lanczos,crop=w={base_w}:h={base_h}:x='clip((iw-{base_w})*({x_frac}),0,iw-{base_w})':y='clip((ih-{base_h})*({y_frac}),0,ih-{base_h})'"
        )
    };

    match motion.preset {
        MotionPreset::None => None,
        MotionPreset::KenBurnsIn => {
            let amp = 0.18 * k;
            Some(make_sc(format!("1+{amp:.4}*{p}"), "0.5".into(), "0.5".into()))
        }
        MotionPreset::KenBurnsOut => {
            let amp = 0.18 * k;
            Some(make_sc(
                format!("1+{amp:.4}*(1-{p})"),
                "0.5".into(),
                "0.5".into(),
            ))
        }
        MotionPreset::DramaticPush => {
            let amp = 0.32 * k;
            Some(make_sc(
                format!("1+{amp:.4}*pow({p},2)*(3-2*{p})"),
                "0.5".into(),
                "0.5".into(),
            ))
        }
        MotionPreset::PanLeft => {
            let z = 1.0 + 0.16 * k;
            Some(make_sc(format!("{z:.4}"), format!("1-{p}"), "0.5".into()))
        }
        MotionPreset::PanRight => {
            let z = 1.0 + 0.16 * k;
            Some(make_sc(format!("{z:.4}"), p, "0.5".into()))
        }
        MotionPreset::PanUp => {
            let z = 1.0 + 0.16 * k;
            Some(make_sc(format!("{z:.4}"), "0.5".into(), format!("1-{p}")))
        }
        MotionPreset::PanDown => {
            let z = 1.0 + 0.16 * k;
            Some(make_sc(format!("{z:.4}"), "0.5".into(), p))
        }
        MotionPreset::Handheld => {
            let z = 1.0 + 0.08 * k;
            let xf = format!(
                "0.5+0.36*sin({t}*{:.3})+0.14*sin({t}*{:.3})",
                2.1 * spd,
                5.3 * spd
            );
            let yf = format!(
                "0.5+0.34*cos({t}*{:.3})+0.14*cos({t}*{:.3})",
                1.7 * spd,
                4.1 * spd
            );
            Some(make_sc(format!("{z:.4}"), xf, yf))
        }
        MotionPreset::Float => {
            let z_base = 1.0 + 0.09 * k;
            let z_osc = 0.025 * k;
            let z_expr = format!("{z_base:.4}+{z_osc:.4}*sin({t}*{:.3})", 1.4 * spd);
            let xf = format!("0.5+0.42*sin({t}*{:.3})", 1.1 * spd);
            let yf = format!("0.5+0.38*sin({t}*{:.3})", 2.2 * spd);
            Some(make_sc(z_expr, xf, yf))
        }
        MotionPreset::PunchZoomIn => {
            let dur_p = (0.35 / spd).max(0.1);
            let amp = 0.22 * k;
            let z_expr = format!(
                "1+{amp:.4}*if(lt({t},{dur_p:.4}),1-pow(1-{t}/{dur_p:.4},3),1)"
            );
            Some(make_sc(z_expr, "0.5".into(), "0.5".into()))
        }
        MotionPreset::WhipZoomOut => {
            let dur_w = (0.42 / spd).max(0.1);
            let amp = 0.42 * k;
            let z_expr = format!(
                "1+{amp:.4}*if(lt({t},{dur_w:.4}),pow(1-{t}/{dur_w:.4},3),0)"
            );
            Some(make_sc(z_expr, "0.5".into(), "0.5".into()))
        }
        MotionPreset::ShakeImpact => {
            let dur_s = (0.48 / spd).max(0.1);
            let decay = format!("if(lt({t},{dur_s:.4}),pow(1-{t}/{dur_s:.4},2),0)");
            let z_expr = format!("1+{:.4}*{decay}+{:.4}", 0.12 * k, 0.02 * k);
            let xf = format!("0.5+0.48*sin({t}*{:.3})*{decay}", 52.0 * spd);
            let yf = format!("0.5+0.48*cos({t}*{:.3})*{decay}", 43.0 * spd);
            Some(make_sc(z_expr, xf, yf))
        }
        MotionPreset::Heartbeat => {
            let amp = 0.075 * k;
            let freq = std::f64::consts::PI * 1.8 * spd;
            let z_expr = format!(
                "1+{amp:.4}*(pow(max(0,sin({t}*{freq:.4})),4)+0.45*pow(max(0,sin(({t}-0.16)*{freq:.4})),6))"
            );
            Some(make_sc(z_expr, "0.5".into(), "0.5".into()))
        }
        MotionPreset::DutchTilt => {
            let max_rad = (3.5 * k).clamp(0.6, 8.0) * std::f64::consts::PI / 180.0;
            let aspect_pad =
                max_rad.sin() * (base_w as f64 / base_h.max(1) as f64 + base_h as f64 / base_w.max(1) as f64);
            let z = 1.0 + aspect_pad + 0.05;
            let sw = (((base_w as f64 * z) / 2.0).ceil() as u32 * 2).max(base_w + 2);
            let sh = (((base_h as f64 * z) / 2.0).ceil() as u32 * 2).max(base_h + 2);
            Some(format!(
                "scale={sw}:{sh}:flags=bicubic,rotate='-{max_rad:.5}+{:.5}*{p}':ow={base_w}:oh={base_h}:c=black",
                2.0 * max_rad
            ))
        }
        MotionPreset::VigPulse => {
            let amp = 0.14 * k;
            let sc = make_sc(format!("1+{amp:.4}*{p}"), "0.5".into(), "0.5".into());
            let vig = format!(
                "vignette=angle='PI/4.5+{:.4}*sin({t}*{:.3})':eval=frame",
                0.12 * k.min(1.4),
                2.0 * spd
            );
            Some(format!("{sc},{vig}"))
        }
    }
}

fn build_mask_filter(shape: MaskShape, corner_radius_1080: f64, layer_h: u32) -> Option<String> {
    let scale = (layer_h as f64 / 1080.0).max(0.15);
    match shape {
        MaskShape::Rect => None,
        MaskShape::Rounded => {
            let r = (corner_radius_1080 * scale).round().clamp(4.0, layer_h as f64 * 0.45);
            Some(format!(
                "format=rgba,geq=r='r(X,Y)':g='g(X,Y)':b='b(X,Y)':a='if(lt(hypot(max(0,max({r:.1}-X,X-(W-{r:.1}))),max(0,max({r:.1}-Y,Y-(H-{r:.1})))),{r:.1}),alpha(X,Y),0)'"
            ))
        }
        MaskShape::Circle => Some(
            "crop='min(iw,ih)':'min(iw,ih)',format=rgba,geq=r='r(X,Y)':g='g(X,Y)':b='b(X,Y)':a='if(lte(hypot(X-W/2,Y-H/2),W/2-1),alpha(X,Y),0)'"
                .to_string(),
        ),
    }
}

fn atempo_chain(speed: f64) -> String {
    let mut s = speed.clamp(0.1, 16.0);
    let mut filters = Vec::new();
    while s > 2.0 {
        filters.push("atempo=2.0".to_string());
        s /= 2.0;
    }
    while s < 0.5 {
        filters.push("atempo=0.5".to_string());
        s /= 0.5;
    }
    if (s - 1.0).abs() > 0.001 {
        filters.push(format!("atempo={s:.4}"));
    }
    if filters.is_empty() {
        "anull".to_string()
    } else {
        filters.join(",")
    }
}

fn find_windows_font() -> Option<String> {
    let candidates = [
        r"C:\Windows\Fonts\msyhbd.ttc",
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\arialbd.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
    ];
    for c in candidates {
        if Path::new(c).exists() {
            return Some(c.replace('\\', "/").replace(':', "\\:"));
        }
    }
    None
}

fn escape_drawtext(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(':', "\\:")
        .replace('\'', "\\'")
        .replace('%', "\\%")
}

fn hex_to_ass_bgr(hex: &str, alpha_byte: u8) -> String {
    let clean = hex.trim_start_matches('#');
    if clean.len() >= 6 {
        let r = &clean[0..2];
        let g = &clean[2..4];
        let b = &clean[4..6];
        format!("&H{alpha_byte:02X}{b}{g}{r}")
    } else {
        format!("&H{alpha_byte:02X}FFFFFF")
    }
}

fn format_ass_time(sec: f64) -> String {
    let s = sec.max(0.0);
    let h = (s / 3600.0).floor() as u32;
    let m = ((s % 3600.0) / 60.0).floor() as u32;
    let whole_s = (s % 60.0).floor() as u32;
    let cs = ((s - s.floor()) * 100.0).round() as u32 % 100;
    format!("{h}:{m:02}:{whole_s:02}.{cs:02}")
}

fn write_ass_captions(
    captions: &[CaptionItem],
    style: &CaptionStyle,
    fonts: &[FontInfo],
    out_w: u32,
    out_h: u32,
    range_start: f64,
    range_end: f64,
) -> Result<Option<PathBuf>> {
    let visible: Vec<&CaptionItem> = captions
        .iter()
        .filter(|c| c.end > range_start + 0.01 && c.start < range_end - 0.01 && !c.text.trim().is_empty())
        .collect();
    if visible.is_empty() {
        return Ok(None);
    }

    let resolved_font = resolve_font(fonts, style.font_id.as_deref());
    let font_family = resolved_font
        .map(|f| f.family.as_str())
        .unwrap_or("Microsoft YaHei");
    let ass_bold = if resolved_font.map(|f| f.is_custom).unwrap_or(false) {
        0
    } else {
        1
    };

    let font_size = ((style.font_size * (out_h as f64 / 1080.0)).round() as u32).max(18);
    let primary = hex_to_ass_bgr(&style.color, 0x00);
    let bg_alpha = ((1.0 - style.bg_opacity.clamp(0.0, 1.0)) * 255.0).round() as u8;
    let back = hex_to_ass_bgr(&style.bg_color, bg_alpha);
    let border_style = if style.bg_opacity > 0.05 { 3 } else { 1 };
    let outline_w = if style.bg_opacity > 0.05 {
        10
    } else if style.outline {
        3
    } else {
        0
    };
    let margin_v = (((1.0 - style.y.clamp(0.1, 0.96)) * out_h as f64).round() as u32).max(20);
    let cx = out_w / 2;
    let cy = (style.y.clamp(0.1, 0.96) * out_h as f64).round() as u32;

    let mut ass = String::new();
    ass.push_str("[Script Info]\nScriptType: v4.00+\n");
    ass.push_str(&format!("PlayResX: {out_w}\nPlayResY: {out_h}\nWrapStyle: 1\n\n"));
    ass.push_str("[V4+ Styles]\n");
    ass.push_str("Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n");
    let outline_col = if style.bg_opacity > 0.05 {
        back.clone()
    } else {
        "&H00000000".to_string()
    };
    ass.push_str(&format!(
        "Style: Default,{font_family},{font_size},{primary},&H0000FFFF,{outline_col},{back},{ass_bold},0,0,0,100,100,0,0,{border_style},{outline_w},1,2,48,48,{margin_v},1\n\n"
    ));
    ass.push_str("[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");

    for c in visible {
        let s = (c.start - range_start).max(0.0);
        let e = (c.end.min(range_end) - range_start).max(s + 0.1);
        let tag = match style.animation {
            TextAnimation::Fade => "{\\fad(180,160)}".to_string(),
            TextAnimation::Pop => {
                "{\\fscx84\\fscy84\\t(0,170,\\fscx105\\fscy105)\\t(170,250,\\fscx100\\fscy100)\\fad(100,120)}"
                    .to_string()
            }
            TextAnimation::SlideUp => {
                format!("{{\\an5\\move({cx},{},{cx},{cy},0,240)\\fad(160,140)}}", cy + 32)
            }
            TextAnimation::SlideLeft => {
                format!("{{\\an5\\move({},{cy},{cx},{cy},0,240)\\fad(160,140)}}", cx + 60)
            }
            TextAnimation::Typewriter | TextAnimation::None => String::new(),
        };
        let safe_text = c.text.replace('\n', "\\N");
        ass.push_str(&format!(
            "Dialogue: 0,{},{},Default,,0,0,0,,{tag}{safe_text}\n",
            format_ass_time(s),
            format_ass_time(e)
        ));
    }

    let path = cache_dir().join(format!("subs_{}.ass", Uuid::new_v4()));
    std::fs::write(&path, ass.as_bytes())?;
    Ok(Some(path))
}

pub fn compute_output_dimensions(project: &Project, req: &ExportRequest) -> (u32, u32) {
    let even = |v: f64| -> u32 { ((v / 2.0).round() as u32 * 2).max(2) };
    if let (Some(w), Some(h)) = (req.width, req.height) {
        return (even(w as f64), even(h as f64));
    }
    let shape = req.shape.to_ascii_lowercase();
    match shape.as_str() {
        "landscape" | "16:9" | "16x9" => {
            let h = req.height.unwrap_or(1080) as f64;
            (even(h * 16.0 / 9.0), even(h))
        }
        "vertical" | "9:16" | "9x16" => {
            let w = req.height.unwrap_or(1080) as f64;
            (even(w), even(w * 16.0 / 9.0))
        }
        "square" | "1:1" | "1x1" => {
            let s = req.height.unwrap_or(1080) as f64;
            (even(s), even(s))
        }
        "portrait" | "4:5" | "4x5" => {
            let w = req.height.unwrap_or(1080) as f64;
            (even(w), even(w * 5.0 / 4.0))
        }
        "portrait34" | "3:4" | "3x4" => {
            let w = req.height.unwrap_or(1080) as f64;
            (even(w), even(w * 4.0 / 3.0))
        }
        "classic43" | "4:3" | "4x3" => {
            let h = req.height.unwrap_or(1080) as f64;
            (even(h * 4.0 / 3.0), even(h))
        }
        "cinema" | "21:9" | "21x9" => {
            let h = req.height.unwrap_or(1080) as f64;
            (even(h * 21.0 / 9.0), even(h))
        }
        _ => {
            let h = req.height.unwrap_or(project.height) as f64;
            let aspect = project.width as f64 / project.height.max(1) as f64;
            (even(h * aspect), even(h))
        }
    }
}

fn infer_container_format(req: &ExportRequest) -> String {
    if let Some(ref fmt) = req.format {
        let f = fmt.trim().to_ascii_lowercase();
        if !f.is_empty() && f != "auto" {
            return f;
        }
    }
    match Path::new(&req.output_path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("mov") => "mov".to_string(),
        Some("mkv") => "mkv".to_string(),
        Some("webm") => "webm".to_string(),
        Some("gif") => "gif".to_string(),
        _ => "mp4".to_string(),
    }
}

fn is_fullframe_xfade_eligible(clip: &Clip) -> bool {
    if !matches!(clip.kind, ClipKind::Video | ClipKind::Image | ClipKind::Solid) {
        return false;
    }
    let has_mask = clip.mask.as_ref().map(|m| m.enabled).unwrap_or(false);
    if has_mask {
        return false;
    }
    if let Some(ref tf) = clip.transform {
        if (tf.scale - 1.0).abs() > 0.01
            || tf.x.abs() > 0.005
            || tf.y.abs() > 0.005
            || tf.rotation.abs() > 0.1
        {
            return false;
        }
    }
    true
}

/// The subject is a source coordinate, not a fraction of the available pan.
/// Keep the crop inside the scaled source, including for subjects at the edges.
fn reframe_filter(w: u32, h: u32, x: f64, y: f64, protect: bool, label: &str) -> String {
    if !protect {
        let (x, y) = (x.clamp(0., 1.), y.clamp(0., 1.));
        return format!(
            "scale={w}:{h}:force_original_aspect_ratio=increase,\
             crop={w}:{h}:'clip(iw*{x:.8}-ow/2,0,iw-ow)':'clip(ih*{y:.8}-oh/2,0,ih-oh)':exact=1,setsar=1"
        );
    }

    // Decode once. Only the soft background runs at quarter resolution. An
    // overscan keeps its blurred edge outside the frame, as in PreviewPlayer.
    let even = |v: f64| ((v / 2.).round() as u32 * 2).max(4);
    let (bw, bh) = (even(w as f64 / 4.), even(h as f64 / 4.));
    let (sw, sh) = (even(bw as f64 * 1.18), even(bh as f64 * 1.18));
    let sigma = (bw.min(bh) as f64 * 0.022).max(0.25);
    format!(
        "split=2[{label}back][{label}front];\
         [{label}back]scale={sw}:{sh}:force_original_aspect_ratio=increase,\
         crop={sw}:{sh},gblur=sigma={sigma:.3}:steps=2,crop={bw}:{bh},\
         scale={w}:{h},setsar=1[{label}blur];\
         [{label}front]scale={w}:{h}:force_original_aspect_ratio=decrease:force_divisible_by=2,\
         setsar=1[{label}fit];\
         [{label}blur][{label}fit]overlay=(W-w)/2:(H-h)/2:shortest=1:format=auto,setsar=1"
    )
}

/// Builds a clip's video filtergraph stream (at local PTS starting at 0, length `vis_dur + extra_tail`)
/// and outputs to `[out_lbl]`. Returns `Some((pos_x_frac, pos_y_frac))` if built, or `None` if skipped.
#[allow(clippy::too_many_arguments)]
fn build_visual_clip_stream(
    clip: &Clip,
    project: &Project,
    req: &ExportRequest,
    out_w: u32,
    out_h: u32,
    fps: f64,
    vis_dur: f64,
    extra_tail: f64,
    clip_trim_offset: f64,
    apply_fade_in: bool,
    apply_fade_out: bool,
    apply_standalone_transition_fade: bool,
    out_lbl: &str,
    args: &mut Vec<String>,
    filter_parts: &mut Vec<String>,
    next_input_idx: &mut usize,
) -> Option<(f64, f64)> {
    let total_dur = (vis_dur + extra_tail).max(0.02);
    let tf = clip.transform.as_ref();
    let static_scale = tf.map(|t| t.scale.clamp(0.1, 4.0)).unwrap_or(1.0);
    let pos_x_frac = tf.map(|t| t.x).unwrap_or(0.0);
    let pos_y_frac = tf.map(|t| t.y).unwrap_or(0.0);
    let rot_deg = tf.map(|t| t.rotation).unwrap_or(0.0);

    let layer_w = (((out_w as f64 * static_scale) / 2.0).round() as u32 * 2).max(16);
    let layer_h = (((out_h as f64 * static_scale) / 2.0).round() as u32 * 2).max(16);

    let mut chain = Vec::new();
    let input_prefix: String;

    match clip.kind {
        ClipKind::Video | ClipKind::Image => {
            let aid = clip.asset_id.as_ref()?;
            let asset = project.asset(aid)?;
            let input_idx = *next_input_idx;
            *next_input_idx += 1;

            if clip.kind == ClipKind::Image {
                args.extend([
                    "-loop".into(),
                    "1".into(),
                    "-t".into(),
                    format!("{total_dur:.4}"),
                    "-i".into(),
                    asset.path.clone(),
                ]);
            } else {
                // Scenes and detected cuts create separate inputs. Bound the
                // decode queue rather than multiplying CPU count by shot count.
                if clip.scene_id.is_some() || tf.is_some_and(|t| t.reframe.is_some()) {
                    args.extend(["-threads".into(), "2".into()]);
                }
                let src_offset = clip.source_start + clip_trim_offset * clip.speed;
                let src_read_dur = (total_dur * clip.speed + 0.35).max(0.1);
                args.extend([
                    "-ss".into(),
                    format!("{src_offset:.4}"),
                    "-t".into(),
                    format!("{src_read_dur:.4}"),
                    "-i".into(),
                    asset.path.clone(),
                ]);
            }

            input_prefix = format!("[{input_idx}:v]");
            if clip.kind == ClipKind::Video && (clip.speed - 1.0).abs() > 0.001 {
                chain.push(format!("setpts=(PTS-STARTPTS)/{:.4}", clip.speed));
            } else {
                chain.push("setpts=PTS-STARTPTS".into());
            }
            chain.push(format!("fps={fps:.3}"));
            if extra_tail > 0.001 && clip.kind == ClipKind::Video {
                chain.push(format!("tpad=stop_mode=clone:stop_duration={extra_tail:.4}"));
            }
            chain.push(format!("trim=duration={total_dur:.4}"));
            chain.push("setpts=PTS-STARTPTS".into());

            let has_mask = clip.mask.as_ref().map(|m| m.enabled).unwrap_or(false);
            if let Some(frame) = tf.and_then(|t| t.reframe.as_ref()).filter(|_| clip.scene_id.is_none()) {
                chain.push(reframe_filter(layer_w, layer_h, frame.x, frame.y, frame.protect, out_lbl));
            } else if (req.shape == "original" || clip.scene_id.is_some()) && !has_mask && (static_scale - 1.0).abs() < 0.01 {
                chain.push(format!(
                    "scale={layer_w}:{layer_h}:force_original_aspect_ratio=decrease,pad={layer_w}:{layer_h}:(ow-iw)/2:(oh-ih)/2:color=black"
                ));
            } else {
                chain.push(format!(
                    "scale={layer_w}:{layer_h}:force_original_aspect_ratio=increase,crop={layer_w}:{layer_h}"
                ));
            }
        }
        ClipKind::Solid => {
            let hex = clip
                .color
                .as_deref()
                .unwrap_or("#1f2937")
                .trim_start_matches('#');
            input_prefix = format!(
                "color=c=0x{hex}:s={layer_w}x{layer_h}:r={fps:.3}:d={total_dur:.4},"
            );
            chain.push("setpts=PTS-STARTPTS".into());
        }
        _ => return None,
    }

    // Camera motion preset (Ken Burns, Pan, Handheld, Shake, Punch, DutchTilt, VigPulse, ...)
    if let Some(ref motion) = clip.motion {
        if let Some(mf) =
            build_motion_filter(motion, layer_w, layer_h, clip.duration, clip_trim_offset)
        {
            chain.push(mf);
        }
    }

    // Smooth animated ZoomMove keyframes (screen recording zoom-in / hold / zoom-out)
    if let Some(tf_ref) = tf {
        if let Some(zf) =
            build_zoom_move_filter(&tf_ref.zoom_moves, layer_w, layer_h, clip_trim_offset)
        {
            chain.push(zf);
        }
    }

    if let Some(ref grade) = clip.grade {
        if let Some(gf) = color_grade_filter(grade) {
            chain.push(gf);
        }
    }

    chain.push("format=rgba".into());

    // Mask shape (Rounded PiP / Circle webcam overlay)
    if let Some(ref m) = clip.mask {
        if m.enabled {
            if let Some(mf) = build_mask_filter(m.shape, m.corner_radius, layer_h) {
                chain.push(mf);
            }
        }
    }

    // Static rotation if needed
    if rot_deg.abs() > 0.1 {
        let rad = rot_deg * std::f64::consts::PI / 180.0;
        chain.push(format!(
            "rotate={rad:.5}:c=none:ow='rotw({rad:.5})':oh='roth({rad:.5})'"
        ));
    }

    let mut eff_fade_in = if apply_fade_in { clip.fade_in } else { 0.0 };
    if apply_standalone_transition_fade {
        if let Some(ref tr) = clip.transition_in {
            eff_fade_in = eff_fade_in.max(tr.duration);
        }
    }
    if eff_fade_in > 0.02 {
        chain.push(format!(
            "fade=t=in:st=0:d={:.3}:alpha=1",
            eff_fade_in.min(vis_dur)
        ));
    }
    if apply_fade_out && clip.fade_out > 0.02 {
        let st = (vis_dur - clip.fade_out).max(0.0);
        chain.push(format!(
            "fade=t=out:st={st:.3}:d={:.3}:alpha=1",
            clip.fade_out.min(vis_dur)
        ));
    }

    chain.push("settb=1/30000".into());

    filter_parts.push(format!("{input_prefix}{}[{out_lbl}]", chain.join(",")));
    Some((pos_x_frac, pos_y_frac))
}

/// Sample the actual export graph. Select *after* tracks, transitions and
/// captions so timing and keyframe interpolation use the uncut timeline.
pub(crate) async fn preview_composition(
    ffmpeg: &str,
    project: &Project,
    runtime: &RuntimeInfo,
    fonts: &[FontInfo],
    frames: &mut std::collections::BTreeMap<u64, String>,
) -> Result<()> {
    static PERMIT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
    let _permit = PERMIT.try_acquire().context("COMPOSITE_BUSY")?;
    anyhow::ensure!((1..=4).contains(&frames.len()), "Invalid preview request");
    let req = ExportRequest {
        output_path: String::new(),
        width: Some(project.width),
        height: Some(project.height),
        shape: "original".into(),
        format: Some("mp4".into()),
        fps: Some(project.fps),
        codec: "libx264".into(),
        quality: "high".into(),
        loudness_lufs: None,
        range_only: false,
        include_audio: false,
        burn_captions: true,
    };
    let (_cancel, rx) = tokio::sync::watch::channel(false);
    let render = render_project(ffmpeg, project, &req, runtime, fonts, None, rx, |_| {}, |_| {}, Some(frames));
    tokio::time::timeout(std::time::Duration::from_secs(180), render)
        .await.context("COMPOSITE_TIMEOUT")??;
    Ok(())
}

async fn collect_preview(
    ffmpeg: &str,
    mut args: Vec<String>,
    mut graph: Vec<String>,
    frames: &mut std::collections::BTreeMap<u64, String>,
) -> Result<()> {
    use crate::motion_render::Temp;
    use base64::Engine;
    let indexes = frames.keys().map(|n| format!("eq(n,{n})")).collect::<Vec<_>>().join("+");
    graph.push(format!("[vout]select='{indexes}',scale=640:640:force_original_aspect_ratio=decrease:force_divisible_by=2,format=rgb24[preview]"));
    let id = Uuid::new_v4();
    let dir = cache_dir();
    let script = Temp(dir.join(format!("preview-{id}.txt")));
    tokio::fs::write(&script.0, graph.join(";\n")).await?;
    let paths: Vec<_> = (0..frames.len())
        .map(|n| Temp(dir.join(format!("preview-{id}-{n}.png")))).collect();
    // The image2 pattern has exactly one numeric field, even when a user's
    // local data directory contains percent signs.
    let pattern = PathBuf::from(dir.to_string_lossy().replace('%', "%%"))
        .join(format!("preview-{id}-%d.png"));
    if let Some(flag) = args.iter_mut().find(|a| a.as_str()=="-y") {
        *flag = "-n".into();
    }
    let mut cmd = AsyncCommand::new(ffmpeg);
    apply_no_window_async(&mut cmd);
    let status = cmd.args(&args).args(["-nostdin","-filter_complex_script"]).arg(&script.0)
        .args(["-map","[preview]","-an","-frames:v",&frames.len().to_string(),
            "-fps_mode","passthrough","-c:v","png","-threads","1","-f","image2","-start_number","0"])
        .arg(pattern).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .kill_on_drop(true).status().await?;
    anyhow::ensure!(status.success(),"COMPOSITE_ENCODE_FAILED");
    for (png,path) in frames.values_mut().zip(paths) {
        let data = tokio::fs::read(&path.0).await.context("COMPOSITE_MISSING_FRAME")?;
        anyhow::ensure!(data.starts_with(b"\x89PNG\r\n\x1a\n"),"Invalid PNG");
        *png = base64::engine::general_purpose::STANDARD.encode(data);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn export_project<F, S>(
    ffmpeg: &str,
    project: &Project,
    req: &ExportRequest,
    runtime: &RuntimeInfo,
    fonts: &[FontInfo],
    nvenc_semaphore: Option<std::sync::Arc<tokio::sync::Semaphore>>,
    cancel_rx: tokio::sync::watch::Receiver<bool>,
    on_progress: F,
    on_state: S,
) -> Result<(String, f64)>
where
    F: FnMut(f64) + Send,
    S: FnMut(&str) + Send,
{
    render_project(ffmpeg, project, req, runtime, fonts, nvenc_semaphore, cancel_rx, on_progress, on_state, None).await
}

#[allow(clippy::too_many_arguments)]
async fn render_project<F, S>(
    ffmpeg: &str,
    project: &Project,
    req: &ExportRequest,
    runtime: &RuntimeInfo,
    fonts: &[FontInfo],
    nvenc_semaphore: Option<std::sync::Arc<tokio::sync::Semaphore>>,
    mut cancel_rx: tokio::sync::watch::Receiver<bool>,
    mut on_progress: F,
    mut on_state: S,
    selected: Option<&mut std::collections::BTreeMap<u64, String>>,
) -> Result<(String, f64)>
where
    F: FnMut(f64) + Send,
    S: FnMut(&str) + Send,
{
    let started = Instant::now();
    // Keep temporary lossless sources alive through every fallback attempt.
    let mut prepared;
    let _motion_sources;
    let project = if project.clips.iter().any(|c| c.scene_id.is_some()) {
        // This is the job state shared by the GUI, MCP and cancellation path.
        on_state("running");
        prepared = project.clone();
        if *cancel_rx.borrow() { return Err(anyhow!("Cancelled")); }
        _motion_sources = tokio::select! {
            result = crate::motion_render::materialize(ffmpeg, &mut prepared, true) => result?,
            _ = cancel_rx.changed() => return Err(anyhow!("Cancelled")),
        };
        &prepared
    } else { project };
    let total_dur = project.duration();
    if total_dur <= 0.05 {
        return Err(anyhow!(
            "Timeline is empty — add at least one clip before exporting."
        ));
    }

    // Pre-flight check: fail fast with exact missing media file name instead of cryptic FFmpeg stderr
    for clip in &project.clips {
        if let Some(ref aid) = clip.asset_id {
            if let Some(asset) = project.asset(aid) {
                if !Path::new(&asset.path).exists() {
                    return Err(anyhow!(
                        "Missing media file on disk: {} (asset: {})",
                        asset.path,
                        asset.name
                    ));
                }
            }
        }
    }

    let (range_start, range_end) = if req.range_only {
        let s = project.in_point.unwrap_or(0.0).clamp(0.0, total_dur);
        let e = project
            .out_point
            .unwrap_or(total_dur)
            .clamp(s + 0.05, total_dur);
        (s, e)
    } else {
        (0.0, total_dur)
    };
    let export_dur = (range_end - range_start).max(0.05);
    let (out_w, out_h) = compute_output_dimensions(project, req);
    let fps = req.fps.unwrap_or(project.fps).clamp(12.0, 120.0);
    let container = infer_container_format(req);

    let preferred_encoder = if container == "gif" || req.codec == "gif" {
        "gif"
    } else if container == "webm" || req.codec == "vp9" || req.codec == "libvpx-vp9" {
        "vp9"
    } else if req.codec == "prores" || req.codec == "prores_ks" {
        "prores"
    } else if req.codec == "libx265" {
        "libx265"
    } else {
        match req.codec.as_str() {
            "h264_nvenc" if runtime.nvenc_h264 => "h264_nvenc",
            "hevc_nvenc" if runtime.nvenc_hevc => "hevc_nvenc",
            "hevc_nvenc" => "libx265",
            "h264_qsv" if runtime.qsv_h264 => "h264_qsv",
            "libx264" => "libx264",
            _ if runtime.nvenc_h264 => "h264_nvenc",
            _ => "libx264",
        }
    };

    let video_tracks: Vec<&str> = project
        .tracks
        .iter()
        .filter(|t| t.kind == TrackKind::Video && !t.hidden)
        .map(|t| t.id.as_str())
        .collect();

    let mut args: Vec<String> = vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-y".into(),
    ];
    if project.clips.iter().any(|clip| {
        clip.scene_id.is_some() || clip.transform.as_ref().is_some_and(|t| t.reframe.is_some())
    }) {
        args.extend(["-filter_complex_threads".into(), "4".into()]);
    }
    let mut filter_parts: Vec<String> = Vec::new();
    let mut next_input_idx: usize = 0;

    filter_parts.push(format!(
        "color=c=black:s={out_w}x{out_h}:r={fps:.3}:d={export_dur:.4},format=rgba[base0]"
    ));
    let mut current_video = "base0".to_string();
    let mut overlay_step = 0usize;
    let mut xfade_uid = 0usize;

    let fallback_font_path = find_windows_font();

    for (rank, tid) in video_tracks.iter().enumerate() {
        let mut track_clips: Vec<&Clip> = project
            .clips
            .iter()
            .filter(|c| {
                c.track_id == *tid
                    && c.kind != ClipKind::Audio
                    && c.end() > range_start + 1e-4
                    && c.start < range_end - 1e-4
            })
            .collect();
        track_clips.sort_by(|a, b| a.start.total_cmp(&b.start));

        // Visual clips (Video / Image / Solid) with real FFmpeg xfade chaining on adjacent full-frame cuts
        let visual_clips: Vec<&Clip> = track_clips
            .iter()
            .copied()
            .filter(|c| c.kind != ClipKind::Text)
            .collect();

        let mut idx = 0usize;
        while idx < visual_clips.len() {
            let head = visual_clips[idx];
            if is_fullframe_xfade_eligible(head) {
                // Collect contiguous full-frame xfade chain where each subsequent clip touches the previous & has transition_in
                let mut end_idx = idx;
                while end_idx + 1 < visual_clips.len() {
                    let prev_c = visual_clips[end_idx];
                    let next_c = visual_clips[end_idx + 1];
                    let prev_vis_end = prev_c.end().min(range_end);
                    let next_vis_start = next_c.start.max(range_start);
                    if is_fullframe_xfade_eligible(next_c)
                        && next_c.transition_in.is_some()
                        && (next_vis_start - prev_vis_end).abs() <= 0.08
                    {
                        end_idx += 1;
                    } else {
                        break;
                    }
                }

                let group = &visual_clips[idx..=end_idx];
                let group_start = group[0].start.max(range_start);
                let group_end = group[group.len() - 1].end().min(range_end);
                let group_tl_offset = (group_start - range_start).max(0.0);
                let group_tl_end = (group_end - range_start).max(group_tl_offset + 0.02);

                let mut chain_labels: Vec<(String, f64, f64, Option<(String, f64)>)> = Vec::new();
                for (gi, clip) in group.iter().enumerate() {
                    let vis_start = clip.start.max(range_start);
                    let vis_end = clip.end().min(range_end);
                    let vis_dur = (vis_end - vis_start).max(0.02);
                    let clip_trim_offset = (vis_start - clip.start).max(0.0);
                    let extra_tail = if gi + 1 < group.len() {
                        let next_c = group[gi + 1];
                        let next_vis_dur =
                            (next_c.end().min(range_end) - next_c.start.max(range_start)).max(0.04);
                        next_c
                            .transition_in
                            .as_ref()
                            .map(|t| t.duration.clamp(0.1, (next_vis_dur * 0.48).max(0.1)))
                            .unwrap_or(0.0)
                    } else {
                        0.0
                    };
                    let seg_lbl = format!("vseg{xfade_uid}");
                    xfade_uid += 1;
                    let ok = build_visual_clip_stream(
                        clip,
                        project,
                        req,
                        out_w,
                        out_h,
                        fps,
                        vis_dur,
                        extra_tail,
                        clip_trim_offset,
                        gi == 0,
                        gi + 1 == group.len(),
                        false, // handled by real xfade below!
                        &seg_lbl,
                        &mut args,
                        &mut filter_parts,
                        &mut next_input_idx,
                    );
                    if ok.is_some() {
                        let tr_info = clip.transition_in.as_ref().map(|t| {
                            (
                                t.kind.xfade_name().to_string(),
                                t.duration.clamp(0.1, (vis_dur * 0.48).max(0.1)),
                            )
                        });
                        chain_labels.push((seg_lbl, vis_start, vis_dur, tr_info));
                    }
                }

                if !chain_labels.is_empty() {
                    let mut acc = chain_labels[0].0.clone();
                    // Standalone / head-of-chain intro transition via real FFmpeg xfade from black (or transparent on overlay tracks)
                    if let Some((ref tr_name, tr_dur)) = chain_labels[0].3 {
                        let pre_lbl = format!("xfpre{xfade_uid}");
                        let out_xf = format!("xfout{xfade_uid}");
                        xfade_uid += 1;
                        let bg_col = if rank == 0 { "black" } else { "black@0.0" };
                        filter_parts.push(format!(
                            "color=c={bg_col}:s={out_w}x{out_h}:r={fps:.3}:d={tr_dur:.4},format=rgba,settb=1/30000[{pre_lbl}]"
                        ));
                        filter_parts.push(format!(
                            "[{pre_lbl}][{acc}]xfade=transition={tr_name}:duration={tr_dur:.4}:offset=0.0,settb=1/30000[{out_xf}]"
                        ));
                        acc = out_xf;
                    }

                    // Chain adjacent clips via real xfade with zero timeline drift!
                    for (seg_lbl, vis_start, _vis_dur, tr_info) in chain_labels.iter().skip(1) {
                        if let Some((ref tr_name, tr_dur)) = tr_info {
                            let offset = (*vis_start - group_start).max(0.0);
                            let out_xf = format!("xfout{xfade_uid}");
                            xfade_uid += 1;
                            filter_parts.push(format!(
                                "[{acc}][{seg_lbl}]xfade=transition={tr_name}:duration={tr_dur:.4}:offset={offset:.4},settb=1/30000[{out_xf}]"
                            ));
                            acc = out_xf;
                        }
                    }

                    let v_lbl = format!("vclip{overlay_step}");
                    let next_base = format!("base{}", overlay_step + 1);
                    filter_parts.push(format!(
                        "[{acc}]setpts=PTS+{group_tl_offset:.4}/TB[{v_lbl}]"
                    ));
                    filter_parts.push(format!(
                        "[{current_video}][{v_lbl}]overlay=x=0:y=0:enable='between(t,{group_tl_offset:.4},{group_tl_end:.4})':eof_action=pass[{next_base}]"
                    ));
                    current_video = next_base;
                    overlay_step += 1;
                }

                idx = end_idx + 1;
            } else {
                // PiP / Masked / Transformed standalone visual clip
                let vis_start = head.start.max(range_start);
                let vis_end = head.end().min(range_end);
                let vis_dur = (vis_end - vis_start).max(0.02);
                let tl_offset = (vis_start - range_start).max(0.0);
                let clip_trim_offset = (vis_start - head.start).max(0.0);

                let seg_lbl = format!("vseg{xfade_uid}");
                xfade_uid += 1;
                if let Some((pos_x_frac, pos_y_frac)) = build_visual_clip_stream(
                    head,
                    project,
                    req,
                    out_w,
                    out_h,
                    fps,
                    vis_dur,
                    0.0,
                    clip_trim_offset,
                    true,
                    true,
                    true,
                    &seg_lbl,
                    &mut args,
                    &mut filter_parts,
                    &mut next_input_idx,
                ) {
                    let v_lbl = format!("vclip{overlay_step}");
                    let next_base = format!("base{}", overlay_step + 1);
                    let ov_x = format!("(W-w)/2+W*({pos_x_frac:.4})");
                    let ov_y = format!("(H-h)/2+H*({pos_y_frac:.4})");
                    filter_parts.push(format!("[{seg_lbl}]setpts=PTS+{tl_offset:.4}/TB[{v_lbl}]"));
                    filter_parts.push(format!(
                        "[{current_video}][{v_lbl}]overlay=x='{ov_x}':y='{ov_y}':enable='between(t,{tl_offset:.4},{:.4})':eof_action=pass[{next_base}]",
                        tl_offset + vis_dur
                    ));
                    current_video = next_base;
                    overlay_step += 1;
                }
                idx += 1;
            }
        }

        // Text titles on this track (rendered with per-title open-source or system font!)
        for clip in track_clips.iter().copied().filter(|c| c.kind == ClipKind::Text) {
            let vis_start = clip.start.max(range_start);
            let vis_end = clip.end().min(range_end);
            let vis_dur = (vis_end - vis_start).max(0.02);
            let tl_offset = (vis_start - range_start).max(0.0);

            if let Some(ref ts) = clip.text {
                let next_base = format!("base{}", overlay_step + 1);
                let resolved_font_path = resolve_font(fonts, ts.font_id.as_deref())
                    .map(|f| {
                        f.path
                            .replace('\\', "/")
                            .replace(':', "\\:")
                            .replace('\'', "\\'")
                    })
                    .or_else(|| fallback_font_path.clone());
                let font_opt = resolved_font_path
                    .as_ref()
                    .map(|p| format!("fontfile='{p}':"))
                    .unwrap_or_default();
                let scaled_size =
                    ((ts.font_size * (out_h as f64 / 1080.0)).round() as u32).max(16);
                let t0 = tl_offset;
                let t1 = tl_offset + vis_dur;
                let anim_d = 0.38_f64.min(vis_dur * 0.45);
                let base_x = format!("(w-text_w)*{:.3}", ts.x.clamp(0.0, 1.0));
                let base_y = format!("(h-text_h)*{:.3}", ts.y.clamp(0.0, 1.0));

                let (x_expr, y_expr, alpha_opt) = match ts.animation {
                    TextAnimation::SlideUp => (
                        base_x,
                        format!(
                            "({base_y})+if(lt(t-{t0:.3},{anim_d:.3}),44*(1-(t-{t0:.3})/{anim_d:.3}),0)"
                        ),
                        format!(
                            "alpha='if(lt(t-{t0:.3},{anim_d:.3}),(t-{t0:.3})/{anim_d:.3},if(gt(t,{:.3}),({t1:.3}-t)/{anim_d:.3},1))':",
                            (t1 - anim_d).max(t0)
                        ),
                    ),
                    TextAnimation::SlideLeft => (
                        format!(
                            "({base_x})+if(lt(t-{t0:.3},{anim_d:.3}),75*(1-(t-{t0:.3})/{anim_d:.3}),0)"
                        ),
                        base_y,
                        format!(
                            "alpha='if(lt(t-{t0:.3},{anim_d:.3}),(t-{t0:.3})/{anim_d:.3},if(gt(t,{:.3}),({t1:.3}-t)/{anim_d:.3},1))':",
                            (t1 - anim_d).max(t0)
                        ),
                    ),
                    TextAnimation::Fade | TextAnimation::Pop => (
                        base_x,
                        base_y,
                        format!(
                            "alpha='if(lt(t-{t0:.3},{anim_d:.3}),(t-{t0:.3})/{anim_d:.3},if(gt(t,{:.3}),({t1:.3}-t)/{anim_d:.3},1))':",
                            (t1 - anim_d).max(t0)
                        ),
                    ),
                    TextAnimation::Typewriter | TextAnimation::None => {
                        (base_x, base_y, String::new())
                    }
                };

                let border = if ts.outline {
                    "borderw=3:bordercolor=black@0.85:"
                } else {
                    ""
                };
                let shadow = if ts.shadow {
                    "shadowx=2:shadowy=2:shadowcolor=black@0.7:"
                } else {
                    ""
                };
                let bg_box = if ts.bg_box {
                    let bg_hex = ts.bg_color.trim_start_matches('#');
                    format!("box=1:boxcolor=0x{bg_hex}@0.68:boxborderw=14:")
                } else {
                    String::new()
                };
                let color = ts.color.trim_start_matches('#');
                let escaped = escape_drawtext(&ts.text);
                filter_parts.push(format!(
                    "[{current_video}]drawtext={font_opt}text='{escaped}':fontsize={scaled_size}:fontcolor=0x{color}:x='{x_expr}':y='{y_expr}':{alpha_opt}{bg_box}{border}{shadow}enable='between(t,{t0:.4},{t1:.4})'[{next_base}]"
                ));
                current_video = next_base;
                overlay_step += 1;
            }
        }
    }

    // Optional ASS burned-in captions track with custom SIL OFL fontsdir!
    let mut temp_ass_path: Option<PathBuf> = None;
    if req.burn_captions && !project.captions_hidden && !project.captions.is_empty() {
        if let Some(ass_path) = write_ass_captions(
            &project.captions,
            &project.caption_style,
            fonts,
            out_w,
            out_h,
            range_start,
            range_end,
        )? {
            let esc = ass_path
                .to_string_lossy()
                .replace('\\', "/")
                .replace(':', "\\:");
            let fonts_dir_esc = custom_fonts_dir()
                .to_string_lossy()
                .replace('\\', "/")
                .replace(':', "\\:");
            let next_base = format!("base{}", overlay_step + 1);
            filter_parts.push(format!(
                "[{current_video}]ass='{esc}':fontsdir='{fonts_dir_esc}'[{next_base}]"
            ));
            current_video = next_base;
            temp_ass_path = Some(ass_path);
        }
    }

    filter_parts.push(format!("[{current_video}]format=yuv420p[vout]"));

    if let Some(frames) = selected {
        let _captions = temp_ass_path.map(crate::motion_render::Temp);
        collect_preview(ffmpeg, args, filter_parts, frames).await?;
        return Ok(("png".to_string(), started.elapsed().as_secs_f64()));
    }

    // Audio tracks mixing with per-track stems + Sidechain Auto-Ducking!
    let mut track_stems: HashMap<String, String> = HashMap::new();
    let mut track_order: Vec<String> = Vec::new();
    let mut duck_configs: HashMap<String, (String, f64)> = HashMap::new();

    if req.include_audio {
        let mut audio_idx = 0usize;
        for (t_idx, tr) in project
            .tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Audio)
            .enumerate()
        {
            if !project.is_track_audible(tr) {
                continue;
            }
            if let Some(ref du) = tr.duck_under {
                duck_configs.insert(tr.id.clone(), (du.clone(), tr.duck_db));
            }
            let mut clips_in_track = Vec::new();
            for clip in &project.clips {
                if clip.kind != ClipKind::Audio || clip.track_id != tr.id {
                    continue;
                }
                if clip.end() <= range_start + 1e-4 || clip.start >= range_end - 1e-4 {
                    continue;
                }
                let Some(aid) = &clip.asset_id else { continue };
                let Some(asset) = project.asset(aid) else { continue };
                if !asset.has_audio {
                    continue;
                }

                let vis_start = clip.start.max(range_start);
                let vis_end = clip.end().min(range_end);
                let vis_dur = (vis_end - vis_start).max(0.02);
                let at_sample = |seconds: f64| (seconds.max(0.0) * 48_000.0).round() as u64;
                let delay = at_sample(vis_start - range_start);
                let src_offset =
                    clip.source_start + (vis_start - clip.start).max(0.0) * clip.speed;
                let src_read_dur = (vis_dur * clip.speed + 0.25).max(0.1);

                let input_idx = next_input_idx;
                next_input_idx += 1;
                args.extend([
                    "-ss".into(),
                    format!("{src_offset:.9}"),
                    "-t".into(),
                    format!("{src_read_dur:.4}"),
                    "-i".into(),
                    asset.path.clone(),
                ]);

                let mut achain = vec![
                    "aformat=sample_rates=48000:channel_layouts=stereo".to_string(),
                    atempo_chain(clip.speed),
                    format!("atrim=end_sample={}", at_sample(vis_dur)),
                    "asetpts=PTS-STARTPTS".to_string(),
                ];

                let total_db = (clip.gain_db + tr.gain_db).clamp(-60.0, 18.0);
                if total_db.abs() > 0.05 {
                    achain.push(format!("volume={total_db:.2}dB"));
                }
                if clip.fade_in > 0.02 {
                    achain.push(format!("afade=t=in:st=0:d={:.3}", clip.fade_in.min(vis_dur)));
                }
                if clip.fade_out > 0.02 {
                    let st = (vis_dur - clip.fade_out).max(0.0);
                    achain.push(format!(
                        "afade=t=out:st={st:.3}:d={:.3}",
                        clip.fade_out.min(vis_dur)
                    ));
                }
                if delay > 0 {
                    achain.push(format!("adelay={delay}S:all=1"));
                }
                achain.push(format!("apad=whole_len={}", at_sample(export_dur)));
                achain.push(format!("atrim=end_sample={}", at_sample(export_dur)));

                let lbl = format!("aclip{audio_idx}");
                filter_parts.push(format!("[{input_idx}:a]{}[{lbl}]", achain.join(",")));
                clips_in_track.push(lbl);
                audio_idx += 1;
            }

            if !clips_in_track.is_empty() {
                let stem_lbl = if clips_in_track.len() == 1 {
                    clips_in_track[0].clone()
                } else {
                    let ins: String = clips_in_track.iter().map(|l| format!("[{l}]")).collect();
                    let out_l = format!("astem{t_idx}");
                    filter_parts.push(format!(
                        "{ins}amix=inputs={}:duration=first:normalize=0[{out_l}]",
                        clips_in_track.len()
                    ));
                    out_l
                };
                track_stems.insert(tr.id.clone(), stem_lbl);
                track_order.push(tr.id.clone());
            }
        }
    }

    // Apply broadcast sidechain auto-ducking where a track ducks under another active track!
    let mut sidechain_consumers: HashMap<String, Vec<(String, f64)>> = HashMap::new();
    for (ducked_tid, (trigger_tid, duck_db)) in &duck_configs {
        if track_stems.contains_key(ducked_tid) && track_stems.contains_key(trigger_tid) {
            sidechain_consumers
                .entry(trigger_tid.clone())
                .or_default()
                .push((ducked_tid.clone(), *duck_db));
        }
    }

    for (trigger_tid, consumers) in sidechain_consumers {
        if let Some(orig_stem) = track_stems.get(&trigger_tid).cloned() {
            let split_n = 1 + consumers.len();
            let main_lbl = format!("{orig_stem}_main");
            let mut out_labels = vec![format!("[{main_lbl}]")];
            for idx in 0..consumers.len() {
                out_labels.push(format!("[{orig_stem}_key{idx}]"));
            }
            filter_parts.push(format!(
                "[{orig_stem}]asplit={split_n}{}",
                out_labels.join("")
            ));
            track_stems.insert(trigger_tid.clone(), main_lbl);

            for (idx, (ducked_tid, duck_db)) in consumers.into_iter().enumerate() {
                if let Some(bgm_stem) = track_stems.get(&ducked_tid).cloned() {
                    let key_lbl = format!("{orig_stem}_key{idx}");
                    let ducked_out = format!("{bgm_stem}_ducked");
                    // Map duck_db (-6..-24 dB) to musical sidechain compression ratio (3..12)
                    let ratio = (duck_db.abs() / 2.0).clamp(3.0, 14.0);
                    filter_parts.push(format!(
                        "[{bgm_stem}][{key_lbl}]sidechaincompress=threshold=0.035:ratio={ratio:.1}:attack=25:release=380:knee=4[{ducked_out}]"
                    ));
                    track_stems.insert(ducked_tid, ducked_out);
                }
            }
        }
    }

    let final_audio_stems: Vec<String> = track_order
        .iter()
        .filter_map(|tid| track_stems.get(tid).cloned())
        .collect();
    let has_audio_out = !final_audio_stems.is_empty();

    if has_audio_out {
        let mixed_lbl = if final_audio_stems.len() == 1 {
            final_audio_stems[0].clone()
        } else {
            let inputs_str: String = final_audio_stems.iter().map(|l| format!("[{l}]")).collect();
            filter_parts.push(format!(
                "{inputs_str}amix=inputs={}:duration=first:normalize=0[amix0]",
                final_audio_stems.len()
            ));
            "amix0".to_string()
        };

        if let Some(target_lufs) = req.loudness_lufs {
            // loudnorm internally upsamples to 96/192 kHz; explicitly resample back to standard 48 kHz stereo
            filter_parts.push(format!(
                "[{mixed_lbl}]loudnorm=I={target_lufs:.1}:TP=-1.5:LRA=11,aresample=48000,aformat=sample_rates=48000:channel_layouts=stereo[aout]"
            ));
        } else {
            filter_parts.push(format!(
                "[{mixed_lbl}]aformat=sample_rates=48000:channel_layouts=stereo[aout]"
            ));
        }
    }

    let is_gif = preferred_encoder == "gif";
    let video_out_label = if is_gif {
        let gif_fps = fps.min(15.0);
        filter_parts.push(format!(
            "[vout]fps={gif_fps:.2},split[gs0][gs1];[gs0]palettegen=stats_mode=diff[gp];[gs1][gp]paletteuse=dither=bayer[vgif]"
        ));
        "[vgif]"
    } else {
        "[vout]"
    };

    // Write filtergraph to a UTF-8 script file so Windows CreateProcessW never hits the 32KB command-line limit!
    let fc_script_path = cache_dir().join(format!("fc_{}.txt", Uuid::new_v4()));
    std::fs::write(&fc_script_path, filter_parts.join(";\n").as_bytes())
        .context("Failed to write FFmpeg filter_complex_script")?;

    let mut base_args = args;
    base_args.extend([
        "-filter_complex_script".into(),
        fc_script_path.to_string_lossy().to_string(),
    ]);
    base_args.extend(["-map".into(), video_out_label.into()]);
    if has_audio_out && !is_gif {
        base_args.extend(["-map".into(), "[aout]".into()]);
    }

    if let Some(parent) = Path::new(&req.output_path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let is_draft = req.quality == "draft";
    let is_high = req.quality == "high";
    let encoders_to_try: Vec<&str> = match preferred_encoder {
        "gif" => vec!["gif"],
        "vp9" => vec!["vp9"],
        "prores" => vec!["prores"],
        "libx264" => vec!["libx264"],
        "libx265" => vec!["libx265", "libx264"],
        "hevc_nvenc" => vec!["hevc_nvenc", "libx265", "libx264"],
        other => vec![other, "libx264"],
    };

    let mut last_err = String::new();
    let mut final_encoder_label = String::new();
    let mut succeeded = false;

    for (attempt_idx, encoder) in encoders_to_try.iter().enumerate() {
        if *cancel_rx.borrow() {
            let _ = std::fs::remove_file(&fc_script_path);
            if let Some(ref p) = temp_ass_path {
                let _ = std::fs::remove_file(p);
            }
            return Err(anyhow!("Export cancelled by user"));
        }

        // Acquire GPU NVENC concurrency permit so simultaneous batch sessions never exhaust GeForce NVENC slots!
        let _nvenc_permit = if matches!(*encoder, "h264_nvenc" | "hevc_nvenc") {
            if let Some(ref sem) = nvenc_semaphore {
                if sem.available_permits() == 0 {
                    on_state("queued");
                }
                let acquired = tokio::select! {
                    p = sem.clone().acquire_owned() => p.ok(),
                    _ = cancel_rx.changed() => None,
                };
                if *cancel_rx.borrow() || acquired.is_none() {
                    let _ = std::fs::remove_file(&fc_script_path);
                    if let Some(ref p) = temp_ass_path {
                        let _ = std::fs::remove_file(p);
                    }
                    return Err(anyhow!("Export cancelled by user"));
                }
                on_state("running");
                acquired
            } else {
                on_state("running");
                None
            }
        } else {
            on_state("running");
            None
        };

        let mut run_args = base_args.clone();
        match *encoder {
            "h264_nvenc" => {
                run_args.extend([
                    "-c:v".into(),
                    "h264_nvenc".into(),
                    "-preset".into(),
                    if is_draft { "p1" } else if is_high { "p5" } else { "p3" }.into(),
                    "-rc".into(),
                    "vbr".into(),
                    "-cq".into(),
                    if is_draft { "28" } else if is_high { "19" } else { "24" }.into(),
                    "-b:v".into(),
                    "0".into(),
                ]);
            }
            "hevc_nvenc" => {
                run_args.extend([
                    "-c:v".into(),
                    "hevc_nvenc".into(),
                    "-preset".into(),
                    if is_draft { "p1" } else if is_high { "p5" } else { "p3" }.into(),
                    "-rc".into(),
                    "vbr".into(),
                    "-cq".into(),
                    if is_draft { "30" } else if is_high { "21" } else { "26" }.into(),
                    "-b:v".into(),
                    "0".into(),
                    "-tag:v".into(),
                    "hvc1".into(),
                ]);
            }
            "h264_qsv" => {
                run_args.extend([
                    "-c:v".into(),
                    "h264_qsv".into(),
                    "-global_quality".into(),
                    if is_draft { "28" } else if is_high { "20" } else { "25" }.into(),
                ]);
            }
            "libx265" => {
                run_args.extend([
                    "-c:v".into(),
                    "libx265".into(),
                    "-preset".into(),
                    if is_draft { "ultrafast" } else if is_high { "medium" } else { "fast" }.into(),
                    "-crf".into(),
                    if is_draft { "29" } else if is_high { "22" } else { "26" }.into(),
                    "-tag:v".into(),
                    "hvc1".into(),
                ]);
            }
            "prores" => {
                run_args.extend([
                    "-c:v".into(),
                    "prores_ks".into(),
                    "-profile:v".into(),
                    if is_high { "3" } else if is_draft { "0" } else { "2" }.into(),
                    "-pix_fmt".into(),
                    "yuv422p10le".into(),
                ]);
            }
            "vp9" => {
                run_args.extend([
                    "-c:v".into(),
                    "libvpx-vp9".into(),
                    "-b:v".into(),
                    "0".into(),
                    "-crf".into(),
                    if is_draft { "38" } else if is_high { "26" } else { "32" }.into(),
                    "-deadline".into(),
                    "good".into(),
                    "-cpu-used".into(),
                    if is_draft { "6" } else { "4" }.into(),
                    "-row-mt".into(),
                    "1".into(),
                ]);
            }
            "gif" => {
                run_args.extend(["-loop".into(), "0".into()]);
            }
            _ => {
                run_args.extend([
                    "-c:v".into(),
                    "libx264".into(),
                    "-preset".into(),
                    if is_draft { "ultrafast" } else if is_high { "medium" } else { "veryfast" }.into(),
                    "-crf".into(),
                    if is_draft { "27" } else if is_high { "18" } else { "23" }.into(),
                ]);
            }
        }

        if has_audio_out && !is_gif {
            match *encoder {
                "vp9" => {
                    run_args.extend([
                        "-c:a".into(),
                        "libopus".into(),
                        "-ar".into(),
                        "48000".into(),
                        "-b:a".into(),
                        if is_high { "192k" } else { "128k" }.into(),
                    ]);
                }
                "prores" => {
                    run_args.extend([
                        "-c:a".into(),
                        "pcm_s16le".into(),
                        "-ar".into(),
                        "48000".into(),
                    ]);
                }
                _ => {
                    run_args.extend([
                        "-c:a".into(),
                        "aac".into(),
                        "-ar".into(),
                        "48000".into(),
                        "-b:a".into(),
                        if is_high { "256k" } else { "160k" }.into(),
                    ]);
                }
            }
        }

        if matches!(container.as_str(), "mp4" | "mov") && !is_gif {
            run_args.extend(["-movflags".into(), "+faststart".into()]);
        }

        run_args.extend([
            "-progress".into(),
            "pipe:1".into(),
            req.output_path.clone(),
        ]);

        let mut cmd = AsyncCommand::new(ffmpeg);
        apply_no_window_async(&mut cmd);
        let mut child = cmd
            .args(&run_args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Failed to spawn ffmpeg export process")?;

        let stdout = child.stdout.take().ok_or_else(|| anyhow!("No ffmpeg stdout"))?;
        let stderr = child.stderr.take().ok_or_else(|| anyhow!("No ffmpeg stderr"))?;

        let stderr_handle = tokio::spawn(async move {
            let mut err_buf = String::new();
            let mut reader = BufReader::new(stderr);
            let mut line = String::new();
            while reader.read_line(&mut line).await.unwrap_or(0) > 0 {
                err_buf.push_str(&line);
                line.clear();
            }
            err_buf
        });

        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let mut was_cancelled = false;

        loop {
            line.clear();
            tokio::select! {
                _ = cancel_rx.changed() => {
                    if *cancel_rx.borrow() {
                        was_cancelled = true;
                        let _ = child.kill().await;
                        break;
                    }
                }
                read_res = reader.read_line(&mut line) => {
                    match read_res {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {
                            if let Some(val) = line.strip_prefix("out_time_us=") {
                                if let Ok(us) = val.trim().parse::<f64>() {
                                    let sec = us / 1_000_000.0;
                                    on_progress((sec / export_dur).clamp(0.0, 0.99));
                                }
                            }
                        }
                    }
                }
            }
        }

        let status = child.wait().await?;
        let err_txt = stderr_handle.await.unwrap_or_default();

        if was_cancelled {
            let _ = std::fs::remove_file(&req.output_path);
            let _ = std::fs::remove_file(&fc_script_path);
            if let Some(ref p) = temp_ass_path {
                let _ = std::fs::remove_file(p);
            }
            return Err(anyhow!("Export cancelled by user"));
        }

        if status.success() {
            final_encoder_label = if attempt_idx > 0 {
                format!("{encoder} (fallback from {preferred_encoder})")
            } else {
                (*encoder).to_string()
            };
            succeeded = true;
            break;
        } else {
            last_err = format!("FFmpeg export failed ({encoder}): {}", err_txt.trim());
            on_progress(0.0);
        }
    }

    let _ = std::fs::remove_file(&fc_script_path);
    if let Some(p) = temp_ass_path {
        let _ = std::fs::remove_file(p);
    }

    if !succeeded {
        return Err(anyhow!("{last_err}"));
    }

    on_progress(1.0);
    Ok((final_encoder_label, started.elapsed().as_secs_f64()))
}

#[cfg(test)]
mod portrait_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn display_matrix_takes_priority_for_phone_footage() {
        let mut stream = json!({"width": 1920, "height": 1080, "tags": {"rotate": "270"}});
        assert_eq!(displayed_size(&stream), (1080, 1920));
        stream["side_data_list"] = json!([{"rotation": 180}]);
        assert_eq!(displayed_size(&stream), (1920, 1080));
        stream["side_data_list"] = json!([{}, {"rotation": -90}]);
        assert_eq!(displayed_size(&stream), (1080, 1920));
    }
}
