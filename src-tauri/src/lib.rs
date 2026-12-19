pub mod ffmpeg;
pub mod fonts;
pub mod mcp;
pub mod model;
pub mod sfx;
pub mod tts;

use crate::ffmpeg::{detect_runtime, probe_and_index_media};
use crate::fonts::{custom_fonts_dir, discover_fonts, FontInfo};
use crate::mcp::{
    build_router, generate_and_place_voiceover, insert_sfx_into_timeline, start_export_job,
    SharedState,
};
use crate::model::{
    built_in_looks, motion_catalog, parse_srt, transition_catalog, CaptionStyle, Clip, ClipMask,
    ClipMotion, ClipTransform, ColorGrade, EditorStore, ExportJobStatus, ExportRequest, Marker,
    McpLogEntry, MediaAsset, MotionPresetInfo, Project, RuntimeInfo, SilenceSpan, TextStyle,
    Track, TrackKind, Transition, TransitionPresetInfo, TtsRequest, VoiceInfo, ZoomMove,
};
use crate::sfx::{sfx_catalog, SfxInfo};
use crate::tts::{detect_silences, list_available_voices};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{Manager, State};
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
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
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LookPresetInfo {
    pub name: String,
    pub description: String,
    pub grade: ColorGrade,
}

async fn make_snapshot(state: &SharedState) -> Snapshot {
    let store = state.store.lock().await;
    let mut jobs: Vec<ExportJobStatus> = store.export_jobs.values().cloned().collect();
    jobs.sort_by(|a, b| a.id.cmp(&b.id));
    Snapshot {
        duration: store.project.duration(),
        project: store.project.clone(),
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
    }
}

