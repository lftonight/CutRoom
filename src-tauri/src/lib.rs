pub mod ffmpeg;
pub mod beat_edit;
pub mod fonts;
pub mod mcp;
pub mod model;
pub mod motion_scene;
mod motion_render;
mod motion_jobs;
mod motion_cache;
mod motion_graphics;
mod motion_edit;
mod reframe;
mod reframe_focus;
mod reframe_scene;
pub mod session;
pub mod sfx;
pub mod tts;
pub mod whisper;

use crate::ffmpeg::{detect_runtime, probe_and_index_media};
use crate::fonts::{custom_fonts_dir, discover_fonts, FontInfo};
use crate::mcp::{
    build_router, generate_and_place_voiceover, insert_sfx_into_timeline, start_export_job,
    transcribe_into_session, SharedState,
};
use crate::model::{
    built_in_looks, format_srt, has_session_autosave, motion_catalog, parse_srt,
    session_autosave_path, transition_catalog, write_session_autosave_atomic, CaptionStyle, Clip,
    ClipMask, ClipMotion, ClipTransform, ColorGrade, ExportJobStatus, ExportRequest, Marker,
    McpLogEntry, MediaAsset, MotionPresetInfo, Project, RuntimeInfo, SilenceSpan, TextStyle, Track,
    TrackKind, Transition, TransitionPresetInfo, TtsRequest, VoiceInfo, ZoomMove,
};
use crate::session::{CliConfig, StudioManager, StudioOverview};
use crate::sfx::{sfx_catalog, SfxInfo};
use crate::tts::{detect_silences, list_available_voices};
use crate::whisper::{detect_whisper, whisper_models_dir, TranscribeRequest, WhisperInfo};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{Manager, State};
use tokio::net::TcpListener;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub session_id: String,
    pub agent_name: String,
    pub control_mode: String,
    pub project: Project,
    pub playhead: f64,
    pub duration: f64,
    pub can_undo: bool,
    pub can_redo: bool,
    pub runtime: RuntimeInfo,
    pub voices: Vec<VoiceInfo>,
    pub fonts: Vec<FontInfo>,
    pub sfx_catalog: Vec<SfxInfo>,
    pub transitions: Vec<TransitionPresetInfo>,
    pub motions: Vec<MotionPresetInfo>,
    pub export_jobs: Vec<ExportJobStatus>,
    pub mcp_logs: Vec<McpLogEntry>,
    pub looks: Vec<LookPresetInfo>,
    pub whisper: WhisperInfo,
    pub has_autosave: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LookPresetInfo {
    pub name: String,
    pub description: String,
    pub grade: ColorGrade,
}

async fn make_snapshot(state: &SharedState) -> Snapshot {
    let (agent_name, control_mode) = {
        let m = state.session_meta.lock().await;
        (m.agent_name.clone(), m.control_mode.clone())
    };
    let store = state.store.lock().await;
    let proj_clone = store.project.clone();
    let sid = state.session_id.clone();
    let mut jobs: Vec<ExportJobStatus> = store.export_jobs.values().cloned().collect();
    jobs.sort_by(|a, b| a.id.cmp(&b.id));
    let snap = Snapshot {
        session_id: sid.clone(),
        agent_name,
        control_mode,
        duration: store.project.duration(),
        project: proj_clone.clone(),
        playhead: store.playhead,
        can_undo: !store.undo_stack.is_empty(),
        can_redo: !store.redo_stack.is_empty(),
        runtime: store.runtime.clone(),
        voices: store.voices.clone(),
        fonts: store.fonts.clone(),
        sfx_catalog: sfx_catalog(),
        transitions: transition_catalog(),
        motions: motion_catalog(),
        export_jobs: jobs,
        mcp_logs: store.mcp_logs.clone(),
        looks: built_in_looks()
            .into_iter()
            .map(|(n, d, g)| LookPresetInfo {
                name: n.to_string(),
                description: d.to_string(),
                grade: g,
            })
            .collect(),
        whisper: detect_whisper(),
        has_autosave: has_session_autosave(&sid),
    };
    drop(store);
    tokio::spawn(async move {
        let _ = tokio::task::spawn_blocking(move || write_session_autosave_atomic(&sid, &proj_clone))
            .await;
    });
    snap
}

#[tauri::command]
async fn list_sessions_cmd(studio: State<'_, StudioManager>) -> Result<StudioOverview, String> {
    Ok(studio.list_overview().await)
}

