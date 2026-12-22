//! Build an editable portrait revision off the live timeline, then publish atomically.
use crate::{
    mcp::SharedState,
    model::{Clip, ClipKind, ClipTransform, Project, Reframe, TextStyle},
    motion_jobs::{Progress, NAMESPACE},
    motion_render as render, motion_scene as motion,
    reframe_focus::{self, Shot},
};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};
use tauri::Emitter;
use uuid::Uuid;

#[derive(Default)]
pub struct Queue(Mutex<Option<(String, Arc<Progress>)>>);

struct Job<'a> {
    state: &'a SharedState,
    id: &'a str,
    progress: Arc<Progress>,
    ticket: u64,
}

impl Drop for Job<'_> {
    fn drop(&mut self) {
        let mut q = self.state.reframe.0.lock().unwrap();
        if q.as_ref()
            .is_some_and(|(_, p)| Arc::ptr_eq(p, &self.progress))
        {
            q.take();
        }
    }
}

impl Job<'_> {
    fn update(&self, done: usize, total: usize) -> Result<()> {
        ensure!(!self.progress.cancelled(), "CANCELLED");
        ensure!(
            self.state.motion_jobs.generation() == self.ticket,
            "STALE_JOB"
        );
        if let Some(app) = &self.state.app_handle {
            let _ = app.emit(
                "reframe-progress",
                json!({"request":self.id,"done":done,"total":total}),
            );
        }
        Ok(())
    }
}

fn dimensions(a: &Value) -> Result<(u32, u32)> {
    let width = match a.get("width") {
        None => 1080,
        Some(v) => v
            .as_u64()
            .filter(|w| matches!(w, 720 | 1080 | 1440 | 2160))
            .context("Invalid portrait width")? as u32,
    };
    Ok((
        width,
        match a["shape"].as_str() {
            Some("3:4") => width * 4 / 3,
            Some("9:16") => width * 16 / 9,
            _ => bail!("Expected 3:4 or 9:16"),
        },
    ))
}

// Classic timeline text uses a 1080-high design space and remaining-space anchors.
// Keep original text intact so subsequent typing and text animation still work.
fn title(style: &mut TextStyle, ratio: f64) {
    let em = style
        .text
        .lines()
        .map(|line| {
            line.chars()
                .map(|ch| match ch {
                    ' ' | 'i' | 'l' | '.' | ',' => 0.34,
                    'M' | 'W' | '@' => 1.0,
                    c if c.is_ascii() => 0.68,
                    _ => 1.05,
                })
                .sum::<f64>()
        })
        .fold(1., f64::max);
    style.font_size = style
        .font_size
        .min(1080. * ratio * 0.88 / em)
        .clamp(12., 120.);
    if style.x < 0.35 || style.x > 0.65 {
        style.y = if style.y > 0.65 {
            0.80
        } else if style.y < 0.35 {
            0.14
        } else if style.x < 0.5 {
            0.18
        } else {
            0.76
        };
        style.x = 0.5;
    }
    style.y = style.y.clamp(0.07, 0.90);
}

fn parts(c: &Clip, shots: &[Shot], fps: f64, adjacent_transition: bool) -> Vec<Clip> {
    let mut out = Vec::new();
    // Time-dependent effects must keep the parent clip's local clock. Preserve a
    // wide view across cuts in this case, rather than restarting zoom/fades.
    let continuous = c.motion.is_some()
        || c.transform
            .as_ref()
            .is_some_and(|t| !t.zoom_moves.is_empty())
        || c.transition_in.is_some()
        || adjacent_transition
        || c.fade_in > 0.
        || c.fade_out > 0.;
    let whole = Shot {
        start: 0.,
        end: c.duration,
        x: 0.5,
        y: 0.5,
        protect: true,
    };
    let shots = if shots.is_empty() || (continuous && shots.len() > 1) {
        std::slice::from_ref(&whole)
    } else {
        shots
    };
    let mut start = 0.;
    for (i, shot) in shots.iter().enumerate() {
        let end = if i + 1 == shots.len() {
            c.duration
        } else {
            let edge = ((c.start + shot.end) * fps).round() / fps - c.start;
            if edge - start < 0.05 || c.duration - edge < 0.05 {
                continue;
            }
            edge
        };
        let mut part = c.clone();
        if start > 0. {
            part.id = Uuid::new_v4().to_string();
            part.start += start;
            part.source_start += start * c.speed;
        }
        part.duration = end - start;
        let tf = part.transform.get_or_insert_with(ClipTransform::default);
        // PiP offsets are signed fractions of the canvas; keep insets in view.
        if tf.scale < 1. {
            let margin = (1. - tf.scale) * 0.5;
            tf.x = tf.x.clamp(-margin, margin);
            tf.y = tf.y.clamp(-margin, margin);
        }
        tf.reframe = Some(Reframe {
            x: shot.x.clamp(0., 1.),
            y: shot.y.clamp(0., 1.),
            protect: shot.protect,
        });
        out.push(part);
        start = end;
    }
    out
}

