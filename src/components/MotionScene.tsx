import { useId, useMemo, useRef, useState, type ReactNode } from "react";
import { ArrowDown, ArrowUp, Link2, Plus } from "lucide-react";
import { useI18n } from "../i18n";
import type { Dict } from "../i18n";
import type { Clip, GraphicLayer, MotionScene, Project, Snapshot } from "../types";
import { inspect, motionError, run, useMotionWork, type Revision } from "./MotionWork";
import { adjustKeys, editGraphic, freeFrame, motionImages, type Operation, type Geometry, type Scope, type GraphicEdits } from "./sceneOps";

interface Preview extends Revision {
  beforePng: string;
  afterPng: string;
  localFrames: [number, number][];
  dirtyChunks?: number[];
  diff?: unknown[];
}

interface Commit {
  snapshot: Snapshot;
  clipId: string;
  projectRev: number;
  cache?: { hits: number; misses: number };
}

interface Props {
  project: Project;
  sessionId: string;
  onLocate: (time: number) => void;
  onCommit: (result: Commit, time: number, isNew: boolean) => void;
}

export function AddMotionScene({ project, sessionId, onCommit, playhead }: Props & { playhead: number }) {
  const { t } = useI18n();
  const work = useMotionWork(sessionId, project.id);
  const [busy, setBusy] = useState<"ring" | "vibe" | null>(null);
  const [error, setError] = useState("");
  const frame = Math.round(playhead * project.fps);
  const time = frame / project.fps;
  const track = project.tracks.find(tr =>
    tr.kind === "video" && !tr.locked && !tr.hidden &&
    !project.clips.some(c => c.trackId === tr.id && c.start < time + 4 - 1e-6 && c.start + c.duration > time + 1e-6)
  );
  const blocked = project.width !== 1920 || project.height !== 1080
    ? t.sceneResolution : project.fps !== 30 ? t.sceneFps : !track ? t.sceneNoTrack : "";

  async function insert(template: "ring" | "vibe") {
    if (!track || busy || blocked) return;
    setBusy(template);
    setError("");
    try {
      const state = await inspect(sessionId, project.id);
      const result = await work.submit<Commit>("scene_create", {
        project_id: state.projectId,
        expected_rev: state.projectRev,
        ...(template === "vibe" ? { template } : {}),
        track_id: track.id,
        start_frame: frame,
      });
      onCommit(result, time, true);
    } catch (e) {
      setError(motionError(e, t));
    } finally {
      setBusy(null);
    }
  }

  return (
    <div className="scene-add">
      {(["ring", "vibe"] as const).map(template => (
        <button
          key={template} className="btn"
          title={blocked || t.sceneAddHint(track?.name ?? "")}
          disabled={!!busy || !!blocked}
          onClick={() => insert(template)}
          data-agent-target={template === "ring" ? "scene-create" : "scene-create-vibe"}
        >
          <Plus size={13} aria-hidden />
          {busy === template ? t.sceneAdding : template === "ring" ? t.sceneAdd : t.sceneVibe}
          <span>{track ? track.name + " · " : ""}4s</span>
        </button>
      ))}
      {busy && work.status(true)}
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
  if (scene.overlays && (!Array.isArray(scene.overlays) || scene.overlays.some(l =>
    !l?.id || !Object.hasOwn(t.sceneKinds, l.type)))) return <p role="status">{t.sceneReadOnly}</p>;
  return <ScenePanel key={clip.id + scene.id} {...props} clip={clip} scene={scene} />;
}

type PanelProps = Props & { clip: Clip; scene: MotionScene };
function timelineTime({ scene, clip, project }: Pick<PanelProps, "scene" | "clip" | "project">, frame: number) {
  const local = frame * scene.fps.den / scene.fps.num - clip.sourceStart;
  return Math.max(clip.start, Math.min(clip.start + clip.duration - 1 / project.fps,
    clip.start + local / (clip.speed || 1)));
}
function focusFrame(scene: MotionScene, layer?: GraphicLayer) {
  if (!layer) {
    const keys = scene.layers[0].keys;
    return (keys.find(k => k.frame === 90) ?? keys[keys.length - 1]).frame;
  }
  const start = layer.start ?? 0;
  const end = layer.end ?? scene.durationFrames;
  return start <= 90 && end > 90 ? 90 : Math.floor((start + end - 1) / 2);
}
type FormProps = PanelProps & {
  busy: "preview" | "render" | null;
  setBusy: (state: "preview" | "render" | null) => void;
  work: ReturnType<typeof useMotionWork>;
};

function layerName(layer: GraphicLayer, t: Dict) {
  const named = Object.hasOwn(t.sceneNames, layer.id) ? t.sceneNames[layer.id as keyof typeof t.sceneNames] : "";
  const name = named || t.sceneKinds[layer.type];
  const detail = layer.type === "text" ? layer.text : layer.id;
  return name + (detail ? " · " + detail : "") + (layer.visible === false ? " (" + t.sceneHidden + ")" : "");
}

function ScenePanel(props: PanelProps) {
  const { scene, sessionId, project, clip } = props;
  const { t } = useI18n();
  const overlays = scene.overlays ?? [];
  const keys = scene.layers[0].keys;
  const offscreen = keys.every(k => k.x + k.rx < 0 || k.y + k.ry < 0 || k.x - k.rx > scene.width || k.y - k.ry > scene.height);
  const [selected, setSelected] = useState(offscreen ? overlays.find(l => l.type === "text")?.id ?? "" : "");
  const active = overlays.find(l => l.id === selected);
  const [busy, setBusy] = useState<FormProps["busy"]>(null);
  const work = useMotionWork(sessionId, project.id, clip.id);
  const shared = { ...props, busy, setBusy, work };
  return (
    <section className="scene-editor" data-agent-target="scene-inspector">
      <div className="section-title">{overlays.length ? t.sceneLayer : t.sceneTitle}</div>
      {!!overlays.length && (
        <select data-scene="layer" aria-label={t.sceneLayer} value={active?.id ?? ""}
          disabled={!!busy} onChange={event => {
            const id = event.target.value;
            setSelected(id);
            props.onLocate(timelineTime(props, focusFrame(scene, overlays.find(l => l.id === id))));
          }}>
          <option value="">{t.scenePath}</option>
          {overlays.slice().reverse().map(l => <option value={l.id} key={l.id}>{layerName(l, t)}</option>)}
        </select>
      )}
      {active
        ? <GraphicFields key={active.id} {...shared} layer={active} />
        : <KeyFields {...shared} />}
      {work.status(!!busy)}
    </section>
  );
}

interface Plan {
  ops: Operation[];
  frame: number;
  dirty: boolean;
  warning?: string;
  captions?: [string, string];
  reset: () => void;
  applied?: () => void;
  children: ReactNode;
}

function EditForm({ project, sessionId, clip, onCommit, scene, busy, setBusy, work,
  ops, frame, dirty, warning, captions, reset, applied, children }: FormProps & Plan) {
  const { t } = useI18n();
  const locked = project.tracks.find(tr => tr.id === clip.trackId)?.locked;
  const composing = useRef(false);
  const [error, setError] = useState("");
  const [last, setLast] = useState<{ preview: Preview; plan: string }>();
  const plan = JSON.stringify({ ops, frame });
  const preview = last?.plan === plan ? last.preview : undefined;
  const blocked = !!busy || locked || !!warning || !ops.length || (!!preview && work.warming);

  function clear() {
    setLast(undefined);
    setError("");
  }

  async function change() {
    if (blocked) return;
    setBusy(preview ? "render" : "preview");
    setError("");
    try {
      const state = preview ?? await inspect(sessionId, project.id);
      const args = {
        project_id: state.projectId, expected_rev: state.projectRev, clip_id: clip.id,
        scene_id: scene.id, scope: "instance", preview_frame: frame, dry_run: !preview, ops,
      };
      if (!preview) {
        const result = await run<Preview>(sessionId, "scene_patch", { ...args, request_id: crypto.randomUUID() });
        if (!result.localFrames?.length && !result.diff?.length) setError(t.sceneEmpty);
        else setLast({ preview: { ...result, projectId: state.projectId, projectRev: state.projectRev }, plan });
      } else {
        // Commit the exact revision and operations used to generate both comparison frames.
        const result = await work.submit<Commit>("scene_patch", args);
        clear();
        reset();
        applied?.();
        onCommit(result, timelineTime({ project, clip, scene }, frame), false);
      }
    } catch (e) {
      setLast(undefined);
      setError(motionError(e, t));
    } finally {
      setBusy(null);
    }
  }

  return (
    <form className="scene-fields" aria-busy={!!busy}
      onCompositionStart={() => { composing.current = true; }}
      onCompositionEnd={() => { composing.current = false; }}
      onSubmit={ev => { ev.preventDefault(); if (!composing.current) void change(); }}
      onChange={clear}
      onKeyDown={ev => {
        if (ev.nativeEvent.isComposing || ev.keyCode === 229) {
          ev.stopPropagation();
          return;
        }
        if (ev.key === "Escape" && !busy) { ev.stopPropagation(); clear(); reset(); }
        // Let native controls handle Space and arrows without triggering timeline shortcuts.
        if ((ev.target as HTMLElement).tagName === "BUTTON") ev.stopPropagation();
      }}>
      <fieldset disabled={!!busy || locked}>{children}</fieldset>
      {preview && (
        <div aria-live="polite">
          <div className="scene-comparison">
            {[preview.beforePng, preview.afterPng].map((png, i) => (
              <figure key={i}>
                <img src={`data:image/png;base64,${png}`} alt="" />
                <figcaption>{i ? t.sceneAfter : t.sceneBefore}{captions && " · " + captions[i]}</figcaption>
              </figure>
            ))}
          </div>
          {preview.localFrames.length
            ? t.sceneChanged(preview.localFrames.map(([a, b]) => b === a + 1 ? String(a) : a + "–" + (b - 1)).join(", "))
            : t.sceneDataOnly}
          {preview.dirtyChunks && " · " + t.sceneChunks(preview.dirtyChunks.length)}
        </div>
      )}
      <div className="scene-actions">
        <button type="button" className="btn-ghost" disabled={!dirty || !!busy} onClick={() => { clear(); reset(); }}>{t.reset}</button>
        <button className="btn btn-primary" type="submit" disabled={blocked}>
          {busy === "render" ? t.sceneApplying : busy === "preview" ? t.scenePreviewing : preview ? t.sceneApply : t.scenePreview}
        </button>
      </div>
      {locked && <p role="status">{t.sceneLocked}</p>}
      {(warning || error) && <p role="alert">{warning || error}</p>}
    </form>
  );
}

type Field = Geometry | "frame" | "add" | "delete";

function KeyFields(props: FormProps) {
  const { t } = useI18n();
  const { scene } = props;
  const layer = scene.layers[0];
  const { keys } = layer;
  const [keyId, setKeyId] = useState(() => (keys.find(k => k.frame === 90) ?? keys[keys.length - 1]).id);
  const current = keys.find(k => k.id === keyId) ?? keys[keys.length - 1];
  const [field, setField] = useState<Field>("x");
  const [scope, setScope] = useState<Scope>(keys.length > 40 ? "smooth" : "one");
  const [spread, setSpread] = useState(() => String(Math.min(16, scene.durationFrames)));
  const [input, setInput] = useState<string | null>(null);
  const [pendingId, setPendingId] = useState(() => crypto.randomUUID());
  const nextFree = freeFrame(keys, current.frame, scene.durationFrames);
  const frameEvent = field === "frame" || field === "add" || field === "delete";
  const initial = field === "add" ? nextFree : field === "delete" ? current.frame : current[field];
  const value = input ?? (initial === null ? "" : String(Number(initial.toFixed(3))));
  const n = input === null && initial !== null ? initial : Number(value);
  const valid = value !== "" && Number.isFinite(n);
  const frame = valid && frameEvent ? n : current.frame;
  let ops: Operation[] = [];
  let warning = "";
  let captions: [string, string] | undefined;
  const keyRef = { layer_id: layer.id, key_id: current.id };
  if (field === "delete") {
    if (current.frame !== 0) ops = [{ op: "delete_key", ...keyRef }];
  } else if (field === "add" || field === "frame") {
    if (valid && (field === "add" || (current.frame !== 0 && n !== current.frame))) {
      if (keys.some(k => k.frame === n)) warning = t.sceneTaken;
      else if (Number.isInteger(n) && n > 0 && n < scene.durationFrames) {
        ops = field === "add"
          ? [{ op: "add_key", layer_id: layer.id, key: { id: pendingId, frame: n } }]
          : [{ op: "set_key_value", ...keyRef, field: "frame", value: n }];
      }
    }
  } else if (valid && (scope !== "smooth" || Number(spread) >= 1)) {
    ops = adjustKeys(layer, current, field, n, scope, Number(spread));
    if (ops.length > 256) warning = t.sceneDryLimit;
    captions = [Number(current[field].toFixed(2)) + " px", Number(n.toFixed(2)) + " px"];
  }

  function reset() {
    setInput(null);
    if (frameEvent) setField("x");
  }

  return (
    <EditForm {...props} frame={frame} ops={ops} warning={warning} dirty={input !== null || frameEvent}
      captions={captions} reset={reset} applied={() => {
        if (field === "add") { setKeyId(pendingId); setPendingId(crypto.randomUUID()); }
        if (field === "delete") setKeyId(keys[Math.max(0, keys.indexOf(current) - 1)].id);
      }}>
      <div className="scene-values">
        <label>
          {t.sceneKey}
          <select data-scene="key" value={current.id} onChange={ev => {
            reset();
            const key = keys.find(k => k.id === ev.target.value);
            if (key) { setKeyId(key.id); props.onLocate(timelineTime(props, key.frame)); }
          }}>
            {keys.map(k => <option key={k.id} value={k.id}>{k.frame}</option>)}
          </select>
        </label>
        <label>
          {t.sceneField}
          <select data-scene="field" value={field} onChange={ev => { setInput(null); setField(ev.target.value as Field); }}>
            <option value="x">{t.scenePositionX}</option>
            <option value="y">{t.scenePositionY}</option>
            <option value="rx">{t.sceneRadius}</option>
            <option value="add" disabled={nextFree === null}>{t.sceneAddKey}</option>
            <option value="frame" disabled={!current.frame || nextFree === null}>{t.sceneRetime}</option>
            <option value="delete" disabled={!current.frame}>{t.sceneDelete}</option>
          </select>
        </label>
        {field !== "delete" && (
          <label className={frameEvent ? "scene-wide" : ""}>
            {field === "x" ? t.scenePosition : field === "y" ? t.sceneYValue : field === "rx" ? t.sceneRadiusValue : t.sceneTargetFrame}
            <input className="tabular" data-scene="value" type="number" required
              min={frameEvent ? 1 : field === "rx" ? 0.001 : -65536}
              max={frameEvent ? scene.durationFrames - 1 : 65536}
              step={frameEvent ? 1 : "any"}
              value={value} onChange={ev => setInput(ev.target.value)} />
          </label>
        )}
        {!frameEvent && (
          <label>
            {t.sceneRange}
            <select data-scene="scope" value={scope} onChange={ev => setScope(ev.target.value as Scope)}>
              <option value="one">{t.sceneOne}</option>
              <option value="smooth">{t.sceneSmooth}</option>
              <option value="all">{field === "rx" ? t.sceneScaleAll : t.sceneMoveAll}</option>
            </select>
          </label>
        )}
        {!frameEvent && scope === "smooth" && (
          <label className="scene-wide scene-spread">
            {t.sceneSpread}
            <input type="number" min={1} max={scene.durationFrames} step={1} required data-scene="spread"
              value={spread} onChange={ev => setSpread(ev.target.value)} />
          </label>
        )}
      </div>
      {!warning && !frameEvent && ops.length > 0 && scope !== "one" &&
        <span role="status">{t.sceneCount(ops.length / (field === "rx" ? 2 : 1))}</span>}
    </EditForm>
  );
}

function ImageSource({ project, layer, pending, choose }: {
  project: Project;
  layer: GraphicLayer;
  pending: GraphicLayer;
  choose: (source?: { assetId: string; hash: string }) => void;
}) {
  const cn = useI18n().lang === "zh";
  const hintId = useId();
  const { current, choices } = useMemo(() => motionImages(project, layer), [project, layer]);
  const picked = choices.find(c => c.asset.id === pending.assetId);
  const describe = (a: Project["assets"][number]) => a.name + " · " + a.width + " × " + a.height;
  const hint = !choices.length
    ? layer.growth
      ? (cn ? "没有其他同尺寸的动效 PNG。生长起点使用原图坐标。" : "No other PNG of this size. Growth uses source pixel coordinates.")
      : (cn ? "项目动效中没有其他可选 PNG。" : "No other PNG in this project's motion scenes.")
    : pending.visible === false
      ? (cn ? "先显示本层，才能看到替换效果。" : "Show this layer to preview the replacement.")
    : layer.growth
      ? (cn ? "仅列出同尺寸 PNG。请预览并核对生长起点。" : "Same-size PNGs only. Check the growth origin in preview.")
    : picked && !picked.sameAspect
      ? (cn ? "宽高比不同，图片高度会改变。请核对裁切和标注。" : "Aspect ratio differs. Check the new height, crop and labels.")
    : "";
  return (
    <div className="scene-wide">
      <label>
        {cn ? "替换图片" : "Replace image"}
        <select data-scene="assetId" value={picked?.asset.id ?? ""} disabled={!choices.length}
          aria-describedby={hint ? hintId : undefined} style={{ textOverflow: "ellipsis", width: "100%" }}
          onChange={e => {
            const next = choices.find(c => c.asset.id === e.currentTarget.value);
            choose(next && { assetId: next.asset.id, hash: next.hash });
          }}>
          <option value="">{cn ? "当前 · " : "Current · "}{current ? describe(current) : layer.id}</option>
          {choices.map(({ asset }) => <option key={asset.id} value={asset.id}>{describe(asset)}</option>)}
        </select>
      </label>
      <div id={hintId} role="status">{hint}</div>
    </div>
  );
}

function GraphicFields(props: FormProps & { layer: GraphicLayer }) {
  const { t, lang } = useI18n();
  const cn = lang === "zh";
  const { scene, layer } = props;
  const overlays = scene.overlays ?? [];
  const index = overlays.indexOf(layer);
  const [edits, setEdits] = useState<GraphicEdits>({});
  const pending = { ...layer, ...edits };
  const order = edits.index ?? index;
  const ops = editGraphic(layer, index, edits);
  // For timing edits compare inside the interval whose visibility changes.
  const firstChange = pending.start !== layer.start ? Math.max(pending.start, layer.start) - 1
    : pending.end !== layer.end ? Math.min(pending.end, layer.end)
    : pending.assetId !== layer.assetId ? Math.floor((pending.start + pending.end - 1) / 2)
    : pending.growth?.frames !== layer.growth?.frames ? pending.start + Math.floor((pending.growth?.frames ?? 2) / 2)
    : focusFrame(scene, pending);
  const frame = Math.min(scene.durationFrames - 1, Math.max(0, Number.isFinite(firstChange) ? firstChange : layer.start));
  const marks = (props.project.beats ?? []).map(b => ({
    beat: b,
    frame: Math.round(((b.sample / 48000 - props.clip.start) * props.clip.speed + props.clip.sourceStart) * scene.fps.num / scene.fps.den)
  })).filter(m => m.frame >= 0 && m.frame < scene.durationFrames);
  const [vertex, setVertex] = useState(0);
  const point = pending.path?.[vertex];
  const dirty = Object.keys(edits).length > 0;

  function number(field: "x" | "y" | "amplitude" | "glow" | "size" | "scale" | "toX" | "toY" | "toScale" | "opacity" | "start" | "end" | "fadeIn" | "fadeOut" | "typeFrames", label: string,
    fallback: number, min: number, max: number) {
    return (
      <label>
        {label}
        <input data-scene={field} className="tabular" type="number" min={min} max={max} step={["start","end","fadeIn","fadeOut","typeFrames"].includes(field) ? 1 : "any"} required
          value={Number.isNaN(pending[field]) ? "" : pending[field] ?? fallback}
          onChange={ev => setEdits({ ...edits, [field]: ev.currentTarget.valueAsNumber })} />
      </label>
    );
  }

  function color(field: "color" | "color2", label: string, fallback: string) {
    const value = pending[field] ?? fallback;
    return (
      <label>
        {label}
        <span className="scene-swatch">
          <input data-scene={field} type="color" value={value} onChange={ev => setEdits({ ...edits, [field]: ev.target.value })} />
          <span aria-hidden>{value}</span>
        </span>
      </label>
    );
  }

  return (
    <EditForm {...props} ops={ops} dirty={dirty} frame={frame} reset={() => setEdits({})}>
      <div className="scene-values">
        {layer.type === "image" && (
          <ImageSource project={props.project} layer={layer} pending={pending}
            choose={source => setEdits(previous => {
              const { assetId, hash, ...rest } = previous;
              return { ...rest, ...source };
            })} />
        )}
        {layer.type === "text" && (
          <>
            <label className="scene-wide">
              {t.sceneText}
              <input type="text" data-scene="text" required maxLength={120} value={pending.text ?? ""}
                onChange={ev => setEdits({ ...edits, text: ev.target.value })} />
            </label>
            {number("size", t.sceneSize, 64, 8, 400)}
            {color("color", t.sceneColor, "#ffffff")}
          </>
        )}
        {layer.type === "waves" && (
          <>
            {layer.follow && <span className="scene-wide scene-linked"><Link2 aria-hidden size={13} />{t.sceneLinked}</span>}
            {number("amplitude", t.sceneAmplitude, 68, 0, 240)}
            {number("glow", t.sceneGlow, 1, 0, 3)}
            {color("color", t.sceneFirst, "#1068ff")}
            {color("color2", t.sceneSecond, "#ff2f1c")}
          </>
        )}
        {layer.type !== "waves" && (
          <>
            {number("x", "X (px)", scene.width / 2, -65536, 65536)}
            {number("y", "Y (px)", scene.height / 2, -65536, 65536)}
          </>
        )}
        {layer.type === "image" && number("scale", t.sceneImageScale, 1, 0.001, 128)}
        {layer.type !== "text" && layer.type !== "waves" && layer.type !== "image" && color("color",t.sceneColor,"#ffffff")}
        <details className="scene-wide motion-time">
          <summary>{cn ? "时间与动效" : "Timing & animation"}　{pending.start}–{pending.end} f</summary>
          <div className="scene-values">
            {number("start",cn?"入点（帧）":"In (frames)",0,0,pending.end-1)}
            {number("end",cn?"出点（不含）":"End (exclusive)",scene.durationFrames,pending.start+1,scene.durationFrames)}
            {marks.length > 0 && <label className="scene-wide">{cn?"将入点对齐到音乐拍点":"Align in point to music"}
              <select data-scene="snap-in" value="" onChange={e=>{if(e.target.value!=="") setEdits({...edits,start:Number(e.target.value)})}}>
                <option value="">{cn?"选择镜头内的拍点":"Choose a beat in this shot"}</option>
                {marks.map(({beat,frame:f})=><option key={beat.id} disabled={f >= pending.end} value={f}>{(beat.sample/48000).toFixed(3)} s · {beat.label} · {f} f</option>)}
              </select>
            </label>}
            {number("fadeIn",cn?"淡入帧数":"Fade in (f)",0,0,18000)}
            {number("fadeOut",cn?"淡出帧数":"Fade out (f)",0,0,18000)}
            {number("opacity",cn?"不透明度":"Opacity",1,0,1)}
            {["text","meter"].includes(layer.type) && number("typeFrames",cn?"显现帧数":"Reveal (f)",0,0,18000)}
            {layer.type!=="waves" && <>
              {number("toX",cn?"终点 X":"End X",pending.x??0,-65536,65536)}
              {number("toY",cn?"终点 Y":"End Y",pending.y??0,-65536,65536)}
              {number("toScale",cn?"终点缩放":"End scale",pending.scale??1,.001,128)}
            </>}
            {pending.growth && <label>{cn?"生长帧数":"Growth (f)"}
              <input data-scene="growth" type="number" step={1} min={2} max={18000} required value={pending.growth.frames}
                onChange={e=>setEdits({...edits,growth:{...pending.growth!,frames:e.target.valueAsNumber}})} />
            </label>}
            {point && <>
              <label className="scene-wide">{cn?"路径节点":"Path point"}
                <select data-scene="vertex" value={vertex} onChange={e=>setVertex(Number(e.target.value))}>
                  {pending.path!.map((p,i)=><option key={i} value={i}>{i+1} · {p.frame} f</option>)}
                </select>
              </label>
              {(["x","y"] as const).map(axis=><label key={axis}>{axis.toUpperCase()} (px)
                <input data-scene={"vertex-"+axis} type="number" required step="any" min={-65536} max={65536} value={point[axis]}
                  onChange={e=>setEdits({...edits,path:pending.path!.map((p,i)=>i===vertex?{...p,[axis]:e.target.valueAsNumber}:p)})}/>
              </label>)}
            </>}
          </div>
        </details>
        <div className="scene-wide scene-layer-options">
          <label className="scene-all">
            <input type="checkbox" data-scene="visible" checked={pending.visible !== false}
              onChange={ev => setEdits({ ...edits, visible: ev.target.checked })} />
            {t.sceneVisible}
          </label>
          <div role="group" aria-label={t.sceneOrder}>
            <button type="button" className="btn-icon" data-scene="forward" aria-label={t.sceneUp} title={t.sceneUp}
              disabled={order >= overlays.length - 1} onClick={() => setEdits({ ...edits, index: order + 1 })}>
              <ArrowUp size={14} aria-hidden />
            </button>
            <span>{order + 1} / {overlays.length}</span>
            <button type="button" className="btn-icon" data-scene="backward" aria-label={t.sceneDown} title={t.sceneDown}
              disabled={order <= 0} onClick={() => setEdits({ ...edits, index: order - 1 })}>
              <ArrowDown size={14} aria-hidden />
            </button>
          </div>
        </div>
      </div>
    </EditForm>
  );
}
