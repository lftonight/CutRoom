use crate::ffmpeg::{
    build_contact_sheet_jpeg, export_project, extract_frame_jpeg, probe_and_index_media,
};
use crate::fonts::{discover_fonts, resolve_font};
use crate::model::{
    autosave_path, built_in_looks, format_srt, motion_catalog, parse_srt, transition_catalog,
    write_session_autosave_atomic, CaptionItem, ClipKind, ClipMask, ClipMotion, ClipTransform,
    EditorStore, ExportJobStatus, ExportRequest, MaskShape, MotionPreset, Project, TextAnimation,
    TextStyle, TrackKind, Transition, TransitionKind, TtsRequest, ZoomMove,
};
use crate::session::{now_ms, SessionMeta, StudioManager};
use crate::sfx::{ensure_sfx_wav, sfx_catalog};
use crate::tts::{detect_silences, synthesize_voiceover};
use crate::whisper::{detect_whisper, transcribe_media_local, TranscribeRequest};
use axum::body::Body;
use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tauri::Emitter;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt, SeekFrom};
use tokio::sync::{watch, Mutex, Semaphore};
use tower_http::cors::{Any, CorsLayer};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCursorPayload {
    #[serde(default)]
    pub session_id: Option<String>,
    pub agent_id: String,
    pub agent_name: String,
    pub color: String,
    pub action: String,
    pub target_kind: String,
    pub target_id: Option<String>,
    pub time_sec: Option<f64>,
    pub norm_x: Option<f64>,
    pub norm_y: Option<f64>,
    pub click: bool,
    pub dragging: bool,
    pub select_clip_id: Option<String>,
    pub inspector_tab: Option<String>,
    pub ttl_ms: u64,
}

#[derive(Clone)]
pub struct SharedState {
    pub session_id: String,
    pub store: Arc<Mutex<EditorStore>>,
    pub app_handle: Option<tauri::AppHandle>,
    pub export_cancels: Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
    pub nvenc_semaphore: Arc<Semaphore>,
    pub session_meta: Arc<Mutex<SessionMeta>>,
    pub active_session_id: Arc<Mutex<String>>,
    pub(crate) motion_jobs: Arc<crate::motion_jobs::Queue>,
    pub(crate) reframe: Arc<crate::reframe::Queue>,
}

impl SharedState {
    pub fn emit_project_updated(&self) {
        if let Some(ref handle) = self.app_handle {
            let _ = handle.emit("studio-updated", ());
            let _ = handle.emit("project-updated", json!({ "sessionId": self.session_id }));
        }
        // Background atomic per-session autosave for crash recovery
        let store = self.store.clone();
        let sid = self.session_id.clone();
        tokio::spawn(async move {
            let proj = {
                let s = store.lock().await;
                s.project.clone()
            };
            let _ = tokio::task::spawn_blocking(move || write_session_autosave_atomic(&sid, &proj))
                .await;
        });
    }

    pub async fn cancel_export_job(&self, job_id: &str) -> Result<bool, String> {
        let sender = {
            let map = self.export_cancels.lock().await;
            map.get(job_id).cloned()
        };
        if let Some(tx) = sender {
            let _ = tx.send(true);
            {
                let mut store = self.store.lock().await;
                if let Some(job) = store.export_jobs.get_mut(job_id) {
                    if job.state == "running" || job.state == "queued" {
                        job.state = "cancelled".to_string();
                        job.message = Some("Cancelled by user".to_string());
                    }
                }
                store.log_mcp("cancel_export", format!("Cancelled export {job_id}"), true);
            }
            {
                let mut meta = self.session_meta.lock().await;
                meta.last_active_ms = now_ms();
                meta.last_action = "Export cancelled".to_string();
            }
            self.emit_project_updated();
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn emit_playback_command(&self, action: &str, time: Option<f64>) {
        if let Some(ref handle) = self.app_handle {
            let _ = handle.emit(
                "playback-command",
                json!({ "sessionId": self.session_id, "action": action, "time": time }),
            );
        }
    }

    pub fn emit_agent_cursor(&self, cursor: &AgentCursorPayload) {
        if let Some(ref handle) = self.app_handle {
            let mut payload = cursor.clone();
            payload.session_id = Some(self.session_id.clone());
            let _ = handle.emit("agent-cursor", &payload);
        }
    }

    pub fn emit_clear_agent_cursors(&self, agent_id: Option<&str>) {
        if let Some(ref handle) = self.app_handle {
            let _ = handle.emit(
                "agent-cursor-clear",
                json!({ "sessionId": self.session_id, "agentId": agent_id }),
            );
        }
    }
}

#[derive(Deserialize, Default)]
struct SessionQuery {
    session: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CreateSessionBody {
    id: Option<String>,
    name: Option<String>,
    agent_name: Option<String>,
    color: Option<String>,
    activate: Option<bool>,
}

pub fn build_router(studio: StudioManager) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any)
        .expose_headers(Any);

    Router::new()
        .route("/health", get(health_handler))
        .route("/sessions", get(list_sessions_handler).post(create_session_handler))
        .route("/sessions/{session_id}", delete(close_session_handler))
        .route("/sessions/{session_id}/activate", post(activate_session_handler))
        .route("/sessions/{session_id}/control", post(control_session_handler))
        .route("/media/{asset_id}", get(media_range_handler))
        .route("/thumb/{asset_id}", get(thumb_handler))
        .route("/sfx/{sfx_id}", get(sfx_handler))
        .route("/font/{font_id}", get(font_handler))
        .route("/ui/lang", post(ui_lang_handler))
        .route("/ui/view", post(ui_view_handler))
        .route("/ui/open_window", post(ui_open_window_handler))
        .route("/ui/close_windows", post(ui_close_windows_handler))
        .route("/mcp", post(mcp_handler))
        .layer(cors)
        .with_state(studio)
}

async fn health_handler(State(studio): State<StudioManager>) -> impl IntoResponse {
    let (_, active_state) = studio.active_session().await;
    let session_count = studio.sessions.lock().await.len();
    let store = active_state.store.lock().await;
    let wh = detect_whisper();
    Json(json!({
        "ok": true,
        "name": "CutRoom",
        "version": "0.9.0",
        "pid": std::process::id(),
        "headless": studio.headless,
        "multiSession": true,
        "multiWindow": true,
        "controlHandoff": true,
        "whisperReady": wh.ready,
        "whisperModels": wh.models.len(),
        "sessions": session_count,
        "maxNvenc": studio.max_nvenc,
        "runtime": store.runtime,
        "tools": mcp_tool_definitions().len(),
        "agentCursors": true,
        "autosave": autosave_path().exists(),
        "voices": store.voices.len(),
        "fonts": store.fonts.len(),
        "sfx": sfx_catalog().len(),
        "transitions": transition_catalog().len(),
        "motions": motion_catalog().len(),
        "clips": store.project.clips.len(),
        "captions": store.project.captions.len(),
        "assets": store.project.assets.len(),
        "duration": store.project.duration(),
    }))
}

async fn list_sessions_handler(State(studio): State<StudioManager>) -> impl IntoResponse {
    Json(studio.list_overview().await)
}

async fn create_session_handler(
    State(studio): State<StudioManager>,
    Json(body): Json<CreateSessionBody>,
) -> impl IntoResponse {
    let (sid, state, created) = studio
        .create_session(
            body.id.as_deref(),
            body.name.as_deref(),
            body.agent_name.as_deref(),
            body.color.as_deref(),
        )
        .await;
    if body.activate.unwrap_or(false) {
        let _ = studio.set_active_session(&sid).await;
    }
    let mcp_ep = {
        let s = state.store.lock().await;
        s.runtime.mcp_endpoint.clone()
    };
    let meta = state.session_meta.lock().await.clone();
    Json(json!({
        "ok": true,
        "created": created,
        "sessionId": sid,
        "title": meta.title,
        "agentName": meta.agent_name,
        "color": meta.color,
        "mcpEndpoint": mcp_ep,
    }))
}

async fn close_session_handler(
    State(studio): State<StudioManager>,
    AxumPath(session_id): AxumPath<String>,
) -> impl IntoResponse {
    match studio.close_session(&session_id).await {
        Ok(next_active) => Json(json!({
            "ok": true,
            "closed": session_id,
            "activeSessionId": next_active
        }))
        .into_response(),
        Err(e) => (StatusCode::NOT_FOUND, Json(json!({ "ok": false, "error": e }))).into_response(),
    }
}

async fn activate_session_handler(
    State(studio): State<StudioManager>,
    AxumPath(session_id): AxumPath<String>,
) -> impl IntoResponse {
    match studio.set_active_session(&session_id).await {
        Ok(_) => Json(json!({ "ok": true, "activeSessionId": session_id })).into_response(),
        Err(e) => (StatusCode::NOT_FOUND, Json(json!({ "ok": false, "error": e }))).into_response(),
    }
}

#[derive(Deserialize)]
struct ControlBody {
    mode: String,
}

async fn control_session_handler(
    State(studio): State<StudioManager>,
    AxumPath(session_id): AxumPath<String>,
    Json(body): Json<ControlBody>,
) -> impl IntoResponse {
    match studio.set_control_mode(&session_id, &body.mode).await {
        Ok(mode) => Json(json!({ "ok": true, "sessionId": session_id, "mode": mode })).into_response(),
        Err(e) => (StatusCode::NOT_FOUND, Json(json!({ "ok": false, "error": e }))).into_response(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenWindowBody {
    #[serde(alias = "session_id")]
    session_id: String,
    x: Option<f64>,
    y: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
}

async fn ui_open_window_handler(
    State(studio): State<StudioManager>,
    Json(body): Json<OpenWindowBody>,
) -> impl IntoResponse {
    match studio
        .open_session_window(&body.session_id, body.x, body.y, body.width, body.height)
        .await
    {
        Ok(label) => Json(json!({ "ok": true, "window": label, "sessionId": body.session_id })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": e }))).into_response(),
    }
}

async fn ui_close_windows_handler(State(studio): State<StudioManager>) -> impl IntoResponse {
    let closed = studio.close_popout_windows();
    Json(json!({ "ok": true, "closed": closed }))
}

#[derive(Deserialize)]
struct UiLangBody {
    lang: String,
}

async fn ui_lang_handler(
    State(studio): State<StudioManager>,
    Json(body): Json<UiLangBody>,
) -> impl IntoResponse {
    let normalized = if body.lang.eq_ignore_ascii_case("en") {
        "en"
    } else {
        "zh"
    };
    if let Some(ref handle) = studio.app_handle {
        let _ = handle.emit("set-ui-lang", json!({ "lang": normalized }));
    }
    Json(json!({ "ok": true, "lang": normalized }))
}

#[derive(Deserialize)]
struct UiViewBody {
    mode: String,
}

async fn ui_view_handler(
    State(studio): State<StudioManager>,
    Json(body): Json<UiViewBody>,
) -> impl IntoResponse {
    let normalized = if body.mode.eq_ignore_ascii_case("wall") {
        "wall"
    } else {
        "editor"
    };
    if let Some(ref handle) = studio.app_handle {
        let _ = handle.emit("set-ui-view", json!({ "mode": normalized }));
    }
    Json(json!({ "ok": true, "mode": normalized }))
}

fn guess_mime(path: &str) -> &'static str {
    match Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("mp4" | "m4v") => "video/mp4",
        Some("mov") => "video/quicktime",
        Some("webm") => "video/webm",
        Some("mkv") => "video/x-matroska",
        Some("avi") => "video/x-msvideo",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("m4a" | "aac") => "audio/mp4",
        Some("ogg") => "audio/ogg",
        Some("flac") => "audio/flac",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        _ => "application/octet-stream",
    }
}

async fn media_range_handler(
    State(studio): State<StudioManager>,
    AxumPath(asset_id): AxumPath<String>,
    Query(q): Query<SessionQuery>,
    headers: HeaderMap,
) -> Response {
    let file_path = studio
        .find_asset_path_any(&asset_id, q.session.as_deref())
        .await;
    let Some(path) = file_path else {
        return (StatusCode::NOT_FOUND, "Asset not found").into_response();
    };
    let Ok(mut file) = File::open(&path).await else {
        return (StatusCode::NOT_FOUND, "Media file missing on disk").into_response();
    };
    let Ok(meta) = file.metadata().await else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "Failed to stat file").into_response();
    };
    let total_len = meta.len();
    let mime = guess_mime(&path);

    if let Some(range_val) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        if let Some(spec) = range_val.strip_prefix("bytes=") {
            let mut parts = spec.split('-');
            let start = parts
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let max_chunk: u64 = 4 * 1024 * 1024;
            let requested_end = parts
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or_else(|| (start + max_chunk - 1).min(total_len.saturating_sub(1)));
            let end = requested_end.min(total_len.saturating_sub(1));

            if start >= total_len || start > end {
                return (
                    StatusCode::RANGE_NOT_SATISFIABLE,
                    [(
                        header::CONTENT_RANGE,
                        HeaderValue::from_str(&format!("bytes */{total_len}")).unwrap(),
                    )],
                    Body::empty(),
                )
                    .into_response();
            }

            let len = (end - start + 1).min(max_chunk);
            let actual_end = start + len - 1;
            if file.seek(SeekFrom::Start(start)).await.is_err() {
                return (StatusCode::INTERNAL_SERVER_ERROR, "Seek failed").into_response();
            }
            let mut buf = vec![0u8; len as usize];
            if file.read_exact(&mut buf).await.is_err() {
                return (StatusCode::INTERNAL_SERVER_ERROR, "Read failed").into_response();
            }

            let mut resp = Response::new(Body::from(buf));
            *resp.status_mut() = StatusCode::PARTIAL_CONTENT;
            let h = resp.headers_mut();
            h.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
            h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
            h.insert(
                header::CONTENT_LENGTH,
                HeaderValue::from_str(&len.to_string()).unwrap(),
            );
            h.insert(
                header::CONTENT_RANGE,
                HeaderValue::from_str(&format!("bytes {start}-{actual_end}/{total_len}")).unwrap(),
            );
            return resp;
        }
    }

    let Ok(bytes) = tokio::fs::read(&path).await else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "Read failed").into_response();
    };
    let mut resp = Response::new(Body::from(bytes));
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    h.insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&total_len.to_string()).unwrap(),
    );
    resp
}

async fn thumb_handler(
    State(studio): State<StudioManager>,
    AxumPath(asset_id): AxumPath<String>,
    Query(q): Query<SessionQuery>,
) -> Response {
    let thumb_path = studio
        .find_thumb_path_any(&asset_id, q.session.as_deref())
        .await;
    let Some(path) = thumb_path else {
        return (StatusCode::NOT_FOUND, "No thumbnail").into_response();
    };
    let Ok(bytes) = tokio::fs::read(&path).await else {
        return (StatusCode::NOT_FOUND, "Thumbnail missing").into_response();
    };
    let mut resp = Response::new(Body::from(bytes));
    resp.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg"));
    resp
}

