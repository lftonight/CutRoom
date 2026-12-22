//! Session-owned motion jobs. Background work only warms the content cache.
//! Edits publish once, under the original session, revision and takeover guard.
use crate::{
    mcp::SharedState,
    model::Project,
    motion_render::{self, Temp},
    motion_scene::Scene,
};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
use tokio::sync::{Notify, Semaphore, SemaphorePermit};
use uuid::Uuid;

// Protect memory even when many sessions submit snapshots concurrently.
static SLOTS: Semaphore = Semaphore::const_new(12);
static RENDERER: Semaphore = Semaphore::const_new(1);
tokio::task_local! {pub(crate) static NAMESPACE: String;}

pub struct Progress {
    namespace: String,
    stop: AtomicBool,
    blocks: Mutex<Vec<(u32, u32, bool)>>,
}
impl Default for Progress {
    fn default() -> Self {
        Self {
            namespace: NAMESPACE
                .try_with(Clone::clone)
                .unwrap_or_else(|_| "default".to_string()),
            stop: AtomicBool::new(false),
            blocks: Mutex::new(Vec::new()),
        }
    }
}
impl Progress {
    pub(crate) fn cancel(&self) {
        self.stop.store(true, Ordering::Release);
    }
    pub fn namespace(&self) -> &str {
        &self.namespace
    }
    pub fn cancelled(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
    pub fn block(&self, first: u32, end: u32, hit: bool) {
        self.blocks.lock().unwrap().push((first, end, hit));
    }
    fn summary(&self) -> (u32, Value) {
        let b = self.blocks.lock().unwrap();
        let hits = b.iter().filter(|item| item.2).count();
        let blocks: Vec<_> = b
            .iter()
            .map(|&(first, end, hit)| json!({"first":first,"end":end,"hit":hit}))
            .collect();
        (
            b.iter().map(|(first, end, _)| end - first).sum(),
            json!({"hits":hits,"misses":blocks.len()-hits,"blocks":blocks}),
        )
    }
}

#[derive(Copy, Clone, PartialEq)]
enum Phase {
    Queued,
    Running,
    Done,
    Stopped(&'static str),
}
impl Phase {
    fn active(self) -> bool {
        matches!(self, Self::Queued | Self::Running)
    }
    fn check(self) -> Result<()> {
        if let Self::Stopped(code) = self {
            bail!("{code}")
        }
        Ok(())
    }
}

struct Job {
    id: String,
    request: String,
    project: String,
    rev: u64,
    clip: String,
    scene: String,
    duration: u32,
    human: bool,
    lossless: bool,
    action: &'static str,
    phase: Mutex<Phase>,
    progress: Progress,
    wake: Notify,
}
impl Job {
    fn stop(&self, code: &'static str) {
        let mut phase = self.phase.lock().unwrap();
        if phase.active() {
            *phase = Phase::Stopped(code);
            self.progress.stop.store(true, Ordering::Release);
            self.wake.notify_one();
        }
    }
    fn status(&self) -> Value {
        let phase = *self.phase.lock().unwrap();
        let (frames, cache) = self.progress.summary();
        let state = match phase {
            Phase::Queued => "queued",
            Phase::Running => "running",
            Phase::Done => "done",
            Phase::Stopped("CANCELLED") => "cancelled",
            Phase::Stopped("STALE_JOB" | "HUMAN_CONTROL" | "REV_CONFLICT") => "stale",
            Phase::Stopped(_) => "failed",
        };
        let error = if let Phase::Stopped(code) = phase {
            Some(code)
        } else {
            None
        };
        json!({"ok":true,"sessionId":self.progress.namespace(),"projectId":self.project,
               "projectRev":self.rev,"clipId":self.clip,"sceneId":self.scene,"jobId":self.id,
               "action":self.action,"requestId":self.request,"quality":if self.lossless {"lossless"} else {"proxy"},
               "state":state,"progress":if phase==Phase::Done {1.0} else {(frames as f64/self.duration.max(1) as f64).min(0.99)},
               "cache":cache,"errorCode":error,"retryable":error.is_some()})
    }
}

#[derive(Default)]
struct Jobs {
    closed: bool,
    generation: u64,
    list: VecDeque<Arc<Job>>,
}
#[derive(Default)]
pub(crate) struct Queue(Mutex<Jobs>);

impl Queue {
    pub fn generation(&self) -> u64 {
        self.0.lock().unwrap().generation
    }

