export type TrackKind = "video" | "audio";
export type MediaKind = "video" | "audio" | "image";
export type ClipKind = "video" | "audio" | "image" | "text" | "solid";
export type TransitionKind =
  | "dissolve"
  | "fade"
  | "dipToBlack"
  | "fadeWhite"
  | "fadeGrays"
  | "wipe"
  | "wipeRight"
  | "wipeUp"
  | "wipeDown"
  | "diagTl"
  | "slideLeft"
  | "slideRight"
  | "slideUp"
  | "slideDown"
  | "smoothLeft"
  | "smoothRight"
  | "circleOpen"
  | "circleClose"
  | "radial"
  | "horzOpen"
  | "vertOpen"
  | "zoomIn"
  | "pixelize"
  | "hBlur"
  | "squeezeH"
  | "hlSlice";

export type MotionPreset =
  | "none"
  | "kenBurnsIn"
  | "kenBurnsOut"
  | "panLeft"
  | "panRight"
  | "panUp"
  | "panDown"
  | "handheld"
  | "shakeImpact"
  | "heartbeat"
  | "float"
  | "punchZoomIn"
  | "whipZoomOut"
  | "dutchTilt"
  | "dramaticPush"
  | "vigPulse";

export interface ClipMotion {
  preset: MotionPreset;
  intensity: number;
  speed: number;
}

export interface FontInfo {
  id: string;
  name: string;
  family: string;
  category: string;
  license: string;
  path: string;
  isCustom: boolean;
}

export interface SfxInfo {
  id: string;
  name: string;
  category: string;
  duration: number;
  description: string;
}

export interface TransitionPresetInfo {
  id: TransitionKind;
  name: string;
  category: string;
}

export interface MotionPresetInfo {
  id: MotionPreset;
  name: string;
  category: string;
  description: string;
}

export type MaskShape = "rect" | "rounded" | "circle";
export type TextAnimation =
  | "none"
  | "fade"
  | "pop"
  | "slideUp"
  | "slideLeft"
  | "typewriter";

export interface Track {
  id: string;
  kind: TrackKind;
  name: string;
  hidden: boolean;
  muted: boolean;
  solo: boolean;
  locked: boolean;
  gainDb: number;
  duckUnder?: string | null;
  duckDb: number;
}

export interface MediaAsset {
  id: string;
  name: string;
  path: string;
  kind: MediaKind;
  duration: number;
  width: number;
  height: number;
  fps: number;
  hasAudio: boolean;
  audioSampleRate: number;
  codec: string;
  notes?: string | null;
  thumbPath?: string | null;
  waveform: number[];
}

export interface ColorGrade {
  look?: string | null;
  lookIntensity: number;
  exposure: number;
  contrast: number;
  saturation: number;
  temperature: number;
  tint: number;
  enabled: boolean;
}

export interface ZoomMove {
  id: string;
  start: number;
  duration: number;
  ease: number;
  scale: number;
  focusX: number;
  focusY: number;
}

export interface ClipTransform {
  reframe?: { x: number; y: number; protect: boolean } | null;
  scale: number;
  x: number;
  y: number;
  rotation: number;
  zoomMoves: ZoomMove[];
}

export interface ClipMask {
  enabled: boolean;
  shape: MaskShape;
  cornerRadius: number;
  borderWidth: number;
  borderColor: string;
  shadow: boolean;
}

export interface Transition {
  kind: TransitionKind;
  duration: number;
}

export interface TextStyle {
  text: string;
  fontSize: number;
  color: string;
  x: number;
  y: number;
  bold: boolean;
  outline: boolean;
  shadow: boolean;
  animation: TextAnimation;
  bgBox: boolean;
  bgColor: string;
  fontId?: string | null;
}

export interface CaptionItem {
  id: string;
  start: number;
  end: number;
  text: string;
}

export interface CaptionStyle {
  fontSize: number;
  color: string;
  bgColor: string;
  bgOpacity: number;
  y: number;
  outline: boolean;
  animation: TextAnimation;
  fontId?: string | null;
}

export interface Clip {
  id: string;
  trackId: string;
  kind: ClipKind;
  assetId?: string | null;
  sceneId?: string;
  name: string;
  start: number;
  duration: number;
  sourceStart: number;
  speed: number;
  gainDb: number;
  fadeIn: number;
  fadeOut: number;
  linkId?: string | null;
  grade?: ColorGrade | null;
  transform?: ClipTransform | null;
  motion?: ClipMotion | null;
  mask?: ClipMask | null;
  transitionIn?: Transition | null;
  text?: TextStyle | null;
  color?: string | null;
}

