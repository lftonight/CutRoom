import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  Copy,
  ExternalLink,
  FilePlus,
  Film,
  FolderOpen,
  Hand,
  History,
  Image as ImageIcon,
  LayoutGrid,
  MousePointer2,
  Music,
  Plus,
  Redo2,
  Save,
  Search,
  Sparkles,
  Undo2,
  Upload,
  X,
} from "lucide-react";
import { useI18n } from "./i18n";
import {
  AgentCursorPayload,
  BEAT_RATE,
  CaptionStyle,
  ClipMask,
  ClipMotion,
  ClipTransform,
  ColorGrade,
  ExportRequest,
  LiveAgentCursor,
  MediaAsset,
  Snapshot,
  StudioOverview,
  TextStyle,
  Track,
  TrackKind,
  Transition,
  TranscribeRequest,
  TtsRequest,
  WhisperInfo,
  formatDurationShort,
} from "./types";
import { PreviewPlayer } from "./components/PreviewPlayer";
import { PendingAssetDrop, Timeline } from "./components/Timeline";
import { Inspector } from "./components/Inspector";
import { BeatEditor } from "./components/BeatEditor";
import { AddMotionScene, SceneInspector } from "./components/MotionScene";
import { ExportModal } from "./components/ExportModal";
import { StudioWall } from "./components/StudioWall";
import { BrandMark } from "./components/BrandMark";
import {
  AgentCursorOverlay,
  buildMultiCursorSwarmDemoSteps,
  resolveAgentCursorTarget,
} from "./components/AgentCursorOverlay";

