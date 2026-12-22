import type { GraphicLayer, MotionScene, RingKey } from "../types";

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
