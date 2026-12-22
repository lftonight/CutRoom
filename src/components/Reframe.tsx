import type { Clip, ClipTransform, MediaAsset, Project } from "../types";
import { DEFAULT_TRANSFORM } from "../types";
import { useI18n } from "../i18n";

/** CSS object-position is a fraction of the overflow, not a subject coordinate. */
function cropAxis(asset: MediaAsset, targetRatio: number) {
  const sourceRatio = asset.width / asset.height;
  const axis = sourceRatio >= targetRatio ? "x" : "y";
  const visible = axis === "x" ? targetRatio / sourceRatio : sourceRatio / targetRatio;
  return { axis, min: visible / 2, max: 1 - visible / 2 } as const;
}

export function mediaPosition(clip: Clip, asset: MediaAsset | undefined, targetRatio: number) {
  const frame = clip.transform?.reframe;
  if (!asset?.width || !asset.height || !frame || frame.protect) return "50% 50%";
  const { axis, min, max } = cropAxis(asset, targetRatio);
  if (max - min < 1e-6) return "50% 50%";
  const offset = 100 * Math.min(1, Math.max(0, (frame[axis] - min) / (max - min)));
  return axis === "x" ? `${offset}% 50%` : `50% ${offset}%`;
}

export function ReframeControls({ project, clip, apply }: {
  project: Project;
  clip: Clip;
  apply: (clipId: string, transform: ClipTransform) => void;
}) {
  const cn = useI18n().lang === "zh";
  const asset = project.assets.find(a => a.id === clip.assetId);
  if (!asset?.width || !asset.height || !project.width || !project.height) return null;
  const { axis, min, max } = cropAxis(asset, project.width / project.height);
  if (max - min < 0.001) return null;
  const tf = clip.transform ?? DEFAULT_TRANSFORM;
  const frame = tf.reframe ?? { x: 0.5, y: 0.5, protect: false };
  const locked = !!project.tracks.find(t => t.id === clip.trackId)?.locked;
  const update = (patch: Partial<typeof frame>) =>
    apply(clip.id, { ...tf, reframe: { ...frame, ...patch } });
  const focus = Math.max(min, Math.min(max, frame[axis]));
  const label = axis === "x" ? (cn ? "水平焦点" : "Horizontal focus") : (cn ? "垂直焦点" : "Vertical focus");

  return (
    <div role="group" aria-label={cn ? "镜头取景" : "Framing"} data-agent-target="inspector-reframe">
      <div className="section-title">{cn ? "镜头取景" : "Framing"}</div>
      <div className="field" style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6 }}>
        {[false, true].map(protect => (
          <button type="button" key={String(protect)} disabled={locked}
            className={`look-chip${tf.reframe?.protect === protect ? " active" : ""}`}
            aria-pressed={tf.reframe?.protect === protect}
            onClick={() => { if (tf.reframe?.protect !== protect) update({ protect }); }}>
            {protect ? (cn ? "保留全图" : "Fit with blur") : (cn ? "填满画面" : "Fill frame")}
          </button>
        ))}
      </div>
      {frame.protect ? (
        <div style={{ color: "var(--text-secondary)", fontSize: 11 }}>
          {cn ? "用模糊背景填满空白区域。" : "Blurred edges fill the canvas."}
        </div>
      ) : (
        <div className="field">
          <div className="field-row">
            <span>{label}</span>
            <span className="tabular">{Math.round(focus * 100)}%</span>
            <button className="pill" type="button" disabled={locked || Math.abs(focus - 0.5) < 0.001}
              onClick={() => update({ x: 0.5, y: 0.5 })}>
              {cn ? "居中" : "Center"}
            </button>
          </div>
          {/* The async snapshot may arrive after the browser's trailing change.
              Only input carries the user's position before React restores value. */}
          <input aria-label={label} aria-valuetext={`${Math.round(focus * 100)}%`} type="range" disabled={locked}
            min={min} max={max} step={(max - min) / 200} value={focus}
            onInput={event => update({ [axis]: event.currentTarget.valueAsNumber })} />
        </div>
      )}
    </div>
  );
}