async fn sfx_handler(AxumPath(sfx_id): AxumPath<String>) -> Response {
    let Ok(path) = ensure_sfx_wav(&sfx_id) else {
        return (StatusCode::NOT_FOUND, "Unknown SFX id").into_response();
    };
    let Ok(bytes) = tokio::fs::read(&path).await else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "Failed to read SFX").into_response();
    };
    let mut resp = Response::new(Body::from(bytes));
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("audio/wav"));
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=86400"),
    );
    resp
}

async fn font_handler(
    State(studio): State<StudioManager>,
    AxumPath(font_id): AxumPath<String>,
) -> Response {
    let path_opt = {
        let fonts = studio.fonts.lock().await;
        resolve_font(&fonts, Some(&font_id)).map(|f| f.path.clone())
    };
    let Some(path) = path_opt else {
        return (StatusCode::NOT_FOUND, "Font not found").into_response();
    };
    let Ok(bytes) = tokio::fs::read(&path).await else {
        return (StatusCode::NOT_FOUND, "Font file missing").into_response();
    };
    let mime = match Path::new(&path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("otf") => "font/otf",
        Some("ttc") => "font/collection",
        _ => "font/ttf",
    };
    let mut resp = Response::new(Body::from(bytes));
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=86400"),
    );
    resp
}

fn check_loopback_headers(headers: &HeaderMap) -> bool {
    if let Some(host) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) {
        let host_only = host.split(':').next().unwrap_or("");
        if !matches!(host_only, "127.0.0.1" | "localhost" | "[::1]") {
            return false;
        }
    }
    true
}

const MCP_INSTRUCTIONS: &str = "CutRoom is a lightweight native Windows video editor with NVENC hardware export and live Multi-Agent Swarm Cursors. \
Times are in seconds except the scene tools, which use zero-based frame numbers. Call scene_inspect and pass projectId and projectRev as project_id and expected_rev, scene_create to insert, scene_patch with dry_run=true to preview key changes, then commit with a fresh request ID. scene_preview supports isolated scenes or composite timeline frames. scene_render warms local chunks; scene_job reports progress or cancels by jobId. Video tracks are V1, V2, ... (higher tracks overlay lower ones for Picture-in-Picture & titles) \
and audio tracks are A1, A2, .... Key capabilities: \
1) Transitions (26 real FFmpeg xfade presets): call list_transitions + set_transition on clips (dissolve, fadeWhite, wipe, slideLeft, circleOpen, radial, zoomIn, pixelize, hBlur, squeezeH, hlSlice, etc.). \
2) Camera Motion (15 presets): call list_motions + set_motion (kenBurnsIn, kenBurnsOut, dramaticPush, panLeft/Right/Up/Down, handheld, float, dutchTilt, punchZoomIn, whipZoomOut, shakeImpact, heartbeat, vigPulse), plus add_zoom for screen-recording focus zooms and set_transform + set_mask for rounded/circle PiP. \
3) Open-Source SFX Library (20 CC0 procedural studio WAVs): call list_sfx + add_sfx (whoosh_fast, riser_cinematic, boom_impact, pop_bubble, click_mouse, ding_bell, sparkle_magic, etc.). \
4) Fonts (SIL OFL Chinese/English + system fonts): call list_fonts, then pass font_id to set_title_style or set_captions. \
5) Voiceover & Audio Ducking: list_voices + generate_voiceover, set_track_ducking, detect_silences + remove_range. \
6) Live Multi-Agent Cursors: every MCP call renders a live colored virtual AI cursor in the UI (pass optional `_agent: { id, name, color }` in arguments or `X-CutRoom-Agent-Id/Name/Color` HTTP headers to identify parallel agents, or call `agent_cursor` / `clear_agent_cursors` directly). \
Every edit creates an undo step (use history undo/redo).";

fn tool_def(
    name: &str,
    description: &str,
    properties: Value,
    required: &[&str],
    read_only: bool,
) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required
        },
        "annotations": {
            "readOnlyHint": read_only,
            "destructiveHint": false,
            "openWorldHint": false
        }
    })
}