#[tauri::command]
async fn get_snapshot(state: State<'_, SharedState>) -> Result<Snapshot, String> {
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn import_media_files(
    paths: Vec<String>,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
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
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn add_clip_cmd(
    asset_id: String,
    start: Option<f64>,
    track_ref: Option<String>,
    source_start: Option<f64>,
    duration: Option<f64>,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.add_clip(&asset_id, start, track_ref.as_deref(), source_start, duration)?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn add_title_cmd(
    text: String,
    start: f64,
    duration: f64,
    track_ref: Option<String>,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.add_title(text, start, duration, track_ref.as_deref())?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn move_clip_cmd(
    clip_id: String,
    start: f64,
    track_ref: Option<String>,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.move_clip(&clip_id, start, track_ref.as_deref())?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn trim_clip_cmd(
    clip_id: String,
    start: Option<f64>,
    end: Option<f64>,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.trim_clip(&clip_id, start, end)?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn split_clip_cmd(
    clip_id: String,
    at: f64,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.split_clip(&clip_id, at)?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn delete_clips_cmd(
    clip_ids: Vec<String>,
    ripple: bool,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.delete_clips(&clip_ids, ripple)?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn remove_range_cmd(
    start: f64,
    end: f64,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.remove_range(start, end, None)?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_speed_cmd(
    clip_id: String,
    speed: f64,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.set_speed(&clip_id, speed)?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_grade_cmd(
    clip_ids: Vec<String>,
    grade: ColorGrade,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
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
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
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
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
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
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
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
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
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
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.upsert_caption(id, start, end, text);
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn delete_caption_cmd(
    id: String,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.delete_caption(&id);
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_caption_style_cmd(
    style: CaptionStyle,
    hidden: Option<bool>,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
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
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    let text = tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| format!("Failed to read SRT: {e}"))?;
    let parsed = parse_srt(&text);
    {
        let mut store = state.store.lock().await;
        store.set_captions(Some(parsed), None, append, Some(false));
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn generate_voiceover_cmd(
    request: TtsRequest,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    let _ = generate_and_place_voiceover(&state, request).await?;
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn detect_silences_cmd(
    clip_id: String,
    noise_db: f64,
    min_duration: f64,
    state: State<'_, SharedState>,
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
        (ff, asset.path.clone(), clip.start, clip.source_start, clip.speed, clip.duration)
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
async fn cut_silences_cmd(
    clip_id: String,
    noise_db: f64,
    min_duration: f64,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    let spans = detect_silences_cmd(clip_id, noise_db, min_duration, state.clone()).await?;
    {
        let mut store = state.store.lock().await;
        // Cut from latest to earliest so timestamps remain valid
        for sp in spans.into_iter().rev() {
            if sp.duration >= min_duration {
                // Keep a tiny 0.08s breathing pad on each side so speech sounds natural!
                let cut_s = sp.start + 0.08;
                let cut_e = sp.end - 0.08;
                if cut_e > cut_s + 0.12 {
                    let _ = store.remove_range(cut_s, cut_e, None);
                }
            }
        }
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_audio_cmd(
    clip_id: String,
    gain_db: Option<f64>,
    fade_in: Option<f64>,
    fade_out: Option<f64>,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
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
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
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
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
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
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    let _ = insert_sfx_into_timeline(
        &state,
        &sfx_id,
        start,
        track_ref.as_deref(),
        gain_db.unwrap_or(-2.0),
    )
    .await?;
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn refresh_fonts_cmd(state: State<'_, SharedState>) -> Result<Snapshot, String> {
    let fresh = discover_fonts();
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
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.set_title_style(&clip_id, style)?;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn add_track_cmd(kind: TrackKind, state: State<'_, SharedState>) -> Result<Snapshot, String> {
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
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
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
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.set_sequence(width, height, fps, name);
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_marker_cmd(
    time: f64,
    label: String,
    color: Option<String>,
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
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
    state: State<'_, SharedState>,
) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.set_in_out(in_point, out_point);
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn set_playhead_cmd(time: f64, state: State<'_, SharedState>) -> Result<(), String> {
    let mut store = state.store.lock().await;
    store.playhead = time.max(0.0);
    Ok(())
}

#[tauri::command]
async fn undo_cmd(state: State<'_, SharedState>) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.undo();
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn redo_cmd(state: State<'_, SharedState>) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.redo();
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn save_project_cmd(path: String, state: State<'_, SharedState>) -> Result<Snapshot, String> {
    let json_text = {
        let mut store = state.store.lock().await;
        store.project.file_path = Some(path.clone());
        serde_json::to_string_pretty(&store.project).map_err(|e| e.to_string())?
    };
    tokio::fs::write(&path, json_text)
        .await
        .map_err(|e| format!("Failed to save project: {e}"))?;
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn load_project_cmd(path: String, state: State<'_, SharedState>) -> Result<Snapshot, String> {
    let text = tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| format!("Failed to read project: {e}"))?;
    let mut proj: Project =
        serde_json::from_str(&text).map_err(|e| format!("Invalid .cutroom project JSON: {e}"))?;
    proj.file_path = Some(path);
    {
        let mut store = state.store.lock().await;
        store.push_undo();
        store.project = proj;
        store.playhead = 0.0;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn new_project_cmd(state: State<'_, SharedState>) -> Result<Snapshot, String> {
    {
        let mut store = state.store.lock().await;
        store.push_undo();
        store.project = Project::default();
        store.playhead = 0.0;
    }
    Ok(make_snapshot(&state).await)
}

#[tauri::command]
async fn start_export_cmd(
    request: ExportRequest,
    state: State<'_, SharedState>,
) -> Result<String, String> {
    start_export_job((*state).clone(), request).await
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

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let (port_tx, port_rx) = std::sync::mpsc::channel::<(u16, Arc<Mutex<EditorStore>>)>();

            let handle_for_server = handle.clone();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()
                    .expect("Failed to create tokio runtime for CutRoom server");

                rt.block_on(async move {
                    let listener = match TcpListener::bind("127.0.0.1:47920").await {
                        Ok(l) => l,
                        Err(_) => TcpListener::bind("127.0.0.1:0")
                            .await
                            .expect("Failed to bind loopback port"),
                    };
                    let actual_port = listener.local_addr().unwrap().port();
                    let runtime_info = detect_runtime(actual_port);
                    let voices = list_available_voices();
                    let fonts = discover_fonts();
                    let store = Arc::new(Mutex::new(EditorStore::new(runtime_info, voices, fonts)));
                    let _ = port_tx.send((actual_port, store.clone()));

                    let shared = SharedState {
                        store,
                        app_handle: Some(handle_for_server),
                    };
                    let router = build_router(shared);
                    let _ = axum::serve(listener, router).await;
                });
            });

            let (_port, store) = port_rx
                .recv()
                .expect("Failed to start CutRoom local HTTP/MCP server");

            app.manage(SharedState {
                store,
                app_handle: Some(handle),
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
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
            open_in_explorer,
        ])
        .run(tauri::generate_context!())
        .expect("error while running CutRoom");
}