export interface Marker {
  id: string;
  time: number;
  label: string;
  color: string;
}

export interface RingKey {
  id: string;
  frame: number;
  x: number;
  y: number;
  rx: number;
  ry: number;
  hole: number;
  holeY?: number;
  glow?: number;
  rgb: [number, number, number];
  ease: "hold" | "linear" | "smoothstep";
}

export interface GraphicLayer {
  id: string;
  type: "text" | "waves" | "cursor" | "pointer" | "panel" | "iris" | "gradient" | "image" | "stroke" | "meter";
  opacity?: number;
  fadeIn?: number;
  fadeOut?: number;
  typeFrames?: number;
  toScale?: number | null;
  toX?: number | null;
  toY?: number | null;
  growth?: {frames: number; feather?: number; seeds?: number[][]; origin?: number[]} | null;
  path?: {frame: number; x: number; y: number}[];
  assetId?: string;
  hash?: string;
  start: number;
  end: number;
  visible?: boolean;
  x?: number;
  y?: number;
  text?: string;
  size?: number;
  color?: string;
  color2?: string;
  amplitude?: number;
  glow?: number;
  follow?: string;
  scale?: number;
}

export interface MotionScene {
  schemaVersion: number;
  id: string;
  width: number;
  height: number;
  fps: { num: number; den: number };
  durationFrames: number;
  background: string;
  backgroundAssetId?: string;
  layers: { id: string; type: "ring"; keys: RingKey[] }[];
  overlays?: GraphicLayer[];
}

export interface Beat {
  id: string;
  sample: number;
  label: string;
  strong: boolean;
  locked: boolean;
}

export const BEAT_RATE = 48000;

export interface Project {
  id: string;
  name: string;
  width: number;
  height: number;
  fps: number;
  tracks: Track[];
  clips: Clip[];
  assets: MediaAsset[];
  motionScenes?: { schemaVersion: number; scenes: MotionScene[] };
  markers: Marker[];
  beats?: Beat[];
  captions: CaptionItem[];
  captionStyle: CaptionStyle;
  captionsHidden: boolean;
  inPoint?: number | null;
  outPoint?: number | null;
  filePath?: string | null;
}

export interface RuntimeInfo {
  mcpToolCount: number;
  ffmpegPath?: string | null;
  ffprobePath?: string | null;
  nvencH264: boolean;
  nvencHevc: boolean;
  qsvH264: boolean;
  serverPort: number;
  mcpEndpoint: string;
  mediaBaseUrl: string;
}

export interface VoiceInfo {
  id: string;
  name: string;
  language: string;
  gender: string;
  engine: string;
}

export interface TtsRequest {
  text: string;
  voice?: string | null;
  rate: number;
  start?: number | null;
  track?: string | null;
  addCaption: boolean;
  apiEndpoint?: string | null;
  apiKey?: string | null;
  apiModel?: string | null;
}

export interface ExportJobStatus {
  id: string;
  outputPath: string;
  state: "queued" | "running" | "done" | "failed" | "cancelled";
  progress: number;
  encoderUsed: string;
  message?: string | null;
  elapsedSecs: number;
}

export interface SessionSummary {
  id: string;
  title: string;
  agentName: string;
  color: string;
  mcpEndpoint: string;
  projectName: string;
  width: number;
  height: number;
  fps: number;
  assetCount: number;
  clipCount: number;
  captionCount: number;
  duration: number;
  status: "idle" | "editing" | "queued" | "exporting" | "done" | "error";
  controlMode?: "agent" | "human";
  lastAction: string;
  lastActiveMs: number;
  previewAssetId?: string | null;
  activeExport?: ExportJobStatus | null;
}

export interface StudioOverview {
  activeSessionId: string;
  headless: boolean;
  serverPort: number;
  maxNvenc: number;
  pid: number;
  sessions: SessionSummary[];
}

export interface McpLogEntry {
  id: string;
  timestamp: string;
  tool: string;
  summary: string;
  ok: boolean;
}

export interface LookPresetInfo {
  name: string;
  description: string;
  grade: ColorGrade;
}

export interface WhisperModelInfo {
  name: string;
  path: string;
  sizeMb: number;
}

export interface WhisperInfo {
  cliPath?: string | null;
  modelsDir: string;
  models: WhisperModelInfo[];
  ready: boolean;
}

export interface TranscribeRequest {
  clipId?: string | null;
  assetId?: string | null;
  language?: string | null;
  model?: string | null;
  replaceExisting?: boolean;
  maxLen?: number | null;
  prompt?: string | null;
}