pub fn mcp_tool_definitions() -> Vec<Value> {
    let mutation = json!({
        "project_id":{"type":"string"}, "expected_rev":{"type":"integer"},
        "request_id":{"type":"string"}
    });
    let with_identity = |mut fields: Value| {
        fields.as_object_mut().unwrap().extend(mutation.as_object().unwrap().clone());
        fields
    };
    vec![
        tool_def("auto_reframe", "Recompose a landscape edit per shot. dry_run returns the plan. Apply opens an unsaved portrait copy in this session. Undo restores the original. Use get_project for the revision.",
            with_identity(json!({"shape":{"enum":["3:4","9:16"]},"dry_run":{"type":"boolean"},
                "width":{"enum":[720,1080,1440,2160],"default":1080},"preview_clip_id":{"type":"string"},"preview_frame":{"type":"integer","minimum":0}})),
            &["shape","project_id","expected_rev","request_id","dry_run"],false),
        tool_def("cancel_reframe", "Cancel the matching portrait operation before it commits.",
            json!({"request_id":{"type":"string"}}), &["request_id"],false),
        tool_def("beat_patch", "Edit 48000 Hz timeline beats atomically. put adds or edits a marker. shift moves an audible accent and marker between adjacent beats. snap aligns an unlinked audio clip start to a beat. Read beats and projectRev via get_project.",
            with_identity(json!({"dry_run":{"type":"boolean"},"ops":{"type":"array","minItems":1,"maxItems":256,
                "items":{"type":"object","properties":{"op":{"enum":["put","delete","shift","snap"]},
                  "id":{"type":"string"},"clip_id":{"type":"string"},"sample":{"type":"integer","minimum":0},
                  "beat":{"type":"object","properties":{"id":{"type":"string"},"label":{"type":"string"},
                  "sample":{"type":"integer","minimum":0},"strong":{"type":"boolean"},"locked":{"type":"boolean"}},"required":["id","sample"]}},
                  "required":["op"]}}})), &["project_id","expected_rev","request_id","dry_run","ops"], false),
        tool_def("scene_inspect", "Read the current project revision and, optionally, one clip's editable scene.",
            json!({"project_id":{"type":"string"},"clip_id":{"type":"string"}}), &[], true),
        tool_def("scene_create", "Insert an editable scene into a free range. Supply scene or select the ring or vibe template.",
            with_identity(json!({"track_id":{"type":"string"},"start_frame":{"type":"integer","minimum":0},
                "template":{"enum":["ring","vibe"]},"scene":{"type":"object"}})),
            &["project_id","expected_rev","request_id","track_id","start_frame"],false),
        tool_def("scene_patch", "Edit keys and graphic layers atomically. Use set_layer with field text for titles. Preview via dry_run; preview_frame addresses a local frame.",
            with_identity(json!({"clip_id":{"type":"string"},"scene_id":{"type":"string"},"scope":{"enum":["instance","all_refs"]},
                "dry_run":{"type":"boolean"},"background_asset_id":{"type":["string","null"]},
                "preview_frame":{"type":"integer","minimum":0},
                "ops":{"type":"array","minItems":1,"maxItems":256,"items":{"type":"object","properties":{
                    "op":{"enum":["set_key_value","add_key","delete_key","set_layer","add_layer","delete_layer","move_layer"]},
                    "layer_id":{"type":"string"},"key_id":{"type":"string"},"field":{"type":"string"},
                    "value":{},"index":{"type":"integer","minimum":0},"layer":{"type":"object"},"key":{"type":"object"}},
                    "required":["op"]}}
            })), &["project_id","expected_rev","request_id","clip_id","scene_id","scope","ops","dry_run"], false),
        tool_def("scene_preview", "Preview up to four timeline frames inside a scene clip. Isolated renders the scene alone; composite includes other tracks, transitions and visible captions.",
            json!({"project_id":{"type":"string"},"expected_rev":{"type":"integer"},"clip_id":{"type":"string"},
                "frames":{"type":"array","minItems":1,"maxItems":4,"items":{"type":"integer","minimum":0}},
                "mode":{"enum":["isolated","composite"]},"scope":{"enum":["instance","all_refs"]},
                "ops":{"type":"array"},"background_asset_id":{"type":["string","null"]}}),
            &["project_id","expected_rev","clip_id","frames","mode"],true),
        tool_def("scene_render", "Warm motion chunks in the current session. Returns jobId without changing clips. Use export to produce a video.",
            json!({"project_id":{"type":"string"},"expected_rev":{"type":"integer"},"clip_id":{"type":"string"},
                "quality":{"enum":["proxy","lossless"]}}),
            &["project_id","expected_rev","clip_id","quality"],false),
        tool_def("scene_job", "Poll or cancel a motion job by jobId. Only status is read-only. Returns state, progress, cache hits, misses, blocks and errors.",
            json!({"project_id":{"type":"string"},"job_id":{"type":"string"},"action":{"enum":["status","cancel"]}}),
            &["project_id","job_id","action"],false),
        tool_def(
            "get_project",
            "Returns sequence settings, tracks (with ducking), clips (with transform/zoom/mask/grade), captions, markers, and playhead.",
            json!({}),
            &[],
            true,
        ),
        tool_def(
            "list_media",
            "Lists all imported media assets in the library.",
            json!({}),
            &[],
            true,
        ),
        tool_def(
            "import_media",
            "Imports local video, audio, or image files into the media library.",
            json!({
                "paths": { "type": "array", "items": { "type": "string" } }
            }),
            &["paths"],
            false,
        ),
        tool_def(
            "look_at_media",
            "Returns a JPEG contact sheet (grid of timestamped frames) for a video or image asset.",
            json!({
                "asset_id": { "type": "string" },
                "frames": { "type": "integer", "description": "1-12 (default 6)" }
            }),
            &["asset_id"],
            true,
        ),
        tool_def(
            "get_frame",
            "Extracts a 640px JPEG preview frame of the active timeline clip at a timestamp.",
            json!({ "time": { "type": "number" } }),
            &[],
            true,
        ),
        tool_def(
            "note_media",
            "Saves descriptive notes on a library asset.",
            json!({ "asset_id": { "type": "string" }, "notes": { "type": "string" } }),
            &["asset_id", "notes"],
            false,
        ),
        tool_def(
            "add_clip",
            "Places a library asset onto the timeline. Video with audio adds a linked audio clip on A1.",
            json!({
                "asset_id": { "type": "string" },
                "start": { "type": "number" },
                "track": { "type": "string" },
                "source_start": { "type": "number" },
                "duration": { "type": "number" }
            }),
            &["asset_id"],
            false,
        ),
        tool_def(
            "add_title",
            "Adds an animated text title overlay onto a video track (defaults to V2).",
            json!({
                "text": { "type": "string" },
                "start": { "type": "number" },
                "duration": { "type": "number" },
                "track": { "type": "string" }
            }),
            &["text"],
            false,
        ),
        tool_def(
            "move_clip",
            "Moves a clip (and linked pair) to a new start time and optionally another track.",
            json!({
                "clip_id": { "type": "string" },
                "start": { "type": "number" },
                "track": { "type": "string" }
            }),
            &["clip_id", "start"],
            false,
        ),
        tool_def(
            "trim_clip",
            "Trims a clip's start and/or end edge on the timeline.",
            json!({
                "clip_id": { "type": "string" },
                "start": { "type": "number" },
                "end": { "type": "number" }
            }),
            &["clip_id"],
            false,
        ),
        tool_def(
            "split_clip",
            "Splits a clip (and its linked clip) into two pieces at a timeline timestamp.",
            json!({ "clip_id": { "type": "string" }, "at": { "type": "number" } }),
            &["clip_id", "at"],
            false,
        ),
        tool_def(
            "delete_clips",
            "Deletes clips (and linked pairs). Set ripple=true to close gaps.",
            json!({
                "clip_ids": { "type": "array", "items": { "type": "string" } },
                "ripple": { "type": "boolean" }
            }),
            &["clip_ids"],
            false,
        ),
        tool_def(
            "remove_range",
            "Ripple-deletes a time range [start, end] across all unlocked tracks (or specified tracks).",
            json!({
                "start": { "type": "number" },
                "end": { "type": "number" },
                "tracks": { "type": "array", "items": { "type": "string" } }
            }),
            &["start", "end"],
            false,
        ),
        tool_def(
            "set_speed",
            "Changes clip playback speed (0.1 to 16.0) and ripples following clips.",
            json!({ "clip_id": { "type": "string" }, "speed": { "type": "number" } }),
            &["clip_id", "speed"],
            false,
        ),
        tool_def(
            "set_transform",
            "Sets clip static scale (0.1..4.0), position (x, y in -1..1), and rotation (-180..180) for framing or Picture-in-Picture.",
            json!({
                "clip_id": { "type": "string" },
                "scale": { "type": "number" },
                "x": { "type": "number" },
                "y": { "type": "number" },
                "rotation": { "type": "number" },
                "reset": { "type": "boolean" }
            }),
            &["clip_id"],
            false,
        ),
        tool_def(
            "add_zoom",
            "Adds a smooth zoom-in / hold / zoom-out keyframe animation onto a clip (ideal for focusing on screen UI details).",
            json!({
                "clip_id": { "type": "string" },
                "start": { "type": "number", "description": "Start seconds relative to clip start." },
                "duration": { "type": "number", "description": "Total zoom duration in seconds." },
                "scale": { "type": "number", "description": "Zoom factor e.g. 1.8 (1.05..4.0)." },
                "focus_x": { "type": "number", "description": "Target X in 0..1 (0=left, 0.5=center, 1=right)." },
                "focus_y": { "type": "number", "description": "Target Y in 0..1 (0=top, 0.5=center, 1=bottom)." },
                "ease": { "type": "number", "description": "Ease-in/out seconds (default 0.45)." }
            }),
            &["clip_id", "start", "duration", "scale"],
            false,
        ),
        tool_def(
            "clear_zooms",
            "Removes a specific zoom move (by zoom_id) or all zoom moves from a clip.",
            json!({
                "clip_id": { "type": "string" },
                "zoom_id": { "type": "string" }
            }),
            &["clip_id"],
            false,
        ),
        tool_def(
            "set_mask",
            "Applies a rounded rectangle or circle mask (with optional border & drop shadow) to a visual clip for PiP/webcam overlays.",
            json!({
                "clip_id": { "type": "string" },
                "enabled": { "type": "boolean" },
                "shape": { "type": "string", "enum": ["rect", "rounded", "circle"] },
                "corner_radius": { "type": "number" },
                "border_width": { "type": "number" },
                "border_color": { "type": "string" },
                "shadow": { "type": "boolean" }
            }),
            &["clip_id"],
            false,
        ),
        tool_def(
            "set_grade",
            "Applies color grading and/or a built-in look preset to visual clips.",
            json!({
                "clip_ids": { "type": "array", "items": { "type": "string" } },
                "look": { "type": "string" },
                "look_intensity": { "type": "number" },
                "exposure": { "type": "number" },
                "contrast": { "type": "number" },
                "saturation": { "type": "number" },
                "temperature": { "type": "number" },
                "tint": { "type": "number" },
                "enabled": { "type": "boolean" }
            }),
            &["clip_ids"],
            false,
        ),
        tool_def("list_looks", "Lists built-in color grading looks.", json!({}), &[], true),
        tool_def(
            "set_audio",
            "Sets clip gain (dB) and fade-in / fade-out durations.",
            json!({
                "clip_id": { "type": "string" },
                "gain_db": { "type": "number" },
                "fade_in": { "type": "number" },
                "fade_out": { "type": "number" }
            }),
            &["clip_id"],
            false,
        ),
        tool_def(
            "set_track_ducking",
            "Automatically lowers an audio track (e.g. A2 BGM) whenever another track (e.g. A1 narration) speaks.",
            json!({
                "track": { "type": "string", "description": "Track to duck (e.g. A2)." },
                "duck_under": { "type": "string", "description": "Trigger track (e.g. A1) or 'none' to disable." },
                "duck_db": { "type": "number", "description": "Ducking reduction in dB, e.g. -12 (-30..-1)." }
            }),
            &["track", "duck_under"],
            false,
        ),
        tool_def(
            "detect_silences",
            "Detects silent pauses in a media asset or clip using FFmpeg silencedetect, returning exact start/end timestamps.",
            json!({
                "asset_id": { "type": "string" },
                "clip_id": { "type": "string" },
                "noise_db": { "type": "number", "description": "Threshold in dB (default -35)." },
                "min_duration": { "type": "number", "description": "Minimum pause length in seconds (default 0.5)." }
            }),
            &[],
            true,
        ),
        tool_def(
            "list_voices",
            "Lists all installed Windows 11 offline TTS voices available for generate_voiceover.",
            json!({}),
            &[],
            true,
        ),
        tool_def(
            "generate_voiceover",
            "Synthesizes speech audio from text (offline Windows 11 voices or optional OpenAI-compatible TTS endpoint), imports it, places it on an audio track, and optionally adds a matching subtitle.",
            json!({
                "text": { "type": "string", "description": "Spoken script text." },
                "voice": { "type": "string", "description": "Voice name from list_voices (e.g. 'Microsoft Huihui', 'Microsoft Kangkang', 'Microsoft Yaoyao')." },
                "rate": { "type": "number", "description": "Speaking speed multiplier 0.6..1.8 (default 1.0)." },
                "start": { "type": "number", "description": "Timeline start in seconds (default: end of target track)." },
                "track": { "type": "string", "description": "Target audio track (default A1)." },
                "add_caption": { "type": "boolean", "description": "Also add matching caption on CC track (default true)." },
                "api_endpoint": { "type": "string", "description": "Optional OpenAI-compatible /v1/audio/speech URL." },
                "api_key": { "type": "string" },
                "api_model": { "type": "string" }
            }),
            &["text"],
            false,
        ),
        tool_def(
            "set_captions",
            "Sets or appends captions on the CC subtitle track and updates subtitle styling/animation.",
            json!({
                "items": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "start": { "type": "number" },
                            "end": { "type": "number" },
                            "text": { "type": "string" }
                        },
                        "required": ["start", "end", "text"]
                    }
                },
                "append": { "type": "boolean" },
                "hidden": { "type": "boolean" },
                "font_size": { "type": "number" },
                "color": { "type": "string" },
                "bg_color": { "type": "string" },
                "bg_opacity": { "type": "number" },
                "y": { "type": "number" },
                "animation": { "type": "string", "enum": ["none", "fade", "pop", "slideUp", "slideLeft"] },
                "font_id": { "type": "string", "description": "Font ID or family name from list_fonts (e.g. 'ofl_smileysans-oblique', '得意黑', 'LXGW WenKai')." }
            }),
            &[],
            false,
        ),
        tool_def(
            "import_srt",
            "Imports an .srt subtitle file directly onto the CC caption track.",
            json!({
                "path": { "type": "string" },
                "append": { "type": "boolean" }
            }),
            &["path"],
            false,
        ),
        tool_def(
            "list_transitions",
            "Lists all 26 open-source FFmpeg xfade transition presets (grouped by category).",
            json!({}),
            &[],
            true,
        ),
        tool_def(
            "set_transition",
            "Sets one of 26 real xfade transitions into a clip (use list_transitions for IDs, or 'none' to clear).",
            json!({
                "clip_id": { "type": "string" },
                "kind": { "type": "string", "description": "Transition ID from list_transitions (e.g. dissolve, fadeWhite, dipToBlack, wipe, wipeRight, slideLeft, smoothLeft, circleOpen, radial, horzOpen, zoomIn, pixelize, hBlur, squeezeH, hlSlice) or 'none'." },
                "duration": { "type": "number", "description": "Duration in seconds (default 0.5)." }
            }),
            &["clip_id", "kind"],
            false,
        ),
        tool_def(
            "list_motions",
            "Lists all 15 built-in camera motion presets (Ken Burns, Pan, Handheld, ShakeImpact, PunchZoomIn, DutchTilt, VigPulse, etc.).",
            json!({}),
            &[],
            true,
        ),
        tool_def(
            "set_motion",
            "Applies or clears a camera motion preset on a visual clip (previewed live & rendered via FFmpeg).",
            json!({
                "clip_id": { "type": "string" },
                "preset": { "type": "string", "description": "Motion preset ID from list_motions (e.g. kenBurnsIn, dramaticPush, panLeft, handheld, float, punchZoomIn, whipZoomOut, shakeImpact, heartbeat, dutchTilt, vigPulse) or 'none'." },
                "intensity": { "type": "number", "description": "Motion strength 0.2..2.0 (default 1.0)." },
                "speed": { "type": "number", "description": "Motion speed multiplier 0.5..2.0 (default 1.0)." }
            }),
            &["clip_id", "preset"],
            false,
        ),
        tool_def(
            "list_sfx",
            "Lists all 20 built-in CC0 studio sound effects (whooshes, risers, booms, pops, clicks, dings, sparkles, etc.).",
            json!({}),
            &[],
            true,
        ),
        tool_def(
            "add_sfx",
            "Synthesizes (or reuses cached) open-source WAV sound effect from list_sfx and places it onto a free audio track.",
            json!({
                "sfx_id": { "type": "string", "description": "SFX ID from list_sfx (e.g. whoosh_fast, boom_impact, pop_bubble, ding_bell)." },
                "start": { "type": "number", "description": "Timeline start in seconds (default: current playhead)." },
                "track": { "type": "string", "description": "Optional audio track name/ID (defaults to free secondary audio track)." },
                "gain_db": { "type": "number", "description": "Volume gain in dB (default -2.0)." }
            }),
            &["sfx_id"],
            false,
        ),
        tool_def(
            "list_fonts",
            "Lists all available open-source SIL OFL fonts (in %LOCALAPPDATA%\\CutRoom\\fonts) and curated system fonts for titles & captions.",
            json!({}),
            &[],
            true,
        ),
        tool_def(
            "set_title_style",
            "Updates text content, font, font size, hex color, position, animation (none/fade/pop/slideUp/slideLeft/typewriter), and background pill box of a title clip.",
            json!({
                "clip_id": { "type": "string" },
                "text": { "type": "string" },
                "font_id": { "type": "string", "description": "Font ID or family name from list_fonts (e.g. '得意黑', 'ofl_smileysans-oblique', 'Ma Shan Zheng')." },
                "font_size": { "type": "number" },
                "color": { "type": "string" },
                "x": { "type": "number" },
                "y": { "type": "number" },
                "animation": { "type": "string", "enum": ["none", "fade", "pop", "slideUp", "slideLeft", "typewriter"] },
                "bg_box": { "type": "boolean" },
                "bg_color": { "type": "string" }
            }),
            &["clip_id"],
            false,
        ),
        tool_def(
            "add_track",
            "Adds a new video or audio track.",
            json!({ "kind": { "type": "string", "enum": ["video", "audio"] } }),
            &["kind"],
            false,
        ),
        tool_def(
            "set_sequence",
            "Updates project resolution (width, height), frame rate (fps), or name.",
            json!({
                "width": { "type": "integer" },
                "height": { "type": "integer" },
                "fps": { "type": "number" },
                "name": { "type": "string" }
            }),
            &[],
            false,
        ),
        tool_def(
            "set_marker",
            "Adds a timeline marker at a timestamp.",
            json!({
                "time": { "type": "number" },
                "label": { "type": "string" },
                "color": { "type": "string" }
            }),
            &["time", "label"],
            false,
        ),
        tool_def(
            "playback",
            "Controls timeline playback (play, pause, or seek).",
            json!({
                "action": { "type": "string", "enum": ["play", "pause", "seek"] },
                "time": { "type": "number" }
            }),
            &["action"],
            false,
        ),
        tool_def(
            "history",
            "Undoes or redoes the last edit.",
            json!({ "action": { "type": "string", "enum": ["undo", "redo"] } }),
            &["action"],
            false,
        ),
        tool_def(
            "export",
            "Starts NVENC/FFmpeg export with multi-aspect reframing (16:9, 9:16, 3:4, 4:3, 4:5, 1:1, 21:9, or custom width/height), 720p/1080p/2K/4K, multi-format output (mp4/mov/mkv/webm/gif), ASS captions, sidechain ducking, and 48kHz LUFS loudness.",
            json!({
                "output_path": { "type": "string" },
                "shape": { "type": "string", "enum": ["original", "landscape", "16:9", "vertical", "9:16", "square", "1:1", "portrait", "4:5", "portrait34", "3:4", "classic43", "4:3", "cinema", "21:9"] },
                "width": { "type": "integer", "description": "Optional explicit output width (paired with height)" },
                "height": { "type": "integer", "description": "Target resolution height (e.g. 720, 1080, 1440, 2160 for 4K)" },
                "fps": { "type": "number", "description": "Optional output frame rate override (e.g. 24, 30, 60)" },
                "format": { "type": "string", "enum": ["auto", "mp4", "mov", "mkv", "webm", "gif"], "description": "Container format (auto-inferred from output_path extension if omitted)" },
                "codec": { "type": "string", "enum": ["h264_nvenc", "hevc_nvenc", "h264_qsv", "libx264", "libx265", "prores", "vp9", "gif"] },
                "quality": { "type": "string", "enum": ["high", "web", "draft"] },
                "loudness_lufs": { "type": "number" },
                "range_only": { "type": "boolean" },
                "burn_captions": { "type": "boolean" }
            }),
            &["output_path"],
            false,
        ),
        tool_def(
            "export_status",
            "Checks progress and status of an export job.",
            json!({ "job_id": { "type": "string" } }),
            &[],
            true,
        ),
        tool_def(
            "whisper_status",
            "Inspects optional local whisper.cpp CLI installation and downloaded GGML models for offline 1-click auto-subtitles.",
            json!({}),
            &[],
            true,
        ),
        tool_def(
            "transcribe_captions",
            "Transcribes a video/audio clip (or the active timeline's primary audio/video clip) locally using optional whisper.cpp and populates timestamped captions directly onto the CC track.",
            json!({
                "clip_id": { "type": "string", "description": "Optional timeline clip ID to transcribe (auto-picks primary speech/video clip if omitted)" },
                "asset_id": { "type": "string", "description": "Optional media asset ID to transcribe from 0.0s" },
                "language": { "type": "string", "description": "Language code: auto | zh | en | ja | ko (default: auto)" },
                "model": { "type": "string", "description": "Optional GGML model filename or stem (e.g. 'base', 'small', 'turbo', 'ggml-base.bin')" },
                "replace_existing": { "type": "boolean", "description": "Replace existing CC captions instead of merging (default: false)" },
                "max_len": { "type": "integer", "description": "Optional max characters per subtitle line (8..120)" },
                "prompt": { "type": "string", "description": "Optional initial prompt to guide terminology or script style" }
            }),
            &[],
            false,
        ),
        tool_def(
            "agent_cursor",
            "Displays or animates one or more live multiplayer AI cursors on the CutRoom canvas (supports single cursor fields or a `cursors` array for parallel multi-agent choreography).",
            json!({
                "agent_id": { "type": "string", "description": "Unique agent cursor ID (e.g. 'director', 'colorist', 'audio', 'caption', 'scout')" },
                "agent_name": { "type": "string", "description": "Display label next to the cursor" },
                "color": { "type": "string", "description": "Hex accent color (e.g. '#38BDF8', '#C084FC', '#34D399', '#F59E0B')" },
                "action": { "type": "string", "description": "Live action status badge text" },
                "target_kind": { "type": "string", "description": "DOM anchor: media-bin | media-item | viewport | timeline-ruler | timeline-track | timeline-clip | timeline-caption | inspector-wheels | inspector-grade | inspector-fx | inspector-voice | inspector-mcp | btn-export | custom" },
                "target_id": { "type": "string", "description": "Optional clip_id, asset_id, or track name ('V1','V2','A1','A2','CC')" },
                "time_sec": { "type": "number", "description": "Optional timeline timestamp in seconds" },
                "norm_x": { "type": "number", "description": "Optional normalized 0..1 X position" },
                "norm_y": { "type": "number", "description": "Optional normalized 0..1 Y position" },
                "click": { "type": "boolean", "description": "Trigger click ripple animation" },
                "dragging": { "type": "boolean", "description": "Show active drag/tether trail" },
                "select_clip_id": { "type": "string", "description": "Optionally focus/select a clip in the Inspector" },
                "inspector_tab": { "type": "string", "description": "Optional right inspector tab: inspector | fx | voice | mcp" },
                "ttl_ms": { "type": "integer", "description": "Auto-fade duration in ms (default 6500)" },
                "cursors": { "type": "array", "items": { "type": "object" }, "description": "Batch list of cursor payloads to animate simultaneously" }
            }),
            &[],
            false,
        ),
        tool_def(
            "clear_agent_cursors",
            "Clears active virtual AI agent cursors from the UI (omit agent_id to clear all).",
            json!({
                "agent_id": { "type": "string", "description": "Optional specific agent cursor ID to dismiss" }
            }),
            &[],
            false,
        ),
        tool_def(
            "new_project",
            "Resets CutRoom to a clean blank project (undoable with history undo). Ideal before starting a fresh video edit without restarting CutRoom.",
            json!({
                "name": { "type": "string", "description": "Optional project name" },
                "width": { "type": "integer", "description": "Sequence width (default 1920)" },
                "height": { "type": "integer", "description": "Sequence height (default 1080)" },
                "fps": { "type": "number", "description": "Frames per second (default 30)" }
            }),
            &[],
            false,
        ),
        tool_def(
            "save_project",
            "Saves the current CutRoom project (.cutroom JSON) atomically to disk.",
            json!({
                "path": { "type": "string", "description": "Destination .cutroom file path" },
                "flatten_motion": {"type":"boolean","description":"Write a separate legacy project with baked motion clips."}
            }),
            &["path"],
            false,
        ),
        tool_def(
            "load_project",
            "Loads an existing .cutroom project file from disk (undoable).",
            json!({
                "path": { "type": "string", "description": "Source .cutroom file path" }
            }),
            &["path"],
            false,
        ),
        tool_def(
            "export_srt",
            "Exports the CC subtitle track to a UTF-8 .srt SubRip file.",
            json!({
                "output_path": { "type": "string", "description": "Destination .srt file path" }
            }),
            &["output_path"],
            false,
        ),
        tool_def(
            "remove_media",
            "Removes a media asset from the library along with any timeline clips referencing it (undoable).",
            json!({
                "asset_id": { "type": "string", "description": "Media asset ID to remove" }
            }),
            &["asset_id"],
            false,
        ),
        tool_def(
            "cancel_export",
            "Cancels a currently running or queued background FFmpeg export job and cleans up partial output.",
            json!({
                "job_id": { "type": "string", "description": "Running export job ID" }
            }),
            &["job_id"],
            false,
        ),
        tool_def(
            "create_session",
            "Creates a completely isolated concurrent editing workspace session (like a new tab in Egolite/Studio Monitor) so multiple AI Agents can edit & export different videos simultaneously without interfering with each other.",
            json!({
                "session_id": { "type": "string", "description": "Optional custom session slug (e.g. 'antigravity-01' or 'workbuddy-02')" },
                "name": { "type": "string", "description": "Display title for the workspace tab" },
                "agent_name": { "type": "string", "description": "Owner Agent name (e.g. 'Antigravity', 'WorkBuddy', 'Batch #1')" },
                "color": { "type": "string", "description": "Optional hex status dot color" },
                "activate": { "type": "boolean", "description": "Whether to switch the desktop UI view to this tab immediately" }
            }),
            &[],
            false,
        ),
        tool_def(
            "list_sessions",
            "Lists all active concurrent Studio sessions, their owner Agent, clip count, duration, status, MCP URL, and live export progress.",
            json!({}),
            &[],
            true,
        ),
        tool_def(
            "close_session",
            "Closes an isolated workspace session and cancels any running export inside it without affecting other concurrent sessions.",
            json!({
                "session_id": { "type": "string", "description": "Session ID to close" }
            }),
            &["session_id"],
            false,
        ),
    ]
}

