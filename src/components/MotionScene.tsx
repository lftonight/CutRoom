import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Plus } from "lucide-react";
import { useI18n } from "../i18n";
import type { Clip, MotionScene, Project, RingKey, Snapshot } from "../types";

interface Revision {
  projectId: string;
  projectRev: number;
}

interface Preview extends Revision {
  beforePng: string;
  afterPng: string;
  localFrames: [number, number][];
}

interface Commit {
  snapshot: Snapshot;
  clipId: string;
  projectRev: number;
}

interface Props {
  project: Project;
  sessionId: string;
  onCommit: (result: Commit, time: number, isNew: boolean) => void;
}

function run<T>(sessionId: string, action: string, args: Record<string, unknown>) {
  return invoke<T>("motion_action", { sessionId, action, args });
}

async function inspect(sessionId: string, project: Project) {
  const state = await run<Revision>(sessionId, "scene_inspect", {});
  if (state.projectId !== project.id) throw new Error("REV_CONFLICT");
  return state;
}

export function AddMotionScene({ project, sessionId, onCommit, playhead }: Props & { playhead: number }) {
  const { t } = useI18n();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const frame = Math.round(playhead * project.fps);
  const time = frame / project.fps;
  const track = project.tracks.find(tr =>
    tr.kind === "video" && !tr.locked && !tr.hidden &&
    !project.clips.some(c => c.trackId === tr.id && c.start < time + 4 - 1e-6 && c.start + c.duration > time + 1e-6)
  );
  const blocked = project.fps !== 30 ? t.sceneFps : !track ? t.sceneNoTrack : "";

  async function insert() {
    if (!track || busy || blocked) return;
    setBusy(true);
    setError("");
    try {
      const state = await inspect(sessionId, project);
      const result = await run<Commit>(sessionId, "scene_create", {
        project_id: state.projectId,
        expected_rev: state.projectRev,
        request_id: crypto.randomUUID(),
        track_id: track.id,
        start_frame: frame,
      });
      onCommit(result, time, true);
    } catch (e) {
      setError(String(e).includes("REV_CONFLICT") ? t.sceneConflict : String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="scene-add">
      <button
        className="btn"
        title={blocked || t.sceneAddHint(track?.name ?? "")}
        disabled={busy || !!blocked}
        onClick={insert}
        data-agent-target="scene-create"
      >
        <Plus size={13} aria-hidden />
        {busy ? t.sceneAdding : t.sceneAdd}
        <span>{track ? track.name + " · " : ""}4s</span>
      </button>
      {error && <p role="alert">{error}</p>}
    </div>
  );
}

export function SceneInspector({ clip, ...props }: Props & { clip: Clip }) {
  const { t } = useI18n();
  const registry = props.project.motionScenes;
  const scene = registry?.schemaVersion === 1 && Array.isArray(registry.scenes)
    ? registry.scenes.find(s => s?.id === clip.sceneId)
    : undefined;
  const layer = scene?.layers?.[0];
  if (scene?.schemaVersion !== 1 || !scene.fps?.num || !scene.fps?.den || scene.layers?.length !== 1 ||
      layer?.type !== "ring" || !Array.isArray(layer.keys) || !layer.keys.length ||
      layer.keys.some(k => !k?.id || !Number.isFinite(k.x) || !Number.isFinite(k.y) ||
        !(k.rx > 0 && k.ry > 0) || !Number.isInteger(k.frame))) {
    return <p role="status">{t.sceneReadOnly}</p>;
  }
  return <SceneFields key={clip.id + scene.id} {...props} clip={clip} scene={scene} />;
}

type Field = "x" | "y" | "rx";

// The chosen key comes first so the before/after thumbnails always use its frame.
function makeOps(layer: MotionScene["layers"][number], current: RingKey, field: Field, value: number, all: boolean) {
  const keys = all ? [current, ...layer.keys.filter(k => k.id !== current.id)] : [current];
  return keys.flatMap(k => {
    const op = { op: "set_key_value", layer_id: layer.id, key_id: k.id };
    if (field !== "rx") {
      return [{ ...op, field, value: k === current ? value : k[field] + (value - current[field]) }];
    }
    const scale = value / current.rx;
    return [
      { ...op, field: "rx", value: k === current ? value : k.rx * scale },
      { ...op, field: "ry", value: k.ry * scale },
    ];
  });
}

function SceneFields({ project, sessionId, clip, onCommit, scene }: Props & { clip: Clip; scene: MotionScene }) {
  const { t } = useI18n();
  const layer = scene.layers[0];
  const [keyId, setKeyId] = useState(() =>
    (layer.keys.find(k => k.frame === 90) ?? layer.keys[layer.keys.length - 1]).id
  );
  const current = layer.keys.find(k => k.id === keyId) ?? layer.keys[layer.keys.length - 1];
  const [field, setField] = useState<Field>("x");
  const [all, setAll] = useState(false);
  const limit = field === "rx" ? 128 : 256;
  const batchAllowed = layer.keys.length <= limit;
  const [edit, setEdit] = useState<{ base: number; value: string; preview?: Preview } | null>(null);
  const [busy, setBusy] = useState<"preview" | "render" | null>(null);
  const [error, setError] = useState("");
  const locked = project.tracks.find(tr => tr.id === clip.trackId)?.locked;
  const original = current[field];
  const draft = edit?.base === original ? edit : null;
  const value = draft?.value ?? String(original);
  const preview = draft?.preview;
  const dirty = value !== "" && Number.isFinite(Number(value)) && Number(value) !== original;
  const keyTime = clip.start + current.frame * scene.fps.den / scene.fps.num - clip.sourceStart;

  function reset() {
    setEdit(null);
    setError("");
  }

  async function change(dryRun: boolean) {
    if (busy || locked || !dirty || (!dryRun && !preview)) return;
    setBusy(dryRun ? "preview" : "render");
    setError("");
    try {
      // Apply exactly the revision that was previewed. A stale write must fail, never auto-rebase.
      const state = preview ?? await inspect(sessionId, project);
      const args = {
        project_id: state.projectId,
        expected_rev: state.projectRev,
        request_id: crypto.randomUUID(),
        clip_id: clip.id,
        scene_id: scene.id,
        scope: "instance",
        dry_run: dryRun,
        ops: makeOps(layer, current, field, Number(value), all && batchAllowed),
      };
      if (dryRun) {
        const result = await run<Preview>(sessionId, "scene_patch", args);
        setEdit({ base: original, value, preview: { ...result, ...state } });
      } else {
        const result = await run<Commit>(sessionId, "scene_patch", args);
        reset();
        onCommit(result, Math.max(clip.start, Math.min(clip.start + clip.duration - 1 / project.fps, keyTime)), false);
      }
    } catch (e) {
      setEdit({ base: original, value });
      setError(String(e).includes("REV_CONFLICT") ? t.sceneConflict : String(e));
    } finally {
      setBusy(null);
    }
  }

  return (
    <form
      className="scene-fields"
      data-agent-target="scene-inspector"
      onSubmit={ev => { ev.preventDefault(); void change(!preview); }}
      onKeyDown={ev => { if (!busy && ev.key === "Escape") reset(); }}
      aria-busy={!!busy}
    >
      <div className="section-title">{t.sceneTitle}</div>
      <div className="scene-values">
        <label>
          {t.sceneKey}
          <select disabled={!!busy} value={current.id} onChange={ev => { reset(); setKeyId(ev.target.value); }}>
            {layer.keys.map(k => <option key={k.id} value={k.id}>{k.frame}</option>)}
          </select>
        </label>
        <label>
          {t.sceneField}
          <select
            disabled={!!busy}
            value={field}
            onChange={ev => { reset(); setAll(false); setField(ev.target.value as Field); }}
          >
            <option value="x">{t.scenePositionX}</option>
            <option value="y">{t.scenePositionY}</option>
            <option value="rx">{t.sceneRadius}</option>
          </select>
        </label>
        <label>
          {field === "x" ? t.scenePosition : field === "y" ? t.sceneYValue : t.sceneRadiusValue}
          <input
            className="tabular"
            type="number"
            min={field === "rx" ? Number.MIN_VALUE : -65536}
            max={65536}
            step="any"
            disabled={!!busy || locked}
            value={value}
            onChange={ev => { setError(""); setEdit({ base: original, value: ev.target.value }); }}
          />
        </label>
        <label className="scene-all" title={batchAllowed ? "" : t.sceneLimit(limit)}>
          <input
            type="checkbox"
            disabled={!batchAllowed || !!busy || locked}
            checked={all && batchAllowed}
            onChange={ev => {
              setAll(ev.target.checked);
              setError("");
              setEdit(draft ? { base: original, value } : null);
            }}
          />
          {field === "rx" ? t.sceneScaleAll : t.sceneMoveAll}
        </label>
      </div>
      {preview && (
        <div aria-live="polite">
          <div className="scene-comparison">
            {[preview.beforePng, preview.afterPng].map((png, i) => (
              <figure key={i}>
                <img src={`data:image/png;base64,${png}`} alt="" />
                <figcaption>{i ? t.sceneAfter : t.sceneBefore} · {Number(Number(i ? value : original).toFixed(2))} px</figcaption>
              </figure>
            ))}
          </div>
          {t.sceneChanged(preview.localFrames.map(([a, b]) => a + "–" + (b - 1)).join(", "))}
        </div>
      )}
      <div className="scene-actions">
        <button type="button" className="btn-ghost" disabled={!edit || !!busy} onClick={reset}>{t.reset}</button>
        <button className="btn btn-primary" type="submit" disabled={!!busy || !dirty || locked}>
          {busy === "render" ? t.sceneApplying : busy === "preview" ? t.scenePreviewing : preview ? t.sceneApply : t.scenePreview}
        </button>
      </div>
      {locked && <p role="status">{t.sceneLocked}</p>}
      {error && <p role="alert">{error}</p>}
    </form>
  );
}