export interface Snapshot {
  sessionId?: string;
  agentName?: string;
  controlMode?: "agent" | "human";
  project: Project;
  playhead: number;
  duration: number;
  canUndo: boolean;
  canRedo: boolean;
  runtime: RuntimeInfo;
  voices: VoiceInfo[];
  fonts: FontInfo[];
  sfxCatalog: SfxInfo[];
  transitions: TransitionPresetInfo[];
  motions: MotionPresetInfo[];
  exportJobs: ExportJobStatus[];
  mcpLogs: McpLogEntry[];
  looks: LookPresetInfo[];
  whisper?: WhisperInfo;
  hasAutosave?: boolean;
}

export interface ExportRequest {
  outputPath: string;
  shape:
    | "original"
    | "landscape"
    | "vertical"
    | "square"
    | "portrait"
    | "portrait34"
    | "classic43"
    | "cinema";
  width?: number | null;
  height?: number | null;
  fps?: number | null;
  format?: "auto" | "mp4" | "mov" | "mkv" | "webm" | "gif" | null;
  codec:
    | "h264_nvenc"
    | "hevc_nvenc"
    | "h264_qsv"
    | "libx264"
    | "libx265"
    | "prores"
    | "vp9"
    | "gif";
  quality: "high" | "web" | "draft";
  loudnessLufs?: number | null;
  rangeOnly: boolean;
  includeAudio: boolean;
  burnCaptions: boolean;
}

export const DEFAULT_GRADE: ColorGrade = {
  look: null,
  lookIntensity: 1,
  exposure: 0,
  contrast: 0,
  saturation: 0,
  temperature: 0,
  tint: 0,
  enabled: true,
};

export const DEFAULT_TRANSFORM: ClipTransform = {
  scale: 1,
  x: 0,
  y: 0,
  rotation: 0,
  zoomMoves: [],
};

export const DEFAULT_MASK: ClipMask = {
  enabled: false,
  shape: "rounded",
  cornerRadius: 28,
  borderWidth: 0,
  borderColor: "#f59e0b",
  shadow: true,
};

export function formatTimecode(seconds: number, fps = 30): string {
  const s = Math.max(0, Number.isFinite(seconds) ? seconds : 0);
  const hrs = Math.floor(s / 3600);
  const mins = Math.floor((s % 3600) / 60);
  const secs = Math.floor(s % 60);
  const frames = Math.floor((s - Math.floor(s)) * fps);
  return `${String(hrs).padStart(2, "0")}:${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}:${String(frames).padStart(2, "0")}`;
}

export function formatDurationShort(seconds: number): string {
  const s = Math.max(0, Number.isFinite(seconds) ? seconds : 0);
  const m = Math.floor(s / 60);
  const r = Math.floor(s % 60);
  return m > 0 ? `${m}:${String(r).padStart(2, "0")}` : `${s.toFixed(1)}s`;
}

function smoothstep(u: number): number {
  const x = Math.max(0, Math.min(1, u));
  return x * x * (3 - 2 * x);
}

/** Evaluates dynamic ZoomMove scale and pan shift at clip-relative time `relT` */
export function evaluateZoomAt(
  tf: ClipTransform | null | undefined,
  relT: number
): { zoomScale: number; focusX: number; focusY: number } {
  if (!tf || !tf.zoomMoves || tf.zoomMoves.length === 0) {
    return { zoomScale: 1, focusX: 0.5, focusY: 0.5 };
  }
  let extraZoom = 0;
  let fx = 0.5;
  let fy = 0.5;
  for (const z of tf.zoomMoves) {
    const s = z.start;
    const e = z.start + z.duration;
    if (relT < s || relT > e) continue;
    const ea = Math.max(0.05, Math.min(z.ease, z.duration * 0.48));
    let k = 1;
    if (relT < s + ea) {
      k = smoothstep((relT - s) / ea);
    } else if (relT > e - ea) {
      k = smoothstep((e - relT) / ea);
    }
    extraZoom += (z.scale - 1) * k;
    fx = z.focusX;
    fy = z.focusY;
  }
  return { zoomScale: 1 + extraZoom, focusX: fx, focusY: fy };
}

export interface MotionEval {
  scale: number;
  txPct: number;
  tyPct: number;
  rotDeg: number;
  vignetteAlpha: number;
}