async fn compose(
    p: &mut Project,
    job: &Job<'_>,
    w: u32,
    h: u32,
    dry: bool,
    ff: &str,
    reply: &mut Value,
) -> Result<Vec<render::Temp>> {
    let mut scenes = Vec::new();
    let mut seen = HashSet::new();
    let mut plans = vec![];
    let mut files = vec![];
    // Shared instances use a single layout and playback source.
    for c in &p.clips {
        if let Some(id) = &c.scene_id {
            if seen.insert(id.clone()) {
                scenes.push(id.clone())
            }
        }
    }
    let total = scenes.len()
        + p.clips
            .iter()
            .filter(|c| c.scene_id.is_none() && matches!(c.kind, ClipKind::Video | ClipKind::Image))
            .count();
    let mut done = 0;
    job.update(done, total)?;
    p.width = w;
    p.height = h;
    p.caption_style.font_size =
        p.caption_style
            .font_size
            .min(if w * 4 == h * 3 { 44. } else { 36. });
    p.caption_style.y = p.caption_style.y.clamp(0.12, 0.89);
    let transitions: Vec<_> = p
        .clips
        .iter()
        .filter(|c| c.transition_in.is_some())
        .map(|c| (c.track_id.clone(), c.start))
        .collect();
    for mut c in std::mem::take(&mut p.clips) {
        if c.scene_id.is_none() && matches!(c.kind, ClipKind::Video | ClipKind::Image) {
            let asset = c
                .asset_id
                .as_deref()
                .and_then(|id| p.asset(id))
                .context("MISSING_ASSET: media")?;
            ensure!(
                std::path::Path::new(&asset.path).is_file(),
                "MISSING_ASSET: {}",
                asset.name
            );
            let shots = reframe_focus::analyze(asset, &c, w, h).await;
            let failed = shots.is_err();
            let shots = shots.unwrap_or_default();
            let next_transition = transitions
                .iter()
                .any(|(track, start)| track == &c.track_id && (start - c.end()).abs() < 0.05);
            let pieces = parts(&c, &shots, p.fps, next_transition);
            let counts=pieces.iter().map(|x| {
                json!({"start":x.start,"duration":x.duration,"framing":x.transform.as_ref().and_then(|t|t.reframe)})
            }).collect::<Vec<_>>();
            plans.push(json!({"clipId":c.id,"strategy":"media","segments":counts,"analysisFallback":failed}));
            p.clips.extend(pieces);
            done += 1;
            job.update(done, total)?;
        } else {
            if let Some(t) = &mut c.text {
                title(t, w as f64 / h as f64);
            }
            p.clips.push(c);
        }
    }
    for id in scenes {
        let mut s = motion::get_scene(p, &id)?;
        let kind = crate::reframe_scene::layout(&mut s, w, h, &p.assets)?;
        render::check(p, &s).with_context(|| format!("Layout of scene {id}"))?;
        motion::put_scene(p, &s)?;
        plans.push(json!({"sceneId":id,"strategy":kind,"layers":s.overlays.len()}));
        if !dry {
            let file = render::render_tracked(ff, p, &s, false, &job.progress).await?;
            render::bind(p, &s, file.0.to_string_lossy().into_owned())?;
            files.push(file);
        }
        done += 1;
        job.update(done, total)?;
    }
    reply["plan"] = Value::Array(plans);
    reply["shots"] = json!(p
        .clips
        .iter()
        .filter(|c| matches!(c.kind, ClipKind::Video | ClipKind::Image))
        .count());
    Ok(files)
}