fn parse_animation(s: &str) -> TextAnimation {
    match s {
        "fade" => TextAnimation::Fade,
        "pop" => TextAnimation::Pop,
        "slideUp" | "slide_up" => TextAnimation::SlideUp,
        "slideLeft" | "slide_left" => TextAnimation::SlideLeft,
        "typewriter" => TextAnimation::Typewriter,
        _ => TextAnimation::None,
    }
}

fn default_agent_persona(tool_name: &str) -> (&'static str, &'static str, &'static str) {
    match tool_name {
        "import_media" | "remove_media" | "list_media" | "look_at_media" | "note_media" => {
            ("scout", "Scout · 素材库", "#818CF8")
        }
        "set_grade" | "set_motion" | "set_transition" | "add_zoom" | "remove_zoom"
        | "set_transform" | "set_mask" | "get_frame" | "list_looks" | "list_transitions"
        | "list_motions" => ("colorist", "Color · 调色运镜", "#C084FC"),
        "generate_voiceover" | "add_sfx" | "set_audio" | "set_track_ducking"
        | "detect_silences" | "list_voices" | "list_sfx" => ("audio", "Audio · 配音音效", "#34D399"),
        "add_title" | "set_title_style" | "set_captions" | "import_srt" | "export_srt"
        | "transcribe_captions" | "whisper_status" | "list_fonts" => {
            ("caption", "Caption · Whisper", "#F59E0B")
        }
        "export" | "export_status" | "cancel_export" => ("render", "Render · NVENC", "#FB7185"),
        _ => ("director", "Director · 剪辑", "#38BDF8"),
    }
}

fn resolve_agent_identity(
    tool_name: &str,
    headers: &HeaderMap,
    args: &Value,
) -> (String, String, String) {
    let (def_id, def_name, def_color) = default_agent_persona(tool_name);
    let agent_obj = args.get("_agent");

    let header_str = |k: &str| {
        headers
            .get(k)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
    };

    let id = agent_obj
        .and_then(|a| a.get("id"))
        .and_then(|v| v.as_str())
        .or_else(|| args.get("agent_id").and_then(|v| v.as_str()))
        .map(String::from)
        .or_else(|| header_str("x-cutroom-agent-id"))
        .unwrap_or_else(|| def_id.to_string());

    let name = agent_obj
        .and_then(|a| a.get("name"))
        .and_then(|v| v.as_str())
        .or_else(|| args.get("agent_name").and_then(|v| v.as_str()))
        .map(String::from)
        .or_else(|| header_str("x-cutroom-agent-name"))
        .unwrap_or_else(|| def_name.to_string());

    let color = agent_obj
        .and_then(|a| a.get("color"))
        .and_then(|v| v.as_str())
        .or_else(|| args.get("agent_color").and_then(|v| v.as_str()))
        .map(String::from)
        .or_else(|| header_str("x-cutroom-agent-color"))
        .unwrap_or_else(|| def_color.to_string());

    (id, name, color)
}

async fn emit_auto_cursor_for_tool(
    state: &SharedState,
    headers: &HeaderMap,
    tool_name: &str,
    args: &Value,
    pre_phase: bool,
) {
    if matches!(tool_name, "agent_cursor" | "clear_agent_cursors") {
        return;
    }

    let (agent_id, agent_name, color) = resolve_agent_identity(tool_name, headers, args);

    let (clip_meta, playhead, last_asset_id) = {
        let store = state.store.lock().await;
        let cid = args
            .get("clip_id")
            .and_then(|v| v.as_str())
            .or_else(|| {
                args.get("clip_ids")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|v| v.as_str())
            });
        let cmeta = cid.and_then(|id| {
            store.project.clips.iter().find(|c| c.id == id).map(|c| {
                let tname = store
                    .project
                    .tracks
                    .iter()
                    .find(|t| t.id == c.track_id)
                    .map(|t| t.name.clone())
                    .unwrap_or_else(|| "V1".to_string());
                (c.id.clone(), tname, c.start + c.duration * 0.5, c.name.clone())
            })
        });
        let last_aid = store.project.assets.last().map(|a| a.id.clone());
        (cmeta, store.playhead, last_aid)
    };

    let (action, target_kind, target_id, time_sec, norm_x, norm_y, select_clip_id, inspector_tab) =
        match tool_name {
            "import_media" => {
                let cnt = args["paths"].as_array().map(|a| a.len()).unwrap_or(1);
                let act = if pre_phase {
                    format!("📥 正在索引 {cnt} 个素材...")
                } else {
                    format!("+ 已导入 {cnt} 个素材")
                };
                (
                    act,
                    if pre_phase || last_asset_id.is_none() {
                        "media-bin".to_string()
                    } else {
                        "media-item".to_string()
                    },
                    if pre_phase { None } else { last_asset_id },
                    None,
                    None,
                    None,
                    None,
                    None,
                )
            }
            "list_media" | "look_at_media" | "note_media" => {
                let aid = args["asset_id"].as_str().map(String::from);
                (
                    if tool_name == "look_at_media" {
                        "👁 分析视频关键帧".to_string()
                    } else {
                        "🔎 检索媒体库素材".to_string()
                    },
                    if aid.is_some() {
                        "media-item".to_string()
                    } else {
                        "media-bin".to_string()
                    },
                    aid,
                    None,
                    None,
                    None,
                    None,
                    None,
                )
            }
            "add_clip" => {
                let tr = args["track"].as_str().unwrap_or("V1").to_string();
                let st = args["start"].as_f64().unwrap_or(playhead);
                (
                    format!("＋ 铺入轨道 {tr} @ {st:.1}s"),
                    "timeline-track".to_string(),
                    Some(tr),
                    Some(st + 1.2),
                    None,
                    None,
                    None,
                    None,
                )
            }
            "move_clip" | "trim_clip" | "split_clip" | "set_speed" => {
                let act = match tool_name {
                    "split_clip" => format!(
                        "✂ 分割片段 @ {:.1}s",
                        args["at"].as_f64().unwrap_or(playhead)
                    ),
                    "trim_clip" => "↔ 精修片段入出点".to_string(),
                    "set_speed" => format!(
                        "⚡ 变速 {:.2}x",
                        args["speed"].as_f64().unwrap_or(1.0)
                    ),
                    _ => "⇄ 调整时间线位置".to_string(),
                };
                if let Some((cid, _tname, mid, _)) = clip_meta {
                    (
                        act,
                        "timeline-clip".to_string(),
                        Some(cid.clone()),
                        Some(args["at"].as_f64().or_else(|| args["start"].as_f64()).unwrap_or(mid)),
                        None,
                        None,
                        Some(cid),
                        None,
                    )
                } else {
                    (
                        act,
                        "timeline-track".to_string(),
                        Some("V1".to_string()),
                        Some(playhead),
                        None,
                        None,
                        None,
                        None,
                    )
                }
            }
            "delete_clips" | "remove_range" => (
                "⌫ 清理多余片段".to_string(),
                "timeline-track".to_string(),
                Some("V1".to_string()),
                Some(args["start"].as_f64().unwrap_or(playhead)),
                None,
                None,
                None,
                None,
            ),
            "set_grade" => {
                let look = args["look"].as_str().unwrap_or("自定义调色");
                let sel = clip_meta.as_ref().map(|(id, _, _, _)| id.clone());
                (
                    format!("🎨 电影调色 · {look}"),
                    "inspector-wheels".to_string(),
                    None,
                    None,
                    None,
                    None,
                    sel,
                    Some("inspector".to_string()),
                )
            }
            "set_motion" => {
                let preset = args["preset"].as_str().unwrap_or("kenBurnsIn");
                let sel = clip_meta.as_ref().map(|(id, _, _, _)| id.clone());
                let mid = clip_meta.as_ref().map(|(_, _, m, _)| *m);
                (
                    format!("🎥 套用运镜 · {preset}"),
                    if sel.is_some() {
                        "timeline-clip".to_string()
                    } else {
                        "viewport".to_string()
                    },
                    sel.clone(),
                    mid,
                    None,
                    None,
                    sel,
                    None,
                )
            }
            "set_transition" => {
                let kind = args["kind"].as_str().unwrap_or("dissolve");
                let sel = clip_meta.as_ref().map(|(id, _, _, _)| id.clone());
                let mid = clip_meta.as_ref().map(|(_, _, m, _)| *m);
                (
                    format!("✦ xfade 转场 · {kind}"),
                    if sel.is_some() {
                        "timeline-clip".to_string()
                    } else {
                        "timeline-track".to_string()
                    },
                    sel.clone().or_else(|| Some("V1".to_string())),
                    mid,
                    None,
                    None,
                    sel,
                    None,
                )
            }
            "add_zoom" | "set_transform" | "set_mask" => {
                let fx = args["focus_x"].as_f64().unwrap_or(0.5);
                let fy = args["focus_y"].as_f64().unwrap_or(0.5);
                let sel = clip_meta.as_ref().map(|(id, _, _, _)| id.clone());
                let act = if tool_name == "add_zoom" {
                    format!("🔍 聚焦推拉 {:.1}x", args["scale"].as_f64().unwrap_or(1.5))
                } else if tool_name == "set_mask" {
                    "◯ 画中画遮罩".to_string()
                } else {
                    "⤢ 画面构图缩放".to_string()
                };
                (
                    act,
                    "viewport".to_string(),
                    None,
                    None,
                    Some(fx),
                    Some(fy),
                    sel,
                    None,
                )
            }
            "generate_voiceover" => {
                let st = args["start"].as_f64().unwrap_or(playhead);
                let tr = args["track"].as_str().unwrap_or("A1").to_string();
                let act = if pre_phase {
                    "🎙️ 正在合成 TTS 配音...".to_string()
                } else {
                    format!("🎙️ TTS 配音落轨 {tr}")
                };
                (
                    act,
                    "timeline-track".to_string(),
                    Some(tr),
                    Some(st + 1.0),
                    None,
                    None,
                    None,
                    None,
                )
            }
            "add_sfx" => {
                let sfx = args["sfx_id"].as_str().unwrap_or("sfx");
                let st = args["start"].as_f64().unwrap_or(playhead);
                let tr = args["track"].as_str().unwrap_or("A2").to_string();
                (
                    format!("🔊 铺设音效 · {sfx}"),
                    "timeline-track".to_string(),
                    Some(tr),
                    Some(st),
                    None,
                    None,
                    None,
                    None,
                )
            }
            "set_audio" | "set_track_ducking" | "detect_silences" => {
                let act = match tool_name {
                    "set_track_ducking" => "🎚️ BGM 侧链自动闪避".to_string(),
                    "detect_silences" => "🔇 检测静音气口".to_string(),
                    _ => "🎚️ 混音音量淡入淡出".to_string(),
                };
                (
                    act,
                    "timeline-track".to_string(),
                    Some("A2".to_string()),
                    Some(playhead),
                    None,
                    None,
                    None,
                    None,
                )
            }
            "add_title" | "set_title_style" => {
                let raw_t = args["text"].as_str().unwrap_or("突出标题");
                let short: String = raw_t.chars().take(12).collect();
                let st = args["start"].as_f64().unwrap_or(playhead);
                let sel = clip_meta.as_ref().map(|(id, _, _, _)| id.clone());
                let x = args["x"].as_f64();
                let y = args["y"].as_f64();
                if tool_name == "set_title_style" && (x.is_some() || y.is_some()) {
                    (
                        format!("✨ 排版样式 · {short}"),
                        "viewport".to_string(),
                        None,
                        None,
                        Some(x.unwrap_or(0.5)),
                        Some(y.unwrap_or(0.5)),
                        sel,
                        None,
                    )
                } else {
                    (
                        format!("Aa 醒目标题 · {short}"),
                        "timeline-track".to_string(),
                        Some(args["track"].as_str().unwrap_or("V2").to_string()),
                        Some(st + 1.0),
                        None,
                        None,
                        sel,
                        None,
                    )
                }
            }
            "transcribe_captions" => (
                if pre_phase {
                    "Whisper 本地识别语音中".to_string()
                } else {
                    "Whisper 自动字幕已上轨".to_string()
                },
                "timeline-track".to_string(),
                Some("CC".to_string()),
                Some(playhead + 1.0),
                None,
                None,
                None,
                Some("voice".to_string()),
            ),
            "set_captions" | "import_srt" => {
                let cnt = args["captions"].as_array().map(|a| a.len()).unwrap_or(0);
                let act = if cnt > 0 {
                    format!("CC 同步 {cnt} 条双语/中文字幕")
                } else {
                    "CC 样式与字幕轨同步".to_string()
                };
                (
                    act,
                    "timeline-track".to_string(),
                    Some("CC".to_string()),
                    Some(playhead + 1.5),
                    None,
                    None,
                    None,
                    None,
                )
            }
            "playback" => {
                let t = args["time"].as_f64().unwrap_or(playhead);
                (
                    format!("▶ 定位播放头 {t:.1}s"),
                    "timeline-ruler".to_string(),
                    None,
                    Some(t),
                    None,
                    None,
                    None,
                    None,
                )
            }
            "set_marker" => {
                let t = args["time"].as_f64().unwrap_or(playhead);
                let lbl = args["label"].as_str().unwrap_or("Marker");
                (
                    format!("⚑ 章节标记 · {lbl}"),
                    "timeline-ruler".to_string(),
                    None,
                    Some(t),
                    None,
                    None,
                    None,
                    None,
                )
            }
            "export" | "export_status" => (
                if tool_name == "export" {
                    "🚀 启动 NVENC 硬件导出".to_string()
                } else {
                    "⏳ 监测 NVENC 导出进度".to_string()
                },
                "btn-export".to_string(),
                None,
                None,
                None,
                None,
                None,
                None,
            ),
            "get_frame" => (
                "👁 视觉抽帧质检".to_string(),
                "viewport".to_string(),
                None,
                None,
                Some(0.52),
                Some(0.46),
                None,
                None,
            ),
            _ => (
                format!("⚡ {tool_name}"),
                "viewport".to_string(),
                None,
                None,
                Some(0.5),
                Some(0.5),
                None,
                None,
            ),
        };

    state.emit_agent_cursor(&AgentCursorPayload {
        session_id: Some(state.session_id.clone()),
        agent_id,
        agent_name,
        color,
        action,
        target_kind,
        target_id,
        time_sec,
        norm_x,
        norm_y,
        click: !pre_phase,
        dragging: pre_phase,
        select_clip_id,
        inspector_tab,
        ttl_ms: 7000,
    });
}

