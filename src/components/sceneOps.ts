import type { GraphicLayer, MotionScene, Project, RingKey } from "../types";

export type Geometry = "x" | "y" | "rx";
export type Scope = "one" | "smooth" | "all";
export type Operation = Record<string, unknown>;
export type GraphicEdits = Partial<Pick<GraphicLayer,
  "visible" | "text" | "color" | "color2" | "amplitude" | "glow" | "x" | "y" | "size" | "scale" |
  "opacity" | "start" | "end" | "fadeIn" | "fadeOut" | "toX" | "toY" | "toScale" | "typeFrames" | "growth" | "path" | "assetId" | "hash"
>> & { index?: number };

// Taper the edit itself. Interpolating the resulting keys at playback time belongs to Rust.
export function adjustKeys(
  layer: MotionScene["layers"][0], current: RingKey, field: Geometry,
  value: number, scope: Scope, spread: number
): Operation[] {
  if (!Number.isFinite(value) || value === current[field]) return [];
  const ops: Operation[] = [];
  for (const key of [current, ...layer.keys.filter(k => k !== current)]) {
    if (key !== current && scope === "one") break;
    const distance = Math.abs(current.frame - key.frame);
    if (scope === "smooth" && distance >= spread) continue;
    const weight = scope === "smooth" ? (1 + Math.cos(Math.PI * distance / spread)) / 2 : 1;
    const op = { op: "set_key_value", layer_id: layer.id, key_id: key.id };
    if (field === "rx") {
      const scale = 1 + (value / current.rx - 1) * weight;
      ops.push(
        { ...op, field, value: key === current ? value : key.rx * scale },
        { ...op, field: "ry", value: key.ry * scale }
      );
    } else {
      ops.push({ ...op, field, value: key === current ? value : key[field] + (value - current[field]) * weight });
    }
  }
  return ops;
}

// Reuse only PNGs with an existing motion-layer fingerprint. Rust verifies the
// actual bytes on preview and commit. Growth coordinates use source pixels.
export function motionImages(project: Project, layer: GraphicLayer) {
  const current = project.assets.find(a => a.id === layer.assetId);
  const hashes = new Map<string, string>();
  for (const scene of project.motionScenes?.scenes ?? []) {
    for (const l of scene.overlays ?? []) {
      if (l.type === "image" && l.assetId && l.hash && /^[0-9a-f]{64}$/.test(l.hash)) {
        hashes.set(l.assetId, l.hash);
      }
    }
  }
  const choices = project.assets.flatMap(a => {
    const hash = hashes.get(a.id);
    if (!hash || a.kind !== "image" || a.id === layer.assetId ||
        !/\.png$/i.test(a.path) || a.width <= 0 || a.height <= 0) return [];
    const exact = a.width === current?.width && a.height === current?.height;
    if (layer.growth && !exact) return [];
    const sameAspect = !!current && a.width * current.height === a.height * current.width;
    return [{ asset: a, hash, exact, sameAspect }];
  });
  choices.sort((a, b) => Number(b.exact) - Number(a.exact) ||
    Number(b.sameAspect) - Number(a.sameAspect) || a.asset.name.localeCompare(b.asset.name));
  return { current, choices };
}

export function editGraphic(layer: GraphicLayer, index: number, edits: GraphicEdits): Operation[] {
  const ops: Operation[] = [];
  for (const [field, value] of Object.entries(edits)) {
    if (field === "index") continue;
    const original = field === "visible" ? layer.visible !== false : layer[field as keyof GraphicLayer];
    if (value !== original) ops.push({ op: "set_layer", layer_id: layer.id, field, value });
  }
  if (edits.index !== undefined && edits.index !== index) {
    ops.push({ op: "move_layer", layer_id: layer.id, index: edits.index });
  }
  return ops;
}

export function freeFrame(keys: RingKey[], frame: number, duration: number) {
  if (keys.length >= duration || keys.length >= 4096) return null;
  const taken = new Set(keys.map(key => key.frame));
  for (let delta = 1; delta < duration; delta++) {
    if (frame + delta < duration && !taken.has(frame + delta)) return frame + delta;
    if (frame - delta > 0 && !taken.has(frame - delta)) return frame - delta;
  }
  return null;
}
