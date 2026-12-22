import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useI18n } from "../i18n";
import type { Dict } from "../i18n";

interface Cache {
  hits: number;
  misses: number;
}

interface Job {
  requestId: string;
  jobId: string;
  state: "queued" | "running" | "done" | "cancelled" | "stale" | "failed";
  progress: number;
  cache: Cache;
  errorCode?: string | null;
}

export interface Revision {
  projectId: string;
  projectRev: number;
  activeJobs?: Job[];
}

export function run<T>(sessionId: string, action: string, args: Record<string, unknown>) {
  return invoke<T>("motion_action", { sessionId, action, args });
}

export async function inspect(sessionId: string, projectId: string) {
  const state = await run<Revision>(sessionId, "scene_inspect", { project_id: projectId });
  if (state.projectId !== projectId) throw new Error("REV_CONFLICT");
  return state;
}

export function motionError(e: unknown, t: Dict) {
  const detail = String(e);
  if (detail.includes("REV_CONFLICT") || detail.includes("STALE_JOB")) return t.sceneConflict;
  if (detail.includes("CANCELLED")) return t.sceneCancelled;
  return detail;
}

// Monitor only jobs owned by this control. A session can also have unrelated MCP work.
export function useMotionWork(sessionId: string, projectId: string, clipId?: string) {
  const { t } = useI18n();
  const [request, setRequest] = useState("");
  const [job, setJob] = useState<Job>();
  const [cache, setCache] = useState<Cache>();
  const [error, setError] = useState("");
  const [stopping, setStopping] = useState(false);
  const [warming, setWarming] = useState(false);

  useEffect(() => {
    if (!request && (!warming || !job?.jobId)) return;
    let dead = false;
    let timer = 0;
    async function poll() {
      try {
        const update = job
          ? await run<Job>(sessionId, "scene_job", { project_id: projectId, job_id: job.jobId, action: "status" })
          : (await inspect(sessionId, projectId)).activeJobs?.find(j => j.requestId === request);
        if (dead) return;
        if (update) {
          if (update.state === "queued" || update.state === "running") {
            setJob(update);
          } else {
            if (warming) {
              setCache(update.state === "done" ? update.cache : undefined);
              if (update.state !== "done") setError(motionError(update.errorCode ?? t.sceneCacheError, t));
              setWarming(false);
            }
            setJob(undefined);
            return;
          }
        }
      } catch (e) {
        if (dead) return;
        setError(motionError(e, t));
        setWarming(false);
        return;
      }
      timer = window.setTimeout(poll, 400);
    }
    timer = window.setTimeout(poll, 300);
    return () => { dead = true; clearTimeout(timer); };
  }, [sessionId, projectId, request, warming, job?.jobId, t]);

  function clear() {
    setError("");
    setStopping(false);
    setCache(undefined);
    setJob(undefined);
  }

  async function submit<T extends { cache?: Cache }>(action: string, args: Record<string, unknown>) {
    clear();
    const requestId = crypto.randomUUID();
    setRequest(requestId);
    try {
      const result = await run<T>(sessionId, action, { ...args, request_id: requestId });
      setCache(result.cache);
      return result;
    } finally {
      setJob(undefined);
      setRequest("");
    }
  }

  async function warm() {
    if (!clipId || request || warming) return;
    clear();
    setWarming(true);
    try {
      const rev = await inspect(sessionId, projectId);
      const result = await run<Job>(sessionId, "scene_render", {
        project_id: projectId, clip_id: clipId, expected_rev: rev.projectRev,
        request_id: crypto.randomUUID(), quality: "lossless",
      });
      setJob(result);
    } catch (e) {
      setError(motionError(e, t));
      setWarming(false);
    }
  }

  async function cancel() {
    if (!job || stopping) return;
    setStopping(true);
    try {
      await run(sessionId, "scene_job", { project_id: projectId, job_id: job.jobId, action: "cancel" });
    } catch (e) {
      setError(motionError(e, t));
      setStopping(false);
    }
  }

  const status = (disabled: boolean) => (
    <>
      {(clipId || job || cache) && (
        <div className="scene-jobs">
          {job ? (
            <>
              <progress max={1} value={job.progress} aria-label={t.sceneApplying} />
              <span>{job.state === "queued" ? t.sceneQueued : Math.round(job.progress * 100) + "%"}</span>
              <button type="button" className="btn-ghost" onClick={cancel} disabled={stopping} data-scene="cancel">
                {stopping ? t.sceneStopping : t.sceneCancel}
              </button>
            </>
          ) : (
            <>
              {cache && <span role="status">{t.sceneCacheStats(cache.hits, cache.misses)}</span>}
              {clipId && <button type="button" className="btn-ghost" disabled={disabled || warming}
                data-scene="warm" onClick={warm}>{t.sceneCache}</button>}
            </>
          )}
        </div>
      )}
      {error && <p role="alert">{error}</p>}
    </>
  );
  return { submit, status, warming };
}