fn parse_cursor_payload(v: &Value) -> AgentCursorPayload {
    AgentCursorPayload {
        session_id: None,
        agent_id: v["agent_id"]
            .as_str()
            .or_else(|| v["agentId"].as_str())
            .unwrap_or("director")
            .to_string(),
        agent_name: v["agent_name"]
            .as_str()
            .or_else(|| v["agentName"].as_str())
            .unwrap_or("AI Agent")
            .to_string(),
        color: v["color"].as_str().unwrap_or("#38BDF8").to_string(),
        action: v["action"].as_str().unwrap_or("协同编辑中").to_string(),
        target_kind: v["target_kind"]
            .as_str()
            .or_else(|| v["targetKind"].as_str())
            .unwrap_or("viewport")
            .to_string(),
        target_id: v["target_id"]
            .as_str()
            .or_else(|| v["targetId"].as_str())
            .map(String::from),
        time_sec: v["time_sec"].as_f64().or_else(|| v["timeSec"].as_f64()),
        norm_x: v["norm_x"].as_f64().or_else(|| v["normX"].as_f64()),
        norm_y: v["norm_y"].as_f64().or_else(|| v["normY"].as_f64()),
        click: v["click"].as_bool().unwrap_or(true),
        dragging: v["dragging"].as_bool().unwrap_or(false),
        select_clip_id: v["select_clip_id"]
            .as_str()
            .or_else(|| v["selectClipId"].as_str())
            .map(String::from),
        inspector_tab: v["inspector_tab"]
            .as_str()
            .or_else(|| v["inspectorTab"].as_str())
            .map(String::from),
        ttl_ms: v["ttl_ms"]
            .as_u64()
            .or_else(|| v["ttlMs"].as_u64())
            .unwrap_or(6500)
            .clamp(800, 30000),
    }
}

async fn mcp_handler(
    State(studio): State<StudioManager>,
    Query(q): Query<SessionQuery>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if !check_loopback_headers(&headers) {
        return (StatusCode::FORBIDDEN, "Loopback access only").into_response();
    }

    let id = body.get("id").cloned();
    let method = body
        .get("method")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let params = body.get("params").cloned().unwrap_or(json!({}));

    if method == "notifications/initialized" || method.starts_with("notifications/") {
        return StatusCode::ACCEPTED.into_response();
    }

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2025-03-26",
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "CutRoom", "version": env!("CARGO_PKG_VERSION") },
            "instructions": MCP_INSTRUCTIONS
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": mcp_tool_definitions() })),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let args = params.get("arguments").cloned().unwrap_or(json!({}));

            // Studio-level multi-session management tools
            if matches!(name, "create_session" | "list_sessions" | "close_session") {
                match execute_studio_tool(&studio, name, args).await {
                    Ok(content) => Ok(json!({ "content": content, "isError": false })),
                    Err(err) => Ok(json!({
                        "content": [{ "type": "text", "text": err }],
                        "isError": true
                    })),
                }
            } else {
                // Resolve target isolated session from ?session=, X-CutRoom-Session header, or _session arg
                let session_hint = q
                    .session
                    .clone()
                    .or_else(|| {
                        headers
                            .get("x-cutroom-session")
                            .and_then(|v| v.to_str().ok())
                            .map(|s| s.to_string())
                    })
                    .or_else(|| args["_session"].as_str().map(|s| s.to_string()));

                let agent_hint = headers
                    .get("x-cutroom-agent-name")
                    .and_then(|v| v.to_str().ok())
                    .map(|s| s.to_string())
                    .or_else(|| args["_agent"]["name"].as_str().map(|s| s.to_string()));

                let (_sid, state) = studio
                    .get_or_create_session(session_hint.as_deref(), agent_hint.as_deref())
                    .await;

                let is_readonly_poll = matches!(
                    name,
                    "scene_inspect" | "scene_preview" | "export_status" | "get_project" | "list_media" | "list_fonts" | "list_voices" | "list_sfx"
        | "list_motions" | "list_transitions" | "list_looks" | "whisper_status"
                ) || (name == "scene_job" && args["action"] == "status");

                // Scene workers may not circumvent human takeover.
                let bypass = !name.starts_with("scene_") && !matches!(name, "beat_patch" | "auto_reframe" | "cancel_reframe")
                    && args["_force"].as_bool() == Some(true);
                let human_locked = if !is_readonly_poll && !bypass {
                    let meta = state.session_meta.lock().await;
                    meta.control_mode == "human"
                } else {
                    false
                };

                if human_locked {
                    Ok(json!({
                        "content": [{
                            "type": "text",
                            "text": json!({
                                "ok": false,
                                "pausedByHuman": true,
                                "sessionId": state.session_id,
                                "message": "User is currently in control of this workspace. Wait until the user clicks 'Hand Back to Agent'."
                            }).to_string()
                        }],
                        "isError": true
                    }))
                } else {
                    // Record live activity on this session for Studio Wall & Tab Strip (ignore read-only polls)
                    if !is_readonly_poll {
                        let mut meta = state.session_meta.lock().await;
                        meta.last_active_ms = now_ms();
                        meta.last_action = name.to_string();
                        if let Some(ref ag) = agent_hint {
                            if !ag.trim().is_empty() {
                                meta.agent_name = ag.trim().to_string();
                            }
                        }
                        drop(meta);
                        studio.emit_studio_updated();
                    }

                    if matches!(
                        name,
                        "import_media"
                            | "generate_voiceover"
                            | "transcribe_captions"
                            | "export"
                            | "detect_silences"
                    ) {
                        emit_auto_cursor_for_tool(&state, &headers, name, &args, true).await;
                    }
                    match execute_mcp_tool(&state, name, args.clone()).await {
                        Ok(content) => {
                            if !is_readonly_poll {
                                emit_auto_cursor_for_tool(&state, &headers, name, &args, false)
                                    .await;
                                let mut meta = state.session_meta.lock().await;
                                meta.last_active_ms = now_ms();
                                if name != "export" {
                                    meta.last_action = name.to_string();
                                }
                                drop(meta);
                                studio.emit_studio_updated();
                            }
                            Ok(json!({ "content": content, "isError": false }))
                        }
                        Err(err) => {
                            {
                                let mut store = state.store.lock().await;
                                store.log_mcp(name, format!("Error: {err}"), false);
                            }
                            {
                                let mut meta = state.session_meta.lock().await;
                                meta.last_active_ms = now_ms();
                                meta.last_action = format!("{name} (error)");
                            }
                            state.emit_project_updated();
                            Ok(json!({
                                "content": [{ "type": "text", "text": err }],
                                "isError": true
                            }))
                        }
                    }
                }
            }
        }
        _ => Err((-32601, format!("Method not found: {method}"))),
    };

    let response_json = match result {
        Ok(res) => json!({
            "jsonrpc": "2.0",
            "id": id.unwrap_or(Value::Null),
            "result": res
        }),
        Err((code, msg)) => json!({
            "jsonrpc": "2.0",
            "id": id.unwrap_or(Value::Null),
            "error": { "code": code, "message": msg }
        }),
    };

    Json(response_json).into_response()
}

fn text_content(val: Value) -> Vec<Value> {
    let text = if let Some(s) = val.as_str() {
        s.to_string()
    } else {
        serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".to_string())
    };
    vec![json!({ "type": "text", "text": text })]
}

pub async fn generate_and_place_voiceover(
    state: &SharedState,
    req: TtsRequest,
) -> Result<(crate::model::MediaAsset, crate::model::Clip, Option<CaptionItem>), String> {
    let audio_path = synthesize_voiceover(&req)
        .await
        .map_err(|e| e.to_string())?;

    let (ffmpeg, ffprobe) = {
        let store = state.store.lock().await;
        (
            store
                .runtime
                .ffmpeg_path
                .clone()
                .ok_or("FFmpeg not found")?,
            store
                .runtime
                .ffprobe_path
                .clone()
                .ok_or("ffprobe not found")?,
        )
    };

    let mut asset = probe_and_index_media(&ffmpeg, &ffprobe, &audio_path.to_string_lossy())
        .await
        .map_err(|e| e.to_string())?;
    let snippet: String = req.text.trim().chars().take(18).collect();
    asset.name = format!("配音: {snippet}");

    let mut store = state.store.lock().await;
    store.project.assets.push(asset.clone());
    let clips = store.add_clip(
        &asset.id,
        req.start,
        req.track.as_deref(),
        Some(0.0),
        Some(asset.duration),
    )?;
    let clip = clips.into_iter().next().ok_or("Failed to place voiceover clip")?;

    let caption = if req.add_caption {
        Some(store.upsert_caption(None, clip.start, clip.end(), req.text.trim().to_string()))
    } else {
        None
    };

    store.log_mcp(
        "generate_voiceover",
        format!("TTS ({:.2}s): {snippet}", asset.duration),
        true,
    );
    drop(store);
    state.emit_project_updated();
    Ok((asset, clip, caption))
}

pub async fn insert_sfx_into_timeline(
    state: &SharedState,
    sfx_id: &str,
    start: Option<f64>,
    track_ref: Option<&str>,
    gain_db: f64,
) -> Result<(crate::model::MediaAsset, crate::model::Clip), String> {
    let info = sfx_catalog()
        .into_iter()
        .find(|s| s.id.eq_ignore_ascii_case(sfx_id))
        .ok_or_else(|| format!("Unknown SFX id: {sfx_id}"))?;

    let wav_path = ensure_sfx_wav(&info.id).map_err(|e| e.to_string())?;
    let wav_path_str = wav_path.to_string_lossy().to_string();

    let (existing_asset, ffmpeg, ffprobe, default_start) = {
        let store = state.store.lock().await;
        let existing = store
            .project
            .assets
            .iter()
            .find(|a| a.path == wav_path_str)
            .cloned();
        let ff = store
            .runtime
            .ffmpeg_path
            .clone()
            .ok_or("FFmpeg not found")?;
        let fp = store
            .runtime
            .ffprobe_path
            .clone()
            .ok_or("ffprobe not found")?;
        (existing, ff, fp, store.playhead)
    };

    let asset = if let Some(a) = existing_asset {
        a
    } else {
        let mut probed = probe_and_index_media(&ffmpeg, &ffprobe, &wav_path_str)
            .await
            .map_err(|e| e.to_string())?;
        probed.name = format!("音效: {}", info.name);
        let mut store = state.store.lock().await;
        if !store.project.assets.iter().any(|x| x.path == wav_path_str) {
            store.project.assets.push(probed.clone());
        }
        probed
    };

    let at = start.unwrap_or(default_start).max(0.0);
    let mut store = state.store.lock().await;
    let clip = store.place_sfx_clip(
        &asset.id,
        format!("🔊 {}", info.name),
        at,
        track_ref,
        gain_db,
    )?;
    store.log_mcp(
        "add_sfx",
        format!("SFX {} @ {:.2}s", info.name, clip.start),
        true,
    );
    drop(store);
    state.emit_project_updated();
    Ok((asset, clip))
}

