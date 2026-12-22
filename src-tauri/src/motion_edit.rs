//! Shared editing transaction for Tauri and MCP. Render before acquiring the commit lock.
use crate::{
    mcp::SharedState,
    model::{Clip, ClipKind, Project, TrackKind},
    motion_jobs::{Spec, NAMESPACE},
    motion_render as render,
    motion_scene::{self as motion, Scene},
};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use uuid::Uuid;

fn string<'a>(a: &'a Value, k: &str) -> Result<&'a str> {
    a[k].as_str()
        .filter(|v| !v.is_empty() && v.len() <= 256)
        .with_context(|| format!("Missing or invalid {k}"))
}
fn clip<'a>(p: &'a Project, a: &Value) -> Result<&'a Clip> {
    let id = string(a, "clip_id")?;
    p.clips
        .iter()
        .find(|c| c.id == id)
        .context("NO_TARGET: clip")
}
fn scene(p: &Project, c: &Clip) -> Result<Scene> {
    motion::get_scene(p, c.scene_id.as_deref().context("NO_TARGET: scene")?)
}
fn replay(s: &crate::model::EditorStore, id: &str, payload: &str) -> Result<Option<Value>> {
    for (k, body, result) in &s.scene_requests {
        if k == id {
            ensure!(body == payload, "REQUEST_ID_REUSED");
            return Ok(Some(result.clone()));
        }
    }
    Ok(None)
}
pub async fn execute(state: &SharedState, action: &str, a: &Value, human: bool) -> Result<Value> {
    let ticket = state.motion_jobs.generation();
    if action == "scene_job" {
        let meta = state.session_meta.lock().await;
        ensure!(
            a["action"] == "status" || human || meta.control_mode != "human",
            "HUMAN_CONTROL"
        );
        return state.motion_jobs.control(a);
    }
    if action == "scene_patch" {
        ensure!(a["dry_run"].is_boolean(), "Missing dry_run");
    }
    let writing = matches!(action, "scene_create" | "scene_patch");
    let dry = match a.get("dry_run") {
        None => false,
        Some(v) => v.as_bool().context("Invalid dry_run")?,
    };
    let request = if writing {
        string(a, "request_id")?
    } else {
        ""
    };
    let payload = if writing {
        format!("{action}:{a}")
    } else {
        String::new()
    };
    ensure!(payload.len() < 1_048_576, "Request too large");
    let (mut p, rev, ff) = {
        let st = state.store.lock().await;
        if action == "scene_inspect" {
            let p = &st.project;
            if let Some(id) = a.get("project_id") {
                ensure!(id == &p.id, "REV_CONFLICT");
            }
            let mut v = json!({"projectId":p.id,"projectRev":st.project_rev,"sessionId":state.session_id,"capabilities":["ring","backgroundAssetId","instance","all_refs","isolated"]});
            v["activeJobs"] = json!(state.motion_jobs.active());
            v["chunkFrames"] = json!(30);
            if a.get("clip_id").is_some() {
                let c = clip(p, a)?;
                v["clipId"] = json!(c.id);
                v["scene"] = json!(scene(p, c)?);
            }
            return Ok(v);
        }
        ensure!(string(a, "project_id")? == st.project.id, "REV_CONFLICT");
        if writing {
            if let Some(v) = replay(&st, request, &payload)? {
                return Ok(v);
            }
        }
        ensure!(
            a["expected_rev"].as_u64() == Some(st.project_rev),
            "REV_CONFLICT"
        );
        (
            st.project.clone(),
            st.project_rev,
            st.runtime.ffmpeg_path.clone().context("FFmpeg not found")?,
        )
    };
    let mut reply =
        json!({"ok":true,"dryRun":dry,"projectId":p.id,"projectRev":rev,"audioChanged":false});
    let (target, cid) = match action {
        "scene_render" => {
            let c = clip(&p, a)?;
            let s = scene(&p, c)?;
            render::check(&p, &s)?;
            let lossless = match string(a, "quality")? {
                "proxy" => false,
                "lossless" => true,
                _ => bail!("Invalid scene quality"),
            };
            if let Some(running) = state.motion_jobs.active().into_iter().find(|j| {
                j["action"] == "scene_render"
                    && j["projectRev"] == rev
                    && j["projectId"] == p.id
                    && j["quality"] == a["quality"]
                    && j["clipId"] == c.id
            }) {
                return Ok(running);
            }
            let work = state.motion_jobs.reserve(
                ticket,
                Spec {
                    session: &state.session_id,
                    request: "",
                    project: &p,
                    rev,
                    clip: &c.id,
                    scene: &s,
                    human,
                    lossless,
                    action: "scene_render",
                },
            )?;
            return Ok(work.warm(state.clone(), ff, p, s));
        }
        "scene_create" => {
            ensure!(!dry, "Use scene_patch to preview edits");
            let s = if let Some(raw) = a.get("scene") {
                serde_json::from_value(raw.clone())?
            } else {
                let mut s = motion::template();
                s.id = Uuid::new_v4().to_string();
                s
            };
            render::check(&p, &s)?;
            if let Some(t) = p.motion_scenes.as_ref() {
                ensure!(
                    !t["scenes"]
                        .as_array()
                        .context("Invalid scene table")?
                        .iter()
                        .any(|r| r["id"] == s.id),
                    "DUPLICATE_SCENE"
                );
            }
            let tr = p
                .track_by_ref(string(a, "track_id")?)
                .filter(|x| x.kind == TrackKind::Video && !x.locked && !x.hidden)
                .context("Invalid or locked video track")?;
            let start = a["start_frame"]
                .as_u64()
                .filter(|&n| n < 100_000_000)
                .context("Invalid start_frame")? as f64
                / p.fps;
            let duration = s.duration_frames as f64 / p.fps;
            ensure!(
                !p.clips.iter().any(|c| c.track_id == tr.id
                    && c.start < start + duration - 1e-6
                    && c.end() > start + 1e-6),
                "TRACK_OCCUPIED"
            );
            let id = Uuid::new_v4().to_string();
            p.clips.push(Clip {
                id: id.clone(),
                track_id: tr.id.clone(),
                scene_id: Some(s.id.clone()),
                asset_id: None,
                kind: ClipKind::Video,
                name: format!("Motion · {}", s.layers[0].id),
                start,
                duration,
                source_start: 0.,
                speed: 1.,
                gain_db: 0.,
                fade_in: 0.,
                fade_out: 0.,
                link_id: None,
                grade: None,
                transform: None,
                motion: None,
                mask: None,
                transition_in: None,
                text: None,
                color: None,
            });
            (s, id)
        }
        "scene_patch" | "scene_preview" => {
            let c = clip(&p, a)?;
            let cid = c.id.clone();
            let original = scene(&p, c)?;
            let mut s = original.clone();
            if action == "scene_preview" {
                ensure!(
                    a["mode"] == "isolated",
                    "UNSUPPORTED_MODE: use isolated or export for composite"
                );
                if a.get("ops").is_some() {
                    motion::apply_ops(&mut s, &a["ops"])?;
                }
                let frames = a["frames"]
                    .as_array()
                    .filter(|q| (1..=4).contains(&q.len()))
                    .context("Expected 1 to 4 timeline frames")?;
                let mut images = vec![];
                for item in frames {
                    let n = item.as_u64().context("Invalid frame")?;
                    let time = n as f64 / p.fps - c.start;
                    ensure!(
                        time >= -1e-6 && time < c.duration - 1e-6,
                        "FRAME_OUT_OF_RANGE"
                    );
                    let local = ((c.source_start + time * c.speed) * p.fps + 1e-6).floor() as u32;
                    images.push(json!({"frame":n,"localFrame":local,"png":render::png(&ff,&p,&s,local).await?}));
                }
                reply["frames"] = json!(images);
                verify_preview(state, ticket, rev).await?;
                return Ok(reply);
            }
            ensure!(string(a, "scene_id")? == s.id, "NO_TARGET: wrong scene");
            let all = match string(a, "scope")? {
                "instance" => false,
                "all_refs" => true,
                _ => bail!("Invalid scope"),
            };
            let mut clips = vec![];
            let mut timeline = vec![];
            let mut range = motion::apply_ops(&mut s, &a["ops"])?;
            if let Some(background) = a.get("background_asset_id") {
                let id = background.as_str().context("Invalid background asset")?;
                if s.background_asset_id.as_deref() != Some(id) {
                    reply["backgroundAssetId"] = json!(id);
                    s.background_asset_id = Some(id.to_owned());
                    range = Some((0, s.duration_frames));
                }
            }
            let mut shared = false;
            for r in p
                .clips
                .iter()
                .filter(|r| r.scene_id.as_ref() == Some(&s.id))
            {
                shared |= r.id != cid;
                if !all && r.id != cid {
                    continue;
                }
                ensure!(
                    p.tracks.iter().any(|t| t.id == r.track_id && !t.locked),
                    "TRACK_LOCKED"
                );
                ensure!((r.speed - 1.).abs() < 1e-6, "Unsupported scene speed");
                clips.push(r.id.clone());
                if let Some((lo, hi)) = range {
                    let start = (r.start * p.fps).round() as i64;
                    let offset = start - (r.source_start * p.fps).round() as i64;
                    let l = start.max(lo as i64 + offset);
                    let h = ((r.end() * p.fps).round() as i64).min(hi as i64 + offset);
                    if l < h {
                        timeline.push([l, h]);
                    }
                }
            }
            reply["changedClips"] = json!(clips);
            reply["timelineFrames"] = json!(timeline);
            reply["localFrames"] = json!(range.into_iter().collect::<Vec<_>>());
            reply["dirtyChunks"] = json!(range
                .map(|(lo, hi)| (lo / 30..hi.div_ceil(30)).collect::<Vec<_>>())
                .unwrap_or_default());
            reply["clipId"] = json!(cid);
            let keys = &s.layers[0].keys;
            let mut diff = Vec::new();
            for (old, new) in original.layers[0].keys.iter().zip(keys) {
                if old != new {
                    let (u, v) = (json!(old), json!(new));
                    for field in ["x", "y", "rx", "ry", "hole"] {
                        if u[field] != v[field] {
                            diff.push(json!({"layerId":s.layers[0].id,"keyId":old.id,"field":field,"before":u[field],"after":v[field]}));
                        }
                    }
                }
            }
            reply["diff"] = json!(diff);
            if dry {
                let f = keys
                    .iter()
                    .find(|k| a["ops"][0]["key_id"] == k.id)
                    .context("NO_TARGET: key")?
                    .frame;
                reply["beforePng"] = json!(render::png(&ff, &p, &original, f).await?);
                reply["afterPng"] = json!(render::png(&ff, &p, &s, f).await?);
                reply["localFrame"] = json!(f);
                verify_preview(state, ticket, rev).await?;
                return Ok(reply);
            }
            if range.is_none() {
                return Ok(reply);
            }
            if shared && !all {
                s.id = Uuid::new_v4().to_string();
                p.clips
                    .iter_mut()
                    .find(|r| r.id == cid)
                    .context("NO_TARGET")?
                    .scene_id = Some(s.id.clone());
            }
            (s, cid)
        }
        _ => bail!("Unknown motion action"),
    };
    motion::put_scene(&mut p, &target)?;
    let work = state.motion_jobs.reserve(
        ticket,
        Spec {
            session: &state.session_id,
            request,
            project: &p,
            rev,
            clip: &cid,
            scene: &target,
            human,
            lossless: false,
            action: if action == "scene_create" {
                "scene_create"
            } else {
                "scene_patch"
            },
        },
    )?;
    let proxy = match work.render(state, &ff, &p, &target).await {
        Ok(proxy) => proxy,
        Err(e) => {
            let st = state.store.lock().await;
            if let Some(v) = replay(&st, request, &payload)? {
                return Ok(v);
            }
            return Err(e);
        }
    };
    work.annotate(&mut reply);
    render::bind(&mut p, &target, proxy.0.to_string_lossy().into_owned())?;
    {
        let meta = state.session_meta.lock().await;
        let mut st = state.store.lock().await;
        if let Some(v) = replay(&st, request, &payload)? {
            return Ok(v);
        }
        let project_id = st.project.id.clone();
        work.commit(st.project_rev, &project_id, &meta.control_mode, || {
            p.file_path = st.project.file_path.clone();
            st.push_undo();
            st.project = p;
            proxy.keep();
            reply["clipId"] = json!(cid);
            reply["sceneId"] = json!(target.id);
            reply["projectRev"] = json!(st.project_rev);
            if st.scene_requests.len() >= 64 {
                st.scene_requests.pop_front();
            }
            st.scene_requests
                .push_back((request.into(), payload, reply.clone()));
        })?;
    }
    state.emit_project_updated();
    Ok(reply)
}