/** Evaluates camera motion preset at clip-relative time `relT`, matching `build_motion_filter` in ffmpeg.rs */
export function evaluateMotionAt(
  motion: ClipMotion | null | undefined,
  relT: number,
  clipDur: number
): MotionEval {
  if (!motion || motion.preset === "none") {
    return { scale: 1, txPct: 0, tyPct: 0, rotDeg: 0, vignetteAlpha: 0 };
  }
  const k = Math.max(0.2, Math.min(2.0, motion.intensity ?? 1.0));
  const spd = Math.max(0.5, Math.min(2.0, motion.speed ?? 1.0));
  const d = Math.max(0.15, clipDur);
  const t = Math.max(0, relT);
  const p = Math.min(1, t / d);

  // Convert FFmpeg crop fraction (0..1, 0.5=center) to CSS translate percentage inside scaled element
  const fracToTranslate = (scale: number, frac: number) =>
    (0.5 - Math.max(0, Math.min(1, frac))) * (scale - 1) * 100;

  switch (motion.preset) {
    case "kenBurnsIn":
      return { scale: 1 + 0.18 * k * p, txPct: 0, tyPct: 0, rotDeg: 0, vignetteAlpha: 0 };
    case "kenBurnsOut":
      return { scale: 1 + 0.18 * k * (1 - p), txPct: 0, tyPct: 0, rotDeg: 0, vignetteAlpha: 0 };
    case "dramaticPush":
      return {
        scale: 1 + 0.32 * k * smoothstep(p),
        txPct: 0,
        tyPct: 0,
        rotDeg: 0,
        vignetteAlpha: 0,
      };
    case "panLeft": {
      const s = 1 + 0.16 * k;
      return { scale: s, txPct: fracToTranslate(s, 1 - p), tyPct: 0, rotDeg: 0, vignetteAlpha: 0 };
    }
    case "panRight": {
      const s = 1 + 0.16 * k;
      return { scale: s, txPct: fracToTranslate(s, p), tyPct: 0, rotDeg: 0, vignetteAlpha: 0 };
    }
    case "panUp": {
      const s = 1 + 0.16 * k;
      return { scale: s, txPct: 0, tyPct: fracToTranslate(s, 1 - p), rotDeg: 0, vignetteAlpha: 0 };
    }
    case "panDown": {
      const s = 1 + 0.16 * k;
      return { scale: s, txPct: 0, tyPct: fracToTranslate(s, p), rotDeg: 0, vignetteAlpha: 0 };
    }
    case "handheld": {
      const s = 1 + 0.08 * k;
      const xf = 0.5 + 0.36 * Math.sin(t * 2.1 * spd) + 0.14 * Math.sin(t * 5.3 * spd);
      const yf = 0.5 + 0.34 * Math.cos(t * 1.7 * spd) + 0.14 * Math.cos(t * 4.1 * spd);
      return {
        scale: s,
        txPct: fracToTranslate(s, xf),
        tyPct: fracToTranslate(s, yf),
        rotDeg: 0,
        vignetteAlpha: 0,
      };
    }
    case "float": {
      const s = 1 + 0.09 * k + 0.025 * k * Math.sin(t * 1.4 * spd);
      const xf = 0.5 + 0.42 * Math.sin(t * 1.1 * spd);
      const yf = 0.5 + 0.38 * Math.sin(t * 2.2 * spd);
      return {
        scale: s,
        txPct: fracToTranslate(s, xf),
        tyPct: fracToTranslate(s, yf),
        rotDeg: 0,
        vignetteAlpha: 0,
      };
    }
    case "punchZoomIn": {
      const dp = Math.max(0.1, 0.35 / spd);
      const ease = t < dp ? 1 - Math.pow(1 - t / dp, 3) : 1;
      return { scale: 1 + 0.22 * k * ease, txPct: 0, tyPct: 0, rotDeg: 0, vignetteAlpha: 0 };
    }
    case "whipZoomOut": {
      const dw = Math.max(0.1, 0.42 / spd);
      const ease = t < dw ? Math.pow(1 - t / dw, 3) : 0;
      return { scale: 1 + 0.42 * k * ease, txPct: 0, tyPct: 0, rotDeg: 0, vignetteAlpha: 0 };
    }
    case "shakeImpact": {
      const ds = Math.max(0.1, 0.48 / spd);
      const decay = t < ds ? Math.pow(1 - t / ds, 2) : 0;
      const s = 1 + 0.12 * k * decay + 0.02 * k;
      const xf = 0.5 + 0.48 * Math.sin(t * 52 * spd) * decay;
      const yf = 0.5 + 0.48 * Math.cos(t * 43 * spd) * decay;
      return {
        scale: s,
        txPct: fracToTranslate(s, xf),
        tyPct: fracToTranslate(s, yf),
        rotDeg: 0,
        vignetteAlpha: 0,
      };
    }
    case "heartbeat": {
      const freq = Math.PI * 1.8 * spd;
      const b1 = Math.pow(Math.max(0, Math.sin(t * freq)), 4);
      const b2 = 0.45 * Math.pow(Math.max(0, Math.sin((t - 0.16) * freq)), 6);
      return {
        scale: 1 + 0.075 * k * (b1 + b2),
        txPct: 0,
        tyPct: 0,
        rotDeg: 0,
        vignetteAlpha: 0,
      };
    }
    case "dutchTilt": {
      const maxDeg = Math.max(0.6, Math.min(8.0, 3.5 * k));
      const rad = (maxDeg * Math.PI) / 180;
      const s = 1 + Math.sin(rad) * 2.4 + 0.05;
      return {
        scale: s,
        txPct: 0,
        tyPct: 0,
        rotDeg: -maxDeg + 2 * maxDeg * p,
        vignetteAlpha: 0,
      };
    }
    case "vigPulse": {
      const vig = 0.42 + 0.18 * Math.sin(t * 2.0 * spd);
      return {
        scale: 1 + 0.14 * k * p,
        txPct: 0,
        tyPct: 0,
        rotDeg: 0,
        vignetteAlpha: Math.max(0.15, Math.min(0.75, vig)),
      };
    }
    default:
      return { scale: 1, txPct: 0, tyPct: 0, rotDeg: 0, vignetteAlpha: 0 };
  }
}