async fn execute_mcp_tool(
    state: &SharedState,
    name: &str,
    args: Value,
) -> Result<Vec<Value>, String> {
    match name {
        "auto_reframe" | "cancel_reframe" => {
            let v = crate::reframe::execute(state, name, &args, false)
                .await.map_err(|e| format!("{e:#}"))?;
            Ok(text_content(v))
        }
        "beat_patch" => {
            let v = crate::beat_edit::execute(state, &args, false)
                .await.map_err(|e| format!("{e:#}"))?;
            Ok(text_content(v))
        }
        "scene_inspect" | "scene_create" | "scene_patch" | "scene_preview" | "scene_render" | "scene_job" => {
            let v = crate::motion_edit::execute(state, name, &args, false)
                .await.map_err(|e| format!("{e:#}"))?;
            Ok(text_content(v))
        }
        "get_project" => {
            let store = state.store.lock().await;
            let p = &store.project;
            Ok(text_content(json!({
                "projectId": p.id, "projectRev": store.project_rev, "beats": p.beats,
                "name": p.name,
                "width": p.width,
                "height": p.height,
                "fps": p.fps,
                "duration": p.duration(),
                "playhead": store.playhead,
                "in_point": p.in_point,
                "out_point": p.out_point,
                "tracks": p.tracks,
                "clips": p.clips,
                "captions": p.captions,
                "caption_style": p.caption_style,
                "captions_hidden": p.captions_hidden,
                "markers": p.markers,
                "undo_depth": store.undo_stack.len(),
                "redo_depth": store.redo_stack.len(),
            })))
        }
        "list_media" => {
            let store = state.store.lock().await;
            let items: Vec<Value> = store
                .project
                .assets
                .iter()
                .map(|a| {
                    json!({
                        "id": a.id,
                        "name": a.name,
                        "path": a.path,
                        "kind": a.kind,
                        "duration": a.duration,
                        "width": a.width,
                        "height": a.height,
                        "fps": a.fps,
                        "has_audio": a.has_audio,
                        "codec": a.codec,
                        "notes": a.notes,
                    })
                })
                .collect();
            Ok(text_content(json!(items)))
        }
        "list_looks" => {
            let looks: Vec<Value> = built_in_looks()
                .into_iter()
                .map(|(n, d, _)| json!({ "name": n, "description": d }))
                .collect();
            Ok(text_content(json!(looks)))
        }
        "list_voices" => {
            let store = state.store.lock().await;
            Ok(text_content(json!(store.voices)))
        }
        "list_transitions" => Ok(text_content(json!(transition_catalog()))),
        "list_motions" => Ok(text_content(json!(motion_catalog()))),
        "list_sfx" => Ok(text_content(json!(sfx_catalog()))),
        "list_fonts" => {
            let mut store = state.store.lock().await;
            store.fonts = discover_fonts();
            Ok(text_content(json!(store.fonts)))
        }
        "import_media" => {
            let paths: Vec<String> = args["paths"]
                .as_array()
                .ok_or("paths must be an array of strings")?
                .iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect();
            let (ffmpeg, ffprobe) = {
                let store = state.store.lock().await;
                (
                    store
                        .runtime
                        .ffmpeg_path
                        .clone()
                        .ok_or("FFmpeg not found on system")?,
                    store
                        .runtime
                        .ffprobe_path
                        .clone()
                        .ok_or("ffprobe not found on system")?,
                )
            };

            let mut imported = Vec::new();
            let mut errors = Vec::new();
            for p in paths {
                match probe_and_index_media(&ffmpeg, &ffprobe, &p).await {
                    Ok(asset) => imported.push(asset),
                    Err(e) => errors.push(format!("{p}: {e}")),
                }
            }

            {
                let mut store = state.store.lock().await;
                if !imported.is_empty() {
                    store.push_undo();
                    for a in &imported {
                        if !store.project.assets.iter().any(|x| x.path == a.path) {
                            store.project.assets.push(a.clone());
                        }
                    }
                }
                store.log_mcp(
                    "import_media",
                    format!("Imported {} file(s)", imported.len()),
                    errors.is_empty(),
                );
            }
            state.emit_project_updated();
            Ok(text_content(json!({
                "imported": imported.iter().map(|a| json!({ "id": a.id, "name": a.name, "duration": a.duration, "kind": a.kind })).collect::<Vec<_>>(),
                "errors": errors
            })))
        }
        "look_at_media" => {
            let asset_id = args["asset_id"].as_str().ok_or("asset_id required")?;
            let frames = args["frames"].as_u64().unwrap_or(6) as usize;
            let (ffmpeg, asset) = {
                let store = state.store.lock().await;
                let ff = store
                    .runtime
                    .ffmpeg_path
                    .clone()
                    .ok_or("FFmpeg not found")?;
                let a = store
                    .project
                    .asset(asset_id)
                    .cloned()
                    .ok_or_else(|| format!("Asset not found: {asset_id}"))?;
                (ff, a)
            };
            let jpeg = build_contact_sheet_jpeg(&ffmpeg, &asset, frames)
                .await
                .map_err(|e| e.to_string())?;
            let b64 = base64::engine::general_purpose::STANDARD.encode(jpeg);
            Ok(vec![
                json!({ "type": "image", "data": b64, "mimeType": "image/jpeg" }),
                json!({ "type": "text", "text": format!("Contact sheet for {} ({:.2}s, {}x{})", asset.name, asset.duration, asset.width, asset.height) }),
            ])
        }
        "get_frame" => {
            let (ffmpeg, time, active) = {
                let store = state.store.lock().await;
                let ff = store
                    .runtime
                    .ffmpeg_path
                    .clone()
                    .ok_or("FFmpeg not found")?;
                let t = args["time"].as_f64().unwrap_or(store.playhead).max(0.0);
                let vis_tracks: Vec<&str> = store
                    .project
                    .tracks
                    .iter()
                    .filter(|tr| tr.kind == TrackKind::Video && !tr.hidden)
                    .map(|tr| tr.id.as_str())
                    .collect();
                let mut found = None;
                for tid in vis_tracks.into_iter().rev() {
                    if let Some(clip) = store.project.clips.iter().find(|c| {
                        c.track_id == tid
                            && matches!(c.kind, ClipKind::Video | ClipKind::Image)
                            && t >= c.start
                            && t <= c.end()
                    }) {
                        if let Some(aid) = &clip.asset_id {
                            if let Some(asset) = store.project.asset(aid) {
                                let src_t = if clip.kind == ClipKind::Image {
                                    0.0
                                } else {
                                    clip.source_start + (t - clip.start) * clip.speed
                                };
                                found = Some((asset.path.clone(), src_t, clip.name.clone()));
                                break;
                            }
                        }
                    }
                }
                (ff, t, found)
            };

            let Some((path, src_t, clip_name)) = active else {
                return Ok(text_content(json!({ "time": time, "note": "Black frame" })));
            };
            let jpeg = extract_frame_jpeg(&ffmpeg, &path, src_t, 640)
                .await
                .map_err(|e| e.to_string())?;
            let b64 = base64::engine::general_purpose::STANDARD.encode(jpeg);
            Ok(vec![
                json!({ "type": "image", "data": b64, "mimeType": "image/jpeg" }),
                json!({ "type": "text", "text": format!("Frame at {time:.2}s (clip: {clip_name}, source: {src_t:.2}s)") }),
            ])
        }
        "note_media" => {
            let asset_id = args["asset_id"].as_str().ok_or("asset_id required")?;
            let notes = args["notes"].as_str().ok_or("notes required")?.to_string();
            let mut store = state.store.lock().await;
            let asset = store
                .project
                .assets
                .iter_mut()
                .find(|a| a.id == asset_id)
                .ok_or_else(|| format!("Asset not found: {asset_id}"))?;
            asset.notes = Some(notes);
            store.log_mcp("note_media", format!("Updated notes for {asset_id}"), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "saved": true })))
        }
        "add_clip" => {
            let asset_id = args["asset_id"].as_str().ok_or("asset_id required")?;
            let mut store = state.store.lock().await;
            let clips = store.add_clip(
                asset_id,
                args["start"].as_f64(),
                args["track"].as_str(),
                args["source_start"].as_f64(),
                args["duration"].as_f64(),
            )?;
            store.log_mcp("add_clip", format!("Added {} clip(s)", clips.len()), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "added": clips })))
        }
        "add_title" => {
            let text = args["text"].as_str().ok_or("text required")?.to_string();
            let start = args["start"].as_f64().unwrap_or(0.0);
            let duration = args["duration"].as_f64().unwrap_or(3.0);
            let mut store = state.store.lock().await;
            let clip = store.add_title(text.clone(), start, duration, args["track"].as_str())?;
            store.log_mcp("add_title", format!("Title \"{text}\" @ {start:.1}s"), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "added": clip })))
        }
        "move_clip" => {
            let clip_id = args["clip_id"].as_str().ok_or("clip_id required")?;
            let start = args["start"].as_f64().ok_or("start required")?;
            let mut store = state.store.lock().await;
            let moved = store.move_clip(clip_id, start, args["track"].as_str())?;
            store.log_mcp("move_clip", format!("Moved to {start:.2}s"), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "moved": moved })))
        }
        "trim_clip" => {
            let clip_id = args["clip_id"].as_str().ok_or("clip_id required")?;
            let mut store = state.store.lock().await;
            let trimmed = store.trim_clip(clip_id, args["start"].as_f64(), args["end"].as_f64())?;
            store.log_mcp("trim_clip", format!("Trimmed {clip_id}"), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "trimmed": trimmed })))
        }
        "split_clip" => {
            let clip_id = args["clip_id"].as_str().ok_or("clip_id required")?;
            let at = args["at"].as_f64().ok_or("at required")?;
            let mut store = state.store.lock().await;
            let right = store.split_clip(clip_id, at)?;
            store.log_mcp("split_clip", format!("Split @ {at:.2}s"), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "right_clips": right })))
        }
        "delete_clips" => {
            let ids: Vec<String> = args["clip_ids"]
                .as_array()
                .ok_or("clip_ids array required")?
                .iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect();
            let ripple = args["ripple"].as_bool().unwrap_or(false);
            let mut store = state.store.lock().await;
            let count = store.delete_clips(&ids, ripple)?;
            store.log_mcp("delete_clips", format!("Deleted {count} (ripple={ripple})"), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "deleted": count })))
        }
        "remove_range" => {
            let start = args["start"].as_f64().ok_or("start required")?;
            let end = args["end"].as_f64().ok_or("end required")?;
            let tracks: Option<Vec<String>> = args["tracks"].as_array().map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            });
            let mut store = state.store.lock().await;
            store.remove_range(start, end, tracks.as_deref())?;
            store.log_mcp("remove_range", format!("Removed {start:.2}s..{end:.2}s"), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "removed_range": [start, end] })))
        }
        "set_speed" => {
            let clip_id = args["clip_id"].as_str().ok_or("clip_id required")?;
            let speed = args["speed"].as_f64().ok_or("speed required")?;
            let mut store = state.store.lock().await;
            let updated = store.set_speed(clip_id, speed)?;
            store.log_mcp("set_speed", format!("Speed {speed:.2}x"), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "updated": updated })))
        }
        "set_transform" => {
            let clip_id = args["clip_id"].as_str().ok_or("clip_id required")?;
            let mut store = state.store.lock().await;
            let next_tf = if args["reset"].as_bool().unwrap_or(false) {
                None
            } else {
                let mut tf = store
                    .project
                    .clips
                    .iter()
                    .find(|c| c.id == clip_id)
                    .and_then(|c| c.transform.clone())
                    .unwrap_or_else(ClipTransform::default);
                if let Some(v) = args["scale"].as_f64() {
                    tf.scale = v;
                }
                if let Some(v) = args["x"].as_f64() {
                    tf.x = v;
                }
                if let Some(v) = args["y"].as_f64() {
                    tf.y = v;
                }
                if let Some(v) = args["rotation"].as_f64() {
                    tf.rotation = v;
                }
                Some(tf)
            };
            let clip = store.set_transform(clip_id, next_tf)?;
            store.log_mcp("set_transform", format!("Transform on {}", clip.name), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "clip": clip })))
        }
        "add_zoom" => {
            let clip_id = args["clip_id"].as_str().ok_or("clip_id required")?;
            let zoom = ZoomMove {
                id: Uuid::new_v4().to_string(),
                start: args["start"].as_f64().ok_or("start required")?,
                duration: args["duration"].as_f64().ok_or("duration required")?,
                ease: args["ease"].as_f64().unwrap_or(0.45),
                scale: args["scale"].as_f64().ok_or("scale required")?,
                focus_x: args["focus_x"].as_f64().unwrap_or(0.5),
                focus_y: args["focus_y"].as_f64().unwrap_or(0.5),
            };
            let mut store = state.store.lock().await;
            let clip = store.add_zoom(clip_id, zoom.clone())?;
            store.log_mcp(
                "add_zoom",
                format!("Zoom {:.1}x @ {:.1}s ({:.1}s)", zoom.scale, zoom.start, zoom.duration),
                true,
            );
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "clip": clip, "zoom": zoom })))
        }
        "clear_zooms" => {
            let clip_id = args["clip_id"].as_str().ok_or("clip_id required")?;
            let mut store = state.store.lock().await;
            let clip = store.remove_zoom(clip_id, args["zoom_id"].as_str())?;
            store.log_mcp("clear_zooms", format!("Cleared zooms on {}", clip.name), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "clip": clip })))
        }
        "set_mask" => {
            let clip_id = args["clip_id"].as_str().ok_or("clip_id required")?;
            let mut store = state.store.lock().await;
            let mut mask = store
                .project
                .clips
                .iter()
                .find(|c| c.id == clip_id)
                .and_then(|c| c.mask.clone())
                .unwrap_or_else(ClipMask::default);
            if let Some(v) = args["enabled"].as_bool() {
                mask.enabled = v;
            }
            if let Some(s) = args["shape"].as_str() {
                mask.shape = match s {
                    "circle" => MaskShape::Circle,
                    "rect" => MaskShape::Rect,
                    _ => MaskShape::Rounded,
                };
            }
            if let Some(v) = args["corner_radius"].as_f64() {
                mask.corner_radius = v;
            }
            if let Some(v) = args["border_width"].as_f64() {
                mask.border_width = v;
            }
            if let Some(v) = args["border_color"].as_str() {
                mask.border_color = v.to_string();
            }
            if let Some(v) = args["shadow"].as_bool() {
                mask.shadow = v;
            }
            let clip = store.set_mask(clip_id, Some(mask))?;
            store.log_mcp("set_mask", format!("Mask updated on {}", clip.name), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "clip": clip })))
        }
        "set_grade" => {
            let ids: Vec<String> = args["clip_ids"]
                .as_array()
                .ok_or("clip_ids array required")?
                .iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect();
            let mut store = state.store.lock().await;
            let mut grade = ids
                .first()
                .and_then(|id| store.project.clips.iter().find(|c| &c.id == id))
                .and_then(|c| c.grade.clone())
                .unwrap_or_default();
            if let Some(look) = args["look"].as_str() {
                grade.look = if look.eq_ignore_ascii_case("none") || look.is_empty() {
                    None
                } else {
                    Some(look.to_string())
                };
            }
            if let Some(v) = args["look_intensity"].as_f64() {
                grade.look_intensity = v.clamp(0.0, 1.0);
            }
            if let Some(v) = args["exposure"].as_f64() {
                grade.exposure = v.clamp(-2.0, 2.0);
            }
            if let Some(v) = args["contrast"].as_f64() {
                grade.contrast = v.clamp(-50.0, 50.0);
            }
            if let Some(v) = args["saturation"].as_f64() {
                grade.saturation = v.clamp(-100.0, 100.0);
            }
            if let Some(v) = args["temperature"].as_f64() {
                grade.temperature = v.clamp(-50.0, 50.0);
            }
            if let Some(v) = args["tint"].as_f64() {
                grade.tint = v.clamp(-50.0, 50.0);
            }
            if let Some(v) = args["enabled"].as_bool() {
                grade.enabled = v;
            }
            let n = store.set_grade(&ids, grade)?;
            store.log_mcp("set_grade", format!("Graded {n} clip(s)"), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "graded": n })))
        }
        "set_audio" => {
            let clip_id = args["clip_id"].as_str().ok_or("clip_id required")?;
            let mut store = state.store.lock().await;
            let clip = store.set_audio(
                clip_id,
                args["gain_db"].as_f64(),
                args["fade_in"].as_f64(),
                args["fade_out"].as_f64(),
            )?;
            store.log_mcp("set_audio", format!("Audio updated on {}", clip.name), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "clip": clip })))
        }
        "set_track_ducking" => {
            let track = args["track"].as_str().ok_or("track required")?;
            let duck_under = args["duck_under"].as_str().ok_or("duck_under required")?;
            let duck_db = args["duck_db"].as_f64();
            let mut store = state.store.lock().await;
            let tr = store.set_track(
                track,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(Some(duck_under.to_string())),
                duck_db,
            )?;
            store.log_mcp(
                "set_track_ducking",
                format!("Track {} ducks under {} ({:.0}dB)", tr.name, duck_under, tr.duck_db),
                true,
            );
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "track": tr })))
        }
        "detect_silences" => {
            let noise_db = args["noise_db"].as_f64().unwrap_or(-35.0);
            let min_dur = args["min_duration"].as_f64().unwrap_or(0.5);
            let (ffmpeg, path, clip_offset) = {
                let store = state.store.lock().await;
                let ff = store
                    .runtime
                    .ffmpeg_path
                    .clone()
                    .ok_or("FFmpeg not found")?;
                if let Some(cid) = args["clip_id"].as_str() {
                    let clip = store
                        .project
                        .clips
                        .iter()
                        .find(|c| c.id == cid)
                        .ok_or_else(|| format!("Clip not found: {cid}"))?;
                    let aid = clip.asset_id.as_deref().ok_or("Clip has no media asset")?;
                    let asset = store
                        .project
                        .asset(aid)
                        .ok_or("Asset not found")?;
                    (ff, asset.path.clone(), Some((clip.start, clip.source_start, clip.speed, clip.duration)))
                } else if let Some(aid) = args["asset_id"].as_str() {
                    let asset = store
                        .project
                        .asset(aid)
                        .ok_or_else(|| format!("Asset not found: {aid}"))?;
                    (ff, asset.path.clone(), None)
                } else {
                    return Err("Provide either asset_id or clip_id".into());
                }
            };

            let raw_spans = detect_silences(&ffmpeg, &path, noise_db, min_dur)
                .await
                .map_err(|e| e.to_string())?;

            let mapped: Vec<Value> = if let Some((c_start, c_src, c_spd, c_dur)) = clip_offset {
                let src_end = c_src + c_dur * c_spd;
                raw_spans
                    .into_iter()
                    .filter(|s| s.end > c_src && s.start < src_end)
                    .map(|s| {
                        let tl_s = c_start + (s.start.max(c_src) - c_src) / c_spd;
                        let tl_e = c_start + (s.end.min(src_end) - c_src) / c_spd;
                        json!({
                            "timeline_start": (tl_s * 1000.0).round() / 1000.0,
                            "timeline_end": (tl_e * 1000.0).round() / 1000.0,
                            "duration": ((tl_e - tl_s) * 1000.0).round() / 1000.0
                        })
                    })
                    .collect()
            } else {
                raw_spans
                    .into_iter()
                    .map(|s| json!({ "start": s.start, "end": s.end, "duration": s.duration }))
                    .collect()
            };

            Ok(text_content(json!({ "count": mapped.len(), "silences": mapped })))
        }
        "generate_voiceover" => {
            let req = TtsRequest {
                text: args["text"].as_str().ok_or("text required")?.to_string(),
                voice: args["voice"].as_str().map(String::from),
                rate: args["rate"].as_f64().unwrap_or(1.0),
                start: args["start"].as_f64(),
                track: args["track"].as_str().map(String::from),
                add_caption: args["add_caption"].as_bool().unwrap_or(true),
                api_endpoint: args["api_endpoint"].as_str().map(String::from),
                api_key: args["api_key"].as_str().map(String::from),
                api_model: args["api_model"].as_str().map(String::from),
            };
            let (asset, clip, caption) = generate_and_place_voiceover(state, req).await?;
            Ok(text_content(json!({
                "asset_id": asset.id,
                "duration": asset.duration,
                "clip": clip,
                "caption": caption
            })))
        }
        "set_captions" => {
            let append = args["append"].as_bool().unwrap_or(false);
            let hidden = args["hidden"].as_bool();
            let items: Option<Vec<CaptionItem>> = args["items"].as_array().map(|arr| {
                arr.iter()
                    .filter_map(|v| {
                        let start = v["start"].as_f64()?;
                        let end = v["end"].as_f64()?;
                        let text = v["text"].as_str()?.to_string();
                        Some(CaptionItem {
                            id: Uuid::new_v4().to_string(),
                            start: start.max(0.0),
                            end: end.max(start + 0.1),
                            text,
                        })
                    })
                    .collect()
            });

            let mut store = state.store.lock().await;
            let mut style = store.project.caption_style.clone();
            let mut style_changed = false;
            if let Some(v) = args["font_size"].as_f64() {
                style.font_size = v.clamp(18.0, 180.0);
                style_changed = true;
            }
            if let Some(v) = args["color"].as_str() {
                style.color = v.to_string();
                style_changed = true;
            }
            if let Some(v) = args["bg_color"].as_str() {
                style.bg_color = v.to_string();
                style_changed = true;
            }
            if let Some(v) = args["bg_opacity"].as_f64() {
                style.bg_opacity = v.clamp(0.0, 1.0);
                style_changed = true;
            }
            if let Some(v) = args["y"].as_f64() {
                style.y = v.clamp(0.1, 0.96);
                style_changed = true;
            }
            if let Some(v) = args["animation"].as_str() {
                style.animation = parse_animation(v);
                style_changed = true;
            }
            if let Some(v) = args["font_id"].as_str() {
                if v.trim().is_empty() || v.eq_ignore_ascii_case("default") {
                    style.font_id = None;
                } else if let Some(f) = resolve_font(&store.fonts, Some(v)) {
                    style.font_id = Some(f.id.clone());
                } else {
                    style.font_id = Some(v.to_string());
                }
                style_changed = true;
            }

            let count_in = items.as_ref().map(|i| i.len()).unwrap_or(0);
            store.set_captions(
                items,
                if style_changed { Some(style) } else { None },
                append,
                hidden,
            );
            let total = store.project.captions.len();
            store.log_mcp(
                "set_captions",
                format!("Captions updated ({count_in} set, {total} total)"),
                true,
            );
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "total_captions": total })))
        }
        "import_srt" => {
            let path = args["path"].as_str().ok_or("path required")?;
            let append = args["append"].as_bool().unwrap_or(false);
            let content = tokio::fs::read_to_string(path)
                .await
                .map_err(|e| format!("Failed to read SRT file: {e}"))?;
            let parsed = parse_srt(&content);
            let n = parsed.len();
            let mut store = state.store.lock().await;
            store.set_captions(Some(parsed), None, append, Some(false));
            store.log_mcp("import_srt", format!("Imported {n} captions from SRT"), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "imported": n })))
        }
        "set_transition" => {
            let clip_id = args["clip_id"].as_str().ok_or("clip_id required")?;
            let kind = args["kind"].as_str().ok_or("kind required")?;
            let dur = args["duration"].as_f64().unwrap_or(0.5);
            let tr = if kind.eq_ignore_ascii_case("none") || kind.trim().is_empty() {
                None
            } else {
                let parsed = TransitionKind::parse_loose(kind)
                    .ok_or_else(|| format!("Unknown transition kind: {kind}. Call list_transitions to inspect all 26 presets."))?;
                Some(Transition {
                    kind: parsed,
                    duration: dur,
                })
            };
            let mut store = state.store.lock().await;
            let clip = store.set_transition(clip_id, tr)?;
            store.log_mcp("set_transition", format!("{kind} ({dur:.2}s)"), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "clip": clip })))
        }
        "set_motion" => {
            let clip_id = args["clip_id"].as_str().ok_or("clip_id required")?;
            let preset_str = args["preset"].as_str().ok_or("preset required")?;
            let intensity = args["intensity"].as_f64().unwrap_or(1.0);
            let speed = args["speed"].as_f64().unwrap_or(1.0);
            let preset = MotionPreset::parse_loose(preset_str)
                .ok_or_else(|| format!("Unknown motion preset: {preset_str}. Call list_motions to inspect all 15 presets."))?;
            let motion = if preset == MotionPreset::None {
                None
            } else {
                Some(ClipMotion {
                    preset,
                    intensity,
                    speed,
                })
            };
            let mut store = state.store.lock().await;
            let clip = store.set_motion(clip_id, motion)?;
            store.log_mcp(
                "set_motion",
                format!("{preset_str} (x{intensity:.1}) on {}", clip.name),
                true,
            );
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "clip": clip })))
        }
        "add_sfx" => {
            let sfx_id = args["sfx_id"].as_str().ok_or("sfx_id required")?;
            let start = args["start"].as_f64();
            let track = args["track"].as_str();
            let gain_db = args["gain_db"].as_f64().unwrap_or(-2.0);
            let (asset, clip) =
                insert_sfx_into_timeline(state, sfx_id, start, track, gain_db).await?;
            Ok(text_content(json!({
                "asset_id": asset.id,
                "duration": asset.duration,
                "clip": clip
            })))
        }
        "set_title_style" => {
            let clip_id = args["clip_id"].as_str().ok_or("clip_id required")?;
            let mut store = state.store.lock().await;
            let mut style = store
                .project
                .clips
                .iter()
                .find(|c| c.id == clip_id)
                .and_then(|c| c.text.clone())
                .unwrap_or_else(TextStyle::default);
            if let Some(t) = args["text"].as_str() {
                style.text = t.to_string();
            }
            if let Some(fid) = args["font_id"].as_str() {
                if fid.trim().is_empty() || fid.eq_ignore_ascii_case("default") {
                    style.font_id = None;
                } else if let Some(f) = resolve_font(&store.fonts, Some(fid)) {
                    style.font_id = Some(f.id.clone());
                } else {
                    style.font_id = Some(fid.to_string());
                }
            }
            if let Some(s) = args["font_size"].as_f64() {
                style.font_size = s.clamp(16.0, 300.0);
            }
            if let Some(c) = args["color"].as_str() {
                style.color = c.to_string();
            }
            if let Some(x) = args["x"].as_f64() {
                style.x = x.clamp(0.0, 1.0);
            }
            if let Some(y) = args["y"].as_f64() {
                style.y = y.clamp(0.0, 1.0);
            }
            if let Some(a) = args["animation"].as_str() {
                style.animation = parse_animation(a);
            }
            if let Some(b) = args["bg_box"].as_bool() {
                style.bg_box = b;
            }
            if let Some(bc) = args["bg_color"].as_str() {
                style.bg_color = bc.to_string();
            }
            let clip = store.set_title_style(clip_id, style)?;
            store.log_mcp("set_title_style", format!("Styled title {}", clip.name), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "clip": clip })))
        }
        "add_track" => {
            let kind = match args["kind"].as_str() {
                Some("video") => TrackKind::Video,
                Some("audio") => TrackKind::Audio,
                _ => return Err("kind must be 'video' or 'audio'".into()),
            };
            let mut store = state.store.lock().await;
            let track = store.add_track(kind);
            store.log_mcp("add_track", format!("Added track {}", track.name), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "track": track })))
        }
        "set_sequence" => {
            let mut store = state.store.lock().await;
            store.set_sequence(
                args["width"].as_u64().map(|v| v as u32),
                args["height"].as_u64().map(|v| v as u32),
                args["fps"].as_f64(),
                args["name"].as_str().map(String::from),
            );
            store.log_mcp("set_sequence", "Updated sequence settings", true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "ok": true })))
        }
        "set_marker" => {
            let time = args["time"].as_f64().ok_or("time required")?;
            let label = args["label"].as_str().ok_or("label required")?.to_string();
            let mut store = state.store.lock().await;
            let marker = store.set_marker(time, label.clone(), args["color"].as_str().map(String::from));
            store.log_mcp("set_marker", format!("Marker \"{label}\" @ {time:.2}s"), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "marker": marker })))
        }
        "playback" => {
            let action = args["action"].as_str().ok_or("action required")?;
            let time = args["time"].as_f64();
            {
                let mut store = state.store.lock().await;
                if let Some(t) = time {
                    store.playhead = t.max(0.0);
                }
                if action == "play" {
                    store.is_playing = true;
                } else if action == "pause" {
                    store.is_playing = false;
                }
                store.log_mcp("playback", format!("Action: {action}"), true);
            }
            state.emit_playback_command(action, time);
            state.emit_project_updated();
            Ok(text_content(json!({ "ok": true, "action": action, "time": time })))
        }
        "history" => {
            let action = args["action"].as_str().ok_or("action required")?;
            let mut store = state.store.lock().await;
            let changed = match action {
                "undo" => store.undo(),
                "redo" => store.redo(),
                _ => return Err("action must be 'undo' or 'redo'".into()),
            };
            store.log_mcp("history", format!("{action} (changed={changed})"), true);
            drop(store);
            state.emit_project_updated();
            Ok(text_content(json!({ "action": action, "changed": changed })))
        }
        "export" => {
            let req = ExportRequest {
                output_path: args["output_path"]
                    .as_str()
                    .ok_or("output_path required")?
                    .to_string(),
                shape: args["shape"].as_str().unwrap_or("original").to_string(),
                width: args["width"].as_u64().map(|v| v as u32),
                height: args["height"].as_u64().map(|v| v as u32),
                fps: args["fps"].as_f64(),
                format: args["format"].as_str().map(String::from),
                codec: args["codec"].as_str().unwrap_or("h264_nvenc").to_string(),
                quality: args["quality"].as_str().unwrap_or("high").to_string(),
                loudness_lufs: args["loudness_lufs"].as_f64(),
                range_only: args["range_only"].as_bool().unwrap_or(false),
                include_audio: true,
                burn_captions: args["burn_captions"].as_bool().unwrap_or(true),
            };
            let job_id = start_export_job(state.clone(), req).await?;
            Ok(text_content(json!({
                "job_id": job_id,
                "session_id": state.session_id,
                "status": "running",
                "note": "Export started in background. Call export_status to monitor progress."
            })))
        }
        "export_status" => {
            let store = state.store.lock().await;
            if let Some(job_id) = args["job_id"].as_str() {
                let job = store
                    .export_jobs
                    .get(job_id)
                    .ok_or_else(|| format!("Export job not found: {job_id}"))?;
                Ok(text_content(json!(job)))
            } else {
                let jobs: Vec<&ExportJobStatus> = store.export_jobs.values().collect();
                Ok(text_content(json!(jobs)))
            }
        }
        "whisper_status" => {
            let info = detect_whisper();
            Ok(text_content(json!({
                "ready": info.ready,
                "cliPath": info.cli_path,
                "modelsDir": info.models_dir,
                "models": info.models,
                "setupHint": "Run scripts/download-whisper.ps1 to install optional local whisper.cpp + GGML model (~8.7 MB CLI + model)."
            })))
        }
        "transcribe_captions" => {
            let req = TranscribeRequest {
                clip_id: args["clip_id"]
                    .as_str()
                    .or_else(|| args["clipId"].as_str())
                    .map(String::from),
                asset_id: args["asset_id"]
                    .as_str()
                    .or_else(|| args["assetId"].as_str())
                    .map(String::from),
                language: args["language"].as_str().map(String::from),
                model: args["model"].as_str().map(String::from),
                replace_existing: args["replace_existing"]
                    .as_bool()
                    .or_else(|| args["replaceExisting"].as_bool()),
                max_len: args["max_len"]
                    .as_u64()
                    .or_else(|| args["maxLen"].as_u64())
                    .map(|v| v as u32),
                prompt: args["prompt"].as_str().map(String::from),
            };
            let res = transcribe_into_session(state, req).await?;
            Ok(text_content(res))
        }
        "agent_cursor" => {
            let mut emitted = 0usize;
            if let Some(arr) = args["cursors"].as_array() {
                for item in arr {
                    let payload = parse_cursor_payload(item);
                    state.emit_agent_cursor(&payload);
                    emitted += 1;
                }
            } else {
                let payload = parse_cursor_payload(&args);
                state.emit_agent_cursor(&payload);
                emitted = 1;
            }
            Ok(text_content(json!({ "ok": true, "emitted": emitted })))
        }
        "clear_agent_cursors" => {
            let aid = args["agent_id"]
                .as_str()
                .or_else(|| args["agentId"].as_str());
            state.emit_clear_agent_cursors(aid);
            Ok(text_content(json!({ "ok": true, "cleared": aid.unwrap_or("all") })))
        }
        "new_project" => {
            let mut proj = Project::default();
            if let Some(n) = args["name"].as_str() {
                if !n.trim().is_empty() {
                    proj.name = n.trim().to_string();
                }
            }
            if let Some(w) = args["width"].as_u64() {
                proj.width = (w as u32).clamp(320, 7680);
            }
            if let Some(h) = args["height"].as_u64() {
                proj.height = (h as u32).clamp(240, 4320);
            }
            if let Some(f) = args["fps"].as_f64() {
                proj.fps = f.clamp(12.0, 120.0);
            }
            let summary = format!("New project \"{}\" ({}x{} @ {}fps)", proj.name, proj.width, proj.height, proj.fps);
            {
                let mut store = state.store.lock().await;
                store.push_undo();
                store.scene_requests.clear();
                store.project = proj.clone();
                store.playhead = 0.0;
                store.log_mcp("new_project", summary.clone(), true);
            }
            state.emit_playback_command("pause", Some(0.0));
            state.emit_project_updated();
            Ok(text_content(json!({ "ok": true, "project": proj.name, "width": proj.width, "height": proj.height, "fps": proj.fps })))
        }
        "save_project" => {
            let path = args["path"].as_str().ok_or("path required")?;
            let flat = args["flatten_motion"].as_bool().unwrap_or(false);
            crate::motion_edit::save(state, path, flat).await?;
            state.emit_project_updated();
            Ok(text_content(json!({ "ok": true, "path": path })))
        }
        "load_project" => {
            let path = args["path"].as_str().ok_or("path required")?;
            let text = tokio::fs::read_to_string(path)
                .await
                .map_err(|e| format!("Failed to read project: {e}"))?;
            let mut proj: Project =
                serde_json::from_str(&text).map_err(|e| format!("Invalid .cutroom JSON: {e}"))?;
            proj.file_path = Some(path.to_string());
            crate::motion_edit::restore(state, &mut proj).await?;
            let missing: Vec<String> = proj
                .assets
                .iter()
                .filter(|a| !Path::new(&a.path).exists())
                .map(|a| a.path.clone())
                .collect();
            let clips_len = proj.clips.len();
            let assets_len = proj.assets.len();
            {
                let mut store = state.store.lock().await;
                store.push_undo();
                store.scene_requests.clear();
                store.project = proj;
                store.playhead = 0.0;
                store.log_mcp("load_project", format!("Loaded {path}"), true);
            }
            state.emit_playback_command("pause", Some(0.0));
            state.emit_project_updated();
            Ok(text_content(json!({
                "ok": true,
                "path": path,
                "assets": assets_len,
                "clips": clips_len,
                "missing_files": missing
            })))
        }
        "export_srt" => {
            let out_path = args["output_path"].as_str().ok_or("output_path required")?;
            if let Some(parent) = Path::new(out_path).parent() {
                let _ = tokio::fs::create_dir_all(parent).await;
            }
            let (srt_text, count) = {
                let mut store = state.store.lock().await;
                let txt = format_srt(&store.project.captions);
                let cnt = store.project.captions.len();
                store.log_mcp("export_srt", format!("Exported {cnt} captions to {out_path}"), true);
                (txt, cnt)
            };
            tokio::fs::write(out_path, srt_text.as_bytes())
                .await
                .map_err(|e| format!("Failed to write SRT: {e}"))?;
            state.emit_project_updated();
            Ok(text_content(json!({ "ok": true, "output_path": out_path, "captions": count })))
        }
        "remove_media" => {
            let asset_id = args["asset_id"].as_str().ok_or("asset_id required")?;
            let removed_clips = {
                let mut store = state.store.lock().await;
                let n = store.remove_asset(asset_id)?;
                store.log_mcp("remove_media", format!("Removed asset {asset_id} ({n} clips)"), true);
                n
            };
            state.emit_project_updated();
            Ok(text_content(json!({ "ok": true, "asset_id": asset_id, "removed_clips": removed_clips })))
        }
        "cancel_export" => {
            let job_id = args["job_id"].as_str().ok_or("job_id required")?;
            let cancelled = state.cancel_export_job(job_id).await?;
            Ok(text_content(json!({ "ok": true, "job_id": job_id, "cancelled": cancelled })))
        }
        _ => Err(format!("Unknown MCP tool: {name}")),
    }
}

