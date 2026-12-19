import React, { useMemo, useRef, useState } from "react";
import {
  Bot,
  Captions,
  Check,
  Copy,
  Crosshair,
  FolderOpen,
  Mic,
  Play,
  Plus,
  RefreshCw,
  Scissors,
  Sliders,
  Sparkles,
  Square,
  Trash2,
  Volume2,
  Wand2,
  ZoomIn,
} from "lucide-react";
import {
  CaptionItem,
  CaptionStyle,
  Clip,
  ClipMask,
  ClipMotion,
  ClipTransform,
  ColorGrade,
  DEFAULT_GRADE,
  DEFAULT_MASK,
  DEFAULT_TRANSFORM,
  FontInfo,
  LookPresetInfo,
  MaskShape,
  McpLogEntry,
  MotionPreset,
  MotionPresetInfo,
  Project,
  RuntimeInfo,
  SfxInfo,
  TextAnimation,
  TextStyle,
  Track,
  Transition,
  TransitionKind,
  TransitionPresetInfo,
  TtsRequest,
  VoiceInfo,
} from "../types";

interface InspectorProps {
  project: Project;
  runtime: RuntimeInfo;
  voices: VoiceInfo[];
  fonts: FontInfo[];
  sfxCatalog: SfxInfo[];
  transitions: TransitionPresetInfo[];
  motions: MotionPresetInfo[];
  activeTab: "inspector" | "fx" | "voice" | "mcp";
  onTabChange: (tab: "inspector" | "fx" | "voice" | "mcp") => void;
  playhead: number;
  selectedClip: Clip | null;
  selectedCaption: CaptionItem | null;
  looks: LookPresetInfo[];
  mcpLogs: McpLogEntry[];
  pickingFocus: boolean;
  zoomFocus: { x: number; y: number };
  onSetPickingFocus: (active: boolean) => void;
  onSetZoomFocus: (fx: number, fy: number) => void;
  onSetSpeed: (clipId: string, speed: number) => void;
  onSetGrade: (clipId: string, grade: ColorGrade) => void;
  onSetTransform: (clipId: string, tf: ClipTransform | null) => void;
  onSetMotion: (clipId: string, motion: ClipMotion | null) => void;
  onAddSfx: (sfxId: string) => Promise<void>;
  onRefreshFonts: () => void;
  onOpenFontsFolder: () => void;
  onAddZoom: (
    clipId: string,
    start: number,
    duration: number,
    scale: number,
    focusX: number,
    focusY: number,
    ease: number
  ) => void;
  onRemoveZoom: (clipId: string, zoomId?: string) => void;
  onSetMask: (clipId: string, mask: ClipMask | null) => void;
  onSetAudio: (
    clipId: string,
    gainDb?: number,
    fadeIn?: number,
    fadeOut?: number
  ) => void;
  onCutSilences: (clipId: string) => void;
  onSetTrackDucking: (trackId: string, duckUnder: string | null, duckDb: number) => void;
  onSetTransition: (clipId: string, tr: Transition | null) => void;
  onSetTitleStyle: (clipId: string, style: TextStyle) => void;
  onUpsertCaption: (id: string | null, start: number, end: number, text: string) => void;
  onDeleteCaption: (id: string) => void;
  onSetCaptionStyle: (style: CaptionStyle, hidden?: boolean) => void;
  onImportSrt: () => void;
  onGenerateVoiceover: (req: TtsRequest) => Promise<void>;
  onSetSequence: (width: number, height: number, fps: number, name: string) => void;
  onSeek: (t: number) => void;
  agentCursorsEnabled?: boolean;
  activeAgentCount?: number;
  onToggleAgentCursors?: () => void;
  onRunSwarmDemo?: () => void;
}

const ANIM_OPTIONS: Array<{ v: TextAnimation; l: string }> = [
  { v: "none", l: "无动效" },
  { v: "fade", l: "淡入淡出" },
  { v: "pop", l: "弹入 Pop" },
  { v: "slideUp", l: "上滑入场" },
  { v: "slideLeft", l: "左滑入场" },
  { v: "typewriter", l: "打字机" },
];