#[tauri::command]
async fn create_session_cmd(
    name: Option<String>,
    agent_name: Option<String>,
    activate: Option<bool>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (sid, state, _) = studio
        .create_session(None, name.as_deref(), agent_name.as_deref(), None)
        .await;
    if activate.unwrap_or(true) {
        let _ = studio.set_active_session(&sid).await;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn switch_session_cmd(
    session_id: String,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let state = studio.set_active_session(&session_id).await?;
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn close_session_cmd(
    session_id: String,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let next_id = studio.close_session(&session_id).await?;
    let state = studio
        .get_session(&next_id)
        .await
        .ok_or_else(|| "Active session unavailable".to_string())?;
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn cancel_session_export_cmd(
    session_id: String,
    job_id: String,
    studio: State<'_, StudioManager>,
) -> Result<bool, String> {
    let state = studio
        .get_session(&session_id)
        .await
        .ok_or_else(|| format!("Session not found: {session_id}"))?;
    state.cancel_export_job(&job_id).await
}

#[tauri::command]
async fn set_session_control_cmd(
    session_id: String,
    mode: String,
    studio: State<'_, StudioManager>,
) -> Result<String, String> {
    studio.set_control_mode(&session_id, &mode).await
}

#[tauri::command]
async fn open_session_window_cmd(
    session_id: String,
    x: Option<f64>,
    y: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
    studio: State<'_, StudioManager>,
) -> Result<String, String> {
    studio
        .open_session_window(&session_id, x, y, width, height)
        .await
}

#[tauri::command]
async fn motion_action(
    action: String,
    args: serde_json::Value,
    session_id: String,
    studio: State<'_, StudioManager>,
) -> Result<serde_json::Value, String> {
    let state = studio.get_session(&session_id).await.ok_or("Session closed")?;
    let mut result = if action == "auto_reframe" || action == "cancel_reframe" {
        reframe::execute(&state, &action, &args, true).await
    } else if action == "beat_patch" {
        beat_edit::execute(&state, &args, true).await
    } else {
        motion_edit::execute(&state, &action, &args, true).await
    }.map_err(|e| format!("{e:#}"))?;
    if matches!(action.as_str(), "scene_create" | "scene_patch" | "beat_patch" | "auto_reframe") && result["dryRun"] == false {
        result["snapshot"] = json!(make_snapshot(&state).await);
    }
    Ok(result)
}

#[tauri::command]
async fn get_snapshot(
    session_id: Option<String>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let state = match session_id {
        Some(ref sid) if !sid.trim().is_empty() => studio
            .get_session(sid)
            .await
            .ok_or_else(|| format!("Session not found: {sid}"))?,
        _ => studio.active_session().await.1,
    };
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn import_media_files(
    paths: Vec<String>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    let (ffmpeg, ffprobe) = {
        let store = state.store.lock().await;
        (
            store
                .runtime
                .ffmpeg_path
                .clone()
                .ok_or("FFmpeg binary not found")?,
            store
                .runtime
                .ffprobe_path
                .clone()
                .ok_or("ffprobe binary not found")?,
        )
    };

    let mut imported: Vec<MediaAsset> = Vec::new();
    let mut first_err: Option<String> = None;
    for path in paths {
        match probe_and_index_media(&ffmpeg, &ffprobe, &path).await {
            Ok(asset) => imported.push(asset),
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(e.to_string());
                }
            }
        }
    }

    if imported.is_empty() {
        if let Some(err) = first_err {
            return Err(err);
        }
    } else {
        let mut store = state.store.lock().await;
        store.push_undo();
        for a in imported {
            if !store.project.assets.iter().any(|x| x.path == a.path) {
                store.project.assets.push(a);
            }
        }
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn add_clip_cmd(
    asset_id: String,
    start: Option<f64>,
    track_ref: Option<String>,
    source_start: Option<f64>,
    duration: Option<f64>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.add_clip(&asset_id, start, track_ref.as_deref(), source_start, duration)?;
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn add_title_cmd(
    text: String,
    start: f64,
    duration: f64,
    track_ref: Option<String>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.add_title(text, start, duration, track_ref.as_deref())?;
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn move_clip_cmd(
    clip_id: String,
    start: f64,
    track_ref: Option<String>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.move_clip(&clip_id, start, track_ref.as_deref())?;
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn trim_clip_cmd(
    clip_id: String,
    start: Option<f64>,
    end: Option<f64>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.trim_clip(&clip_id, start, end)?;
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn split_clip_cmd(
    clip_id: String,
    at: f64,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.split_clip(&clip_id, at)?;
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn delete_clips_cmd(
    clip_ids: Vec<String>,
    ripple: bool,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.delete_clips(&clip_ids, ripple)?;
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn remove_range_cmd(
    start: f64,
    end: f64,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.remove_range(start, end, None)?;
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_speed_cmd(
    clip_id: String,
    speed: f64,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.set_speed(&clip_id, speed)?;
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_grade_cmd(
    clip_ids: Vec<String>,
    grade: ColorGrade,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.set_grade(&clip_ids, grade)?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_transform_cmd(
    clip_id: String,
    transform: Option<ClipTransform>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.set_transform(&clip_id, transform)?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn add_zoom_cmd(
    clip_id: String,
    start: f64,
    duration: f64,
    scale: f64,
    focus_x: f64,
    focus_y: f64,
    ease: f64,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.add_zoom(
            &clip_id,
            ZoomMove {
                id: Uuid::new_v4().to_string(),
                start,
                duration,
                ease,
                scale,
                focus_x,
                focus_y,
            },
        )?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn remove_zoom_cmd(
    clip_id: String,
    zoom_id: Option<String>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.remove_zoom(&clip_id, zoom_id.as_deref())?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_mask_cmd(
    clip_id: String,
    mask: Option<ClipMask>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.set_mask(&clip_id, mask)?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn upsert_caption_cmd(
    id: Option<String>,
    start: f64,
    end: f64,
    text: String,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.upsert_caption(id, start, end, text);
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn delete_caption_cmd(
    id: String,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.delete_caption(&id);
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_caption_style_cmd(
    style: CaptionStyle,
    hidden: Option<bool>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.set_captions(None, Some(style), false, hidden);
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn import_srt_cmd(
    path: String,
    append: bool,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    let text = tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| format!("Failed to read SRT: {e}"))?;
    let parsed = parse_srt(&text);
    {
        let mut store = state.store.lock().await;
        store.set_captions(Some(parsed), None, append, Some(false));
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn generate_voiceover_cmd(
    request: TtsRequest,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    let _ = generate_and_place_voiceover(&state, request).await?;
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

async fn detect_silences_inner(
    clip_id: &str,
    noise_db: f64,
    min_duration: f64,
    state: &SharedState,
) -> Result<Vec<SilenceSpan>, String> {
    let (ffmpeg, path, c_start, c_src, c_spd, c_dur) = {
        let store = state.store.lock().await;
        let ff = store
            .runtime
            .ffmpeg_path
            .clone()
            .ok_or("FFmpeg not found")?;
        let clip = store
            .project
            .clips
            .iter()
            .find(|c| c.id == clip_id)
            .ok_or("Clip not found")?;
        let aid = clip.asset_id.as_deref().ok_or("Clip has no audio source")?;
        let asset = store.project.asset(aid).ok_or("Asset not found")?;
        (
            ff,
            asset.path.clone(),
            clip.start,
            clip.source_start,
            clip.speed,
            clip.duration,
        )
    };

    let raw = detect_silences(&ffmpeg, &path, noise_db, min_duration)
        .await
        .map_err(|e| e.to_string())?;
    let src_end = c_src + c_dur * c_spd;
    Ok(raw
        .into_iter()
        .filter(|s| s.end > c_src && s.start < src_end)
        .map(|s| {
            let tl_s = c_start + (s.start.max(c_src) - c_src) / c_spd;
            let tl_e = c_start + (s.end.min(src_end) - c_src) / c_spd;
            SilenceSpan {
                start: (tl_s * 1000.0).round() / 1000.0,
                end: (tl_e * 1000.0).round() / 1000.0,
                duration: ((tl_e - tl_s) * 1000.0).round() / 1000.0,
            }
        })
        .collect())
}

#[tauri::command]
async fn detect_silences_cmd(
    clip_id: String,
    noise_db: f64,
    min_duration: f64,
    studio: State<'_, StudioManager>,
) -> Result<Vec<SilenceSpan>, String> {
    let (_, state) = studio.active_session().await;
    detect_silences_inner(&clip_id, noise_db, min_duration, &state).await
}

#[tauri::command]
async fn cut_silences_cmd(
    clip_id: String,
    noise_db: f64,
    min_duration: f64,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    let spans = detect_silences_inner(&clip_id, noise_db, min_duration, &state).await?;
    {
        let mut store = state.store.lock().await;
        for sp in spans.into_iter().rev() {
            if sp.duration >= min_duration {
                let cut_s = sp.start + 0.08;
                let cut_e = sp.end - 0.08;
                if cut_e > cut_s + 0.12 {
                    let _ = store.remove_range(cut_s, cut_e, None);
                }
            }
        }
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_audio_cmd(
    clip_id: String,
    gain_db: Option<f64>,
    fade_in: Option<f64>,
    fade_out: Option<f64>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.set_audio(&clip_id, gain_db, fade_in, fade_out)?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_transition_cmd(
    clip_id: String,
    transition: Option<Transition>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.set_transition(&clip_id, transition)?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_motion_cmd(
    clip_id: String,
    motion: Option<ClipMotion>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.set_motion(&clip_id, motion)?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn add_sfx_cmd(
    sfx_id: String,
    start: Option<f64>,
    track_ref: Option<String>,
    gain_db: Option<f64>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    let _ = insert_sfx_into_timeline(
        &state,
        &sfx_id,
        start,
        track_ref.as_deref(),
        gain_db.unwrap_or(-2.0),
    )
    .await?;
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn refresh_fonts_cmd(studio: State<'_, StudioManager>) -> Result<Snapshot, String> {
    let fresh = discover_fonts();
    {
        let mut shared_fonts = studio.fonts.lock().await;
        *shared_fonts = fresh.clone();
    }
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.fonts = fresh;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn open_fonts_folder() -> Result<(), String> {
    let dir = custom_fonts_dir();
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
    }
    Ok(())
}

#[tauri::command]
async fn set_title_style_cmd(
    clip_id: String,
    style: TextStyle,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.set_title_style(&clip_id, style)?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn add_track_cmd(kind: TrackKind, studio: State<'_, StudioManager>) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.add_track(kind);
    }
    Ok(make_snapshot(&state).await)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetTrackArgs {
    track_id: String,
    hidden: Option<bool>,
    muted: Option<bool>,
    solo: Option<bool>,
    locked: Option<bool>,
    gain_db: Option<f64>,
    name: Option<String>,
    duck_under: Option<Option<String>>,
    duck_db: Option<f64>,
}

#[tauri::command]
async fn set_track_cmd(
    args: SetTrackArgs,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.set_track(
            &args.track_id,
            args.hidden,
            args.muted,
            args.solo,
            args.locked,
            args.gain_db,
            args.name,
            args.duck_under,
            args.duck_db,
        )?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_sequence_cmd(
    width: Option<u32>,
    height: Option<u32>,
    fps: Option<f64>,
    name: Option<String>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.set_sequence(width, height, fps, name);
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_marker_cmd(
    time: f64,
    label: String,
    color: Option<String>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.set_marker(time, label, color);
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_in_out_cmd(
    in_point: Option<f64>,
    out_point: Option<f64>,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.set_in_out(in_point, out_point);
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_playhead_cmd(time: f64, studio: State<'_, StudioManager>) -> Result<(), String> {
    let (_, state) = studio.active_session().await;
    let mut store = state.store.lock().await;
    store.playhead = time.max(0.0);
    Ok(())
}

#[tauri::command]
async fn undo_cmd(studio: State<'_, StudioManager>) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.undo();
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn redo_cmd(studio: State<'_, StudioManager>) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.redo();
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn save_project_cmd(
    path: String,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    motion_edit::save(&state, &path, false).await?;
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn load_project_cmd(
    path: String,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    let text = tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| format!("Failed to read project: {e}"))?;
    let mut proj: Project =
        serde_json::from_str(&text).map_err(|e| format!("Invalid .cutroom project JSON: {e}"))?;
    proj.file_path = Some(path);
    motion_edit::restore(&state, &mut proj).await?;
    {
        let mut store = state.store.lock().await;
        store.push_undo();
        store.scene_requests.clear();
        store.project = proj;
        store.playhead = 0.0;
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn new_project_cmd(studio: State<'_, StudioManager>) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.push_undo();
        store.scene_requests.clear();
        store.project = Project::default();
        store.playhead = 0.0;
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn start_export_cmd(
    request: ExportRequest,
    studio: State<'_, StudioManager>,
) -> Result<String, String> {
    let (_, state) = studio.active_session().await;
    start_export_job(state, request).await
}

#[tauri::command]
async fn cancel_export_cmd(
    job_id: String,
    studio: State<'_, StudioManager>,
) -> Result<bool, String> {
    let (_, state) = studio.active_session().await;
    state.cancel_export_job(&job_id).await
}

#[tauri::command]
async fn remove_media_cmd(
    asset_id: String,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.remove_asset(&asset_id)?;
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn duplicate_clip_cmd(
    clip_id: String,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    {
        let mut store = state.store.lock().await;
        store.duplicate_clip(&clip_id)?;
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn export_srt_cmd(
    path: String,
    studio: State<'_, StudioManager>,
) -> Result<usize, String> {
    let (_, state) = studio.active_session().await;
    let (srt_text, count) = {
        let store = state.store.lock().await;
        (format_srt(&store.project.captions), store.project.captions.len())
    };
    tokio::fs::write(&path, srt_text.as_bytes())
        .await
        .map_err(|e| format!("Failed to write SRT: {e}"))?;
    Ok(count)
}

#[tauri::command]
async fn restore_autosave_cmd(studio: State<'_, StudioManager>) -> Result<Snapshot, String> {
    let (sid, state) = studio.active_session().await;
    let path = session_autosave_path(&sid);
    let text = tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| format!("No autosave found: {e}"))?;
    let mut proj: Project =
        serde_json::from_str(&text).map_err(|e| format!("Invalid autosave JSON: {e}"))?;
    motion_edit::restore(&state, &mut proj).await?;
    {
        let mut store = state.store.lock().await;
        store.push_undo();
        store.scene_requests.clear();
        store.project = proj;
        store.playhead = 0.0;
    }
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn clear_autosave_cmd(studio: State<'_, StudioManager>) -> Result<(), String> {
    let (sid, _) = studio.active_session().await;
    let _ = tokio::fs::remove_file(session_autosave_path(&sid)).await;
    Ok(())
}

#[tauri::command]
async fn transcribe_captions_cmd(
    request: TranscribeRequest,
    studio: State<'_, StudioManager>,
) -> Result<Snapshot, String> {
    let (_, state) = studio.active_session().await;
    transcribe_into_session(&state, request).await?;
    studio.emit_studio_updated();
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn refresh_whisper_cmd() -> Result<WhisperInfo, String> {
    Ok(detect_whisper())
}

#[tauri::command]
async fn open_whisper_folder() -> Result<(), String> {
    let dir = whisper_models_dir();
    let _ = std::fs::create_dir_all(&dir);
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe")
            .arg(&dir)
            .spawn();
    }
    Ok(())
}

#[tauri::command]
async fn open_in_explorer(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe")
            .args(["/select,", &path])
            .spawn();
    }
    Ok(())
}

#[allow(dead_code)]
fn _keep_types(_c: Clip, _t: Track, _m: Marker) {}

fn write_port_file(port_file: &str, actual_port: u16, headless: bool) {
    let info = json!({
        "ok": true,
        "version": "0.9.0",
        "pid": std::process::id(),
        "port": actual_port,
        "headless": headless,
        "healthUrl": format!("http://127.0.0.1:{actual_port}/health"),
        "mcpEndpoint": format!("http://127.0.0.1:{actual_port}/mcp"),
        "sessionsUrl": format!("http://127.0.0.1:{actual_port}/sessions")
    });
    let p = std::path::Path::new(port_file);
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = p.with_extension("json.tmp");
    if let Ok(txt) = serde_json::to_string_pretty(&info) {
        if std::fs::write(&tmp, txt.as_bytes()).is_ok() {
            let _ = std::fs::rename(&tmp, p).or_else(|_| {
                std::fs::copy(&tmp, p).map(|_| ())?;
                let _ = std::fs::remove_file(&tmp);
                Ok::<(), std::io::Error>(())
            });
        }
    }
}

async fn bind_studio_listener(cfg: &CliConfig) -> TcpListener {
    let target_addr = format!("127.0.0.1:{}", cfg.port);
    match TcpListener::bind(&target_addr).await {
        Ok(l) => l,
        Err(e) => {
            if cfg.port_explicit && cfg.port != 0 {
                panic!("Failed to bind requested loopback port {}: {e}", cfg.port);
            }
            TcpListener::bind("127.0.0.1:0")
                .await
                .expect("Failed to bind fallback loopback port")
        }
    }
}

/// Pure-Rust headless Studio Server mode (`cutroom.exe --headless [--port N] [--port-file path]`)
/// Zero WebView2 RAM (~15 MB), zero GUI window, ideal for batch AI agents & CI farms.
fn run_headless(cfg: CliConfig) {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("Failed to create tokio runtime for headless CutRoom");

    rt.block_on(async move {
        let listener = bind_studio_listener(&cfg).await;
        let actual_port = listener.local_addr().unwrap().port();
        let runtime_info = detect_runtime(actual_port);
        let voices = list_available_voices();
        let fonts = discover_fonts();
        let studio = StudioManager::new(
            runtime_info,
            voices,
            fonts,
            None,
            cfg.max_nvenc,
            true,
            cfg.initial_session_name.clone(),
        );
        if let Some(ref pf) = cfg.port_file {
            write_port_file(pf, actual_port, true);
        }
        let router = build_router(studio);
        let _ = axum::serve(listener, router).await;
    });
}

pub fn run() {
    let cfg = CliConfig::from_env_and_args();
    if cfg.headless {
        run_headless(cfg);
        return;
    }

    let bg_mode = cfg.background;
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let handle = app.handle().clone();
            let (studio_tx, studio_rx) = std::sync::mpsc::channel::<StudioManager>();

            let handle_for_server = handle.clone();
            let cfg_server = cfg.clone();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()
                    .expect("Failed to create tokio runtime for CutRoom server");

                rt.block_on(async move {
                    let listener = bind_studio_listener(&cfg_server).await;
                    let actual_port = listener.local_addr().unwrap().port();
                    let runtime_info = detect_runtime(actual_port);
                    let voices = list_available_voices();
                    let fonts = discover_fonts();
                    let studio = StudioManager::new(
                        runtime_info,
                        voices,
                        fonts,
                        Some(handle_for_server),
                        cfg_server.max_nvenc,
                        false,
                        cfg_server.initial_session_name.clone(),
                    );
                    if let Some(ref pf) = cfg_server.port_file {
                        write_port_file(pf, actual_port, false);
                    }
                    let _ = studio_tx.send(studio.clone());
                    let router = build_router(studio);
                    let _ = axum::serve(listener, router).await;
                });
            });

            let studio = studio_rx
                .recv()
                .expect("Failed to start CutRoom Studio HTTP/MCP server");

            app.manage(studio);

            // If launched with --background / --minimized by an AI Agent, keep out of the user's way
            if bg_mode {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.minimize();
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_sessions_cmd,
            create_session_cmd,
            switch_session_cmd,
            close_session_cmd,
            cancel_session_export_cmd,
            set_session_control_cmd,
            open_session_window_cmd,
            get_snapshot,
            motion_action,
            import_media_files,
            add_clip_cmd,
            add_title_cmd,
            move_clip_cmd,
            trim_clip_cmd,
            split_clip_cmd,
            delete_clips_cmd,
            remove_range_cmd,
            set_speed_cmd,
            set_grade_cmd,
            set_transform_cmd,
            add_zoom_cmd,
            remove_zoom_cmd,
            set_mask_cmd,
            upsert_caption_cmd,
            delete_caption_cmd,
            set_caption_style_cmd,
            import_srt_cmd,
            generate_voiceover_cmd,
            detect_silences_cmd,
            cut_silences_cmd,
            set_audio_cmd,
            set_transition_cmd,
            set_motion_cmd,
            add_sfx_cmd,
            refresh_fonts_cmd,
            open_fonts_folder,
            set_title_style_cmd,
            add_track_cmd,
            set_track_cmd,
            set_sequence_cmd,
            set_marker_cmd,
            set_in_out_cmd,
            set_playhead_cmd,
            undo_cmd,
            redo_cmd,
            save_project_cmd,
            load_project_cmd,
            new_project_cmd,
            start_export_cmd,
            cancel_export_cmd,
            remove_media_cmd,
            duplicate_clip_cmd,
            export_srt_cmd,
            restore_autosave_cmd,
            clear_autosave_cmd,
            transcribe_captions_cmd,
            refresh_whisper_cmd,
            open_whisper_folder,
            open_in_explorer,
        ])
        .run(tauri::generate_context!())
        .expect("error while running CutRoom");
}