pub async fn execute(state: &SharedState, action: &str, a: &Value, human: bool) -> Result<Value> {
    let id = a["request_id"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 128)
        .context("Missing request_id")?;
    if action == "cancel_reframe" {
        let current = state.reframe.0.lock().unwrap();
        let (_, progress) = current
            .as_ref()
            .filter(|(name, _)| name == id)
            .context("No matching portrait operation")?;
        progress.cancel();
        return Ok(json!({"cancelled":true}));
    }
    let dry = a["dry_run"].as_bool().context("Missing dry_run")?;
    let (w, h) = dimensions(a)?;
    let ticket = state.motion_jobs.generation();
    let payload = format!("auto_reframe:{a}");
    let (mut p, rev, ff) = {
        let st = state.store.lock().await;
        if let Some(old) = crate::motion_edit::replay(&st, id, &payload)? {
            return Ok(old);
        }
        ensure!(
            a["project_id"] == st.project.id && a["expected_rev"] == st.project_rev,
            "REV_CONFLICT"
        );
        ensure!(
            st.project.width > st.project.height && st.project.height > 0,
            "Expected a landscape project"
        );
        ensure!(
            st.project.fps.is_finite() && st.project.fps > 0.,
            "Invalid fps"
        );
        ensure!(
            st.project.clips.iter().any(|c| c.kind != ClipKind::Audio),
            "No visual clips"
        );
        (
            st.project.clone(),
            st.project_rev,
            st.runtime.ffmpeg_path.clone().context("FFmpeg not found")?,
        )
    };
    let progress = Arc::new(
        NAMESPACE
            .scope(state.session_id.clone(), async { Progress::default() })
            .await,
    );
    {
        let mut q = state.reframe.0.lock().unwrap();
        ensure!(q.is_none(), "A portrait operation is already running");
        *q = Some((id.into(), progress.clone()));
    }
    let job = Job {
        state,
        id,
        progress,
        ticket,
    };
    let mut reply = json!({"width":w,"height":h,"dryRun":dry,"sourceId":p.id,"projectRev":rev,"audioChanged":false});
    p.name = format!(
        "{} · {}",
        p.name,
        if w * 4 == h * 3 { "3x4" } else { "9x16" }
    );
    p.file_path = None;
    p.id = Uuid::new_v4().to_string();
    let files = compose(&mut p, &job, w, h, dry, &ff, &mut reply).await?;
    if dry {
        if let Some(clip) = a["preview_clip_id"].as_str() {
            let sid = p
                .clips
                .iter()
                .find(|c| c.id == clip)
                .and_then(|c| c.scene_id.as_deref())
                .context("Expected a motion clip")?;
            let s = motion::get_scene(&p, sid)?;
            let frame = a["preview_frame"]
                .as_u64()
                .unwrap_or((s.duration_frames / 2) as u64);
            ensure!(frame < s.duration_frames as u64, "FRAME_OUT_OF_RANGE");
            reply["previewPng"] = json!(render::png(&ff, &p, &s, frame as u32).await?);
        }
    }
    {
        let meta = state.session_meta.lock().await;
        let mut st = state.store.lock().await;
        let mut q = state.reframe.0.lock().unwrap();
        ensure!(human || meta.control_mode != "human", "HUMAN_CONTROL");
        ensure!(!job.progress.cancelled(), "CANCELLED");
        ensure!(ticket == state.motion_jobs.generation(), "STALE_JOB");
        ensure!(
            st.project.id == a["project_id"] && st.project_rev == rev,
            "REV_CONFLICT"
        );
        if dry {
            return Ok(reply);
        }
        st.push_undo();
        st.project = p;
        for f in files {
            f.keep();
        }
        reply["projectId"] = json!(st.project.id);
        reply["projectRev"] = json!(st.project_rev);
        if st.scene_requests.len() >= 64 {
            st.scene_requests.pop_front();
        }
        st.scene_requests
            .push_back((id.into(), payload, reply.clone()));
        // No cancellation may report success after this publication.
        q.take();
    }
    state.emit_project_updated();
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_aspects_and_widths() {
        assert_eq!(dimensions(&json!({"shape":"9:16"})).unwrap(), (1080, 1920));
        assert_eq!(
            dimensions(&json!({"shape":"3:4","width":720})).unwrap(),
            (720, 960)
        );
        assert!(dimensions(&json!({"shape":"3:4","width":-1})).is_err());
        assert!(dimensions(&json!({"shape":"16:9"})).is_err());
    }
    #[test]
    fn independent_shots_keep_source_time_and_no_effect_restarts() {
        let mut c: Clip =
            serde_json::from_value(json!({"id":"v1","trackId":"v","name":"a","kind":"video",
            "start":5.0,"duration":2.0,"sourceStart":4.0,"speed":1.5}))
            .unwrap();
        let shots = [
            Shot {
                start: 0.,
                end: 0.998,
                x: 0.1,
                y: 0.5,
                protect: false,
            },
            Shot {
                start: 0.998,
                end: 2.,
                x: 0.9,
                y: 0.5,
                protect: false,
            },
        ];
        let ps = parts(&c, &shots, 30., false);
        assert_eq!(ps.len(), 2);
        assert_eq!(ps[1].source_start, 5.5);
        assert_eq!(ps[0].end(), ps[1].start);
        assert_eq!(ps[1].end(), c.end());
        c.fade_in = 0.5;
        let protected = parts(&c, &shots, 30., false);
        assert_eq!(protected.len(), 1);
        assert!(
            protected[0]
                .transform
                .as_ref()
                .unwrap()
                .reframe
                .unwrap()
                .protect
        );
    }
}
