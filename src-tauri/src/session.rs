use crate::fonts::FontInfo;
use crate::mcp::SharedState;
use crate::model::{ClipKind, EditorStore, ExportJobStatus, RuntimeInfo, VoiceInfo};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager};
use tokio::sync::{watch, Mutex, Semaphore};
use uuid::Uuid;

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone)]
pub struct CliConfig {
    pub port: u16,
    pub port_explicit: bool,
    pub headless: bool,
    pub background: bool,
    pub port_file: Option<String>,
    pub max_nvenc: usize,
    pub initial_session_name: Option<String>,
}

impl CliConfig {
    pub fn from_env_and_args() -> Self {
        let mut port: u16 = std::env::var("CUTROOM_PORT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(47920);
        let mut port_explicit = std::env::var("CUTROOM_PORT").is_ok();
        let mut headless = std::env::var("CUTROOM_HEADLESS")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let mut background = false;
        let mut port_file = std::env::var("CUTROOM_PORT_FILE").ok();
        let mut max_nvenc: usize = std::env::var("CUTROOM_MAX_CONCURRENT_NVENC")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(3)
            .clamp(1, 16);
        let mut initial_session_name = None;

        let args: Vec<String> = std::env::args().skip(1).collect();
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--headless" | "--no-window" | "--server" => {
                    headless = true;
                }
                "--background" | "--minimized" | "--silent" => {
                    background = true;
                }
                "--port" => {
                    if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<u16>().ok()) {
                        port = v;
                        port_explicit = true;
                        i += 1;
                    }
                }
                "--port-file" => {
                    if let Some(v) = args.get(i + 1) {
                        port_file = Some(v.clone());
                        i += 1;
                    }
                }
                "--max-nvenc" => {
                    if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
                        max_nvenc = v.clamp(1, 16);
                        i += 1;
                    }
                }
                "--session" => {
                    if let Some(v) = args.get(i + 1) {
                        initial_session_name = Some(v.clone());
                        i += 1;
                    }
                }
                arg if arg.starts_with("--port=") => {
                    if let Ok(v) = arg["--port=".len()..].parse::<u16>() {
                        port = v;
                        port_explicit = true;
                    }
                }
                arg if arg.starts_with("--port-file=") => {
                    port_file = Some(arg["--port-file=".len()..].to_string());
                }
                arg if arg.starts_with("--session=") => {
                    initial_session_name = Some(arg["--session=".len()..].to_string());
                }
                _ => {}
            }
            i += 1;
        }

        Self {
            port,
            port_explicit,
            headless,
            background,
            port_file,
            max_nvenc,
            initial_session_name,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SessionMeta {
    pub title: String,
    pub agent_name: String,
    pub color: String,
    pub created_at_ms: u64,
    pub last_active_ms: u64,
    pub last_action: String,
    pub control_mode: String,
}

#[derive(Clone)]
pub struct SessionEntry {
    pub id: String,
    pub meta: Arc<Mutex<SessionMeta>>,
    pub state: SharedState,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub id: String,
    pub title: String,
    pub agent_name: String,
    pub color: String,
    pub mcp_endpoint: String,
    pub project_name: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub asset_count: usize,
    pub clip_count: usize,
    pub caption_count: usize,
    pub duration: f64,
    pub status: String,
    pub control_mode: String,
    pub last_action: String,
    pub last_active_ms: u64,
    pub preview_asset_id: Option<String>,
    pub active_export: Option<ExportJobStatus>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioOverview {
    pub active_session_id: String,
    pub headless: bool,
    pub server_port: u16,
    pub max_nvenc: usize,
    pub pid: u32,
    pub sessions: Vec<SessionSummary>,
}

const SESSION_DOT_PALETTE: &[&str] = &[
    "#38BDF8", "#34D399", "#C084FC", "#F59E0B", "#FB7185", "#818CF8", "#2DD4BF", "#F472B6",
];

fn sanitize_session_id(raw: &str) -> String {
    let s: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .take(48)
        .collect();
    if s.is_empty() {
        format!("s-{}", &Uuid::new_v4().to_string()[..8])
    } else {
        s
    }
}

#[derive(Clone)]
pub struct StudioManager {
    pub runtime: RuntimeInfo,
    pub voices: Vec<VoiceInfo>,
    pub fonts: Arc<Mutex<Vec<FontInfo>>>,
    pub app_handle: Option<tauri::AppHandle>,
    pub headless: bool,
    pub max_nvenc: usize,
    pub nvenc_semaphore: Arc<Semaphore>,
    pub sessions: Arc<Mutex<HashMap<String, SessionEntry>>>,
    pub order: Arc<Mutex<Vec<String>>>,
    pub active_session_id: Arc<Mutex<String>>,
}

impl StudioManager {
    pub fn new(
        runtime: RuntimeInfo,
        voices: Vec<VoiceInfo>,
        fonts: Vec<FontInfo>,
        app_handle: Option<tauri::AppHandle>,
        max_nvenc: usize,
        headless: bool,
        initial_title: Option<String>,
    ) -> Self {
        let nvenc_sem = Arc::new(Semaphore::new(max_nvenc.max(1)));
        let fonts_arc = Arc::new(Mutex::new(fonts.clone()));
        let active_id = Arc::new(Mutex::new("default".to_string()));

        let mut rt_default = runtime.clone();
        rt_default.mcp_endpoint = format!("http://127.0.0.1:{}/mcp", runtime.server_port);

        let mut init_store = EditorStore::new(rt_default, voices.clone(), fonts);
        if let Some(ref t) = initial_title {
            if !t.trim().is_empty() {
                init_store.project.name = t.trim().to_string();
            }
        }
        let meta = Arc::new(Mutex::new(SessionMeta {
            title: initial_title.unwrap_or_else(|| "Studio #1".to_string()),
            agent_name: "Studio".to_string(),
            color: SESSION_DOT_PALETTE[0].to_string(),
            created_at_ms: now_ms(),
            last_active_ms: now_ms(),
            last_action: "Ready".to_string(),
            control_mode: "agent".to_string(),
        }));

        let shared = SharedState {
            session_id: "default".to_string(),
            store: Arc::new(Mutex::new(init_store)),
            app_handle: app_handle.clone(),
            export_cancels: Arc::new(Mutex::new(HashMap::new())),
            nvenc_semaphore: nvenc_sem.clone(),
            session_meta: meta.clone(),
            active_session_id: active_id.clone(),
            motion_jobs: Arc::default(),
            reframe: Arc::default(),
        };

        let mut map = HashMap::new();
        map.insert(
            "default".to_string(),
            SessionEntry {
                id: "default".to_string(),
                meta,
                state: shared,
            },
        );

        Self {
            runtime,
            voices,
            fonts: fonts_arc,
            app_handle,
            headless,
            max_nvenc: max_nvenc.max(1),
            nvenc_semaphore: nvenc_sem,
            sessions: Arc::new(Mutex::new(map)),
            order: Arc::new(Mutex::new(vec!["default".to_string()])),
            active_session_id: active_id,
        }
    }

    pub fn emit_studio_updated(&self) {
        if let Some(ref handle) = self.app_handle {
            let _ = handle.emit("studio-updated", ());
        }
    }

    pub async fn get_session(&self, id: &str) -> Option<SharedState> {
        let map = self.sessions.lock().await;
        map.get(id).map(|e| e.state.clone())
    }

    pub async fn active_session(&self) -> (String, SharedState) {
        let cur_id = self.active_session_id.lock().await.clone();
        let map = self.sessions.lock().await;
        if let Some(entry) = map.get(&cur_id) {
            return (entry.id.clone(), entry.state.clone());
        }
        if let Some(entry) = map.get("default") {
            return (entry.id.clone(), entry.state.clone());
        }
        let first = map.values().next().expect("Studio must have >=1 session");
        (first.id.clone(), first.state.clone())
    }

    pub async fn set_active_session(&self, id: &str) -> Result<SharedState, String> {
        let state = {
            let mut active = self.active_session_id.lock().await;
            let sessions = self.sessions.lock().await;
            let state = sessions.get(id)
                .map(|e| e.state.clone())
                .ok_or_else(|| format!("Session not found: {id}"))?;
            if active.as_str() != id {
                if let Some(previous) = sessions.get(active.as_str()) {
                    previous.state.motion_jobs.invalidate(false, false);
                }
            }
            *active = id.to_string();
            state
        };
        self.emit_studio_updated();
        if let Some(ref handle) = self.app_handle {
            let _ = handle.emit("project-updated", serde_json::json!({ "sessionId": id }));
        }
        Ok(state)
    }

    pub async fn set_control_mode(&self, id: &str, mode: &str) -> Result<String, String> {
        let normalized = if mode.eq_ignore_ascii_case("human") {
            "human"
        } else {
            "agent"
        };
        let state = self
            .get_session(id)
            .await
            .ok_or_else(|| format!("Session not found: {id}"))?;
        {
            let mut meta = state.session_meta.lock().await;
            if normalized == "human" {
                state.motion_jobs.invalidate(false, true);
            }
            meta.control_mode = normalized.to_string();
            meta.last_active_ms = now_ms();
            meta.last_action = if normalized == "human" {
                "Human takeover".to_string()
            } else {
                "Handed back to Agent".to_string()
            };
        }
        if normalized == "human" {
            state.emit_clear_agent_cursors(None);
        }
        self.emit_studio_updated();
        if let Some(ref handle) = self.app_handle {
            let _ = handle.emit(
                "session-control",
                serde_json::json!({ "sessionId": id, "mode": normalized }),
            );
            let _ = handle.emit("project-updated", serde_json::json!({ "sessionId": id }));
        }
        Ok(normalized.to_string())
    }

    pub async fn open_session_window(
        &self,
        id: &str,
        x: Option<f64>,
        y: Option<f64>,
        width: Option<f64>,
        height: Option<f64>,
    ) -> Result<String, String> {
        let handle = self
            .app_handle
            .as_ref()
            .ok_or_else(|| "GUI window unavailable in headless mode".to_string())?
            .clone();
        let state = self
            .get_session(id)
            .await
            .ok_or_else(|| format!("Session not found: {id}"))?;
        let meta = state.session_meta.lock().await.clone();
        let label = format!("session-{}", sanitize_session_id(id));
        let title = format!("CutRoom — {} ({})", meta.title, meta.agent_name);

        if let Some(existing) = handle.get_webview_window(&label) {
            if let (Some(w), Some(h)) = (width, height) {
                let _ = existing.set_size(tauri::Size::Logical(tauri::LogicalSize::new(w, h)));
            }
            if let (Some(px), Some(py)) = (x, y) {
                let _ = existing.set_position(tauri::Position::Logical(tauri::LogicalPosition::new(px, py)));
            }
            let _ = existing.unminimize();
            let _ = existing.set_focus();
            return Ok(label);
        }

        let url_str = format!("index.html?session={}", sanitize_session_id(id));
        let w = width.unwrap_or(960.0).clamp(640.0, 2400.0);
        let h = height.unwrap_or(560.0).clamp(420.0, 1400.0);

        let mut builder = tauri::WebviewWindowBuilder::new(
            &handle,
            &label,
            tauri::WebviewUrl::App(PathBuf::from(url_str)),
        )
        .title(&title)
        .theme(Some(tauri::Theme::Dark))
        .inner_size(w, h)
        .min_inner_size(640.0, 420.0)
        .resizable(true);

        if let (Some(px), Some(py)) = (x, y) {
            builder = builder.position(px, py);
        } else {
            builder = builder.center();
        }

        builder
            .build()
            .map_err(|e| format!("Failed to open session window: {e}"))?;
        Ok(label)
    }

    pub fn close_popout_windows(&self) -> usize {
        let Some(ref handle) = self.app_handle else {
            return 0;
        };
        let mut closed = 0;
        for (label, win) in handle.webview_windows() {
            if label.starts_with("session-") {
                let _ = win.close();
                closed += 1;
            }
        }
        closed
    }

    pub async fn create_session(
        &self,
        custom_id: Option<&str>,
        title: Option<&str>,
        agent_name: Option<&str>,
        color: Option<&str>,
    ) -> (String, SharedState, bool) {
        let id = match custom_id {
            Some(raw) if !raw.trim().is_empty() => sanitize_session_id(raw),
            _ => format!("s-{}", &Uuid::new_v4().to_string()[..8]),
        };

        {
            let map = self.sessions.lock().await;
            if let Some(existing) = map.get(&id) {
                return (id, existing.state.clone(), false);
            }
        }

        let fonts_snapshot = self.fonts.lock().await.clone();
        let mut ord = self.order.lock().await;
        let idx = ord.len();
        let chosen_color = color
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| SESSION_DOT_PALETTE[idx % SESSION_DOT_PALETTE.len()].to_string());
        let chosen_agent = agent_name
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| {
                if id != "default" && !id.starts_with("s-") {
                    id.clone()
                } else {
                    "Agent".to_string()
                }
            });
        let chosen_title = title
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| format!("Studio #{}", idx + 1));

        let mut rt = self.runtime.clone();
        rt.mcp_endpoint = if id == "default" {
            format!("http://127.0.0.1:{}/mcp", self.runtime.server_port)
        } else {
            format!("http://127.0.0.1:{}/mcp?session={}", self.runtime.server_port, id)
        };

        let mut new_store = EditorStore::new(rt, self.voices.clone(), fonts_snapshot);
        new_store.project.name = chosen_title.clone();

        let meta = Arc::new(Mutex::new(SessionMeta {
            title: chosen_title,
            agent_name: chosen_agent,
            color: chosen_color,
            created_at_ms: now_ms(),
            last_active_ms: now_ms(),
            last_action: "Session created".to_string(),
            control_mode: "agent".to_string(),
        }));

        let shared = SharedState {
            session_id: id.clone(),
            store: Arc::new(Mutex::new(new_store)),
            app_handle: self.app_handle.clone(),
            export_cancels: Arc::new(Mutex::new(HashMap::new())),
            nvenc_semaphore: self.nvenc_semaphore.clone(),
            session_meta: meta.clone(),
            active_session_id: self.active_session_id.clone(),
            motion_jobs: Arc::default(),
            reframe: Arc::default(),
        };

        {
            let mut map = self.sessions.lock().await;
            // Recheck after acquiring fonts and the order lock. Two simultaneous
            // first requests for one slug must bind to the same job owner.
            if let Some(existing) = map.get(&id) {
                return (id, existing.state.clone(), false);
            }
            map.insert(
                id.clone(),
                SessionEntry {
                    id: id.clone(),
                    meta,
                    state: shared.clone(),
                },
            );
        }
        ord.push(id.clone());
        drop(ord);

        self.emit_studio_updated();
        (id, shared, true)
    }

    pub async fn get_or_create_session(
        &self,
        raw_id: Option<&str>,
        agent_hint: Option<&str>,
    ) -> (String, SharedState) {
        let id = match raw_id {
            Some(r) if !r.trim().is_empty() => sanitize_session_id(r),
            _ => "default".to_string(),
        };
        if let Some(st) = self.get_session(&id).await {
            return (id, st);
        }
        let title_hint = agent_hint
            .filter(|s| !s.trim().is_empty())
            .map(|a| format!("{a} · {id}"))
            .unwrap_or_else(|| id.clone());
        let (created_id, st, _) = self
            .create_session(Some(&id), Some(&title_hint), agent_hint, None)
            .await;
        (created_id, st)
    }

    pub async fn close_session(&self, id: &str) -> Result<String, String> {
        let removed = {
            let mut map = self.sessions.lock().await;
            let entry = map.get(id).ok_or_else(|| format!("Session not found: {id}"))?;
            entry.state.motion_jobs.invalidate(true, false);
            map.remove(id)
        };

        if let Some(entry) = removed {
            // Cancel any running FFmpeg exports inside the closing session
            let cancel_txs: Vec<watch::Sender<bool>> = {
                let mut map = entry.state.export_cancels.lock().await;
                map.drain().map(|(_, tx)| tx).collect()
            };
            for tx in cancel_txs {
                let _ = tx.send(true);
            }
        }

        {
            let mut ord = self.order.lock().await;
            ord.retain(|s| s != id);
        }

        // Ensure at least one session always exists
        let next_active = {
            let ord = self.order.lock().await;
            ord.first().cloned()
        };
        let resolved_active = match next_active {
            Some(first) => {
                let mut act = self.active_session_id.lock().await;
                if *act == id {
                    *act = first.clone();
                }
                act.clone()
            }
            None => {
                let (fresh_id, _, _) = self
                    .create_session(Some("default"), Some("Studio #1"), Some("Studio"), None)
                    .await;
                let mut act = self.active_session_id.lock().await;
                *act = fresh_id.clone();
                fresh_id
            }
        };

        self.emit_studio_updated();
        if let Some(ref handle) = self.app_handle {
            let _ = handle.emit("project-updated", ());
        }
        Ok(resolved_active)
    }

    pub async fn find_asset_path_any(
        &self,
        asset_id: &str,
        session_hint: Option<&str>,
    ) -> Option<String> {
        if let Some(sid) = session_hint {
            if let Some(st) = self.get_session(sid).await {
                let store = st.store.lock().await;
                if let Some(a) = store.project.asset(asset_id) {
                    return Some(a.path.clone());
                }
            }
        }
        let states: Vec<SharedState> = {
            let map = self.sessions.lock().await;
            map.values().map(|e| e.state.clone()).collect()
        };
        for st in states {
            let store = st.store.lock().await;
            if let Some(a) = store.project.asset(asset_id) {
                return Some(a.path.clone());
            }
        }
        None
    }

    pub async fn find_thumb_path_any(
        &self,
        asset_id: &str,
        session_hint: Option<&str>,
    ) -> Option<String> {
        if let Some(sid) = session_hint {
            if let Some(st) = self.get_session(sid).await {
                let store = st.store.lock().await;
                if let Some(p) = store.project.asset(asset_id).and_then(|a| a.thumb_path.clone()) {
                    return Some(p);
                }
            }
        }
        let states: Vec<SharedState> = {
            let map = self.sessions.lock().await;
            map.values().map(|e| e.state.clone()).collect()
        };
        for st in states {
            let store = st.store.lock().await;
            if let Some(p) = store.project.asset(asset_id).and_then(|a| a.thumb_path.clone()) {
                return Some(p);
            }
        }
        None
    }

    pub async fn list_overview(&self) -> StudioOverview {
        let active_id = self.active_session_id.lock().await.clone();
        let ordered_entries: Vec<SessionEntry> = {
            let ord = self.order.lock().await;
            let map = self.sessions.lock().await;
            ord.iter().filter_map(|id| map.get(id).cloned()).collect()
        };

        let now = now_ms();
        let mut summaries = Vec::with_capacity(ordered_entries.len());

        for entry in ordered_entries {
            let meta = entry.meta.lock().await.clone();
            let store = entry.state.store.lock().await;

            // Find most recent / active export job
            let mut jobs: Vec<ExportJobStatus> = store.export_jobs.values().cloned().collect();
            jobs.sort_by(|a, b| a.id.cmp(&b.id));
            let active_export = jobs
                .iter()
                .rev()
                .find(|j| j.state == "running" || j.state == "queued")
                .or_else(|| jobs.last())
                .cloned();

            let status = if let Some(ref job) = active_export {
                match job.state.as_str() {
                    "running" => "exporting",
                    "queued" => "queued",
                    "failed" => "error",
                    "done" => {
                        if !meta.last_action.starts_with("Export")
                            && now.saturating_sub(meta.last_active_ms) < 5000
                        {
                            "editing"
                        } else {
                            "done"
                        }
                    }
                    _ => "idle",
                }
            } else if now.saturating_sub(meta.last_active_ms) < 5000
                && meta.last_action != "Ready"
                && meta.last_action != "Session created"
            {
                "editing"
            } else {
                "idle"
            };

            // Pick a representative visual thumbnail for the Studio Wall preview card
            let preview_asset_id = store
                .project
                .clips
                .iter()
                .filter(|c| matches!(c.kind, ClipKind::Video | ClipKind::Image))
                .find_map(|c| {
                    c.asset_id.as_ref().and_then(|aid| {
                        store
                            .project
                            .asset(aid)
                            .filter(|a| a.thumb_path.is_some())
                            .map(|a| a.id.clone())
                    })
                })
                .or_else(|| {
                    store
                        .project
                        .assets
                        .iter()
                        .find(|a| a.thumb_path.is_some())
                        .map(|a| a.id.clone())
                });

            let mcp_endpoint = if entry.id == "default" {
                format!("http://127.0.0.1:{}/mcp", self.runtime.server_port)
            } else {
                format!(
                    "http://127.0.0.1:{}/mcp?session={}",
                    self.runtime.server_port, entry.id
                )
            };

            summaries.push(SessionSummary {
                id: entry.id.clone(),
                title: if store.project.name != "Untitled Cut" && !store.project.name.is_empty() {
                    store.project.name.clone()
                } else {
                    meta.title
                },
                agent_name: meta.agent_name,
                color: meta.color,
                mcp_endpoint,
                project_name: store.project.name.clone(),
                width: store.project.width,
                height: store.project.height,
                fps: store.project.fps,
                asset_count: store.project.assets.len(),
                clip_count: store.project.clips.len(),
                caption_count: store.project.captions.len(),
                duration: store.project.duration(),
                status: status.to_string(),
                control_mode: meta.control_mode,
                last_action: meta.last_action,
                last_active_ms: meta.last_active_ms,
                preview_asset_id,
                active_export,
            });
        }

        StudioOverview {
            active_session_id: active_id,
            headless: self.headless,
            server_port: self.runtime.server_port,
            max_nvenc: self.max_nvenc,
            pid: std::process::id(),
            sessions: summaries,
        }
    }
}