async fn execute_studio_tool(
    studio: &StudioManager,
    name: &str,
    args: Value,
) -> Result<Vec<Value>, String> {
    match name {
        "create_session" => {
            let sid_arg = args["session_id"].as_str().or_else(|| args["sessionId"].as_str());
            let title_arg = args["name"].as_str().or_else(|| args["title"].as_str());
            let agent_arg = args["agent_name"].as_str().or_else(|| args["agentName"].as_str());
            let color_arg = args["color"].as_str();
            let activate = args["activate"].as_bool().unwrap_or(false);
            let (sid, st, created) = studio
                .create_session(sid_arg, title_arg, agent_arg, color_arg)
                .await;
            if activate {
                let _ = studio.set_active_session(&sid).await;
            }
            let mcp_ep = {
                let s = st.store.lock().await;
                s.runtime.mcp_endpoint.clone()
            };
            let meta = st.session_meta.lock().await.clone();
            Ok(text_content(json!({
                "ok": true,
                "created": created,
                "session_id": sid,
                "title": meta.title,
                "agent_name": meta.agent_name,
                "mcp_endpoint": mcp_ep,
                "note": "Send all subsequent MCP calls to mcp_endpoint (or pass X-CutRoom-Session header / _session argument) for 100% isolated concurrent editing and export."
            })))
        }
        "list_sessions" => {
            let overview = studio.list_overview().await;
            Ok(text_content(json!(overview)))
        }
        "close_session" => {
            let sid = args["session_id"]
                .as_str()
                .or_else(|| args["sessionId"].as_str())
                .ok_or("session_id required")?;
            let next_active = studio.close_session(sid).await?;
            Ok(text_content(json!({
                "ok": true,
                "closed": sid,
                "active_session_id": next_active
            })))
        }
        _ => Err(format!("Unknown studio tool: {name}")),
    }
}