async fn verify_preview(state: &SharedState, ticket: u64, rev: u64) -> Result<()> {
    ensure!(state.store.lock().await.project_rev == rev, "REV_CONFLICT");
    ensure!(state.motion_jobs.generation() == ticket, "STALE_JOB");
    Ok(())
}

// A save never rewrites the active document into the legacy format. Serializing saves
// avoids a slow write racing a newer one. Only replace the destination after success.
static SAVES: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
pub async fn save(state: &SharedState, path: &str, flat: bool) -> Result<(), String> {
    let _guard = SAVES.lock().await;
    let mut p = state.store.lock().await.project.clone();
    if flat && std::path::Path::new(path).exists() {
        return Err("Choose a new file for a flattened copy".into());
    }
    p.file_path = Some(path.into());
    if p.motion_scenes.is_some() {
        restore(state, &mut p).await?;
        if flat {
            for clip in &mut p.clips {
                if clip.scene_id.take().is_some()
                    && !p.assets.iter().any(|a| {
                        Some(&a.id) == clip.asset_id.as_ref()
                            && std::path::Path::new(&a.path).is_file()
                    })
                {
                    return Err("No playable proxy for this scene".into());
                }
            }
            p.motion_scenes = None;
        }
    }
    let dest = std::path::Path::new(path);
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| e.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(&p).map_err(|e| e.to_string())?;
    let tmp = render::Temp(dest.with_extension(format!("{}.tmp", Uuid::new_v4())));
    tokio::fs::write(&tmp.0, &bytes)
        .await
        .map_err(|e| e.to_string())?;
    tokio::fs::rename(&tmp.0, dest)
        .await
        .map_err(|e| e.to_string())?;
    let mut store = state.store.lock().await;
    if !flat && store.project.id == p.id {
        store.project.file_path = p.file_path;
    }
    store.log_mcp("save_project", format!("Saved {path}"), true);
    Ok(())
}

pub async fn restore(state: &SharedState, p: &mut Project) -> Result<(), String> {
    if p.clips.iter().any(|c| c.scene_id.is_some()) {
        // Resolve relocated project media from its own inputs directory only.
        // Never turn an arbitrary cache file into an authored source.
        if let Some(base) = p.file_path.as_deref().and_then(|s| std::path::Path::new(s).parent()) {
            let folder = base.join("inputs");
            for a in &mut p.assets {
                if a.notes.as_deref() == Some("CutRoom motion proxy") { continue; }
                let path = std::path::Path::new(&a.path);
                if path.is_file() || !path.parent().is_some_and(|v| v.ends_with("inputs")) { continue; }
                if let Some(name) = path.file_name() {
                    let candidate = folder.join(name);
                    if candidate.is_file() {
                        a.path = candidate.to_string_lossy().into_owned();
                        a.thumb_path = None;
                    }
                }
            }
        }
        let ff = state
            .store
            .lock()
            .await
            .runtime
            .ffmpeg_path
            .clone()
            .ok_or("FFmpeg not found")?;
        NAMESPACE
            .scope(state.session_id.clone(), render::materialize(&ff, p, false))
            .await
            .map_err(|e| format!("{e:#}"))?;
    }
    Ok(())
}
