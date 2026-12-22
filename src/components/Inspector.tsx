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
  TranscribeRequest,
  TtsRequest,
  VoiceInfo,
  WhisperInfo,
} from "../types";
import { useI18n } from "../i18n";
import { ReframeControls } from "./Reframe";

interface InspectorProps {
  project: Project;
  sceneEditor?: React.ReactNode;
  beatEditor?: React.ReactNode;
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
  whisper?: WhisperInfo;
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
  onExportSrt: () => void;
  onGenerateVoiceover: (req: TtsRequest) => Promise<void>;
  onTranscribeCaptions: (req: TranscribeRequest) => Promise<void>;
  onRefreshWhisper: () => void;
  onOpenWhisperFolder: () => void;
  onSetSequence: (width: number, height: number, fps: number, name: string) => void;
  onSeek: (t: number) => void;
  agentCursorsEnabled?: boolean;
  activeAgentCount?: number;
  onToggleAgentCursors?: () => void;
  onRunSwarmDemo?: () => void;
}

/** Interactive Pro Color Wheel (Editroom / DaVinci style) */
const ColorWheel: React.FC<{
  label: string;
  tooltip: string;
  nx: number; // -1 .. 1
  ny: number; // -1 .. 1
  onChange: (nx: number, ny: number) => void;
  onReset: () => void;
}> = ({ label, tooltip, nx, ny, onChange, onReset }) => {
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
        title={tooltip}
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
  sceneEditor,
  beatEditor,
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
  whisper,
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
  onExportSrt,
  onGenerateVoiceover,
  onTranscribeCaptions,
  onRefreshWhisper,
  onOpenWhisperFolder,
  onSetSequence,
  onSeek,
  agentCursorsEnabled = true,
  activeAgentCount = 0,
  onToggleAgentCursors,
  onRunSwarmDemo,
}) => {
  const {
    t,
    trMotion,
    trMotionDesc,
    trTransition,
    trSfx,
    trSfxDesc,
    trLookDesc,
    trCategory,
  } = useI18n();
  const animOptions = useMemo<Array<{ v: TextAnimation; l: string }>>(
    () => [
      { v: "none", l: t.animNone },
      { v: "fade", l: t.animFade },
      { v: "pop", l: t.animPop },
      { v: "slideUp", l: t.animSlideUp },
      { v: "slideLeft", l: t.animSlideLeft },
      { v: "typewriter", l: t.animTypewriter },
    ],
    [t]
  );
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

  // Optional local whisper.cpp auto-caption state
  const [whisperLang, setWhisperLang] = useState<string>("auto");
  const [whisperModel, setWhisperModel] = useState<string>("");
  const [whisperReplace, setWhisperReplace] = useState<boolean>(false);
  const [transcribing, setTranscribing] = useState<boolean>(false);
  const [whisperCmdCopied, setWhisperCmdCopied] = useState<boolean>(false);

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
  const resetPlacement = () => {
    if (!selectedClip) return;
    onSetTransform(selectedClip.id, tf.reframe ? { ...DEFAULT_TRANSFORM, reframe: tf.reframe } : null);
    onSetMask(selectedClip.id, null);
  };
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
            <Sliders size={11} /> {t.tabInspector}
          </button>
          <button
            className={`tab-btn ${tab === "fx" ? "active" : ""}`}
            onClick={() => setTab("fx")}
          >
            <Wand2 size={11} /> {t.tabFx}
          </button>
          <button
            className={`tab-btn ${tab === "voice" ? "active" : ""}`}
            onClick={() => setTab("voice")}
          >
            <Mic size={11} /> {t.tabVoice}
          </button>
          <button
            className={`tab-btn ${tab === "mcp" ? "active" : ""}`}
            onClick={() => setTab("mcp")}
          >
            <Bot size={11} /> {t.tabMcp}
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
                {t.fxMotionTab(motions.length)}
              </button>
              <button
                className={`look-chip ${fxSubTab === "transition" ? "active" : ""}`}
                onClick={() => setFxSubTab("transition")}
              >
                {t.fxTransitionTab(transitions.length)}
              </button>
              <button
                className={`look-chip ${fxSubTab === "sfx" ? "active" : ""}`}
                onClick={() => setFxSubTab("sfx")}
              >
                {t.fxSfxTab(sfxCatalog.length)}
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
                    {t.selectVisualClipFirst}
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
                      <span style={{ fontSize: 11, fontWeight: 600, color: "#e4e4e7", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                        {t.currentClip}: {selectedClip?.name}
                      </span>
                      {clipMotion && (
                        <button
                          className="pill"
                          style={{ cursor: "pointer", flexShrink: 0 }}
                          onClick={() => onSetMotion(selectedClip!.id, null)}
                        >
                          {t.clearMotion}
                        </button>
                      )}
                    </div>
                    {clipMotion && (
                      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>
                        <div className="field" style={{ marginBottom: 0 }}>
                          <div className="field-row">
                            <span>{t.motionIntensity}</span>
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
                            <span>{t.motionSpeed}</span>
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
                    <div className="section-title" style={{ marginTop: 4 }}>{trCategory(cat)}</div>
                    <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 5 }}>
                      {list.map((m) => {
                        const active = clipMotion?.preset === m.id;
                        const dispName = trMotion(m.id, m.name);
                        const dispDesc = trMotionDesc(m.id, m.description);
                        return (
                          <button
                            key={m.id}
                            className={`look-chip ${active ? "active" : ""}`}
                            title={dispDesc}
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
                            <div style={{ fontWeight: 600, fontSize: 11.5 }}>{dispName}</div>
                            <div
                              style={{
                                fontSize: 9.5,
                                color: active ? "#e4e4e7" : "var(--text-muted)",
                                whiteSpace: "nowrap",
                                overflow: "hidden",
                                textOverflow: "ellipsis",
                              }}
                            >
                              {dispDesc}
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
                    {t.selectVisualForTransition}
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
                      <span style={{ fontSize: 11, fontWeight: 600, color: "#e4e4e7", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                        {t.entryTransition}: {selectedClip?.name}
                      </span>
                      {selectedClip?.transitionIn && (
                        <button
                          className="pill"
                          style={{ cursor: "pointer", flexShrink: 0 }}
                          onClick={() => onSetTransition(selectedClip.id, null)}
                        >
                          {t.clearTransition}
                        </button>
                      )}
                    </div>
                    <div className="field" style={{ marginBottom: 0 }}>
                      <div className="field-row">
                        <span>{t.transitionDur}</span>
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
                    <div className="section-title" style={{ marginTop: 4 }}>{trCategory(cat)}</div>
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
                            {trTransition(tr.id, tr.name)}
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
                  <span>{t.sfxBanner(playhead.toFixed(1))}</span>
                </div>

                {sfxGroups.map(([cat, list]) => (
                  <div key={cat} style={{ marginBottom: 10 }}>
                    <div className="section-title" style={{ marginTop: 4 }}>{trCategory(cat)}</div>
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
                                <span style={{ fontSize: 11.5, fontWeight: 600 }}>{trSfx(s.id, s.name)}</span>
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
                                {trSfxDesc(s.id, s.description)}
                              </div>
                            </div>
                            <div style={{ display: "flex", alignItems: "center", gap: 4, flexShrink: 0 }}>
                              <button
                                className="btn-icon"
                                title={isPlaying ? t.sfxStop : t.sfxAudition}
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
                                title={t.sfxPlaceTitle}
                                onClick={() => handleInsertSfx(s.id)}
                              >
                                <Plus size={10} />
                                {isAdding ? "..." : t.sfxPlace}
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
          <div data-agent-target="inspector-voice">
            <div className="section-title">{t.ttsStudioTitle}</div>
            <div className="field">
              <textarea
                rows={4}
                placeholder={t.ttsPlaceholder}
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
                  <span>{t.ttsVoice}</span>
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
                  <span>{t.ttsTrack}</span>
                </div>
                <select value={ttsTrack} onChange={(e) => setTtsTrack(e.target.value)}>
                  {audioTracks.map((tr) => (
                    <option key={tr.id} value={tr.name}>
                      {tr.name}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            <div className="field">
              <div className="field-row">
                <span>{t.ttsSpeed}</span>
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
              {t.ttsAutoCap}
            </label>

            <button
              className="btn btn-primary"
              style={{ width: "100%", justifyContent: "center", padding: "7px 10px" }}
              disabled={ttsBusy || !ttsText.trim()}
              onClick={submitVoiceover}
            >
              <Mic size={13} />
              <span>{ttsBusy ? t.ttsGenerating : t.ttsSubmit}</span>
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
              {showCustomTts ? t.ttsCustomCollapse : t.ttsCustomExpand}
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
                  <div className="field-row"><span>{t.ttsEndpoint}</span></div>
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
                    placeholder={t.ttsModel}
                    value={apiModel}
                    onChange={(e) => setApiModel(e.target.value)}
                  />
                  <input
                    type="text"
                    placeholder={t.ttsApiKey}
                    value={apiKey}
                    onChange={(e) => setApiKey(e.target.value)}
                  />
                </div>
              </div>
            )}

            {/* Optional Local Whisper.cpp 1-Click Auto-Subtitle */}
            <div className="section-title" style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 4 }}>
              <span style={{ display: "inline-flex", alignItems: "center", gap: 5 }}>
                <Mic size={12} /> {t.whisperTitle}
              </span>
              <span style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                <button
                  className="btn-icon"
                  style={{ width: 20, height: 20 }}
                  title={t.whisperOpenDir}
                  onClick={onOpenWhisperFolder}
                >
                  <FolderOpen size={11} />
                </button>
                <button
                  className="btn-icon"
                  style={{ width: 20, height: 20 }}
                  title={t.whisperRefresh}
                  onClick={onRefreshWhisper}
                >
                  <RefreshCw size={11} />
                </button>
              </span>
            </div>

            <div
              style={{
                padding: 10,
                borderRadius: 8,
                background: "var(--bg-surface)",
                border: "1px solid var(--border)",
                marginBottom: 14,
                display: "flex",
                flexDirection: "column",
                gap: 8,
              }}
            >
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                <span className="pill tabular" style={{ fontSize: 10 }}>
                  <span
                    style={{
                      width: 6,
                      height: 6,
                      borderRadius: 999,
                      background: whisper?.ready ? "#34d399" : "#71717a",
                    }}
                  />
                  {whisper?.ready
                    ? t.whisperReadyBadge(whisper.models.length)
                    : t.whisperOptionalBadge}
                </span>
                {selectedClip && (selectedClip.kind === "video" || selectedClip.kind === "audio") && (
                  <span style={{ fontSize: 10, color: "var(--text-muted)", maxWidth: 130, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                    {selectedClip.name}
                  </span>
                )}
              </div>

              {whisper?.ready ? (
                <>
                  <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6 }}>
                    <select
                      value={whisperModel || whisper.models[0]?.name || ""}
                      onChange={(e) => setWhisperModel(e.target.value)}
                    >
                      {whisper.models.map((m) => (
                        <option key={m.name} value={m.name}>
                          {m.name} ({m.sizeMb} MB)
                        </option>
                      ))}
                    </select>
                    <select value={whisperLang} onChange={(e) => setWhisperLang(e.target.value)}>
                      <option value="auto">{t.whisperLangAuto}</option>
                      <option value="zh">{t.whisperLangZh}</option>
                      <option value="en">{t.whisperLangEn}</option>
                      <option value="ja">{t.whisperLangJa}</option>
                    </select>
                  </div>
                  <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 11, color: "var(--text-secondary)", cursor: "pointer" }}>
                    <input
                      type="checkbox"
                      checked={whisperReplace}
                      onChange={(e) => setWhisperReplace(e.target.checked)}
                    />
                    <span>{t.whisperReplaceCc}</span>
                  </label>
                  <button
                    className="btn btn-primary"
                    style={{ width: "100%", justifyContent: "center" }}
                    disabled={transcribing || (project.clips.length === 0 && project.assets.length === 0)}
                    onClick={async () => {
                      setTranscribing(true);
                      try {
                        const targetClipId =
                          selectedClip && (selectedClip.kind === "video" || selectedClip.kind === "audio")
                            ? selectedClip.id
                            : null;
                        await onTranscribeCaptions({
                          clipId: targetClipId,
                          language: whisperLang,
                          model: whisperModel || whisper.models[0]?.name || null,
                          replaceExisting: whisperReplace,
                        });
                      } finally {
                        setTranscribing(false);
                      }
                    }}
                  >
                    <Sparkles size={12} />
                    <span>{transcribing ? t.whisperRunning : t.whisperRunBtn}</span>
                  </button>
                </>
              ) : (
                <>
                  <div style={{ fontSize: 10.5, color: "var(--text-secondary)", lineHeight: 1.5 }}>
                    {t.whisperSetupDesc}
                  </div>
                  <button
                    className="btn"
                    style={{ width: "100%", justifyContent: "center", fontSize: 11 }}
                    onClick={() => {
                      navigator.clipboard
                        .writeText("powershell -ExecutionPolicy Bypass -File .\\scripts\\download-whisper.ps1 -Model base")
                        .catch(() => {});
                      setWhisperCmdCopied(true);
                      setTimeout(() => setWhisperCmdCopied(false), 2000);
                    }}
                  >
                    {whisperCmdCopied ? <Check size={11.5} color="#34d399" /> : <Copy size={11.5} />}
                    <span>{whisperCmdCopied ? t.whisperCopiedInstall : t.whisperCopyInstall}</span>
                  </button>
                </>
              )}
            </div>

            {/* Captions Style & Quick Manager */}
            <div className="section-title" style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 4 }}>
              <span style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                <Captions size={12} /> {t.ccTrackTitle(project.captions.length)}
              </span>
              <span style={{ display: "inline-flex", gap: 4 }}>
                <button className="pill" style={{ cursor: "pointer" }} onClick={onImportSrt}>
                  {t.importSrtShort}
                </button>
                <button
                  className="pill"
                  style={{ cursor: "pointer" }}
                  disabled={project.captions.length === 0}
                  onClick={onExportSrt}
                >
                  {t.exportSrtShort}
                </button>
              </span>
            </div>

            <div className="field">
              <div className="field-row">
                <span>{t.captionFont(fonts.length)}</span>
                <span style={{ display: "inline-flex", gap: 4 }}>
                  <button
                    className="btn-icon"
                    style={{ width: 20, height: 20 }}
                    title={t.openFontsDir}
                    onClick={onOpenFontsFolder}
                  >
                    <FolderOpen size={11} />
                  </button>
                  <button
                    className="btn-icon"
                    style={{ width: 20, height: 20 }}
                    title={t.refreshFonts}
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
                <option value="">{t.defaultFont}</option>
                {customFonts.length > 0 && (
                  <optgroup label={t.oflFontsGroup}>
                    {customFonts.map((f) => (
                      <option key={f.id} value={f.id}>
                        {f.name} · [{trCategory(f.category)}]
                      </option>
                    ))}
                  </optgroup>
                )}
                {systemFonts.length > 0 && (
                  <optgroup label={t.sysFontsGroup}>
                    {systemFonts.map((f) => (
                      <option key={f.id} value={f.id}>
                        {f.name} · [{trCategory(f.category)}]
                      </option>
                    ))}
                  </optgroup>
                )}
              </select>
            </div>

            <div className="field">
              <div className="field-row">
                <span>{t.captionAnim}</span>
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
                {animOptions.filter((o) => o.v !== "typewriter").map((o) => (
                  <option key={o.v} value={o.v}>
                    {o.l}
                  </option>
                ))}
              </select>
            </div>

            <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>
              <div className="field">
                <div className="field-row">
                  <span>{t.fontSize}</span>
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
                  <span>{t.posY}</span>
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
                <span>{t.bgOpacity}</span>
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
                      <div className="tabular" style={{ fontSize: 10, color: "#a1a1aa" }}>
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
            <div className="section-title">{t.mcpServiceTitle}</div>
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
                <span className="pill ok">{t.mcpListening}</span>
                <span className="tabular" style={{ fontSize: 11, color: "var(--text-secondary)" }}>
                  {t.mcpToolsCount(runtime.mcpToolCount)}
                </span>
              </div>
              <div className="tabular" style={{ fontSize: 11.5, color: "#e4e4e7", wordBreak: "break-all" }}>
                {runtime.mcpEndpoint}
              </div>
              <p style={{ fontSize: 11, color: "var(--text-secondary)", marginTop: 6, lineHeight: 1.5 }}>
                {t.mcpDesc(fonts.length)}
              </p>
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6, marginTop: 8 }}>
                <button
                  className="btn"
                  style={{ justifyContent: "center" }}
                  onClick={copyMcpConfig}
                >
                  {copied ? <Check size={12} color="#22c55e" /> : <Copy size={12} />}
                  <span>{copied ? t.copiedMcpCfg : t.copyMcpCfg}</span>
                </button>
                {onRunSwarmDemo && (
                  <button
                    className="btn btn-primary"
                    style={{ justifyContent: "center" }}
                    onClick={onRunSwarmDemo}
                  >
                    <Sparkles size={12} />
                    <span>{t.swarmDemoBtn}</span>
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
                  <span>{t.liveCursorsLabel(activeAgentCount)}</span>
                  <button
                    className={`look-chip ${agentCursorsEnabled ? "active" : ""}`}
                    style={{ padding: "2px 10px" }}
                    onClick={onToggleAgentCursors}
                  >
                    {agentCursorsEnabled ? t.enabled : t.hidden}
                  </button>
                </div>
              )}
            </div>

            <div className="section-title">{t.mcpLogsTitle(mcpLogs.length)}</div>
            {mcpLogs.length === 0 ? (
              <div style={{ fontSize: 11.5, color: "var(--text-muted)", padding: "8px 0" }}>
                {t.mcpLogsEmpty}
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
        {tab === "inspector" && beatEditor}
        {tab === "inspector" && !beatEditor && selectedCaption && (
          <div>
            <div className="section-title">{t.selectedCaptionTitle}</div>
            <div className="field">
              <div className="field-row"><span>{t.captionTextLabel}</span></div>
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
                <div className="field-row"><span>{t.startTime}</span></div>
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
                <div className="field-row"><span>{t.endTime}</span></div>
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
              <Trash2 size={13} /> {t.deleteCaptionBtn}
            </button>
          </div>
        )}

        {tab === "inspector" && !beatEditor && !selectedCaption && !selectedClip && (
          <div>
            <div className="section-title">{t.seqSettings}</div>
            <div className="field">
              <div className="field-row"><span>{t.projectName}</span></div>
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
                <span>{t.aspectPreset}</span>
                <span className="tabular">{project.width}×{project.height}</span>
              </div>
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6 }}>
                {[
                  { label: t.preset1080p, w: 1920, h: 1080 },
                  { label: t.preset4k, w: 3840, h: 2160 },
                  { label: t.preset916, w: 1080, h: 1920 },
                  { label: t.shapePortrait34, w: 1080, h: 1440 },
                  { label: t.shapeClassic43, w: 1440, h: 1080 },
                  { label: t.preset11, w: 1080, h: 1080 },
                ].map((p) => (
                  <button
                    key={`${p.w}x${p.h}`}
                    className={`look-chip ${project.width === p.w && project.height === p.h ? "active" : ""}`}
                    onClick={() => onSetSequence(p.w, p.h, project.fps, project.name)}
                  >
                    {p.label}
                  </button>
                ))}
              </div>
            </div>

            <div className="field">
              <div className="field-row"><span>{t.fpsLabel}</span></div>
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
              {t.emptyInspectorTip}
            </div>
          </div>
        )}

        {tab === "inspector" && !beatEditor && !selectedCaption && selectedClip && (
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

            {sceneEditor}
            {!selectedClip.sceneId && (selectedClip.kind === "video" || selectedClip.kind === "image") && (
              <ReframeControls project={project} clip={selectedClip} apply={onSetTransform} />
            )}

            {/* FADE (Editroom-style top section) */}
            <div className="section-title">{t.fadeSection}</div>
            <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 10 }}>
              <div className="field">
                <div className="field-row">
                  <span>{t.fadeIn}</span>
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
                  <span>{t.fadeOut}</span>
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
                  <span>{t.gradeSection}</span>
                  <button
                    className="pill"
                    style={{ cursor: "pointer" }}
                    onClick={() => onSetGrade(selectedClip.id, DEFAULT_GRADE)}
                  >
                    {t.reset}
                  </button>
                </div>

                <div className="color-wheels-row" data-agent-target="inspector-wheels">
                  <ColorWheel
                    label={t.wheelShadows}
                    tooltip={t.colorWheelTooltip(t.wheelShadows)}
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
                    label={t.wheelMidtones}
                    tooltip={t.colorWheelTooltip(t.wheelMidtones)}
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
                    label={t.wheelHighlights}
                    tooltip={t.colorWheelTooltip(t.wheelHighlights)}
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
                  { key: "exposure" as const, label: t.gradeExposure, min: -2, max: 2, step: 0.05 },
                  { key: "contrast" as const, label: t.gradeContrast, min: -50, max: 50, step: 1 },
                  { key: "saturation" as const, label: t.gradeSaturation, min: -100, max: 100, step: 1 },
                  { key: "temperature" as const, label: t.gradeTemp, min: -50, max: 50, step: 1 },
                  { key: "tint" as const, label: t.gradeTint, min: -50, max: 50, step: 1 },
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
                    {t.originalColor}
                  </button>
                  {looks.map((lk) => (
                    <button
                      key={lk.name}
                      className={`look-chip ${grade.look === lk.name ? "active" : ""}`}
                      title={trLookDesc(lk.name, lk.description)}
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
                  <span>{t.motionTrSection}</span>
                  <button
                    className="pill"
                    style={{ cursor: "pointer" }}
                    onClick={() => setTab("fx")}
                  >
                    {t.viewAll(motions.length + transitions.length)}
                  </button>
                </div>
                <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6, marginBottom: 8 }}>
                  <div className="field" style={{ marginBottom: 0 }}>
                    <div className="field-row"><span>{t.motionLabel}</span></div>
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
                      <option value="none">{t.noMotion}</option>
                      {motions.map((m) => (
                        <option key={m.id} value={m.id}>
                          {trMotion(m.id, m.name)}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div className="field" style={{ marginBottom: 0 }}>
                    <div className="field-row"><span>{t.entryTransition}</span></div>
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
                      <option value="none">{t.noTransition}</option>
                      {transitions.map((tr) => (
                        <option key={tr.id} value={tr.id}>
                          {trTransition(tr.id, tr.name)}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>

                {/* VISUAL TRANSFORM + ZOOM MOVES + MASK */}
                <div className="section-title" style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                  <span style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                    <ZoomIn size={11} /> {t.transformSection}
                  </span>
                  <button
                    className="pill"
                    style={{ cursor: "pointer" }}
                    onClick={resetPlacement}
                  >
                    {t.reset}
                  </button>
                </div>

                {/* Quick PiP presets */}
                <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: 5, marginBottom: 8 }}>
                  <button
                    className="look-chip"
                    onClick={resetPlacement}
                  >
                    {t.pipFull}
                  </button>
                  <button
                    className="look-chip"
                    onClick={() => {
                      onSetTransform(selectedClip.id, { ...tf, scale: 0.34, x: 0.3, y: 0.28, rotation: 0 });
                      onSetMask(selectedClip.id, { ...DEFAULT_MASK, enabled: true, shape: "rounded", cornerRadius: 30, borderWidth: 4, shadow: true });
                    }}
                  >
                    {t.pipCorner}
                  </button>
                  <button
                    className="look-chip"
                    onClick={() => {
                      onSetTransform(selectedClip.id, { ...tf, scale: 0.32, x: 0.32, y: 0.28, rotation: 0 });
                      onSetMask(selectedClip.id, { ...DEFAULT_MASK, enabled: true, shape: "circle", borderWidth: 6, shadow: true });
                    }}
                  >
                    {t.pipCircle}
                  </button>
                </div>

                <div className="field">
                  <div className="field-row">
                    <span>{t.scale}</span>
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
                      <span>{t.offsetX}</span>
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
                      <span>{t.offsetY}</span>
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
                    {t.zoomMoveTitle}
                  </div>
                  <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6, marginBottom: 6 }}>
                    <div>
                      <div className="field-row">
                        <span>{t.zoomRatio}</span>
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
                        <span>{t.zoomDur}</span>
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
                      {t.focusPoint(Math.round(zoomFocus.x * 100), Math.round(zoomFocus.y * 100))}
                    </span>
                    <button
                      className={`btn ${pickingFocus ? "btn-primary" : ""}`}
                      style={{ padding: "3px 8px", fontSize: 11 }}
                      onClick={() => onSetPickingFocus(!pickingFocus)}
                    >
                      <Crosshair size={11} />
                      <span>{pickingFocus ? t.pickingFocusBtn : t.pickFocusBtn}</span>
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
                    {t.addZoomAtPlayhead}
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
                <div className="section-title">{t.maskSection}</div>
                <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: 4, marginBottom: 8 }}>
                  {(
                    [
                      { k: "off", l: t.maskOff },
                      { k: "rect", l: t.maskRect },
                      { k: "rounded", l: t.maskRounded },
                      { k: "circle", l: t.maskCircle },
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
            {!selectedClip.sceneId && (selectedClip.kind === "video" || selectedClip.kind === "audio") && (
              <>
                <div className="section-title">{t.speedSection}</div>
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
                <div className="section-title">{t.audioSection}</div>
                <div className="field">
                  <div className="field-row">
                    <span>{t.clipGain}</span>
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
                  <span>{t.cutSilencesBtn}</span>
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
                      {t.bgmDuckingTitle} ({selectedTrack.name})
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
                        <option value="">{t.duckOff}</option>
                        {audioTracks
                          .filter((tr) => tr.id !== selectedTrack.id)
                          .map((tr) => (
                            <option key={tr.id} value={tr.id}>
                              {t.duckWhenSpeaks(tr.name)}
                            </option>
                          ))}
                      </select>
                    </div>
                    {selectedTrack.duckUnder && (
                      <div className="field" style={{ marginBottom: 0 }}>
                        <div className="field-row">
                          <span>{t.duckAmount}</span>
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
                <div className="section-title">{t.titleStyleSection}</div>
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
                    <span>{t.titleFont(fonts.length)}</span>
                    <span style={{ display: "inline-flex", gap: 4 }}>
                      <button
                        className="btn-icon"
                        style={{ width: 20, height: 20 }}
                        title={t.openFontsDir}
                        onClick={onOpenFontsFolder}
                      >
                        <FolderOpen size={11} />
                      </button>
                      <button
                        className="btn-icon"
                        style={{ width: 20, height: 20 }}
                        title={t.refreshFonts}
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
                    <option value="">{t.defaultFont}</option>
                    {customFonts.length > 0 && (
                      <optgroup label={t.oflFontsGroup}>
                        {customFonts.map((f) => (
                          <option key={f.id} value={f.id}>
                            {f.name} · [{trCategory(f.category)}]
                          </option>
                        ))}
                      </optgroup>
                    )}
                    {systemFonts.length > 0 && (
                      <optgroup label={t.sysFontsGroup}>
                        {systemFonts.map((f) => (
                          <option key={f.id} value={f.id}>
                            {f.name} · [{trCategory(f.category)}]
                          </option>
                        ))}
                      </optgroup>
                    )}
                  </select>
                </div>
                <div className="field">
                  <div className="field-row"><span>{t.animLabel}</span></div>
                  <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: 4 }}>
                    {animOptions.map((o) => (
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
                    <span>{t.fontSize}</span>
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
                    <span>{t.posY}</span>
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
                    {t.bgBoxLabel}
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