export default function App() {
  const { lang, setLang, t } = useI18n();
  const pinnedSessionId = useMemo(
    () => new URLSearchParams(window.location.search).get("session") || null,
    []
  );
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const currentSnap = useRef<Snapshot | null>(null);
  const [playhead, setPlayhead] = useState<number>(0);
  const [isPlaying, setIsPlaying] = useState<boolean>(false);
  const [selectedClipId, setSelectedClipId] = useState<string | null>(null);
  const [selectedCaptionId, setSelectedCaptionId] = useState<string | null>(null);
  const [beatId, setBeatId] = useState<string>();
  const [beatClipId, setBeatClipId] = useState<string>();
  const audition = useRef<{ end: number; returnTo: number } | null>(null);
  useEffect(() => {
    setBeatId(undefined);
    audition.current = null;
  }, [snap?.sessionId, snap?.project.id]);
  const [pickingFocus, setPickingFocus] = useState<boolean>(false);
  const [zoomFocus, setZoomFocus] = useState<{ x: number; y: number }>({ x: 0.5, y: 0.5 });
  const [exportOpen, setExportOpen] = useState<boolean>(false);
  const [activeExportJobId, setActiveExportJobId] = useState<string | null>(null);
  const [exportProgressMap, setExportProgressMap] = useState<Record<string, number>>({});
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [mediaSearch, setMediaSearch] = useState<string>("");
  const [inspectorTab, setInspectorTab] = useState<"inspector" | "fx" | "voice" | "mcp">("inspector");
  const [draggingAsset, setDraggingAsset] = useState<{
    asset: MediaAsset;
    x: number;
    y: number;
  } | null>(null);
  const [osDropHover, setOsDropHover] = useState<boolean>(false);
  const [agentCursorsEnabled, setAgentCursorsEnabled] = useState<boolean>(true);
  const [agentCursors, setAgentCursors] = useState<LiveAgentCursor[]>([]);
  const [editingName, setEditingName] = useState<boolean>(false);
  const [draftName, setDraftName] = useState<string>("");
  const [autosaveDismissed, setAutosaveDismissed] = useState<boolean>(false);
  const [wingetCopied, setWingetCopied] = useState<boolean>(false);
  const [studioOverview, setStudioOverview] = useState<StudioOverview | null>(null);
  const [viewMode, setViewMode] = useState<"editor" | "wall">("editor");

  const playheadRef = useRef<number>(0);
  const durationRef = useRef<number>(0);
  const mySessionIdRef = useRef<string>(pinnedSessionId || "default");
  const pendingDropRef = useRef<PendingAssetDrop | null>(null);
  const demoTimersRef = useRef<number[]>([]);
  const refreshTimerRef = useRef<number | null>(null);
  const studioTimerRef = useRef<number | null>(null);

  const flash = useCallback((msg: string) => {
    setStatusMsg(msg);
    setTimeout(() => {
      setStatusMsg((cur) => (cur === msg ? null : cur));
    }, 3000);
  }, []);

  const applySnap = useCallback((s: Snapshot) => {
    currentSnap.current = s;
    setSnap(s);
    durationRef.current = s.duration;
    if (s.playhead > 0 && playheadRef.current === 0) {
      playheadRef.current = s.playhead;
      setPlayhead(s.playhead);
    }
  }, []);

  const refreshStudio = useCallback(async () => {
    try {
      const ov = await invoke<StudioOverview>("list_sessions_cmd");
      setStudioOverview(ov);
    } catch (e) {
      console.error("Failed to fetch studio overview:", e);
    }
  }, []);

  const refresh = useCallback(async () => {
    try {
      const s = await invoke<Snapshot>("get_snapshot", {
        sessionId: pinnedSessionId,
      });
      applySnap(s);
    } catch (e) {
      console.error("Failed to fetch snapshot:", e);
    }
  }, [applySnap, pinnedSessionId]);

  useEffect(() => {
    mySessionIdRef.current =
      pinnedSessionId || studioOverview?.activeSessionId || snap?.sessionId || "default";
  }, [pinnedSessionId, studioOverview?.activeSessionId, snap?.sessionId]);

  // If user interacts with a popped-out window, keep backend active session synced on focus
  useEffect(() => {
    if (!pinnedSessionId) return;
    const onFocus = () => {
      invoke("switch_session_cmd", { sessionId: pinnedSessionId }).catch(() => {});
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [pinnedSessionId]);

  useEffect(() => {
    refresh();
    refreshStudio();
  }, [refresh, refreshStudio]);

  const handleCreateSession = useCallback(async () => {
    try {
      const s = await invoke<Snapshot>("create_session_cmd", {
        name: null,
        agentName: null,
        activate: true,
      });
      applySnap(s);
      setSelectedClipId(null);
      setSelectedCaptionId(null);
      setAgentCursors([]);
      setIsPlaying(false);
      playheadRef.current = 0;
      setPlayhead(0);
      setAutosaveDismissed(false);
      await refreshStudio();
      flash(t.flashSessionCreated(s.project.name));
    } catch (e) {
      console.error("Failed to create session:", e);
    }
  }, [applySnap, refreshStudio, flash, t]);

  const handleSwitchSession = useCallback(
    async (sessionId: string, openEditor = true) => {
      try {
        const s = await invoke<Snapshot>("switch_session_cmd", { sessionId });
        applySnap(s);
        setSelectedClipId(null);
        setSelectedCaptionId(null);
        setAgentCursors([]);
        setIsPlaying(false);
        playheadRef.current = s.playhead || 0;
        setPlayhead(s.playhead || 0);
        setAutosaveDismissed(false);
        if (openEditor) setViewMode("editor");
        await refreshStudio();
      } catch (e) {
        console.error("Failed to switch session:", e);
      }
    },
    [applySnap, refreshStudio]
  );

  const handleCloseSession = useCallback(
    async (sessionId: string) => {
      try {
        const s = await invoke<Snapshot>("close_session_cmd", { sessionId });
        applySnap(s);
        setSelectedClipId(null);
        setSelectedCaptionId(null);
        setAgentCursors([]);
        setIsPlaying(false);
        playheadRef.current = s.playhead || 0;
        setPlayhead(s.playhead || 0);
        await refreshStudio();
        flash(t.flashSessionClosed);
      } catch (e) {
        console.error("Failed to close session:", e);
      }
    },
    [applySnap, refreshStudio, flash, t]
  );

  const handleCancelSessionExport = useCallback(
    async (sessionId: string, jobId: string) => {
      try {
        await invoke<boolean>("cancel_session_export_cmd", { sessionId, jobId });
        await refreshStudio();
        await refresh();
        flash(t.flashExportCancelled);
      } catch (e) {
        console.error("Failed to cancel session export:", e);
      }
    },
    [refreshStudio, refresh, flash, t]
  );

  const handleSetControlMode = useCallback(
    async (sessionId: string, mode: "agent" | "human") => {
      try {
        await invoke<string>("set_session_control_cmd", { sessionId, mode });
        setSnap((prev) => (prev ? { ...prev, controlMode: mode } : prev));
        if (mode === "human") setAgentCursors([]);
        await refreshStudio();
        flash(mode === "human" ? t.flashTookOver : t.flashHandedBack);
      } catch (e) {
        console.error("Failed to toggle session control mode:", e);
      }
    },
    [refreshStudio, flash, t]
  );

  const handlePopOutSession = useCallback(
    async (sessionId: string) => {
      try {
        await invoke<string>("open_session_window_cmd", { sessionId });
        const found = studioOverview?.sessions.find((s) => s.id === sessionId);
        flash(t.flashPoppedOut(found?.title || sessionId));
      } catch (e) {
        console.error("Failed to pop out session window:", e);
      }
    },
    [studioOverview, flash, t]
  );

  // Dynamically register @font-face for all local open-source SIL OFL fonts served by CutRoom HTTP server
  useEffect(() => {
    if (!snap) return;
    const customFonts = snap.fonts.filter((f) => f.isCustom);
    const rules = customFonts
      .map(
        (f) =>
          `@font-face { font-family: "${f.family.replace(/"/g, '\\"')}"; src: url("${snap.runtime.mediaBaseUrl}/font/${encodeURIComponent(f.id)}"); font-display: swap; }`
      )
      .join("\n");
    let styleEl = document.getElementById("cutroom-ofl-fonts") as HTMLStyleElement | null;
    if (!styleEl) {
      styleEl = document.createElement("style");
      styleEl.id = "cutroom-ofl-fonts";
      document.head.appendChild(styleEl);
    }
    styleEl.textContent = rules;
  }, [snap?.fonts, snap?.runtime.mediaBaseUrl]);

  const applyCursorPayload = useCallback((payload: AgentCursorPayload) => {
    if (payload.selectClipId) {
      setSelectedCaptionId(null);
      setSelectedClipId(payload.selectClipId);
    }
    if (
      payload.inspectorTab === "inspector" ||
      payload.inspectorTab === "fx" ||
      payload.inspectorTab === "voice" ||
      payload.inspectorTab === "mcp"
    ) {
      setInspectorTab(payload.inspectorTab);
    }

    const commit = () => {
      const resolved = resolveAgentCursorTarget(payload);
      const now = Date.now();
      const ttl = Math.max(1000, payload.ttlMs || 6500);
      setAgentCursors((prev) => {
        const existing = prev.find((c) => c.agentId === payload.agentId);
        const nextCursor: LiveAgentCursor = {
          agentId: payload.agentId,
          agentName: payload.agentName,
          color: payload.color || "#38BDF8",
          action: payload.action || "",
          x: resolved.x,
          y: resolved.y,
          prevX: existing ? existing.x : resolved.x,
          prevY: existing ? existing.y : resolved.y,
          tetherUntil: now + 850,
          clickSeq: payload.click ? (existing ? existing.clickSeq + 1 : 1) : existing?.clickSeq ?? 0,
          dragging: !!payload.dragging,
          highlightRect: resolved.highlightRect,
          highlightUntil: resolved.highlightRect ? now + 1550 : 0,
          expiresAt: now + ttl,
          updatedAt: now,
        };
        const others = prev.filter((c) => c.agentId !== payload.agentId);
        return [...others, nextCursor];
      });
    };

    // Wait 1 animation frame so freshly added clips/panels exist in DOM before anchoring
    requestAnimationFrame(commit);
  }, []);

  const runMultiCursorDemo = useCallback(() => {
    setAgentCursorsEnabled(true);
    for (const id of demoTimersRef.current) window.clearTimeout(id);
    demoTimersRef.current = [];
    const steps = buildMultiCursorSwarmDemoSteps(lang);
    for (const step of steps) {
      const tid = window.setTimeout(() => {
        for (const c of step.cursors) {
          applyCursorPayload(c);
        }
      }, step.delayMs);
      demoTimersRef.current.push(tid);
    }
    flash(t.flashSwarmDemo);
  }, [applyCursorPayload, flash, lang, t]);

  useEffect(() => {
    return () => {
      for (const id of demoTimersRef.current) window.clearTimeout(id);
    };
  }, []);

  // Periodic sweep to fade out and prune expired agent cursors
  useEffect(() => {
    if (agentCursors.length === 0) return;
    const iv = window.setInterval(() => {
      const now = Date.now();
      setAgentCursors((prev) => prev.filter((c) => c.expiresAt > now));
    }, 350);
    return () => window.clearInterval(iv);
  }, [agentCursors.length]);

  useEffect(() => {
    let unlistenProj: (() => void) | undefined;
    let unlistenExp: (() => void) | undefined;
    let unlistenPlay: (() => void) | undefined;
    let unlistenCursor: (() => void) | undefined;
    let unlistenCursorClear: (() => void) | undefined;
    let unlistenLang: (() => void) | undefined;
    let unlistenStudio: (() => void) | undefined;
    let unlistenView: (() => void) | undefined;
    let unlistenControl: (() => void) | undefined;

    (async () => {
      unlistenProj = await listen<{ sessionId?: string } | null>("project-updated", (ev) => {
        const sid = ev.payload?.sessionId;
        if (sid && sid !== mySessionIdRef.current) return;
        if (refreshTimerRef.current !== null) return;
        refreshTimerRef.current = window.setTimeout(() => {
          refreshTimerRef.current = null;
          refresh();
        }, 45);
      });
      unlistenStudio = await listen("studio-updated", () => {
        if (studioTimerRef.current !== null) return;
        studioTimerRef.current = window.setTimeout(() => {
          studioTimerRef.current = null;
          refreshStudio();
        }, 70);
      });
      unlistenExp = await listen<{ sessionId?: string; jobId: string; progress: number }>(
        "export-progress",
        (ev) => {
          const sid = ev.payload?.sessionId;
          if (sid && sid !== mySessionIdRef.current) return;
          setExportProgressMap((prev) => ({
            ...prev,
            [ev.payload.jobId]: ev.payload.progress,
          }));
        }
      );
      unlistenPlay = await listen<{ sessionId?: string; action: string; time?: number }>(
        "playback-command",
        (ev) => {
          const sid = ev.payload?.sessionId;
          if (sid && sid !== mySessionIdRef.current) return;
          if (typeof ev.payload.time === "number") {
            playheadRef.current = ev.payload.time;
            setPlayhead(ev.payload.time);
          }
          if (ev.payload.action === "play") setIsPlaying(true);
          if (ev.payload.action === "pause") setIsPlaying(false);
        }
      );
      unlistenCursor = await listen<AgentCursorPayload>("agent-cursor", (ev) => {
        const sid = ev.payload?.sessionId;
        if (sid && sid !== mySessionIdRef.current) return;
        applyCursorPayload(ev.payload);
      });
      unlistenCursorClear = await listen<{ sessionId?: string; agentId?: string | null }>(
        "agent-cursor-clear",
        (ev) => {
          const sid = ev.payload?.sessionId;
          if (sid && sid !== mySessionIdRef.current) return;
          const aid = ev.payload?.agentId;
          if (aid) {
            setAgentCursors((prev) => prev.filter((c) => c.agentId !== aid));
          } else {
            setAgentCursors([]);
          }
        }
      );
      unlistenControl = await listen<{ sessionId?: string; mode?: "agent" | "human" }>(
        "session-control",
        (ev) => {
          const sid = ev.payload?.sessionId;
          if (sid && sid !== mySessionIdRef.current) return;
          if (ev.payload?.mode === "human" || ev.payload?.mode === "agent") {
            const nextMode = ev.payload.mode;
            setSnap((prev) => (prev ? { ...prev, controlMode: nextMode } : prev));
            if (nextMode === "human") setAgentCursors([]);
          }
        }
      );
      unlistenLang = await listen<{ lang?: string }>("set-ui-lang", (ev) => {
        if (ev.payload?.lang === "en" || ev.payload?.lang === "zh") {
          setLang(ev.payload.lang);
        }
      });
      unlistenView = await listen<{ mode?: string }>("set-ui-view", (ev) => {
        if (pinnedSessionId) return;
        if (ev.payload?.mode === "wall" || ev.payload?.mode === "editor") {
          setViewMode(ev.payload.mode);
          if (ev.payload.mode === "wall") refreshStudio();
        }
      });
    })();

    return () => {
      if (refreshTimerRef.current !== null) {
        window.clearTimeout(refreshTimerRef.current);
        refreshTimerRef.current = null;
      }
      if (studioTimerRef.current !== null) {
        window.clearTimeout(studioTimerRef.current);
        studioTimerRef.current = null;
      }
      unlistenProj?.();
      unlistenStudio?.();
      unlistenExp?.();
      unlistenPlay?.();
      unlistenCursor?.();
      unlistenCursorClear?.();
      unlistenControl?.();
      unlistenLang?.();
      unlistenView?.();
    };
  }, [refresh, refreshStudio, applyCursorPayload, setLang, pinnedSessionId]);

  // Native Windows Explorer drag-and-drop import (videos, audio, images, .srt)
  useEffect(() => {
    let unlistenDrop: (() => void) | undefined;
    (async () => {
      try {
        unlistenDrop = await getCurrentWebview().onDragDropEvent(async (event) => {
          const p = event.payload;
          if (p.type === "enter" || p.type === "over") {
            setOsDropHover(true);
          } else if (p.type === "leave") {
            setOsDropHover(false);
          } else if (p.type === "drop") {
            setOsDropHover(false);
            const paths = p.paths ?? [];
            if (paths.length === 0) return;
            const srtFiles = paths.filter((f) => f.toLowerCase().endsWith(".srt"));
            const mediaFiles = paths.filter((f) => !f.toLowerCase().endsWith(".srt"));
            if (mediaFiles.length > 0) {
              flash(t.flashDroppedImport(mediaFiles.length));
              try {
                const s = await invoke<Snapshot>("import_media_files", { paths: mediaFiles });
                applySnap(s);
                flash(t.flashImported(mediaFiles.length));
              } catch (e) {
                flash(t.flashImportFail(e));
              }
            }
            for (const srt of srtFiles) {
              try {
                const s = await invoke<Snapshot>("import_srt_cmd", { path: srt, append: false });
                applySnap(s);
                flash(t.flashSrtImported(s.project.captions.length));
              } catch (e) {
                flash(t.flashSrtFail(e));
              }
            }
          }
        });
      } catch {
        /* ignore outside Tauri */
      }
    })();
    return () => {
      unlistenDrop?.();
    };
  }, [applySnap, flash, t]);

  useEffect(() => {
    if (!isPlaying) { audition.current = null; return; }
    let raf = 0;
    let lastTs = performance.now();

    const step = (now: number) => {
      const dt = (now - lastTs) / 1000;
      lastTs = now;
      const maxDur = Math.max(0.1, durationRef.current);
      const next = playheadRef.current + dt;
      if (audition.current && next >= Math.min(maxDur, audition.current.end)) {
        const pos = audition.current.returnTo;
        audition.current = null;
        playheadRef.current = pos;
        setPlayhead(pos);
        setIsPlaying(false);
        invoke("set_playhead_cmd", { time: pos }).catch(() => {});
        return;
      }
      if (next >= maxDur) {
        playheadRef.current = maxDur;
        setPlayhead(maxDur);
        setIsPlaying(false);
        invoke("set_playhead_cmd", { time: maxDur }).catch(() => {});
        return;
      }
      playheadRef.current = next;
      setPlayhead(next);
      raf = requestAnimationFrame(step);
    };

    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [isPlaying]);

  const seek = useCallback((t: number) => {
    audition.current = null;
    const clamped = Math.max(0, t);
    playheadRef.current = clamped;
    setPlayhead(clamped);
    invoke("set_playhead_cmd", { time: clamped }).catch(() => {});
  }, []);

  const handleImportMedia = useCallback(async () => {
    const picked = await open({
      multiple: true,
      filters: [
        {
          name: "Media Files",
          extensions: [
            "mp4",
            "mov",
            "mkv",
            "webm",
            "avi",
            "m4v",
            "mp3",
            "wav",
            "m4a",
            "aac",
            "flac",
            "png",
            "jpg",
            "jpeg",
            "webp",
          ],
        },
      ],
    });
    if (!picked) return;
    const paths = Array.isArray(picked) ? picked : [picked];
    if (paths.length === 0) return;
    flash(t.flashImporting(paths.length));
    try {
      const s = await invoke<Snapshot>("import_media_files", { paths });
      applySnap(s);
      flash(t.flashImported(paths.length));
    } catch (e) {
      flash(t.flashImportFail(e));
    }
  }, [flash, applySnap, t]);

  const handleImportSrt = useCallback(async () => {
    const chosen = await open({
      multiple: false,
      filters: [{ name: "SubRip Subtitle", extensions: ["srt"] }],
    });
    if (!chosen || Array.isArray(chosen)) return;
    try {
      const s = await invoke<Snapshot>("import_srt_cmd", { path: chosen, append: false });
      applySnap(s);
      flash(t.flashSrtImported(s.project.captions.length));
    } catch (e) {
      flash(t.flashSrtFail(e));
    }
  }, [flash, applySnap, t]);

  const handleExportSrt = useCallback(async () => {
    if (!snap || snap.project.captions.length === 0) {
      flash(t.flashNoCaptions);
      return;
    }
    const chosen = await save({
      defaultPath: `${snap.project.name || "subtitles"}.srt`,
      filters: [{ name: "SubRip Subtitle", extensions: ["srt"] }],
    });
    if (!chosen) return;
    try {
      const count = await invoke<number>("export_srt_cmd", { path: chosen });
      flash(t.flashSrtExported(count));
    } catch (e) {
      flash(t.flashSrtFail(e));
    }
  }, [snap, flash, t]);

  const handleRemoveMedia = useCallback(
    async (asset: MediaAsset) => {
      try {
        const s = await invoke<Snapshot>("remove_media_cmd", { assetId: asset.id });
        applySnap(s);
        flash(t.flashRemovedMedia(asset.name));
      } catch (e) {
        flash(t.flashRemoveMediaFail(e));
      }
    },
    [applySnap, flash, t]
  );

  const handleDuplicateSelected = useCallback(async () => {
    if (!selectedClipId) return;
    try {
      const s = await invoke<Snapshot>("duplicate_clip_cmd", { clipId: selectedClipId });
      applySnap(s);
      flash(t.flashDupClip);
    } catch (e) {
      flash(t.flashDupFail(e));
    }
  }, [selectedClipId, applySnap, flash, t]);

  const handleCancelExport = useCallback(
    async (jobId: string) => {
      await invoke<boolean>("cancel_export_cmd", { jobId });
      await refresh();
      flash(t.flashExportCancelled);
    },
    [refresh, flash, t]
  );

  const handleAddClip = useCallback(
    async (assetId: string, start?: number, trackRef?: string) => {
      try {
        const s = await invoke<Snapshot>("add_clip_cmd", {
          assetId,
          start: start ?? null,
          trackRef: trackRef ?? null,
          sourceStart: null,
          duration: null,
        });
        applySnap(s);
      } catch (e) {
        flash(t.flashAddFail(e));
      }
    },
    [flash, applySnap, t]
  );

  // Pointer-based drag from Media Library to Timeline (100% immune to WebView2 HTML5 DnD interception!)
  const startAssetDrag = useCallback(
    (e: React.MouseEvent, asset: MediaAsset) => {
      if (e.button !== 0) return;
      const target = e.target as HTMLElement | null;
      if (target?.closest("button")) return;

      const startX = e.clientX;
      const startY = e.clientY;
      let started = false;
      pendingDropRef.current = null;

      const onMove = (ev: MouseEvent) => {
        const dist = Math.hypot(ev.clientX - startX, ev.clientY - startY);
        if (!started && dist >= 6) {
          started = true;
          document.body.style.cursor = "grabbing";
          document.body.style.userSelect = "none";
        }
        if (started) {
          setDraggingAsset({ asset, x: ev.clientX, y: ev.clientY });
        }
      };

      const onUp = () => {
        window.removeEventListener("mousemove", onMove);
        window.removeEventListener("mouseup", onUp);
        document.body.style.cursor = "";
        document.body.style.userSelect = "";
        if (started) {
          const drop = pendingDropRef.current;
          setDraggingAsset(null);
          pendingDropRef.current = null;
          if (drop) {
            handleAddClip(asset.id, drop.start, drop.trackId).then(() => {
              flash(t.flashDropped(drop.trackName, drop.start.toFixed(2)));
            });
          }
        }
      };

      window.addEventListener("mousemove", onMove);
      window.addEventListener("mouseup", onUp);
    },
    [handleAddClip, flash, t]
  );

  const handleSplitAtPlayhead = useCallback(async () => {
    if (!snap) return;
    const tNow = playheadRef.current;
    const candidate =
      snap.project.clips.find(
        (c) => c.id === selectedClipId && tNow > c.start + 0.04 && tNow < c.start + c.duration - 0.04
      ) ??
      snap.project.clips.find(
        (c) => tNow > c.start + 0.04 && tNow < c.start + c.duration - 0.04
      );
    if (!candidate) {
      flash(t.flashSplitInside);
      return;
    }
    try {
      const s = await invoke<Snapshot>("split_clip_cmd", {
        clipId: candidate.id,
        at: tNow,
      });
      applySnap(s);
    } catch (e) {
      flash(t.flashSplitFail(e));
    }
  }, [snap, selectedClipId, flash, applySnap, t]);

  const handleDeleteSelected = useCallback(
    async (ripple: boolean) => {
      if (selectedCaptionId) {
        const s = await invoke<Snapshot>("delete_caption_cmd", { id: selectedCaptionId });
        applySnap(s);
        setSelectedCaptionId(null);
        return;
      }
      if (!selectedClipId) return;
      try {
        const s = await invoke<Snapshot>("delete_clips_cmd", {
          clipIds: [selectedClipId],
          ripple,
        });
        applySnap(s);
        setSelectedClipId(null);
      } catch (e) {
        flash(t.flashDeleteFail(e));
      }
    },
    [selectedClipId, selectedCaptionId, flash, applySnap, t]
  );

  const handleUndo = useCallback(async () => {
    applySnap(await invoke<Snapshot>("undo_cmd"));
  }, [applySnap]);

  const handleRedo = useCallback(async () => {
    applySnap(await invoke<Snapshot>("redo_cmd"));
  }, [applySnap]);

  const handleSaveProject = useCallback(async () => {
    if (!snap) return;
    const target =
      snap.project.filePath ??
      (await save({
        defaultPath: `${snap.project.name || "Untitled"}.cutroom`,
        filters: [{ name: "CutRoom Project", extensions: ["cutroom", "json"] }],
      }));
    if (!target) return;
    try {
      applySnap(await invoke<Snapshot>("save_project_cmd", { path: target }));
      flash(t.flashSaved);
    } catch (e) {
      flash(t.flashSaveFail(e));
    }
  }, [snap, flash, applySnap, t]);

  const handleOpenProject = useCallback(async () => {
    const chosen = await open({
      multiple: false,
      filters: [{ name: "CutRoom Project", extensions: ["cutroom", "json"] }],
    });
    if (!chosen || Array.isArray(chosen)) return;
    try {
      const s = await invoke<Snapshot>("load_project_cmd", { path: chosen });
      applySnap(s);
      seek(0);
      flash(t.flashOpened(s.project.name));
    } catch (e) {
      flash(t.flashOpenFail(e));
    }
  }, [flash, seek, applySnap, t]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      const fps = Math.max(1, snap?.project.fps ?? 30);
      const frame = 1 / fps;

      if (e.code === "Space") {
        e.preventDefault();
        setIsPlaying((p) => !p);
      } else if (e.key.toLowerCase() === "k" && !e.ctrlKey && !e.metaKey) {
        e.preventDefault();
        setIsPlaying(false);
      } else if (e.key.toLowerCase() === "l" && !e.ctrlKey && !e.metaKey && !e.altKey) {
        e.preventDefault();
        setIsPlaying(true);
      } else if (e.key.toLowerCase() === "j" && !e.ctrlKey && !e.metaKey) {
        e.preventDefault();
        setIsPlaying(false);
        seek(Math.max(0, playheadRef.current - 1.0));
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        setIsPlaying(false);
        seek(Math.max(0, playheadRef.current - (e.shiftKey ? 1.0 : frame)));
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        setIsPlaying(false);
        seek(playheadRef.current + (e.shiftKey ? 1.0 : frame));
      } else if (e.key === "Home") {
        e.preventDefault();
        seek(0);
      } else if (e.key === "End") {
        e.preventDefault();
        seek(durationRef.current);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "d") {
        e.preventDefault();
        handleDuplicateSelected();
      } else if (e.key.toLowerCase() === "s" && !e.ctrlKey && !e.metaKey) {
        e.preventDefault();
        handleSplitAtPlayhead();
      } else if (e.key === "Delete" || e.key === "Backspace") {
        e.preventDefault();
        handleDeleteSelected(e.shiftKey);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        if (e.shiftKey) handleRedo();
        else handleUndo();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "y") {
        e.preventDefault();
        handleRedo();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        handleSaveProject();
      } else if (e.key.toLowerCase() === "i" && !e.ctrlKey) {
        invoke<Snapshot>("set_in_out_cmd", {
          inPoint: playheadRef.current,
          outPoint: snap?.project.outPoint ?? null,
        }).then(applySnap);
      } else if (e.key.toLowerCase() === "o" && !e.ctrlKey) {
        invoke<Snapshot>("set_in_out_cmd", {
          inPoint: snap?.project.inPoint ?? null,
          outPoint: playheadRef.current,
        }).then(applySnap);
      } else if (e.key.toLowerCase() === "m" && !e.ctrlKey) {
        invoke<Snapshot>("set_marker_cmd", {
          time: playheadRef.current,
          label: `M@${playheadRef.current.toFixed(1)}s`,
          color: "#f59e0b",
        }).then(applySnap);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    handleSplitAtPlayhead,
    handleDuplicateSelected,
    handleDeleteSelected,
    handleUndo,
    handleRedo,
    handleSaveProject,
    seek,
    snap,
    applySnap,
  ]);

  const selectedClip = useMemo(
    () => snap?.project.clips.find((c) => c.id === selectedClipId) ?? null,
    [snap, selectedClipId]
  );

  const selectedCaption = useMemo(
    () => snap?.project.captions.find((c) => c.id === selectedCaptionId) ?? null,
    [snap, selectedCaptionId]
  );

  const filteredAssets = useMemo(() => {
    if (!snap) return [];
    const q = mediaSearch.trim().toLowerCase();
    if (!q) return snap.project.assets;
    return snap.project.assets.filter((a) => a.name.toLowerCase().includes(q));
  }, [snap, mediaSearch]);

  const activeExportJob = useMemo(() => {
    if (!snap || !activeExportJobId) return null;
    const found = snap.exportJobs.find((j) => j.id === activeExportJobId);
    if (!found) return null;
    const liveProg = exportProgressMap[found.id];
    return {
      ...found,
      progress:
        found.state === "running" && typeof liveProg === "number"
          ? Math.max(found.progress, liveProg)
          : found.progress,
    };
  }, [snap, activeExportJobId, exportProgressMap]);

  if (!snap) {
    return (
      <div
        style={{
          height: "100%",
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          color: "var(--text-secondary)",
        }}
      >
        {t.initEngine}
      </div>
    );
  }

  const commitProjectRename = () => {
    setEditingName(false);
    const trimmed = draftName.trim();
    if (trimmed && trimmed !== snap.project.name) {
      invoke<Snapshot>("set_sequence_cmd", {
        width: snap.project.width,
        height: snap.project.height,
        fps: snap.project.fps,
        name: trimmed,
      }).then(applySnap);
    }
  };

  const showFfmpegNotice = !snap.runtime.ffmpegPath;
  const showAutosaveNotice =
    !showFfmpegNotice &&
    !!snap.hasAutosave &&
    !autosaveDismissed &&
    snap.project.clips.length === 0 &&
    snap.project.assets.length === 0;

  const sessionsList = studioOverview?.sessions ?? [];
  const activeSid = pinnedSessionId || studioOverview?.activeSessionId || snap.sessionId || "default";
  const activeSessionMeta = sessionsList.find((s) => s.id === activeSid);
  const controlMode: "agent" | "human" =
    (activeSessionMeta?.controlMode || snap.controlMode || "agent") === "human"
      ? "human"
      : "agent";
  const activeAgentLabel = activeSessionMeta?.agentName || snap.agentName || "Agent";
  const openBeat = (id?: string) => {
    const beats = snap.project.beats ?? [];
    const at = playheadRef.current * BEAT_RATE;
    const nearest = beats.length ? beats.reduce((a, b) =>
      Math.abs(a.sample - at) <= Math.abs(b.sample - at) ? a : b) : undefined;
    const target = id ? beats.find(b => b.id === id) : nearest;
    setIsPlaying(false);
    setBeatId(target?.id ?? "");
    if (beatId === undefined) setBeatClipId(selectedClip?.kind === "audio" ? selectedClip.id : undefined);
    setSelectedClipId(null);
    setInspectorTab("inspector");
    setSelectedCaptionId(null);
    if (id && target) seek(target.sample / BEAT_RATE);
  };
  const sceneProps = {
    project: snap.project,
    sessionId: snap.sessionId ?? activeSid,
    onLocate: (time: number) => {
      setIsPlaying(false);
      seek(time);
    },
    onCommit: ({ snapshot, clipId }: { snapshot: Snapshot; clipId: string }, time: number, isNew: boolean) => {
      // Rendering may finish after the user switches projects or sessions.
      const current = currentSnap.current;
      if (current?.sessionId !== snapshot.sessionId || current?.project.id !== snapshot.project.id) return;
      applySnap(snapshot);
      setIsPlaying(false);
      setBeatId(undefined);
      setSelectedCaptionId(null);
      setSelectedClipId(clipId);
      setInspectorTab("inspector");
      seek(time);
      flash(isNew ? t.sceneCreated : t.sceneApplied);
    },
  };

  const sessionDotColor = (st: string) => {
    if (st === "exporting") return "#f4f4f5";
    if (st === "editing") return "#38bdf8";
    if (st === "done") return "#34d399";
    if (st === "error") return "#ef4444";
    return "#52525b";
  };

  return (
    <div className={`app-shell ${pinnedSessionId ? "is-popout" : ""}`}>
      {/* Row 1: Egolite-Style Multi-Session Studio Chrome */}
      <div className="session-tabbar">
        <div className="session-tabbar-left">
          <div className="brand" style={{ marginRight: 8, flexShrink: 0 }}>
            <BrandMark size={22} />
            <span>CutRoom</span>
          </div>

          {pinnedSessionId ? (
            <div className="session-tabs">
              <div className="session-tab active">
                <span
                  className={`studio-dot ${
                    controlMode === "human"
                      ? ""
                      : activeSessionMeta?.status === "editing" ||
                        activeSessionMeta?.status === "exporting" ||
                        agentCursors.length > 0
                      ? "is-pulse"
                      : ""
                  }`}
                  style={{
                    background:
                      controlMode === "human"
                        ? "#f59e0b"
                        : agentCursors.length > 0
                        ? "#38bdf8"
                        : sessionDotColor(activeSessionMeta?.status || "idle"),
                  }}
                />
                <span className="session-tab-title">{snap.project.name}</span>
                <span className="session-tab-agent">{activeAgentLabel}</span>
                {activeSessionMeta?.activeExport?.state === "running" && (
                  <span className="session-tab-pct tabular">
                    {Math.round(activeSessionMeta.activeExport.progress * 100)}%
                  </span>
                )}
              </div>
            </div>
          ) : (
            <div className="session-tabs">
              {sessionsList.map((sess) => {
                const isActive = viewMode === "editor" && sess.id === activeSid;
                const expPct =
                  sess.activeExport && sess.activeExport.state === "running"
                    ? Math.round(sess.activeExport.progress * 100)
                    : null;
                return (
                  <div
                    key={sess.id}
                    className={`session-tab ${isActive ? "active" : ""}`}
                    onClick={() => handleSwitchSession(sess.id, true)}
                    title={`${sess.title} · ${sess.agentName}\n${sess.mcpEndpoint}`}
                  >
                    <span
                      className={`studio-dot ${sess.status === "editing" || sess.status === "exporting" ? "is-pulse" : ""}`}
                      style={{
                        background:
                          sess.controlMode === "human" ? "#f59e0b" : sessionDotColor(sess.status),
                      }}
                    />
                    <span className="session-tab-title">{sess.title}</span>
                    {sess.agentName && sess.agentName !== "Studio" && (
                      <span className="session-tab-agent">{sess.agentName}</span>
                    )}
                    {expPct !== null && (
                      <span className="session-tab-pct tabular">{expPct}%</span>
                    )}
                    {sessionsList.length > 1 && (
                      <button
                        className="session-tab-close"
                        title={t.closeSessionTitle}
                        onClick={(e) => {
                          e.stopPropagation();
                          handleCloseSession(sess.id);
                        }}
                      >
                        <X size={10} />
                      </button>
                    )}
                  </div>
                );
              })}
              <button
                className="session-add-btn"
                title={t.newSessionTitle}
                onClick={handleCreateSession}
              >
                <Plus size={12.5} />
              </button>
            </div>
          )}
        </div>

        <div className="session-tabbar-right">
          {!pinnedSessionId && viewMode === "editor" && (
            <button
              className="btn-studio-wall"
              title={t.popOutTitle}
              onClick={() => handlePopOutSession(activeSid)}
            >
              <ExternalLink size={11.5} />
              <span>{t.popOutWindow}</span>
            </button>
          )}
          {!pinnedSessionId && (
            <button
              className={`btn-studio-wall ${viewMode === "wall" ? "active" : ""}`}
              onClick={() => {
                const next = viewMode === "wall" ? "editor" : "wall";
                setViewMode(next);
                if (next === "wall") refreshStudio();
              }}
            >
              <LayoutGrid size={11.5} />
              <span>
                {viewMode === "wall"
                  ? t.studioBackEditor
                  : t.studioWallBtn(Math.max(1, sessionsList.length))}
              </span>
            </button>
          )}

          <div className="lang-switch" title={t.langToggleTitle} role="group" aria-label="Language">
            <button
              className={`lang-opt ${lang === "en" ? "active" : ""}`}
              onClick={() => setLang("en")}
            >
              EN
            </button>
            <button
              className={`lang-opt ${lang === "zh" ? "active" : ""}`}
              onClick={() => setLang("zh")}
            >
              中文
            </button>
          </div>

          <span
            className="pill ok"
            title={snap.runtime.ffmpegPath || t.ffmpegMissing}
          >
            <span
              style={{
                width: 6,
                height: 6,
                borderRadius: 999,
                background: snap.runtime.nvencH264
                  ? "#34d399"
                  : snap.runtime.ffmpegPath
                  ? "#a1a1aa"
                  : "#ef4444",
              }}
            />
            {snap.runtime.nvencH264 ? t.nvencReady : t.cpuMode}
          </span>

          {viewMode === "editor" && (
            <button
              className="btn-export"
              data-agent-target="btn-export"
              onClick={() => {
                setActiveExportJobId(null);
                setExportOpen(true);
              }}
            >
              <span>{t.exportBtn}</span>
            </button>
          )}
        </div>
      </div>

      {/* Row 2: Compact Session Toolbar (only in focused single-session Editor view) */}
      {viewMode === "editor" && (
        <header className="topbar">
          <div className="topbar-group">
            <button
              className="btn-icon"
              title={t.newProject}
              onClick={() => invoke<Snapshot>("new_project_cmd").then(applySnap)}
            >
              <FilePlus size={14} />
            </button>
            <button className="btn-icon" title={t.openProject} onClick={handleOpenProject}>
              <FolderOpen size={14} />
            </button>
            <button className="btn-icon" title={t.saveProject} onClick={handleSaveProject}>
              <Save size={14} />
            </button>

            <div style={{ width: 1, height: 14, background: "var(--border)", margin: "0 4px" }} />

            <button className="btn-icon" title={t.undo} disabled={!snap.canUndo} onClick={handleUndo}>
              <Undo2 size={14} />
            </button>
            <button className="btn-icon" title={t.redo} disabled={!snap.canRedo} onClick={handleRedo}>
              <Redo2 size={14} />
            </button>
          </div>

          <div className="topbar-center">
            {editingName ? (
              <input
                autoFocus
                className="project-name-input"
                value={draftName}
                onChange={(e) => setDraftName(e.target.value)}
                onBlur={commitProjectRename}
                onKeyDown={(e) => {
                  if (e.key === "Enter") commitProjectRename();
                  if (e.key === "Escape") setEditingName(false);
                }}
              />
            ) : (
              <button
                className="project-name-btn"
                title={t.renameHint}
                onClick={() => {
                  setDraftName(snap.project.name);
                  setEditingName(true);
                }}
              >
                {snap.project.name}
              </button>
            )}
            <span className="tabular" style={{ fontSize: 10.5, color: "var(--text-muted)" }}>
              {snap.project.width}×{snap.project.height} · {Math.round(snap.project.fps)}fps
            </span>
            {statusMsg && <span className="pill accent">{statusMsg}</span>}
          </div>

          <div className="topbar-right">
            <button
              className={`btn-agents-live ${agentCursors.length > 0 ? "has-active" : ""} ${!agentCursorsEnabled ? "is-muted" : ""}`}
              title={
                agentCursors.length > 0
                  ? t.multiCursorTitleActive(agentCursors.length)
                  : t.multiCursorTitleIdle
              }
              onClick={() => {
                if (agentCursors.length === 0 && agentCursorsEnabled) {
                  runMultiCursorDemo();
                } else {
                  setAgentCursorsEnabled((v) => !v);
                }
              }}
              onContextMenu={(e) => {
                e.preventDefault();
                runMultiCursorDemo();
              }}
            >
              {agentCursors.length > 0 ? (
                <span className="agent-avatar-stack">
                  {agentCursors.slice(0, 5).map((c) => (
                    <span
                      key={c.agentId}
                      className="agent-avatar-dot"
                      style={{ background: c.color }}
                    />
                  ))}
                </span>
              ) : (
                <MousePointer2 size={11} />
              )}
              <span className="tabular">
                {agentCursors.length > 0
                  ? t.agentsLive(agentCursors.length)
                  : agentCursorsEnabled
                  ? t.multiCursor
                  : t.cursorsOff}
              </span>
            </button>
            <button
              className="btn-magic"
              data-agent-target="btn-mcp"
              title={t.magicMcpTitle(snap.runtime.mcpEndpoint, snap.runtime.mcpToolCount)}
              onClick={() => setInspectorTab((tab) => (tab === "mcp" ? "inspector" : "mcp"))}
            >
              <Sparkles size={11} />
              <span>Magic MCP</span>
              <span className="tabular" style={{ opacity: 0.6, fontSize: 10 }}>
                {snap.runtime.mcpToolCount}
              </span>
            </button>
          </div>
        </header>
      )}

      {showFfmpegNotice && (
        <div className="notice-strip">
          <div style={{ display: "inline-flex", alignItems: "center", gap: 7 }}>
            <AlertTriangle size={12.5} color="#a1a1aa" />
            <span>{t.ffmpegBanner}</span>
            <code className="tabular" style={{ fontSize: 10.5, color: "#f4f4f5", background: "rgba(255,255,255,0.06)", padding: "1px 6px", borderRadius: 4 }}>
              winget install Gyan.FFmpeg
            </code>
          </div>
          <button
            className="pill"
            style={{ cursor: "pointer" }}
            onClick={() => {
              navigator.clipboard.writeText("winget install Gyan.FFmpeg").catch(() => {});
              setWingetCopied(true);
              setTimeout(() => setWingetCopied(false), 2000);
            }}
          >
            <Copy size={10.5} />
            <span>{wingetCopied ? t.copiedWinget : t.copyWinget}</span>
          </button>
        </div>
      )}

      {showAutosaveNotice && (
        <div className="notice-strip">
          <div style={{ display: "inline-flex", alignItems: "center", gap: 7 }}>
            <History size={12.5} color="#a1a1aa" />
            <span>{t.autosaveBanner}</span>
          </div>
          <div style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
            <button
              className="pill accent"
              style={{ cursor: "pointer" }}
              onClick={async () => {
                try {
                  const s = await invoke<Snapshot>("restore_autosave_cmd");
                  applySnap(s);
                  setAutosaveDismissed(true);
                  flash(t.flashRestoredAutosave);
                } catch (e) {
                  flash(t.flashOpenFail(e));
                }
              }}
            >
              {t.restoreAutosave}
            </button>
            <button
              className="pill"
              style={{ cursor: "pointer" }}
              onClick={() => {
                setAutosaveDismissed(true);
                invoke("clear_autosave_cmd").catch(() => {});
              }}
            >
              {t.dismiss}
            </button>
          </div>
        </div>
      )}

      {viewMode === "wall" && studioOverview ? (
        <StudioWall
          overview={studioOverview}
          mediaBaseUrl={snap.runtime.mediaBaseUrl}
          onInspectSession={(sid) => handleSwitchSession(sid, true)}
          onPopOutSession={handlePopOutSession}
          onCreateSession={handleCreateSession}
          onCloseSession={handleCloseSession}
          onCancelSessionExport={handleCancelSessionExport}
          onOpenInExplorer={(path) => {
            invoke("open_in_explorer", { path }).catch(() => {});
          }}
          onCopySuccess={() => flash(t.flashCopiedMcp)}
        />
      ) : (
      <>
      <div className="workspace-upper">
        <aside className="panel-library" data-agent-target="media-bin">
          <div className="panel-header">
            <span>{t.mediaHeader(snap.project.assets.length)}</span>
            <div style={{ display: "flex", alignItems: "center", gap: 2 }}>
              <button
                className="btn-icon"
                style={{ width: 24, height: 24 }}
                title={t.importMediaTitle}
                onClick={handleImportMedia}
              >
                <Upload size={13} />
              </button>
            </div>
          </div>
          <div className="panel-body">
            <AddMotionScene key={activeSid + snap.project.id} {...sceneProps} playhead={playhead} />
            {snap.project.assets.length > 0 && (
              <div className="media-search">
                <Search size={12} />
                <input
                  type="text"
                  placeholder={t.searchMedia}
                  value={mediaSearch}
                  onChange={(e) => setMediaSearch(e.target.value)}
                />
              </div>
            )}

            {snap.project.assets.length === 0 ? (
              <div
                onClick={handleImportMedia}
                style={{
                  border: "1px dashed var(--border-strong)",
                  borderRadius: 8,
                  padding: "32px 14px",
                  textAlign: "center",
                  color: "var(--text-secondary)",
                  cursor: "pointer",
                  marginTop: 6,
                }}
              >
                <Upload size={20} style={{ marginBottom: 8, opacity: 0.55 }} />
                <div style={{ fontWeight: 500, fontSize: 12, marginBottom: 4 }}>{t.importEmptyTitle}</div>
                <div style={{ fontSize: 10.5, color: "var(--text-muted)", lineHeight: 1.5 }}>
                  {t.importEmptySub}
                </div>
              </div>
            ) : (
              <div className="media-grid">
                {filteredAssets.map((asset) => (
                  <div
                    key={asset.id}
                    data-agent-target={`media-item:${asset.id}`}
                    className="media-card"
                    onMouseDown={(e) => startAssetDrag(e, asset)}
                    onDoubleClick={() => handleAddClip(asset.id)}
                    style={{
                      opacity: draggingAsset?.asset.id === asset.id ? 0.45 : 1,
                    }}
                    title={t.mediaCardTooltip(asset.name)}
                  >
                    <div className="media-thumb">
                      {asset.thumbPath ? (
                        <img
                          draggable={false}
                          src={`${snap.runtime.mediaBaseUrl}/thumb/${asset.id}`}
                          alt={asset.name}
                        />
                      ) : asset.kind === "audio" ? (
                        <Music size={20} color="#a1a1aa" />
                      ) : asset.kind === "image" ? (
                        <ImageIcon size={20} color="#a1a1aa" />
                      ) : (
                        <Film size={20} color="#a1a1aa" />
                      )}
                      <span className="media-dur tabular">
                        {formatDurationShort(asset.duration)}
                      </span>
                      <button
                        className="media-remove-btn"
                        onClick={(e) => {
                          e.stopPropagation();
                          handleRemoveMedia(asset);
                        }}
                        title={t.removeMediaTitle}
                      >
                        <X size={10} />
                      </button>
                      <button
                        className="media-add-btn"
                        onClick={(e) => {
                          e.stopPropagation();
                          handleAddClip(asset.id);
                        }}
                        title={t.appendToTimeline}
                      >
                        <Plus size={11} />
                      </button>
                    </div>
                    <div className="media-meta">
                      <div className="media-name">{asset.name}</div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </aside>

        <PreviewPlayer
          project={snap.project}
          runtime={snap.runtime}
          looks={snap.looks}
          fonts={snap.fonts}
          playhead={playhead}
          duration={snap.duration}
          isPlaying={isPlaying}
          pickingFocus={pickingFocus}
          onPickFocusPoint={(fx, fy) => {
            setZoomFocus({ x: fx, y: fy });
            setPickingFocus(false);
            flash(t.flashFocusPicked(Math.round(fx * 100), Math.round(fy * 100)));
          }}
          onTogglePlay={() => setIsPlaying((p) => !p)}
          onSeek={seek}
          onSetInPoint={() =>
            invoke<Snapshot>("set_in_out_cmd", {
              inPoint: playhead,
              outPoint: snap.project.outPoint ?? null,
            }).then(applySnap)
          }
          onSetOutPoint={() =>
            invoke<Snapshot>("set_in_out_cmd", {
              inPoint: snap.project.inPoint ?? null,
              outPoint: playhead,
            }).then(applySnap)
          }
          onAddMarker={() =>
            invoke<Snapshot>("set_marker_cmd", {
              time: playhead,
              label: `M@${playhead.toFixed(1)}s`,
              color: "#f59e0b",
            }).then(applySnap)
          }
        />

        <Inspector
          beatEditor={beatId !== undefined && (
            <BeatEditor key={activeSid + snap.project.id} project={snap.project} sessionId={snap.sessionId ?? activeSid}
              clip={snap.project.clips.find(c => c.id === beatClipId) ?? null}
              beatId={beatId} playhead={playhead} isPlaying={isPlaying}
              onSelect={openBeat} onClose={() => { setBeatId(undefined); setIsPlaying(false); }}
              onListen={at => {
                if (isPlaying) { setIsPlaying(false); seek(at); return; }
                seek(Math.max(0, at - 1.2));
                audition.current = { returnTo: at, end: at + 1.2 };
                setIsPlaying(true);
              }}
              onCommit={(s, id, at) => {
                const current = currentSnap.current;
                if (!current || current.sessionId !== s.sessionId || current.project.id !== s.project.id) return;
                applySnap(s);
                setIsPlaying(false);
                setBeatId(previous => previous === beatId ? id : previous);
                seek(at);
                flash(t.beat.changed);
              }}
            />
          )}
          sceneEditor={selectedClip?.sceneId && (
            <SceneInspector key={activeSid + snap.project.id} {...sceneProps} clip={selectedClip} />
          )}
          project={snap.project}
          runtime={snap.runtime}
          voices={snap.voices}
          fonts={snap.fonts}
          sfxCatalog={snap.sfxCatalog}
          transitions={snap.transitions}
          motions={snap.motions}
          activeTab={inspectorTab}
          onTabChange={setInspectorTab}
          playhead={playhead}
          selectedClip={selectedClip}
          selectedCaption={selectedCaption}
          looks={snap.looks}
          whisper={snap.whisper}
          mcpLogs={snap.mcpLogs}
          pickingFocus={pickingFocus}
          zoomFocus={zoomFocus}
          onSetPickingFocus={setPickingFocus}
          onSetZoomFocus={(fx, fy) => setZoomFocus({ x: fx, y: fy })}
          onSetSpeed={(clipId, speed) =>
            invoke<Snapshot>("set_speed_cmd", { clipId, speed }).then(applySnap)
          }
          onSetGrade={(clipId, grade: ColorGrade) =>
            invoke<Snapshot>("set_grade_cmd", { clipIds: [clipId], grade }).then(applySnap)
          }
          onSetTransform={(clipId, transform: ClipTransform | null) =>
            invoke<Snapshot>("set_transform_cmd", { clipId, transform }).then(applySnap)
          }
          onSetMotion={(clipId, motion: ClipMotion | null) =>
            invoke<Snapshot>("set_motion_cmd", { clipId, motion }).then((s) => {
              applySnap(s);
              flash(motion ? t.flashMotionSet(motion.preset) : t.flashMotionCleared);
            })
          }
          onAddSfx={async (sfxId: string) => {
            try {
              const s = await invoke<Snapshot>("add_sfx_cmd", {
                sfxId,
                start: playheadRef.current,
                trackRef: null,
                gainDb: -2.0,
              });
              applySnap(s);
              flash(t.flashSfxAdded);
            } catch (e) {
              flash(t.flashSfxFail(e));
            }
          }}
          onRefreshFonts={() =>
            invoke<Snapshot>("refresh_fonts_cmd").then((s) => {
              applySnap(s);
              flash(t.flashFontsRefreshed(s.fonts.length));
            })
          }
          onOpenFontsFolder={() => {
            invoke("open_fonts_folder").catch(() => {});
          }}
          onTranscribeCaptions={async (req: TranscribeRequest) => {
            try {
              const s = await invoke<Snapshot>("transcribe_captions_cmd", { request: req });
              applySnap(s);
              flash(t.flashWhisperDone(s.project.captions.length));
            } catch (e) {
              flash(t.flashWhisperFail(e));
            }
          }}
          onRefreshWhisper={() => {
            invoke<WhisperInfo>("refresh_whisper_cmd")
              .then((w) => {
                setSnap((prev) => (prev ? { ...prev, whisper: w } : prev));
                flash(t.flashWhisperRefreshed(w.ready, w.models.length));
              })
              .catch(() => {});
          }}
          onOpenWhisperFolder={() => {
            invoke("open_whisper_folder").catch(() => {});
          }}
          onAddZoom={(clipId, start, duration, scale, focusX, focusY, ease) =>
            invoke<Snapshot>("add_zoom_cmd", {
              clipId,
              start,
              duration,
              scale,
              focusX,
              focusY,
              ease,
            }).then((s) => {
              applySnap(s);
              flash(t.flashZoomAdded(scale.toFixed(1)));
            })
          }
          onRemoveZoom={(clipId, zoomId) =>
            invoke<Snapshot>("remove_zoom_cmd", {
              clipId,
              zoomId: zoomId ?? null,
            }).then(applySnap)
          }
          onSetMask={(clipId, mask: ClipMask | null) =>
            invoke<Snapshot>("set_mask_cmd", { clipId, mask }).then(applySnap)
          }
          onSetAudio={(clipId, gainDb, fadeIn, fadeOut) =>
            invoke<Snapshot>("set_audio_cmd", {
              clipId,
              gainDb: gainDb ?? null,
              fadeIn: fadeIn ?? null,
              fadeOut: fadeOut ?? null,
            }).then(applySnap)
          }
          onCutSilences={async (clipId) => {
            flash(t.flashCuttingSilence);
            try {
              const s = await invoke<Snapshot>("cut_silences_cmd", {
                clipId,
                noiseDb: -34,
                minDuration: 0.45,
              });
              applySnap(s);
              flash(t.flashSilenceDone);
            } catch (e) {
              flash(t.flashSilenceFail(e));
            }
          }}
          onSetTrackDucking={(trackId, duckUnder, duckDb) =>
            invoke<Snapshot>("set_track_cmd", {
              args: {
                trackId,
                hidden: null,
                muted: null,
                solo: null,
                locked: null,
                gainDb: null,
                name: null,
                duckUnder: duckUnder ? duckUnder : "",
                duckDb,
              },
            }).then(applySnap)
          }
          onSetTransition={(clipId, transition: Transition | null) =>
            invoke<Snapshot>("set_transition_cmd", { clipId, transition }).then(applySnap)
          }
          onSetTitleStyle={(clipId, style: TextStyle) =>
            invoke<Snapshot>("set_title_style_cmd", { clipId, style }).then(applySnap)
          }
          onUpsertCaption={(id, start, end, text) =>
            invoke<Snapshot>("upsert_caption_cmd", { id, start, end, text }).then(applySnap)
          }
          onDeleteCaption={(id) =>
            invoke<Snapshot>("delete_caption_cmd", { id }).then((s) => {
              applySnap(s);
              if (selectedCaptionId === id) setSelectedCaptionId(null);
            })
          }
          onSetCaptionStyle={(style: CaptionStyle, hidden?: boolean) =>
            invoke<Snapshot>("set_caption_style_cmd", {
              style,
              hidden: hidden ?? null,
            }).then(applySnap)
          }
          onImportSrt={handleImportSrt}
          onExportSrt={handleExportSrt}
          onGenerateVoiceover={async (req: TtsRequest) => {
            flash(t.flashTtsStart);
            try {
              const s = await invoke<Snapshot>("generate_voiceover_cmd", { request: req });
              applySnap(s);
              flash(t.flashTtsDone);
            } catch (e) {
              flash(t.flashTtsFail(e));
            }
          }}
          onSetSequence={(width, height, fps, name) =>
            invoke<Snapshot>("set_sequence_cmd", { width, height, fps, name }).then(applySnap)
          }
          onSeek={seek}
          agentCursorsEnabled={agentCursorsEnabled}
          activeAgentCount={agentCursors.length}
          onToggleAgentCursors={() => setAgentCursorsEnabled((v) => !v)}
          onRunSwarmDemo={runMultiCursorDemo}
        />
      </div>

      <Timeline
        activeBeat={inspectorTab === "inspector" ? beatId : undefined}
        onOpenBeat={openBeat}
        project={snap.project}
        mediaBaseUrl={snap.runtime.mediaBaseUrl}
        playhead={playhead}
        duration={snap.duration}
        selectedClipId={selectedClipId}
        selectedCaptionId={selectedCaptionId}
        draggingAsset={draggingAsset}
        pendingDropRef={pendingDropRef}
        onSelectClip={(id) => {
          if (id) setBeatId(undefined);
          setSelectedClipId(id);
          if (id && snap.project.clips.some(c => c.id === id && c.sceneId)) setInspectorTab("inspector");
        }}
        onSelectCaption={id => { if (id) setBeatId(undefined); setSelectedCaptionId(id); }}
        onSeek={seek}
        onMoveClip={(clipId, start, trackRef) =>
          invoke<Snapshot>("move_clip_cmd", {
            clipId,
            start,
            trackRef: trackRef ?? null,
          }).then(applySnap)
        }
        onTrimClip={(clipId, start, end) =>
          invoke<Snapshot>("trim_clip_cmd", {
            clipId,
            start: start ?? null,
            end: end ?? null,
          }).then(applySnap)
        }
        onSplitAtPlayhead={handleSplitAtPlayhead}
        onDuplicateSelected={handleDuplicateSelected}
        onDeleteSelected={handleDeleteSelected}
        onAddTitle={() =>
          invoke<Snapshot>("add_title_cmd", {
            text: t.defaultTitleText,
            start: playhead,
            duration: 3.0,
            trackRef: null,
          }).then(applySnap)
        }
        onAddCaptionAtPlayhead={() =>
          invoke<Snapshot>("upsert_caption_cmd", {
            id: null,
            start: playhead,
            end: playhead + 2.5,
            text: t.defaultCaptionText,
          }).then((s) => {
            applySnap(s);
            const added = s.project.captions.find(
              (c) => Math.abs(c.start - playhead) < 0.05
            );
            if (added) {
              setSelectedClipId(null);
              setSelectedCaptionId(added.id);
            }
          })
        }
        onImportSrt={handleImportSrt}
        onExportSrt={handleExportSrt}
        onToggleCaptionsHidden={() =>
          invoke<Snapshot>("set_caption_style_cmd", {
            style: snap.project.captionStyle,
            hidden: !snap.project.captionsHidden,
          }).then(applySnap)
        }
        onAddTrack={(kind: TrackKind) =>
          invoke<Snapshot>("add_track_cmd", { kind }).then(applySnap)
        }
        onUpdateTrack={(trackId, patch: Partial<Track>) =>
          invoke<Snapshot>("set_track_cmd", {
            args: {
              trackId,
              hidden: patch.hidden ?? null,
              muted: patch.muted ?? null,
              solo: patch.solo ?? null,
              locked: patch.locked ?? null,
              gainDb: patch.gainDb ?? null,
              name: patch.name ?? null,
              duckUnder: null,
              duckDb: null,
            },
          }).then(applySnap)
        }
        onDropAssetOnTrack={(assetId, start, trackId) =>
          handleAddClip(assetId, start, trackId)
        }
      />
      </>
      )}

      {/* Floating Ghost Card while dragging an asset from Media Library to Timeline */}
      {draggingAsset && (
        <div
          style={{
            position: "fixed",
            left: draggingAsset.x + 14,
            top: draggingAsset.y + 14,
            zIndex: 9999,
            pointerEvents: "none",
            width: 176,
            background: "rgba(18, 18, 22, 0.96)",
            border: "1px solid rgba(255, 255, 255, 0.35)",
            borderRadius: 7,
            padding: 6,
            boxShadow: "0 16px 38px rgba(0,0,0,0.75)",
            display: "flex",
            alignItems: "center",
            gap: 8,
          }}
        >
          {draggingAsset.asset.thumbPath ? (
            <img
              src={`${snap.runtime.mediaBaseUrl}/thumb/${draggingAsset.asset.id}`}
              alt=""
              style={{ width: 44, height: 28, objectFit: "cover", borderRadius: 4, flexShrink: 0 }}
            />
          ) : draggingAsset.asset.kind === "audio" ? (
            <Music size={18} color="#a1a1aa" />
          ) : (
            <Film size={18} color="#a1a1aa" />
          )}
          <div style={{ minWidth: 0, flex: 1 }}>
            <div
              style={{
                fontSize: 11,
                fontWeight: 600,
                color: "#fff",
                whiteSpace: "nowrap",
                overflow: "hidden",
                textOverflow: "ellipsis",
              }}
            >
              {draggingAsset.asset.name}
            </div>
            <div className="tabular" style={{ fontSize: 10, color: "#a1a1aa" }}>
              {t.dragDropGhostSub(formatDurationShort(draggingAsset.asset.duration))}
            </div>
          </div>
        </div>
      )}

      {/* Windows File Explorer Drag-and-Drop Overlay */}
      {osDropHover && (
        <div
          style={{
            position: "fixed",
            inset: 10,
            zIndex: 9998,
            pointerEvents: "none",
            borderRadius: 12,
            border: "1.5px dashed rgba(255, 255, 255, 0.55)",
            background: "rgba(9, 9, 11, 0.78)",
            backdropFilter: "blur(6px)",
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            gap: 10,
            color: "#f4f4f5",
          }}
        >
          <Upload size={34} color="#f4f4f5" />
          <div style={{ fontSize: 15, fontWeight: 600 }}>{t.osDropOverlay}</div>
        </div>
      )}

      {/* Egolite-Style Ambient Perimeter Edge Glow & Floating Control Handoff Dock */}
      {viewMode === "editor" && (
        <>
          {(controlMode === "human" || agentCursors.length > 0) && (
            <div
              className={`control-edge-aura ${
                controlMode === "human" ? "is-human" : "is-agent"
              }`}
            />
          )}
          <div className={`control-handoff-dock ${controlMode === "human" ? "is-human" : "is-agent"}`}>
            <span
              className={`control-dock-dot ${
                controlMode === "agent" && agentCursors.length > 0 ? "is-pulse" : ""
              }`}
            />
            <div className="control-dock-meta">
              <span className="control-dock-title">
                {snap.project.name}
              </span>
              <span className="control-dock-sub">
                {controlMode === "human"
                  ? t.controlHumanActive
                  : agentCursors.length > 0
                  ? t.controlAgentActive(activeAgentLabel)
                  : t.controlAgentReady(activeAgentLabel)}
              </span>
            </div>
            {controlMode === "human" ? (
              <button
                className="control-dock-btn is-primary"
                onClick={() => handleSetControlMode(activeSid, "agent")}
              >
                <Sparkles size={11.5} />
                <span>{t.btnHandBack}</span>
              </button>
            ) : (
              <button
                className="control-dock-btn"
                onClick={() => handleSetControlMode(activeSid, "human")}
              >
                <Hand size={11.5} />
                <span>{t.btnTakeOver}</span>
              </button>
            )}
          </div>
        </>
      )}

      {/* Live Multi-Agent Multiplayer Cursors Overlay (Editor view only so Studio Wall stays unobstructed) */}
      <AgentCursorOverlay
        cursors={agentCursors}
        enabled={agentCursorsEnabled && viewMode === "editor" && controlMode === "agent"}
      />

      {exportOpen && (
        <ExportModal
          sessionId={activeSid}
          onReframed={(snapshot, shots, warnings) => {
            if (currentSnap.current?.sessionId !== snapshot.sessionId) return;
            applySnap(snapshot);
            setIsPlaying(false);
            setExportOpen(false);
            setActiveExportJobId(null);
            setSelectedClipId(null);
            setSelectedCaptionId(null);
            flash(lang === "zh"
              ? `竖版副本已打开 · ${shots} 个镜头${warnings ? " · " + warnings + " 段采样失败，已保留全图" : ""} · Ctrl+S 另存`
              : `Portrait copy · ${shots} shots${warnings ? " · " + warnings + " full-frame fallbacks" : ""} · Ctrl+S to save`);
          }}
          project={snap.project}
          runtime={snap.runtime}
          activeJob={activeExportJob}
          onClose={() => setExportOpen(false)}
          onStartExport={async (req: ExportRequest) => {
            const jobId = await invoke<string>("start_export_cmd", { request: req });
            setActiveExportJobId(jobId);
            await refresh();
          }}
          onCancelExport={handleCancelExport}
          onOpenInExplorer={(path) => {
            invoke("open_in_explorer", { path }).catch(() => {});
          }}
        />
      )}
    </div>
  );
}