    // Called synchronously at lifecycle transitions, including switch-away and
    // immediate switch-back. An old work ticket can never become valid again.
    pub fn invalidate(&self, closed: bool, takeover: bool) {
        let mut jobs = self.0.lock().unwrap();
        jobs.closed |= closed;
        jobs.generation += 1;
        for j in &jobs.list {
            if !takeover || !j.human {
                j.stop(if takeover {
                    "HUMAN_CONTROL"
                } else {
                    "STALE_JOB"
                });
            }
        }
    }
    pub fn active(&self) -> Vec<Value> {
        self.0
            .lock()
            .unwrap()
            .list
            .iter()
            .filter(|j| j.phase.lock().unwrap().active())
            .map(|j| j.status())
            .collect()
    }
    pub fn control(&self, args: &Value) -> Result<Value> {
        let jobs = self.0.lock().unwrap();
        let job = jobs
            .list
            .iter()
            .find(|j| args["project_id"] == j.project && args["job_id"] == j.id)
            .context("NO_TARGET: motion job")?;
        match args["action"].as_str() {
            Some("status") => {}
            Some("cancel") => job.stop("CANCELLED"),
            _ => bail!("Unknown job action"),
        }
        Ok(job.status())
    }

    pub fn reserve(&self, ticket: u64, spec: Spec<'_>) -> Result<Work> {
        let mut jobs = self.0.lock().unwrap();
        ensure!(!jobs.closed && jobs.generation == ticket, "STALE_JOB");
        let slot = SLOTS
            .try_acquire()
            .map_err(|_| anyhow::anyhow!("QUEUE_FULL"))?;
        let job = Arc::new(Job {
            id: Uuid::new_v4().to_string(),
            project: spec.project.id.clone(),
            request: spec.request.to_string(),
            rev: spec.rev,
            clip: spec.clip.to_string(),
            scene: spec.scene.id.clone(),
            duration: spec.scene.duration_frames,
            human: spec.human,
            lossless: spec.lossless,
            action: spec.action,
            phase: Mutex::new(Phase::Queued),
            progress: Progress {
                namespace: spec.session.to_string(),
                ..Default::default()
            },
            wake: Notify::new(),
        });
        while jobs.list.len() >= 64 {
            let idx = jobs
                .list
                .iter()
                .position(|j| !j.phase.lock().unwrap().active())
                .context("QUEUE_FULL")?;
            jobs.list.remove(idx);
        }
        jobs.list.push_back(job.clone());
        Ok(Work { job, _slot: slot })
    }
}

pub struct Spec<'a> {
    pub request: &'a str,
    pub session: &'a str,
    pub project: &'a Project,
    pub rev: u64,
    pub clip: &'a str,
    pub scene: &'a Scene,
    pub human: bool,
    pub lossless: bool,
    pub action: &'static str,
}
pub struct Work {
    job: Arc<Job>,
    _slot: SemaphorePermit<'static>,
}
impl Drop for Work {
    fn drop(&mut self) {
        // Includes caller disconnects, early returns, and panics in the worker.
        self.job.stop("CANCELLED");
    }
}
impl Work {
    fn check(&self, rev: u64, id: &str, control: &str) {
        if !self.job.human && control == "human" {
            self.job.stop("HUMAN_CONTROL");
        } else if self.job.rev != rev || id != self.job.project {
            self.job.stop("REV_CONFLICT");
        }
    }

    pub async fn render(
        &self,
        state: &SharedState,
        ff: &str,
        p: &Project,
        s: &Scene,
    ) -> Result<Temp> {
        let job = &self.job;
        let _permit = tokio::select! {
            slot=RENDERER.acquire() => slot?,
            _=job.wake.notified() => { job.phase.lock().unwrap().check()?; bail!("CANCELLED") }
        };
        {
            let meta = state.session_meta.lock().await;
            let store = state.store.lock().await;
            self.check(store.project_rev, &store.project.id, &meta.control_mode);
            let mut phase = job.phase.lock().unwrap();
            phase.check()?;
            *phase = Phase::Running;
        }
        let result = motion_render::render_tracked(ff, p, s, job.lossless, &job.progress).await;
        if let Err(ref err) = result {
            let msg = format!("{err:#}");
            let code = [
                "MISSING_ASSET",
                "CACHE_FULL",
                "CANCELLED",
                "UNSUPPORTED_VERSION",
                "INVALID_KEY",
                "FONT_MISSING",
            ]
            .into_iter()
            .find(|s| msg.contains(*s))
            .unwrap_or("ENCODE_FAILED");
            job.stop(code);
        }
        job.phase.lock().unwrap().check()?;
        result
    }