pub async fn start_export_job(state: SharedState, req: ExportRequest) -> Result<String, String> {
    let (ffmpeg, project, runtime, fonts) = {
        let store = state.store.lock().await;
        let ff = store
            .runtime
            .ffmpeg_path
            .clone()
            .ok_or("FFmpeg not found on system")?;
        (
            ff,
            store.project.clone(),
            store.runtime.clone(),
            store.fonts.clone(),
        )
    };

    let job_id = Uuid::new_v4().to_string();
    let (cancel_tx, cancel_rx) = watch::channel(false);
    {
        let mut cancels = state.export_cancels.lock().await;
        cancels.insert(job_id.clone(), cancel_tx);
    }
    {
        let mut store = state.store.lock().await;
        store.export_jobs.insert(
            job_id.clone(),
            ExportJobStatus {
                id: job_id.clone(),
                output_path: req.output_path.clone(),
                state: "running".to_string(),
                progress: 0.0,
                encoder_used: req.codec.clone(),
                message: None,
                elapsed_secs: 0.0,
            },
        );
        store.log_mcp("export", format!("Exporting to {}", req.output_path), true);
    }
    {
        let mut meta = state.session_meta.lock().await;
        meta.last_active_ms = now_ms();
        meta.last_action = format!("Exporting ({})", req.codec);
    }
    state.emit_project_updated();

    let state_bg = state.clone();
    let jid_bg = job_id.clone();
    let nvenc_sem = state.nvenc_semaphore.clone();
    tokio::spawn(async move {
        let state_prog = state_bg.clone();
        let jid_prog = jid_bg.clone();
        let state_stage = state_bg.clone();
        let jid_stage = jid_bg.clone();
        let result = crate::motion_jobs::NAMESPACE.scope(state_bg.session_id.clone(), export_project(
            &ffmpeg,
            &project,
            &req,
            &runtime,
            &fonts,
            Some(nvenc_sem),
            cancel_rx,
            move |p| {
                let st = state_prog.clone();
                let id = jid_prog.clone();
                tokio::spawn(async move {
                    {
                        let mut store = st.store.lock().await;
                        if let Some(job) = store.export_jobs.get_mut(&id) {
                            job.progress = p;
                        }
                    }
                    if let Some(ref handle) = st.app_handle {
                        let _ = handle.emit(
                            "export-progress",
                            json!({ "sessionId": st.session_id, "jobId": id, "progress": p }),
                        );
                        let _ = handle.emit("studio-updated", ());
                    }
                });
            },
            move |stage| {
                let st = state_stage.clone();
                let id = jid_stage.clone();
                let stage_str = stage.to_string();
                tokio::spawn(async move {
                    {
                        let mut store = st.store.lock().await;
                        if let Some(job) = store.export_jobs.get_mut(&id) {
                            if job.state != "cancelled" {
                                job.state = stage_str.clone();
                            }
                        }
                    }
                    st.emit_project_updated();
                });
            },
        ))
        .await;

        {
            let mut cancels = state_bg.export_cancels.lock().await;
            cancels.remove(&jid_bg);
        }
        {
            let mut store = state_bg.store.lock().await;
            if let Some(job) = store.export_jobs.get_mut(&jid_bg) {
                match result {
                    Ok((enc, elapsed)) => {
                        job.state = "done".to_string();
                        job.progress = 1.0;
                        job.encoder_used = enc;
                        job.elapsed_secs = elapsed;
                    }
                    Err(e) => {
                        let msg = e.to_string();
                        if job.state != "cancelled" {
                            if msg.contains("cancelled") {
                                job.state = "cancelled".to_string();
                            } else {
                                job.state = "failed".to_string();
                            }
                            job.message = Some(msg);
                        }
                    }
                }
            }
        }
        {
            let mut meta = state_bg.session_meta.lock().await;
            meta.last_active_ms = now_ms();
            meta.last_action = "Export finished".to_string();
        }
        state_bg.emit_project_updated();
    });

    Ok(job_id)
}

pub async fn transcribe_into_session(
    state: &SharedState,
    req: TranscribeRequest,
) -> Result<Value, String> {
    // 1. Resolve ffmpeg path & media source slice (explicit clip_id -> asset_id -> smart auto-pick from timeline!)
    let (ffmpeg_path, media_path, source_start, clip_dur, timeline_offset, target_label) = {
        let store = state.store.lock().await;
        let ffmpeg = store
            .runtime
            .ffmpeg_path
            .clone()
            .ok_or_else(|| "FFmpeg binary not found (required to extract 16kHz audio for whisper.cpp)".to_string())?;

        if let Some(ref cid) = req.clip_id.as_deref().filter(|s| !s.trim().is_empty()) {
            let clip = store
                .project
                .clips
                .iter()
                .find(|c| c.id == *cid)
                .ok_or_else(|| format!("Clip not found: {cid}"))?;
            let aid = clip
                .asset_id
                .as_deref()
                .ok_or_else(|| "Selected clip has no media asset".to_string())?;
            let asset = store
                .project
                .asset(aid)
                .ok_or_else(|| format!("Asset not found: {aid}"))?;
            (
                ffmpeg,
                asset.path.clone(),
                clip.source_start,
                Some(clip.duration),
                clip.start,
                clip.name.clone(),
            )
        } else if let Some(ref aid) = req.asset_id.as_deref().filter(|s| !s.trim().is_empty()) {
            let asset = store
                .project
                .asset(aid)
                .ok_or_else(|| format!("Asset not found: {aid}"))?;
            (ffmpeg, asset.path.clone(), 0.0, None, 0.0, asset.name.clone())
        } else {
            // Smart auto-pick: prefer A1 voiceover/audio clip, else first audio/video clip with audio, else first media asset
            let a1_track_id = store
                .project
                .tracks
                .iter()
                .find(|t| t.name.eq_ignore_ascii_case("A1") || matches!(t.kind, TrackKind::Audio))
                .map(|t| t.id.clone());

            let chosen_clip = a1_track_id
                .as_deref()
                .and_then(|tid| {
                    store
                        .project
                        .clips
                        .iter()
                        .find(|c| c.track_id == tid && c.asset_id.is_some())
                })
                .or_else(|| {
                    store.project.clips.iter().find(|c| {
                        matches!(c.kind, ClipKind::Audio | ClipKind::Video) && c.asset_id.is_some()
                    })
                });

            if let Some(clip) = chosen_clip {
                let aid = clip.asset_id.as_deref().unwrap();
                let asset = store
                    .project
                    .asset(aid)
                    .ok_or_else(|| format!("Asset not found: {aid}"))?;
                (
                    ffmpeg,
                    asset.path.clone(),
                    clip.source_start,
                    Some(clip.duration),
                    clip.start,
                    clip.name.clone(),
                )
            } else if let Some(asset) = store
                .project
                .assets
                .iter()
                .find(|a| a.has_audio || matches!(a.kind, crate::model::MediaKind::Audio | crate::model::MediaKind::Video))
            {
                (ffmpeg, asset.path.clone(), 0.0, None, 0.0, asset.name.clone())
            } else {
                return Err("No audio or video clip found to transcribe. Import media or add a clip first.".to_string());
            }
        }
    };

    // 2. Run local whisper.cpp transcription asynchronously (non-blocking lock!)
    let res = transcribe_media_local(
        &ffmpeg_path,
        &media_path,
        source_start,
        clip_dur,
        timeline_offset,
        req.language.as_deref(),
        req.model.as_deref(),
        req.max_len,
        req.prompt.as_deref(),
    )
    .await?;

    let added_count = res.captions.len();
    let captions_out = res.captions.clone();

    // 3. Commit captions onto the CC track with undo history
    {
        let mut store = state.store.lock().await;
        store.push_undo();
        if req.replace_existing.unwrap_or(false) {
            store.project.captions = res.captions;
        } else {
            store.project.captions.extend(res.captions);
            store.project.captions.sort_by(|a, b| {
                a.start
                    .partial_cmp(&b.start)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        }
        store.log_mcp(
            "transcribe_captions",
            format!(
                "Whisper ({}) generated {} captions for '{}' in {:.1}s",
                res.model_name, added_count, target_label, res.elapsed_secs
            ),
            true,
        );
    }
    state.emit_project_updated();

    Ok(json!({
        "ok": true,
        "count": added_count,
        "target": target_label,
        "model": res.model_name,
        "language": res.language,
        "elapsedSecs": (res.elapsed_secs * 100.0).round() / 100.0,
        "captions": captions_out
    }))
}