export function resolveFontFamily(
  fonts: FontInfo[],
  fontId: string | null | undefined
): string {
  if (fontId) {
    const hit = fonts.find(
      (f) => f.id === fontId || f.family === fontId || f.name === fontId
    );
    if (hit) {
      return `"${hit.family}", "Microsoft YaHei", sans-serif`;
    }
  }
  return `"Microsoft YaHei", system-ui, sans-serif`;
}

export function buildCssFilterFromGrade(
  grade: ColorGrade | null | undefined,
  looks: LookPresetInfo[]
): string {
  if (!grade || !grade.enabled) return "none";
  let exp = grade.exposure;
  let con = grade.contrast;
  let sat = grade.saturation;
  let temp = grade.temperature;
  let tint = grade.tint;

  if (grade.look) {
    const preset = looks.find(
      (l) => l.name.toLowerCase() === grade.look?.toLowerCase()
    );
    if (preset) {
      const k = Math.max(0, Math.min(1, grade.lookIntensity ?? 1));
      exp += preset.grade.exposure * k;
      con += preset.grade.contrast * k;
      sat += preset.grade.saturation * k;
      temp += preset.grade.temperature * k;
      tint += preset.grade.tint * k;
    }
  }

  const brightness = Math.max(0.2, Math.min(2.2, Math.pow(2, exp * 0.55)));
  const contrast = Math.max(0.3, Math.min(2.2, 1 + con / 100));
  const saturate = Math.max(0, Math.min(2.5, 1 + sat / 100));
  const sepia = temp > 0 ? Math.min(0.4, (temp / 50) * 0.25) : 0;
  const hue = (temp < 0 ? (temp / 50) * 18 : 0) + (tint / 50) * 14;

  const parts: string[] = [];
  if (Math.abs(brightness - 1) > 0.01) parts.push(`brightness(${brightness.toFixed(3)})`);
  if (Math.abs(contrast - 1) > 0.01) parts.push(`contrast(${contrast.toFixed(3)})`);
  if (Math.abs(saturate - 1) > 0.01) parts.push(`saturate(${saturate.toFixed(3)})`);
  if (sepia > 0.005) parts.push(`sepia(${sepia.toFixed(3)})`);
  if (Math.abs(hue) > 0.2) parts.push(`hue-rotate(${hue.toFixed(1)}deg)`);
  return parts.length > 0 ? parts.join(" ") : "none";
}

export interface AgentCursorPayload {
  sessionId?: string | null;
  agentId: string;
  agentName: string;
  color: string;
  action: string;
  targetKind: string;
  targetId?: string | null;
  timeSec?: number | null;
  normX?: number | null;
  normY?: number | null;
  click: boolean;
  dragging: boolean;
  selectClipId?: string | null;
  inspectorTab?: string | null;
  ttlMs: number;
}

export interface LiveAgentCursor {
  agentId: string;
  agentName: string;
  color: string;
  action: string;
  x: number;
  y: number;
  prevX: number;
  prevY: number;
  tetherUntil: number;
  clickSeq: number;
  dragging: boolean;
  highlightRect: { left: number; top: number; width: number; height: number } | null;
  highlightUntil: number;
  expiresAt: number;
  updatedAt: number;
}