/** Interactive Pro Color Wheel (Editroom / DaVinci style) */
const ColorWheel: React.FC<{
  label: string;
  nx: number; // -1 .. 1
  ny: number; // -1 .. 1
  onChange: (nx: number, ny: number) => void;
  onReset: () => void;
}> = ({ label, nx, ny, onChange, onReset }) => {
  const ringRef = useRef<HTMLDivElement | null>(null);

  const updateFromClient = (clientX: number, clientY: number) => {
    const el = ringRef.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    const cx = r.left + r.width / 2;
    const cy = r.top + r.height / 2;
    const radius = r.width / 2 - 5;
    let dx = (clientX - cx) / radius;
    let dy = (clientY - cy) / radius;
    const mag = Math.hypot(dx, dy);
    if (mag > 1) {
      dx /= mag;
      dy /= mag;
    }
    onChange(dx, dy);
  };

  const handleMouseDown = (e: React.MouseEvent) => {
    e.preventDefault();
    updateFromClient(e.clientX, e.clientY);
    const onMove = (ev: MouseEvent) => updateFromClient(ev.clientX, ev.clientY);
    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  const clampX = Math.max(-1, Math.min(1, nx));
  const clampY = Math.max(-1, Math.min(1, ny));

  return (
    <div className="color-wheel-wrap">
      <div
        ref={ringRef}
        className="color-wheel-ring"
        title={`拖动调节 ${label} · 双击复位`}
        onMouseDown={handleMouseDown}
        onDoubleClick={onReset}
      >
        <div className="color-wheel-inner">
          <div
            className="color-wheel-puck"
            style={{
              left: `${50 + clampX * 40}%`,
              top: `${50 + clampY * 40}%`,
            }}
          />
        </div>
      </div>
      <span className="color-wheel-label">{label}</span>
    </div>
  );
};

export const Inspector: React.FC<InspectorProps> = ({
  project,
  runtime,
  voices,
  fonts,
  sfxCatalog,
  transitions,
  motions,
  activeTab,
  onTabChange,
  playhead,
  selectedClip,
  selectedCaption,
  looks,
  mcpLogs,
  pickingFocus,
  zoomFocus,
  onSetPickingFocus,
  onSetZoomFocus,
  onSetSpeed,
  onSetGrade,
  onSetTransform,
  onSetMotion,
  onAddSfx,
  onRefreshFonts,
  onOpenFontsFolder,
  onAddZoom,
  onRemoveZoom,
  onSetMask,
  onSetAudio,
  onCutSilences,
  onSetTrackDucking,
  onSetTransition,
  onSetTitleStyle,
  onUpsertCaption,
  onDeleteCaption,
  onSetCaptionStyle,
  onImportSrt,
  onGenerateVoiceover,
  onSetSequence,
  onSeek,
  agentCursorsEnabled = true,
  activeAgentCount = 0,
  onToggleAgentCursors,
  onRunSwarmDemo,
}) => {
  const tab = activeTab;
  const setTab = onTabChange;
  const [fxSubTab, setFxSubTab] = useState<"motion" | "transition" | "sfx">("motion");
  const [playingSfxId, setPlayingSfxId] = useState<string | null>(null);
  const [addingSfxId, setAddingSfxId] = useState<string | null>(null);
  const sfxAudioRef = useRef<HTMLAudioElement | null>(null);
  const [copied, setCopied] = useState(false);

  // Zoom builder local state
  const [zoomScale, setZoomScale] = useState(1.8);
  const [zoomDur, setZoomDur] = useState(2.5);

  // TTS Voiceover studio state
  const [ttsText, setTtsText] = useState("");
  const [ttsVoice, setTtsVoice] = useState(voices[0]?.id || "Microsoft Huihui");
  const [ttsRate, setTtsRate] = useState(1.05);
  const [ttsTrack, setTtsTrack] = useState("A1");
  const [ttsCaption, setTtsCaption] = useState(true);
  const [showCustomTts, setShowCustomTts] = useState(false);
  const [apiEndpoint, setApiEndpoint] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [apiModel, setApiModel] = useState("tts-1");
  const [ttsBusy, setTtsBusy] = useState(false);

  const grade: ColorGrade = selectedClip?.grade ?? DEFAULT_GRADE;
  const tf: ClipTransform = selectedClip?.transform ?? DEFAULT_TRANSFORM;
  const mask: ClipMask = selectedClip?.mask ?? DEFAULT_MASK;
  const clipMotion: ClipMotion | null = selectedClip?.motion ?? null;
  const isVisualSelected =
    !!selectedClip &&
    (selectedClip.kind === "video" ||
      selectedClip.kind === "image" ||
      selectedClip.kind === "solid");

  const textStyle: TextStyle = selectedClip?.text ?? {
    text: "Title",
    fontSize: 64,
    color: "#FFFFFF",
    x: 0.5,
    y: 0.5,
    bold: true,
    outline: true,
    shadow: true,
    animation: "slideUp",
    bgBox: false,
    bgColor: "#000000",
    fontId: null,
  };

  const motionGroups = useMemo(() => {
    const map = new Map<string, MotionPresetInfo[]>();
    for (const m of motions) {
      const list = map.get(m.category) ?? [];
      list.push(m);
      map.set(m.category, list);
    }
    return Array.from(map.entries());
  }, [motions]);

  const transitionGroups = useMemo(() => {
    const map = new Map<string, TransitionPresetInfo[]>();
    for (const t of transitions) {
      const list = map.get(t.category) ?? [];
      list.push(t);
      map.set(t.category, list);
    }
    return Array.from(map.entries());
  }, [transitions]);

  const sfxGroups = useMemo(() => {
    const map = new Map<string, SfxInfo[]>();
    for (const s of sfxCatalog) {
      const list = map.get(s.category) ?? [];
      list.push(s);
      map.set(s.category, list);
    }
    return Array.from(map.entries());
  }, [sfxCatalog]);

  const auditionSfx = (sfxId: string) => {
    if (sfxAudioRef.current) {
      sfxAudioRef.current.pause();
      sfxAudioRef.current = null;
    }
    if (playingSfxId === sfxId) {
      setPlayingSfxId(null);
      return;
    }
    const audio = new Audio(`${runtime.mediaBaseUrl}/sfx/${sfxId}`);
    sfxAudioRef.current = audio;
    setPlayingSfxId(sfxId);
    audio.onended = () => setPlayingSfxId((cur) => (cur === sfxId ? null : cur));
    audio.onerror = () => setPlayingSfxId((cur) => (cur === sfxId ? null : cur));
    audio.play().catch(() => setPlayingSfxId(null));
  };

  const handleInsertSfx = async (sfxId: string) => {
    if (addingSfxId) return;
    setAddingSfxId(sfxId);
    try {
      await onAddSfx(sfxId);
    } finally {
      setAddingSfxId(null);
    }
  };

  const customFonts = useMemo(() => fonts.filter((f) => f.isCustom), [fonts]);
  const systemFonts = useMemo(() => fonts.filter((f) => !f.isCustom), [fonts]);

  const audioTracks = project.tracks.filter((t) => t.kind === "audio");
  const selectedTrack: Track | undefined = selectedClip
    ? project.tracks.find((t) => t.id === selectedClip.trackId)
    : undefined;

  const mcpConfigSnippet = JSON.stringify(
    { mcpServers: { cutroom: { url: runtime.mcpEndpoint } } },
    null,
    2
  );

  const copyMcpConfig = () => {
    navigator.clipboard.writeText(mcpConfigSnippet).catch(() => {});
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  const submitVoiceover = async () => {
    if (!ttsText.trim() || ttsBusy) return;
    setTtsBusy(true);
    try {
      await onGenerateVoiceover({
        text: ttsText.trim(),
        voice: ttsVoice,
        rate: ttsRate,
        start: playhead > 0.05 ? playhead : null,
        track: ttsTrack,
        addCaption: ttsCaption,
        apiEndpoint: showCustomTts && apiEndpoint.trim() ? apiEndpoint.trim() : null,
        apiKey: showCustomTts && apiKey.trim() ? apiKey.trim() : null,
        apiModel: showCustomTts && apiModel.trim() ? apiModel.trim() : null,
      });
      setTtsText("");
    } finally {
      setTtsBusy(false);
    }
  };

  return (
    <div className="panel-inspector" data-agent-target="inspector">
      <div className="panel-header" style={{ padding: "0 8px" }}>
        <div className="tabs">
          <button
            className={`tab-btn ${tab === "inspector" ? "active" : ""}`}
            onClick={() => setTab("inspector")}
          >
            <Sliders size={11} /> 属性
          </button>
          <button
            className={`tab-btn ${tab === "fx" ? "active" : ""}`}
            onClick={() => setTab("fx")}
          >
            <Wand2 size={11} /> 特效·音效
          </button>
          <button
            className={`tab-btn ${tab === "voice" ? "active" : ""}`}
            onClick={() => setTab("voice")}
          >
            <Mic size={11} /> 配音·字幕
          </button>
          <button
            className={`tab-btn ${tab === "mcp" ? "active" : ""}`}
            onClick={() => setTab("mcp")}
          >
            <Bot size={11} /> MCP
          </button>
        </div>
      </div>

      <div className="panel-body">
        {/* TAB: OPEN-SOURCE FX, CAMERA MOTION, TRANSITIONS & SFX */}
        {tab === "fx" && (
          <div data-agent-target="inspector-fx">
            <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 1fr", gap: 4, marginBottom: 10 }}>
              <button
                className={`look-chip ${fxSubTab === "motion" ? "active" : ""}`}
                onClick={() => setFxSubTab("motion")}
              >
                运镜 ({motions.length})
              </button>
              <button
                className={`look-chip ${fxSubTab === "transition" ? "active" : ""}`}
                onClick={() => setFxSubTab("transition")}
              >
                转场 ({transitions.length})
              </button>
              <button
                className={`look-chip ${fxSubTab === "sfx" ? "active" : ""}`}
                onClick={() => setFxSubTab("sfx")}
              >
                音效 ({sfxCatalog.length})
              </button>
            </div>

            {/* SUB-TAB 1: 15 CAMERA MOTION PRESETS */}
            {fxSubTab === "motion" && (
              <div>
                {!isVisualSelected ? (
                  <div
                    style={{
                      padding: 10,
                      borderRadius: 7,
                      background: "var(--bg-surface)",
                      border: "1px solid var(--border)",
                      fontSize: 11.5,
                      color: "var(--text-secondary)",
                      marginBottom: 10,
                    }}
                  >
                    请在下方时间线先点选一个 <b>视频 / 图片</b> 片段，再一键套用运镜特效。
                  </div>
                ) : (
                  <div
                    style={{
                      padding: 8,
                      borderRadius: 7,
                      background: "var(--bg-surface)",
                      border: "1px solid var(--border)",
                      marginBottom: 10,
                    }}
                  >
                    <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 6 }}>
                      <span style={{ fontSize: 11, fontWeight: 600, color: "#c4b5fd" }}>
                        当前片段：{selectedClip?.name}
                      </span>
                      {clipMotion && (
                        <button
                          className="pill"
                          style={{ cursor: "pointer" }}
                          onClick={() => onSetMotion(selectedClip!.id, null)}
                        >
                          清除运镜
                        </button>
                      )}
                    </div>
                    {clipMotion && (
                      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>
                        <div className="field" style={{ marginBottom: 0 }}>
                          <div className="field-row">
                            <span>幅度</span>
                            <span className="tabular">{clipMotion.intensity.toFixed(1)}x</span>
                          </div>
                          <input
                            type="range"
                            min={0.2}
                            max={2.0}
                            step={0.1}
                            value={clipMotion.intensity}
                            onChange={(e) =>
                              onSetMotion(selectedClip!.id, {
                                ...clipMotion,
                                intensity: Number(e.target.value),
                              })
                            }
                          />
                        </div>
                        <div className="field" style={{ marginBottom: 0 }}>
                          <div className="field-row">
                            <span>速度</span>
                            <span className="tabular">{clipMotion.speed.toFixed(1)}x</span>
                          </div>
                          <input
                            type="range"
                            min={0.5}
                            max={2.0}
                            step={0.1}
                            value={clipMotion.speed}
                            onChange={(e) =>
                              onSetMotion(selectedClip!.id, {
                                ...clipMotion,
                                speed: Number(e.target.value),
                              })
                            }
                          />
                        </div>
                      </div>
                    )}
                  </div>
                )}

                {motionGroups.map(([cat, list]) => (
                  <div key={cat} style={{ marginBottom: 10 }}>
                    <div className="section-title" style={{ marginTop: 4 }}>{cat}</div>
                    <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 5 }}>
                      {list.map((m) => {
                        const active = clipMotion?.preset === m.id;
                        return (
                          <button
                            key={m.id}
                            className={`look-chip ${active ? "active" : ""}`}
                            title={m.description}
                            disabled={!isVisualSelected}
                            style={{
                              textAlign: "left",
                              padding: "6px 8px",
                              opacity: isVisualSelected ? 1 : 0.55,
                            }}
                            onClick={() => {
                              if (!selectedClip) return;
                              onSetMotion(selectedClip.id, {
                                preset: m.id as MotionPreset,
                                intensity: clipMotion?.intensity ?? 1.0,
                                speed: clipMotion?.speed ?? 1.0,
                              });
                            }}
                          >
                            <div style={{ fontWeight: 600, fontSize: 11.5 }}>{m.name}</div>
                            <div
                              style={{
                                fontSize: 9.5,
                                color: active ? "#fde68a" : "var(--text-muted)",
                                whiteSpace: "nowrap",
                                overflow: "hidden",
                                textOverflow: "ellipsis",
                              }}
                            >
                              {m.description}
                            </div>
                          </button>
                        );
                      })}
                    </div>
                  </div>
                ))}
              </div>
            )}

            {/* SUB-TAB 2: 26 FFmpeg XFADE TRANSITIONS */}
            {fxSubTab === "transition" && (
              <div>
                {!isVisualSelected ? (
                  <div
                    style={{
                      padding: 10,
                      borderRadius: 7,
                      background: "var(--bg-surface)",
                      border: "1px solid var(--border)",
                      fontSize: 11.5,
                      color: "var(--text-secondary)",
                      marginBottom: 10,
                    }}
                  >
                    请先点选时间线上的 <b>视频 / 图片</b> 片段（特别适合相邻两个镜头之间），再选择 26 种真 FFmpeg xfade 转场。
                  </div>
                ) : (
                  <div
                    style={{
                      padding: 8,
                      borderRadius: 7,
                      background: "var(--bg-surface)",
                      border: "1px solid var(--border)",
                      marginBottom: 10,
                    }}
                  >
                    <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 6 }}>
                      <span style={{ fontSize: 11, fontWeight: 600, color: "#fde68a" }}>
                        入场转场：{selectedClip?.name}
                      </span>
                      {selectedClip?.transitionIn && (
                        <button
                          className="pill"
                          style={{ cursor: "pointer" }}
                          onClick={() => onSetTransition(selectedClip.id, null)}
                        >
                          清除转场
                        </button>
                      )}
                    </div>
                    <div className="field" style={{ marginBottom: 0 }}>
                      <div className="field-row">
                        <span>转场时长</span>
                        <span className="tabular">
                          {(selectedClip?.transitionIn?.duration ?? 0.5).toFixed(2)}s
                        </span>
                      </div>
                      <input
                        type="range"
                        min={0.15}
                        max={2.0}
                        step={0.05}
                        disabled={!selectedClip?.transitionIn}
                        value={selectedClip?.transitionIn?.duration ?? 0.5}
                        onChange={(e) => {
                          if (!selectedClip?.transitionIn) return;
                          onSetTransition(selectedClip.id, {
                            ...selectedClip.transitionIn,
                            duration: Number(e.target.value),
                          });
                        }}
                      />
                    </div>
                  </div>
                )}

                {transitionGroups.map(([cat, list]) => (
                  <div key={cat} style={{ marginBottom: 10 }}>
                    <div className="section-title" style={{ marginTop: 4 }}>{cat}</div>
                    <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 5 }}>
                      {list.map((tr) => {
                        const active = selectedClip?.transitionIn?.kind === tr.id;
                        return (
                          <button
                            key={tr.id}
                            className={`look-chip ${active ? "active" : ""}`}
                            disabled={!isVisualSelected}
                            style={{ opacity: isVisualSelected ? 1 : 0.55, padding: "5px 7px" }}
                            onClick={() => {
                              if (!selectedClip) return;
                              onSetTransition(selectedClip.id, {
                                kind: tr.id as TransitionKind,
                                duration: selectedClip.transitionIn?.duration ?? 0.55,
                              });
                            }}
                          >
                            {tr.name}
                          </button>
                        );
                      })}
                    </div>
                  </div>
                ))}
              </div>
            )}

            {/* SUB-TAB 3: 20 OPEN-SOURCE STUDIO SFX (AUDITION + 1-CLICK PLACE) */}
            {fxSubTab === "sfx" && (
              <div>
                <div
                  style={{
                    fontSize: 11,
                    color: "var(--text-secondary)",
                    background: "var(--bg-surface)",
                    border: "1px solid var(--border)",
                    borderRadius: 6,
                    padding: "6px 8px",
                    marginBottom: 8,
                    display: "flex",
                    alignItems: "center",
                    gap: 6,
                  }}
                >
                  <Volume2 size={13} color="#34d399" />
                  <span>CC0 开源无版权 · 48kHz 立体声 · 点击试听或铺至播放头 ({playhead.toFixed(1)}s)</span>
                </div>

                {sfxGroups.map(([cat, list]) => (
                  <div key={cat} style={{ marginBottom: 10 }}>
                    <div className="section-title" style={{ marginTop: 4 }}>{cat}</div>
                    <div style={{ display: "flex", flexDirection: "column", gap: 5 }}>
                      {list.map((s) => {
                        const isPlaying = playingSfxId === s.id;
                        const isAdding = addingSfxId === s.id;
                        return (
                          <div
                            key={s.id}
                            style={{
                              background: "var(--bg-surface)",
                              border: `1px solid ${isPlaying ? "rgba(52,211,153,0.6)" : "var(--border)"}`,
                              borderRadius: 6,
                              padding: "6px 8px",
                              display: "flex",
                              alignItems: "center",
                              justifyContent: "space-between",
                              gap: 6,
                            }}
                          >
                            <div style={{ minWidth: 0, flex: 1 }}>
                              <div style={{ display: "flex", alignItems: "center", gap: 5 }}>
                                <span style={{ fontSize: 11.5, fontWeight: 600 }}>{s.name}</span>
                                <span className="tabular" style={{ fontSize: 9.5, color: "var(--text-muted)" }}>
                                  {s.duration.toFixed(2)}s
                                </span>
                              </div>
                              <div
                                style={{
                                  fontSize: 10,
                                  color: "var(--text-muted)",
                                  whiteSpace: "nowrap",
                                  overflow: "hidden",
                                  textOverflow: "ellipsis",
                                }}
                              >
                                {s.description}
                              </div>
                            </div>
                            <div style={{ display: "flex", alignItems: "center", gap: 4, flexShrink: 0 }}>
                              <button
                                className="btn-icon"
                                title={isPlaying ? "停止试听" : "试听音效"}
                                style={{
                                  width: 24,
                                  height: 24,
                                  color: isPlaying ? "#34d399" : "var(--text-primary)",
                                  borderColor: isPlaying ? "rgba(52,211,153,0.5)" : undefined,
                                }}
                                onClick={() => auditionSfx(s.id)}
                              >
                                {isPlaying ? <Square size={10} /> : <Play size={11} />}
                              </button>
                              <button
                                className="btn"
                                disabled={isAdding}
                                style={{ padding: "3px 7px", fontSize: 10.5 }}
                                title="插入到当前播放头位置"
                                onClick={() => handleInsertSfx(s.id)}
                              >
                                <Plus size={10} />
                                {isAdding ? "..." : "铺轨"}
                              </button>
                            </div>
                          </div>
                        );
                      })}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        {/* TAB 2: VOICEOVER & CAPTIONS STUDIO */}
        {tab === "voice" && (
          <div>
            <div className="section-title">一键 AI 配音 (离线 Windows / 自定义 TTS)</div>
            <div className="field">
              <textarea
                rows={4}
                placeholder="输入配音旁白文案，生成后自动铺到音轨并生成同步字幕..."
                value={ttsText}
                onChange={(e) => setTtsText(e.target.value)}
                style={{
                  width: "100%",
                  background: "var(--bg-surface)",
                  border: "1px solid var(--border)",
                  borderRadius: 6,
                  padding: 8,
                  color: "var(--text-primary)",
                  fontSize: 12,
                  resize: "vertical",
                  fontFamily: "inherit",
                  outline: "none",
                }}
              />
            </div>

            <div style={{ display: "grid", gridTemplateColumns: "1.4fr 1fr", gap: 6, marginBottom: 8 }}>
              <div className="field" style={{ marginBottom: 0 }}>
                <div className="field-row">
                  <span>配音音色</span>
                </div>
                <select value={ttsVoice} onChange={(e) => setTtsVoice(e.target.value)}>
                  {voices.map((v) => (
                    <option key={`${v.engine}-${v.id}`} value={v.id}>
                      {v.name} ({v.language})
                    </option>
                  ))}
                </select>
              </div>
              <div className="field" style={{ marginBottom: 0 }}>
                <div className="field-row">
                  <span>目标音轨</span>
                </div>
                <select value={ttsTrack} onChange={(e) => setTtsTrack(e.target.value)}>
                  {audioTracks.map((t) => (
                    <option key={t.id} value={t.name}>
                      {t.name}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            <div className="field">
              <div className="field-row">
                <span>语速 (Rate)</span>
                <span className="tabular">{ttsRate.toFixed(2)}x</span>
              </div>
              <input
                type="range"
                min={0.65}
                max={1.6}
                step={0.05}
                value={ttsRate}
                onChange={(e) => setTtsRate(Number(e.target.value))}
              />
            </div>

            <label
              style={{
                display: "flex",
                alignItems: "center",
                gap: 6,
                fontSize: 11.5,
                color: "var(--text-secondary)",
                marginBottom: 8,
                cursor: "pointer",
              }}
            >
              <input
                type="checkbox"
                checked={ttsCaption}
                onChange={(e) => setTtsCaption(e.target.checked)}
              />
              同时在 CC 字幕轨生成对应字幕
            </label>

            <button
              className="btn btn-primary"
              style={{ width: "100%", justifyContent: "center", padding: "7px 10px" }}
              disabled={ttsBusy || !ttsText.trim()}
              onClick={submitVoiceover}
            >
              <Mic size={13} />
              <span>{ttsBusy ? "正在合成配音..." : "生成配音并铺到时间线"}</span>
            </button>

            <button
              style={{
                marginTop: 8,
                fontSize: 11,
                color: "var(--text-muted)",
                textDecoration: "underline",
              }}
              onClick={() => setShowCustomTts((v) => !v)}
            >
              {showCustomTts ? "收起外部 TTS 接口配置" : "高级：接入 CosyVoice / Kokoro / OpenAI TTS"}
            </button>

            {showCustomTts && (
              <div
                style={{
                  marginTop: 8,
                  padding: 8,
                  borderRadius: 6,
                  background: "var(--bg-surface)",
                  border: "1px solid var(--border)",
                }}
              >
                <div className="field">
                  <div className="field-row"><span>API 地址 (/v1/audio/speech)</span></div>
                  <input
                    type="text"
                    placeholder="http://127.0.0.1:8880/v1/audio/speech"
                    value={apiEndpoint}
                    onChange={(e) => setApiEndpoint(e.target.value)}
                  />
                </div>
                <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6 }}>
                  <input
                    type="text"
                    placeholder="Model (tts-1)"
                    value={apiModel}
                    onChange={(e) => setApiModel(e.target.value)}
                  />
                  <input
                    type="text"
                    placeholder="API Key (可选)"
                    value={apiKey}
                    onChange={(e) => setApiKey(e.target.value)}
                  />
                </div>
              </div>
            )}

            {/* Captions Style & Quick Manager */}
            <div className="section-title" style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
              <span style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                <Captions size={12} /> 全局字幕样式 ({project.captions.length})
              </span>
              <button className="pill" style={{ cursor: "pointer" }} onClick={onImportSrt}>
                导入 SRT
              </button>
            </div>

            <div className="field">
              <div className="field-row">
                <span>字幕字体 ({fonts.length} 款开源/系统)</span>
                <span style={{ display: "inline-flex", gap: 4 }}>
                  <button
                    className="btn-icon"
                    style={{ width: 20, height: 20 }}
                    title="打开开源字体目录 (可拖入任意 .ttf/.otf)"
                    onClick={onOpenFontsFolder}
                  >
                    <FolderOpen size={11} />
                  </button>
                  <button
                    className="btn-icon"
                    style={{ width: 20, height: 20 }}
                    title="刷新字体列表"
                    onClick={onRefreshFonts}
                  >
                    <RefreshCw size={11} />
                  </button>
                </span>
              </div>
              <select
                value={project.captionStyle.fontId || ""}
                onChange={(e) =>
                  onSetCaptionStyle({
                    ...project.captionStyle,
                    fontId: e.target.value || null,
                  })
                }
              >
                <option value="">默认 (微软雅黑 Bold)</option>
                {customFonts.length > 0 && (
                  <optgroup label="✨ SIL OFL 免费商用开源字体">
                    {customFonts.map((f) => (
                      <option key={f.id} value={f.id}>
                        {f.name} · [{f.category}]
                      </option>
                    ))}
                  </optgroup>
                )}
                {systemFonts.length > 0 && (
                  <optgroup label="💻 系统内置中英文字体">
                    {systemFonts.map((f) => (
                      <option key={f.id} value={f.id}>
                        {f.name} · [{f.category}]
                      </option>
                    ))}
                  </optgroup>
                )}
              </select>
            </div>

            <div className="field">
              <div className="field-row">
                <span>字幕入场动效</span>
              </div>
              <select
                value={project.captionStyle.animation}
                onChange={(e) =>
                  onSetCaptionStyle({
                    ...project.captionStyle,
                    animation: e.target.value as TextAnimation,
                  })
                }
              >
                {ANIM_OPTIONS.filter((o) => o.v !== "typewriter").map((o) => (
                  <option key={o.v} value={o.v}>
                    {o.l}
                  </option>
                ))}
              </select>
            </div>

            <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>
              <div className="field">
                <div className="field-row">
                  <span>字号</span>
                  <span className="tabular">{Math.round(project.captionStyle.fontSize)}</span>
                </div>
                <input
                  type="range"
                  min={28}
                  max={100}
                  value={project.captionStyle.fontSize}
                  onChange={(e) =>
                    onSetCaptionStyle({
                      ...project.captionStyle,
                      fontSize: Number(e.target.value),
                    })
                  }
                />
              </div>
              <div className="field">
                <div className="field-row">
                  <span>底部位置 Y</span>
                  <span className="tabular">{Math.round(project.captionStyle.y * 100)}%</span>
                </div>
                <input
                  type="range"
                  min={0.15}
                  max={0.94}
                  step={0.01}
                  value={project.captionStyle.y}
                  onChange={(e) =>
                    onSetCaptionStyle({
                      ...project.captionStyle,
                      y: Number(e.target.value),
                    })
                  }
                />
              </div>
            </div>

            <div className="field">
              <div className="field-row">
                <span>底条不透明度</span>
                <span className="tabular">{Math.round(project.captionStyle.bgOpacity * 100)}%</span>
              </div>
              <input
                type="range"
                min={0}
                max={1}
                step={0.05}
                value={project.captionStyle.bgOpacity}
                onChange={(e) =>
                  onSetCaptionStyle({
                    ...project.captionStyle,
                    bgOpacity: Number(e.target.value),
                  })
                }
              />
            </div>

            {project.captions.length > 0 && (
              <div style={{ display: "flex", flexDirection: "column", gap: 5, marginTop: 8 }}>
                {project.captions.map((c) => (
                  <div
                    key={c.id}
                    onClick={() => onSeek(c.start + 0.05)}
                    style={{
                      background: "var(--bg-surface)",
                      border: "1px solid var(--border)",
                      borderRadius: 6,
                      padding: "5px 8px",
                      cursor: "pointer",
                      display: "flex",
                      justifyContent: "space-between",
                      alignItems: "center",
                      gap: 6,
                    }}
                  >
                    <div style={{ minWidth: 0 }}>
                      <div className="tabular" style={{ fontSize: 10, color: "#67e8f9" }}>
                        {c.start.toFixed(1)}s – {c.end.toFixed(1)}s
                      </div>
                      <div
                        style={{
                          fontSize: 11.5,
                          whiteSpace: "nowrap",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                        }}
                      >
                        {c.text}
                      </div>
                    </div>
                    <button
                      className="btn-icon"
                      style={{ width: 22, height: 22 }}
                      onClick={(e) => {
                        e.stopPropagation();
                        onDeleteCaption(c.id);
                      }}
                    >
                      <Trash2 size={11} />
                    </button>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        {/* TAB 3: MCP AGENT CONSOLE */}
        {tab === "mcp" && (
          <div data-agent-target="inspector-mcp">
            <div className="section-title">本地 MCP 协同服务 (v0.5.0 · 多智能体)</div>
            <div
              style={{
                background: "var(--bg-surface)",
                border: "1px solid var(--border)",
                borderRadius: 8,
                padding: 10,
                marginBottom: 10,
              }}
            >
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", marginBottom: 6 }}>
                <span className="pill ok">监听中 · Loopback Only</span>
                <span className="tabular" style={{ fontSize: 11, color: "var(--text-secondary)" }}>
                  44 个工具
                </span>
              </div>
              <div className="tabular" style={{ fontSize: 11.5, color: "#fde68a", wordBreak: "break-all" }}>
                {runtime.mcpEndpoint}
              </div>
              <p style={{ fontSize: 11, color: "var(--text-secondary)", marginTop: 6, lineHeight: 1.5 }}>
                AI Agent 现已支持多智能体多鼠标实时协同可视化 (`agent_cursor`)、26 种真 xfade 转场、15 种运镜、20 种开源音效、{fonts.length} 款免费商用字体、平滑聚焦放大、一键配音、BGM 自动闪避与 NVENC 硬件导出。
              </p>
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6, marginTop: 8 }}>
                <button
                  className="btn"
                  style={{ justifyContent: "center" }}
                  onClick={copyMcpConfig}
                >
                  {copied ? <Check size={12} color="#22c55e" /> : <Copy size={12} />}
                  <span>{copied ? "已复制配置" : "复制 MCP 配置"}</span>
                </button>
                {onRunSwarmDemo && (
                  <button
                    className="btn btn-primary"
                    style={{ justifyContent: "center" }}
                    onClick={onRunSwarmDemo}
                  >
                    <Sparkles size={12} />
                    <span>多鼠标协同演示</span>
                  </button>
                )}
              </div>
              {onToggleAgentCursors && (
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    marginTop: 8,
                    paddingTop: 8,
                    borderTop: "1px solid var(--border)",
                    fontSize: 11,
                    color: "var(--text-secondary)",
                  }}
                >
                  <span>多智能体实时光标 ({activeAgentCount} 活跃)</span>
                  <button
                    className={`look-chip ${agentCursorsEnabled ? "active" : ""}`}
                    style={{ padding: "2px 10px" }}
                    onClick={onToggleAgentCursors}
                  >
                    {agentCursorsEnabled ? "已开启" : "已隐藏"}
                  </button>
                </div>
              )}
            </div>

            <div className="section-title">实时 AI 剪辑日志 ({mcpLogs.length})</div>
            {mcpLogs.length === 0 ? (
              <div style={{ fontSize: 11.5, color: "var(--text-muted)", padding: "8px 0" }}>
                等待外部 AI Agent 连接或执行工具...
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                {[...mcpLogs].reverse().slice(0, 20).map((log) => (
                  <div
                    key={log.id}
                    style={{
                      background: "var(--bg-surface)",
                      border: `1px solid ${log.ok ? "var(--border)" : "rgba(239,68,68,0.4)"}`,
                      borderRadius: 6,
                      padding: "6px 8px",
                    }}
                  >
                    <div style={{ display: "flex", justifyContent: "space-between", fontSize: 11 }}>
                      <span className="tabular" style={{ color: "var(--accent)", fontWeight: 600 }}>
                        {log.tool}
                      </span>
                      <span style={{ color: "var(--text-muted)", fontSize: 10 }}>
                        {new Date(log.timestamp).toLocaleTimeString()}
                      </span>
                    </div>
                    <div style={{ fontSize: 11, color: "var(--text-secondary)", marginTop: 2 }}>
                      {log.summary}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        {/* TAB 1: CONTEXTUAL INSPECTOR */}
        {tab === "inspector" && selectedCaption && (
          <div>
            <div className="section-title">编辑选中字幕</div>
            <div className="field">
              <div className="field-row"><span>字幕文本</span></div>
              <input
                type="text"
                value={selectedCaption.text}
                onChange={(e) =>
                  onUpsertCaption(
                    selectedCaption.id,
                    selectedCaption.start,
                    selectedCaption.end,
                    e.target.value
                  )
                }
              />
            </div>
            <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>
              <div className="field">
                <div className="field-row"><span>开始 (秒)</span></div>
                <input
                  type="number"
                  step={0.1}
                  value={Number(selectedCaption.start.toFixed(2))}
                  onChange={(e) =>
                    onUpsertCaption(
                      selectedCaption.id,
                      Number(e.target.value),
                      selectedCaption.end,
                      selectedCaption.text
                    )
                  }
                />
              </div>
              <div className="field">
                <div className="field-row"><span>结束 (秒)</span></div>
                <input
                  type="number"
                  step={0.1}
                  value={Number(selectedCaption.end.toFixed(2))}
                  onChange={(e) =>
                    onUpsertCaption(
                      selectedCaption.id,
                      selectedCaption.start,
                      Number(e.target.value),
                      selectedCaption.text
                    )
                  }
                />
              </div>
            </div>
            <button
              className="btn"
              style={{ width: "100%", justifyContent: "center", color: "#fca5a5" }}
              onClick={() => onDeleteCaption(selectedCaption.id)}
            >
              <Trash2 size={13} /> 删除这条字幕
            </button>
          </div>
        )}

        {tab === "inspector" && !selectedCaption && !selectedClip && (
          <div>
            <div className="section-title">序列设置</div>
            <div className="field">
              <div className="field-row"><span>工程名称</span></div>
              <input
                type="text"
                value={project.name}
                onChange={(e) =>
                  onSetSequence(project.width, project.height, project.fps, e.target.value)
                }
              />
            </div>

            <div className="field">
              <div className="field-row">
                <span>画幅预设</span>
                <span className="tabular">{project.width}×{project.height}</span>
              </div>
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6 }}>
                {[
                  { label: "1080p 横屏", w: 1920, h: 1080 },
                  { label: "4K 横屏", w: 3840, h: 2160 },
                  { label: "1080p 竖屏 9:16", w: 1080, h: 1920 },
                  { label: "1:1 方形", w: 1080, h: 1080 },
                ].map((p) => (
                  <button
                    key={p.label}
                    className={`look-chip ${project.width === p.w && project.height === p.h ? "active" : ""}`}
                    onClick={() => onSetSequence(p.w, p.h, project.fps, project.name)}
                  >
                    {p.label}
                  </button>
                ))}
              </div>
            </div>

            <div className="field">
              <div className="field-row"><span>帧率 (FPS)</span></div>
              <div style={{ display: "flex", gap: 6 }}>
                {[24, 25, 30, 60].map((f) => (
                  <button
                    key={f}
                    className={`look-chip ${Math.round(project.fps) === f ? "active" : ""}`}
                    style={{ flex: 1 }}
                    onClick={() => onSetSequence(project.width, project.height, f, project.name)}
                  >
                    {f} fps
                  </button>
                ))}
              </div>
            </div>

            <div
              style={{
                marginTop: 14,
                padding: 10,
                borderRadius: 8,
                background: "var(--bg-surface)",
                border: "1px solid var(--border)",
                color: "var(--text-secondary)",
                fontSize: 11.5,
                lineHeight: 1.6,
              }}
            >
              点选时间线上的视频/图片可调<b>放大放小、平滑聚焦推拉、画中画遮罩与调色</b>；点选音轨片段可一键<b>去静音气口</b>或开启<b>BGM 自动闪避</b>。
            </div>
          </div>
        )}

        {tab === "inspector" && !selectedCaption && selectedClip && (
          <div>
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8, marginBottom: 4 }}>
              <div
                style={{
                  fontSize: 12.5,
                  fontWeight: 600,
                  color: "#f4f4f5",
                  overflow: "hidden",
                  textOverflow: "ellipsis",
                  whiteSpace: "nowrap",
                }}
              >
                {selectedClip.name}
              </div>
              <span className="tabular" style={{ fontSize: 10.5, color: "var(--text-muted)", flexShrink: 0 }}>
                {selectedClip.duration.toFixed(2)}s
              </span>
            </div>

            {/* FADE (Editroom-style top section) */}
            <div className="section-title">FADE · 淡入淡出</div>
            <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 10 }}>
              <div className="field">
                <div className="field-row">
                  <span>Fade In</span>
                  <span className="tabular">{selectedClip.fadeIn.toFixed(2)}s</span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={Math.min(5, selectedClip.duration)}
                  step={0.05}
                  value={selectedClip.fadeIn}
                  onChange={(e) =>
                    onSetAudio(selectedClip.id, undefined, Number(e.target.value), undefined)
                  }
                />
              </div>
              <div className="field">
                <div className="field-row">
                  <span>Fade Out</span>
                  <span className="tabular">{selectedClip.fadeOut.toFixed(2)}s</span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={Math.min(5, selectedClip.duration)}
                  step={0.05}
                  value={selectedClip.fadeOut}
                  onChange={(e) =>
                    onSetAudio(selectedClip.id, undefined, undefined, Number(e.target.value))
                  }
                />
              </div>
            </div>

            {/* GRADE (3-Wheel Color Grader right above the fold — Editroom signature!) */}
            {(selectedClip.kind === "video" || selectedClip.kind === "image") && (
              <>
                <div className="section-title" style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
                  <span>GRADE · 电影调色</span>
                  <button
                    className="pill"
                    style={{ cursor: "pointer" }}
                    onClick={() => onSetGrade(selectedClip.id, DEFAULT_GRADE)}
                  >
                    重置
                  </button>
                </div>

                <div className="color-wheels-row" data-agent-target="inspector-wheels">
                  <ColorWheel
                    label="Shadows"
                    nx={grade.temperature / 50}
                    ny={-grade.contrast / 50}
                    onChange={(nx, ny) =>
                      onSetGrade(selectedClip.id, {
                        ...grade,
                        enabled: true,
                        temperature: Math.round(nx * 50),
                        contrast: Math.round(-ny * 50),
                      })
                    }
                    onReset={() =>
                      onSetGrade(selectedClip.id, { ...grade, temperature: 0, contrast: 0 })
                    }
                  />
                  <ColorWheel
                    label="Midtones"
                    nx={grade.temperature / 50}
                    ny={grade.tint / 50}
                    onChange={(nx, ny) =>
                      onSetGrade(selectedClip.id, {
                        ...grade,
                        enabled: true,
                        temperature: Math.round(nx * 50),
                        tint: Math.round(ny * 50),
                      })
                    }
                    onReset={() =>
                      onSetGrade(selectedClip.id, { ...grade, temperature: 0, tint: 0 })
                    }
                  />
                  <ColorWheel
                    label="Highlights"
                    nx={grade.saturation / 100}
                    ny={-grade.exposure / 2}
                    onChange={(nx, ny) =>
                      onSetGrade(selectedClip.id, {
                        ...grade,
                        enabled: true,
                        saturation: Math.round(nx * 100),
                        exposure: Math.round(-ny * 20) / 10,
                      })
                    }
                    onReset={() =>
                      onSetGrade(selectedClip.id, { ...grade, saturation: 0, exposure: 0 })
                    }
                  />
                </div>

                {[
                  { key: "exposure" as const, label: "Exposure", min: -2, max: 2, step: 0.05 },
                  { key: "contrast" as const, label: "Contrast", min: -50, max: 50, step: 1 },
                  { key: "saturation" as const, label: "Saturate", min: -100, max: 100, step: 1 },
                  { key: "temperature" as const, label: "Temp", min: -50, max: 50, step: 1 },
                  { key: "tint" as const, label: "Tint", min: -50, max: 50, step: 1 },
                ].map((s) => (
                  <div key={s.key} className="field" style={{ marginBottom: 6 }}>
                    <div className="field-row">
                      <span>{s.label}</span>
                      <span className="tabular">
                        {grade[s.key] > 0 && s.key === "exposure" ? "+" : ""}
                        {grade[s.key].toFixed(s.step < 1 ? 2 : 0)}
                      </span>
                    </div>
                    <input
                      type="range"
                      min={s.min}
                      max={s.max}
                      step={s.step}
                      value={grade[s.key]}
                      onChange={(e) =>
                        onSetGrade(selectedClip.id, {
                          ...grade,
                          enabled: true,
                          [s.key]: Number(e.target.value),
                        })
                      }
                    />
                  </div>
                ))}

                <div className="look-grid" style={{ marginTop: 8 }}>
                  <button
                    className={`look-chip ${!grade.look ? "active" : ""}`}
                    onClick={() => onSetGrade(selectedClip.id, { ...grade, look: null, enabled: true })}
                  >
                    原色
                  </button>
                  {looks.map((lk) => (
                    <button
                      key={lk.name}
                      className={`look-chip ${grade.look === lk.name ? "active" : ""}`}
                      title={lk.description}
                      onClick={() =>
                        onSetGrade(selectedClip.id, { ...grade, look: lk.name, enabled: true })
                      }
                    >
                      {lk.name}
                    </button>
                  ))}
                </div>

                {/* Quick Motion & Transition */}
                <div className="section-title" style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                  <span>MOTION & TRANSITION</span>
                  <button
                    className="pill"
                    style={{ cursor: "pointer" }}
                    onClick={() => setTab("fx")}
                  >
                    全部 ({motions.length + transitions.length})
                  </button>
                </div>
                <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6, marginBottom: 8 }}>
                  <div className="field" style={{ marginBottom: 0 }}>
                    <div className="field-row"><span>运镜</span></div>
                    <select
                      value={clipMotion?.preset ?? "none"}
                      onChange={(e) => {
                        const p = e.target.value as MotionPreset;
                        onSetMotion(
                          selectedClip.id,
                          p === "none"
                            ? null
                            : {
                                preset: p,
                                intensity: clipMotion?.intensity ?? 1.0,
                                speed: clipMotion?.speed ?? 1.0,
                              }
                        );
                      }}
                    >
                      <option value="none">无运镜</option>
                      {motions.map((m) => (
                        <option key={m.id} value={m.id}>
                          {m.name}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div className="field" style={{ marginBottom: 0 }}>
                    <div className="field-row"><span>入场转场</span></div>
                    <select
                      value={selectedClip.transitionIn?.kind ?? "none"}
                      onChange={(e) => {
                        const k = e.target.value;
                        onSetTransition(
                          selectedClip.id,
                          k === "none"
                            ? null
                            : {
                                kind: k as TransitionKind,
                                duration: selectedClip.transitionIn?.duration ?? 0.55,
                              }
                        );
                      }}
                    >
                      <option value="none">无转场</option>
                      {transitions.map((t) => (
                        <option key={t.id} value={t.id}>
                          {t.name}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>

                {/* VISUAL TRANSFORM + ZOOM MOVES + MASK */}
                <div className="section-title" style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                  <span style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                    <ZoomIn size={11} /> TRANSFORM · 缩放与画中画
                  </span>
                  <button
                    className="pill"
                    style={{ cursor: "pointer" }}
                    onClick={() => {
                      onSetTransform(selectedClip.id, null);
                      onSetMask(selectedClip.id, null);
                    }}
                  >
                    复位
                  </button>
                </div>

                {/* Quick PiP presets */}
                <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: 5, marginBottom: 8 }}>
                  <button
                    className="look-chip"
                    onClick={() => {
                      onSetTransform(selectedClip.id, null);
                      onSetMask(selectedClip.id, null);
                    }}
                  >
                    满屏
                  </button>
                  <button
                    className="look-chip"
                    onClick={() => {
                      onSetTransform(selectedClip.id, { ...tf, scale: 0.34, x: 0.3, y: 0.28, rotation: 0 });
                      onSetMask(selectedClip.id, { ...DEFAULT_MASK, enabled: true, shape: "rounded", cornerRadius: 30, borderWidth: 4, shadow: true });
                    }}
                  >
                    右下画中画
                  </button>
                  <button
                    className="look-chip"
                    onClick={() => {
                      onSetTransform(selectedClip.id, { ...tf, scale: 0.32, x: 0.32, y: 0.28, rotation: 0 });
                      onSetMask(selectedClip.id, { ...DEFAULT_MASK, enabled: true, shape: "circle", borderWidth: 6, shadow: true });
                    }}
                  >
                    圆形头像
                  </button>
                </div>

                <div className="field">
                  <div className="field-row">
                    <span>缩放 Scale</span>
                    <span className="tabular">{Math.round(tf.scale * 100)}%</span>
                  </div>
                  <input
                    type="range"
                    min={0.15}
                    max={3.0}
                    step={0.02}
                    value={tf.scale}
                    onChange={(e) =>
                      onSetTransform(selectedClip.id, { ...tf, scale: Number(e.target.value) })
                    }
                  />
                </div>
                <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>
                  <div className="field">
                    <div className="field-row">
                      <span>水平 X</span>
                      <span className="tabular">{Math.round(tf.x * 100)}%</span>
                    </div>
                    <input
                      type="range"
                      min={-0.6}
                      max={0.6}
                      step={0.01}
                      value={tf.x}
                      onChange={(e) =>
                        onSetTransform(selectedClip.id, { ...tf, x: Number(e.target.value) })
                      }
                    />
                  </div>
                  <div className="field">
                    <div className="field-row">
                      <span>垂直 Y</span>
                      <span className="tabular">{Math.round(tf.y * 100)}%</span>
                    </div>
                    <input
                      type="range"
                      min={-0.6}
                      max={0.6}
                      step={0.01}
                      value={tf.y}
                      onChange={(e) =>
                        onSetTransform(selectedClip.id, { ...tf, y: Number(e.target.value) })
                      }
                    />
                  </div>
                </div>

                {/* Smooth Animated ZoomMove Builder */}
                <div
                  style={{
                    background: "var(--bg-surface)",
                    border: "1px solid var(--border)",
                    borderRadius: 7,
                    padding: 8,
                    marginBottom: 10,
                  }}
                >
                  <div style={{ fontSize: 11, fontWeight: 600, color: "#e4e4e7", marginBottom: 6 }}>
                    平滑推拉放大关键帧 (Zoom Move)
                  </div>
                  <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6, marginBottom: 6 }}>
                    <div>
                      <div className="field-row">
                        <span>倍率</span>
                        <span className="tabular">{zoomScale.toFixed(1)}x</span>
                      </div>
                      <input
                        type="range"
                        min={1.2}
                        max={3.0}
                        step={0.1}
                        value={zoomScale}
                        onChange={(e) => setZoomScale(Number(e.target.value))}
                      />
                    </div>
                    <div>
                      <div className="field-row">
                        <span>持续</span>
                        <span className="tabular">{zoomDur.toFixed(1)}s</span>
                      </div>
                      <input
                        type="range"
                        min={0.6}
                        max={8.0}
                        step={0.2}
                        value={zoomDur}
                        onChange={(e) => setZoomDur(Number(e.target.value))}
                      />
                    </div>
                  </div>
                  <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6, marginBottom: 6 }}>
                    <span className="tabular" style={{ fontSize: 10.5, color: "var(--text-secondary)" }}>
                      焦点 ({Math.round(zoomFocus.x * 100)}%, {Math.round(zoomFocus.y * 100)}%)
                    </span>
                    <button
                      className={`btn ${pickingFocus ? "btn-primary" : ""}`}
                      style={{ padding: "3px 8px", fontSize: 11 }}
                      onClick={() => onSetPickingFocus(!pickingFocus)}
                    >
                      <Crosshair size={11} />
                      <span>{pickingFocus ? "正在取点..." : "点击画面取焦"}</span>
                    </button>
                  </div>
                  <button
                    className="btn btn-primary"
                    style={{ width: "100%", justifyContent: "center", padding: "5px 8px", fontSize: 11.5 }}
                    onClick={() => {
                      const relStart = Math.max(
                        0,
                        Math.min(selectedClip.duration - 0.5, playhead - selectedClip.start)
                      );
                      onAddZoom(
                        selectedClip.id,
                        relStart,
                        zoomDur,
                        zoomScale,
                        zoomFocus.x,
                        zoomFocus.y,
                        0.45
                      );
                      onSetPickingFocus(false);
                    }}
                  >
                    + 在播放头添加平滑放大
                  </button>

                  {tf.zoomMoves.length > 0 && (
                    <div style={{ marginTop: 7, display: "flex", flexDirection: "column", gap: 4 }}>
                      {tf.zoomMoves.map((z) => (
                        <div
                          key={z.id}
                          style={{
                            display: "flex",
                            justifyContent: "space-between",
                            alignItems: "center",
                            fontSize: 10.5,
                            background: "#0d0d10",
                            padding: "4px 6px",
                            borderRadius: 4,
                          }}
                        >
                          <span className="tabular">
                            {z.start.toFixed(1)}s · {z.scale.toFixed(1)}x · {z.duration.toFixed(1)}s
                          </span>
                          <button
                            className="btn-icon"
                            style={{ width: 20, height: 20 }}
                            onClick={() => onRemoveZoom(selectedClip.id, z.id)}
                          >
                            <Trash2 size={10} />
                          </button>
                        </div>
                      ))}
                    </div>
                  )}
                </div>

                {/* Mask Shape */}
                <div className="section-title">MASK · 遮罩形状</div>
                <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: 4, marginBottom: 8 }}>
                  {(
                    [
                      { k: "off", l: "无" },
                      { k: "rect", l: "矩形" },
                      { k: "rounded", l: "圆角" },
                      { k: "circle", l: "圆形" },
                    ] as const
                  ).map((opt) => {
                    const active = opt.k === "off" ? !mask.enabled : mask.enabled && mask.shape === opt.k;
                    return (
                      <button
                        key={opt.k}
                        className={`look-chip ${active ? "active" : ""}`}
                        onClick={() =>
                          opt.k === "off"
                            ? onSetMask(selectedClip.id, null)
                            : onSetMask(selectedClip.id, {
                                ...mask,
                                enabled: true,
                                shape: opt.k as MaskShape,
                              })
                        }
                      >
                        {opt.l}
                      </button>
                    );
                  })}
                </div>
              </>
            )}

            {/* Speed */}
            {(selectedClip.kind === "video" || selectedClip.kind === "audio") && (
              <>
                <div className="section-title">SPEED · 变速</div>
                <div style={{ display: "flex", gap: 4, marginBottom: 8 }}>
                  {[0.5, 1, 1.5, 2, 4].map((sp) => (
                    <button
                      key={sp}
                      className={`look-chip ${Math.abs(selectedClip.speed - sp) < 0.05 ? "active" : ""}`}
                      style={{ flex: 1 }}
                      onClick={() => onSetSpeed(selectedClip.id, sp)}
                    >
                      {sp}x
                    </button>
                  ))}
                </div>
              </>
            )}

            {/* Audio Controls + Silence Removal + Auto-Ducking */}
            {selectedClip.kind === "audio" && (
              <>
                <div className="section-title">AUDIO · 音量与混音</div>
                <div className="field">
                  <div className="field-row">
                    <span>音量增益</span>
                    <span className="tabular">{selectedClip.gainDb.toFixed(1)} dB</span>
                  </div>
                  <input
                    type="range"
                    min={-40}
                    max={12}
                    step={0.5}
                    value={selectedClip.gainDb}
                    onChange={(e) =>
                      onSetAudio(selectedClip.id, Number(e.target.value), undefined, undefined)
                    }
                  />
                </div>

                <button
                  className="btn"
                  style={{ width: "100%", justifyContent: "center", marginBottom: 10 }}
                  onClick={() => onCutSilences(selectedClip.id)}
                >
                  <Scissors size={13} />
                  <span>一键检测并剪除静音气口</span>
                </button>

                {selectedTrack && (
                  <div
                    style={{
                      background: "var(--bg-surface)",
                      border: "1px solid var(--border)",
                      borderRadius: 7,
                      padding: 8,
                      marginBottom: 10,
                    }}
                  >
                    <div style={{ fontSize: 11, fontWeight: 600, marginBottom: 6 }}>
                      BGM 自动闪避 ({selectedTrack.name})
                    </div>
                    <div className="field" style={{ marginBottom: 6 }}>
                      <select
                        value={selectedTrack.duckUnder || ""}
                        onChange={(e) =>
                          onSetTrackDucking(
                            selectedTrack.id,
                            e.target.value || null,
                            selectedTrack.duckDb
                          )
                        }
                      >
                        <option value="">关闭闪避</option>
                        {audioTracks
                          .filter((t) => t.id !== selectedTrack.id)
                          .map((t) => (
                            <option key={t.id} value={t.id}>
                              当 {t.name} 说话时自动压低本轨
                            </option>
                          ))}
                      </select>
                    </div>
                    {selectedTrack.duckUnder && (
                      <div className="field" style={{ marginBottom: 0 }}>
                        <div className="field-row">
                          <span>压低幅度</span>
                          <span className="tabular">{selectedTrack.duckDb.toFixed(0)} dB</span>
                        </div>
                        <input
                          type="range"
                          min={-24}
                          max={-4}
                          step={1}
                          value={selectedTrack.duckDb}
                          onChange={(e) =>
                            onSetTrackDucking(
                              selectedTrack.id,
                              selectedTrack.duckUnder ?? null,
                              Number(e.target.value)
                            )
                          }
                        />
                      </div>
                    )}
                  </div>
                )}
              </>
            )}

            {/* Text Title Style + Animations */}
            {selectedClip.kind === "text" && (
              <>
                <div className="section-title">文字内容与动效</div>
                <div className="field">
                  <input
                    type="text"
                    value={textStyle.text}
                    onChange={(e) =>
                      onSetTitleStyle(selectedClip.id, { ...textStyle, text: e.target.value })
                    }
                  />
                </div>
                <div className="field">
                  <div className="field-row">
                    <span>标题字体 ({fonts.length})</span>
                    <span style={{ display: "inline-flex", gap: 4 }}>
                      <button
                        className="btn-icon"
                        style={{ width: 20, height: 20 }}
                        title="打开开源字体目录 (支持拖入自定义 .ttf/.otf)"
                        onClick={onOpenFontsFolder}
                      >
                        <FolderOpen size={11} />
                      </button>
                      <button
                        className="btn-icon"
                        style={{ width: 20, height: 20 }}
                        title="刷新字体"
                        onClick={onRefreshFonts}
                      >
                        <RefreshCw size={11} />
                      </button>
                    </span>
                  </div>
                  <select
                    value={textStyle.fontId || ""}
                    onChange={(e) =>
                      onSetTitleStyle(selectedClip.id, {
                        ...textStyle,
                        fontId: e.target.value || null,
                      })
                    }
                  >
                    <option value="">默认 (微软雅黑 Bold)</option>
                    {customFonts.length > 0 && (
                      <optgroup label="✨ SIL OFL 免费商用开源字体">
                        {customFonts.map((f) => (
                          <option key={f.id} value={f.id}>
                            {f.name} · [{f.category}]
                          </option>
                        ))}
                      </optgroup>
                    )}
                    {systemFonts.length > 0 && (
                      <optgroup label="💻 系统内置中英文字体">
                        {systemFonts.map((f) => (
                          <option key={f.id} value={f.id}>
                            {f.name} · [{f.category}]
                          </option>
                        ))}
                      </optgroup>
                    )}
                  </select>
                </div>
                <div className="field">
                  <div className="field-row"><span>入场动效 (Animation)</span></div>
                  <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: 4 }}>
                    {ANIM_OPTIONS.map((o) => (
                      <button
                        key={o.v}
                        className={`look-chip ${textStyle.animation === o.v ? "active" : ""}`}
                        onClick={() =>
                          onSetTitleStyle(selectedClip.id, { ...textStyle, animation: o.v })
                        }
                      >
                        {o.l}
                      </button>
                    ))}
                  </div>
                </div>
                <div className="field">
                  <div className="field-row">
                    <span>字号</span>
                    <span className="tabular">{Math.round(textStyle.fontSize)}px</span>
                  </div>
                  <input
                    type="range"
                    min={24}
                    max={180}
                    value={textStyle.fontSize}
                    onChange={(e) =>
                      onSetTitleStyle(selectedClip.id, {
                        ...textStyle,
                        fontSize: Number(e.target.value),
                      })
                    }
                  />
                </div>
                <div className="field">
                  <div className="field-row">
                    <span>垂直位置 Y</span>
                    <span className="tabular">{Math.round(textStyle.y * 100)}%</span>
                  </div>
                  <input
                    type="range"
                    min={0.1}
                    max={0.92}
                    step={0.01}
                    value={textStyle.y}
                    onChange={(e) =>
                      onSetTitleStyle(selectedClip.id, { ...textStyle, y: Number(e.target.value) })
                    }
                  />
                </div>
                <div className="field-row" style={{ marginBottom: 8 }}>
                  <label style={{ display: "flex", alignItems: "center", gap: 6, cursor: "pointer" }}>
                    <input
                      type="checkbox"
                      checked={textStyle.bgBox}
                      onChange={(e) =>
                        onSetTitleStyle(selectedClip.id, { ...textStyle, bgBox: e.target.checked })
                      }
                    />
                    文字背景底条
                  </label>
                  <input
                    type="color"
                    value={textStyle.color}
                    onChange={(e) =>
                      onSetTitleStyle(selectedClip.id, { ...textStyle, color: e.target.value })
                    }
                    style={{ width: 36, height: 20, padding: 0, border: "none", background: "none" }}
                  />
                </div>
              </>
            )}
          </div>
        )}
      </div>
    </div>
  );
};