    // Invoke with meta + editor store locked. Cancellation and final commit have
    // a single ordering: once this closure starts, cancellation sees a done job.
    pub fn commit<T>(
        &self,
        rev: u64,
        id: &str,
        control: &str,
        apply: impl FnOnce() -> T,
    ) -> Result<T> {
        self.check(rev, id, control);
        let mut phase = self.job.phase.lock().unwrap();
        phase.check()?;
        ensure!(phase.active(), "STALE_JOB");
        let result = apply();
        *phase = Phase::Done;
        Ok(result)
    }
    pub fn annotate(&self, reply: &mut Value) {
        reply["jobId"] = json!(self.job.id);
        reply["cache"] = self.job.progress.summary().1;
    }

    // Never rebind clips on a prewarm. Exports and editor transactions reuse
    // validated blocks, not the detached worker's temporary assembly.
    pub fn warm(self, state: SharedState, ff: String, p: Project, s: Scene) -> Value {
        let status = self.job.status();
        tokio::spawn(async move {
            if self.render(&state, &ff, &p, &s).await.is_ok() {
                let meta = state.session_meta.lock().await;
                let store = state.store.lock().await;
                let _ = self.commit(
                    store.project_rev,
                    &store.project.id,
                    &meta.control_mode,
                    || (),
                );
            }
        });
        status
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reserve(q: &Queue, p: &Project, generation: u64) -> Result<Work> {
        q.reserve(
            generation,
            Spec {
                session: "test",
                project: p,
                rev: 7,
                request: "change",
                clip: "clip",
                scene: &crate::motion_scene::template(),
                human: false,
                lossless: false,
                action: "scene_patch",
            },
        )
    }

    #[test]
    fn cancel_and_invalidation_are_terminal() -> Result<()> {
        let p = Project::default();
        let q = Queue::default();
        let old = q.generation();
        let first = reserve(&q, &p, old)?;
        let second = reserve(&q, &p, old)?;
        assert_eq!(q.active().len(), 2);
        let mut args = json!({"project_id":p.id,"job_id":first.job.id,"action":"cancel"});
        assert_eq!(q.control(&args)?["state"], "cancelled");
        assert!(first.job.progress.cancelled());
        assert!(first.commit(7, &p.id, "agent", || panic!()).is_err());
        q.invalidate(false, true);
        assert!(second.commit(7, &p.id, "agent", || panic!()).is_err());
        assert_eq!(second.job.status()["errorCode"], "HUMAN_CONTROL");
        assert!(q.active().is_empty() && reserve(&q, &p, old).is_err());
        let third = reserve(&q, &p, q.generation())?;
        q.invalidate(false, false);
        assert!(third.commit(7, &p.id, "agent", || panic!()).is_err());
        assert_eq!(third.job.status()["errorCode"], "STALE_JOB");
        args["project_id"] = json!("elsewhere");
        assert!(q.control(&args).is_err());
        q.invalidate(true, false);
        assert!(reserve(&q, &p, q.generation()).is_err());
        Ok(())
    }

    #[test]
    fn revision_guard_and_cache_stats() -> Result<()> {
        let p = Project::default();
        let q = Queue::default();
        let old = reserve(&q, &p, q.generation())?;
        assert!(old.commit(8, &p.id, "agent", || panic!()).is_err());
        assert_eq!(old.job.status()["state"], "stale");
        let work = reserve(&q, &p, q.generation())?;
        work.job.progress.block(0, 30, true);
        work.job.progress.block(30, 60, false);
        assert_eq!(work.job.status()["progress"], 0.5);
        assert_eq!(work.job.status()["cache"]["hits"], 1);
        assert_eq!(work.job.status()["cache"]["misses"], 1);
        assert_eq!(work.commit(7, &p.id, "agent", || 42)?, 42);
        work.job.stop("CANCELLED");
        assert_eq!(work.job.status()["state"], "done");
        Ok(())
    }
}
