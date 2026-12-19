import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  FilePlus,
  Film,
  FolderOpen,
  Image as ImageIcon,
  MousePointer2,
  Music,
  Plus,
  Redo2,
  Save,
  Search,
  Sparkles,
  Undo2,
  Upload,
} from "lucide-react";
import {
  AgentCursorPayload,
  CaptionStyle,
  ClipMask,
  ClipMotion,
  ClipTransform,
  ColorGrade,
  ExportRequest,
  LiveAgentCursor,
  MediaAsset,
  Snapshot,
  TextStyle,
  Track,
  TrackKind,
  Transition,
  TtsRequest,
  formatDurationShort,
} from "./types";
import { PreviewPlayer } from "./components/PreviewPlayer";
import { PendingAssetDrop, Timeline } from "./components/Timeline";
import { Inspector } from "./components/Inspector";
import { ExportModal } from "./components/ExportModal";
import {
  AgentCursorOverlay,
  buildMultiCursorSwarmDemoSteps,
  resolveAgentCursorTarget,
} from "./components/AgentCursorOverlay";

export default function App() {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [playhead, setPlayhead] = useState<number>(0);
  const [isPlaying, setIsPlaying] = useState<boolean>(false);
  const [selectedClipId, setSelectedClipId] = useState<string | null>(null);
  const [selectedCaptionId, setSelectedCaptionId] = useState<string | null>(null);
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

  const playheadRef = useRef<number>(0);
  const durationRef = useRef<number>(0);
  const pendingDropRef = useRef<PendingAssetDrop | null>(null);
  const demoTimersRef = useRef<number[]>([]);
  const refreshTimerRef = useRef<number | null>(null);

  const flash = useCallback((msg: string) => {
    setStatusMsg(msg);
    setTimeout(() => {
      setStatusMsg((cur) => (cur === msg ? null : cur));
    }, 3000);
  }, []);

  const applySnap = useCallback((s: Snapshot) => {
    setSnap(s);
    durationRef.current = s.duration;
  }, []);

  const refresh = useCallback(async () => {
    try {
      const s = await invoke<Snapshot>("get_snapshot");
      applySnap(s);
    } catch (e) {
      console.error("Failed to fetch snapshot:", e);
    }
  }, [applySnap]);

  useEffect(() => {
    refresh();
  }, [refresh]);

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
    const steps = buildMultiCursorSwarmDemoSteps();
    for (const step of steps) {
      const tid = window.setTimeout(() => {
        for (const c of step.cursors) {
          applyCursorPayload(c);
        }
      }, step.delayMs);
      demoTimersRef.current.push(tid);
    }
    flash("多智能体多鼠标协同演示已启动 (5 Agents)");
  }, [applyCursorPayload, flash]);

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

    (async () => {
      unlistenProj = await listen("project-updated", () => {
        if (refreshTimerRef.current !== null) return;
        refreshTimerRef.current = window.setTimeout(() => {
          refreshTimerRef.current = null;
          refresh();
        }, 45);
      });
      unlistenExp = await listen<{ jobId: string; progress: number }>(
        "export-progress",
        (ev) => {
          setExportProgressMap((prev) => ({
            ...prev,
            [ev.payload.jobId]: ev.payload.progress,
          }));
        }
      );
      unlistenPlay = await listen<{ action: string; time?: number }>(
        "playback-command",
        (ev) => {
          if (typeof ev.payload.time === "number") {
            playheadRef.current = ev.payload.time;
            setPlayhead(ev.payload.time);
          }
          if (ev.payload.action === "play") setIsPlaying(true);
          if (ev.payload.action === "pause") setIsPlaying(false);
        }
      );
      unlistenCursor = await listen<AgentCursorPayload>("agent-cursor", (ev) => {
        applyCursorPayload(ev.payload);
      });
      unlistenCursorClear = await listen<{ agentId?: string | null }>(
        "agent-cursor-clear",
        (ev) => {
          const aid = ev.payload?.agentId;
          if (aid) {
            setAgentCursors((prev) => prev.filter((c) => c.agentId !== aid));
          } else {
            setAgentCursors([]);
          }
        }
      );
    })();

    return () => {
      if (refreshTimerRef.current !== null) {
        window.clearTimeout(refreshTimerRef.current);
        refreshTimerRef.current = null;
      }
      unlistenProj?.();
      unlistenExp?.();
      unlistenPlay?.();
      unlistenCursor?.();
      unlistenCursorClear?.();
    };
  }, [refresh, applyCursorPayload]);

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
              flash(`正在导入拖入的 ${mediaFiles.length} 个媒体文件...`);
              try {
                const s = await invoke<Snapshot>("import_media_files", { paths: mediaFiles });
                applySnap(s);
                flash(`成功导入 ${mediaFiles.length} 个素材`);
              } catch (e) {
                flash(`导入失败: ${e}`);
              }
            }
            for (const srt of srtFiles) {
              try {
                const s = await invoke<Snapshot>("import_srt_cmd", { path: srt, append: false });
                applySnap(s);
                flash(`已导入字幕 (${s.project.captions.length} 条)`);
              } catch (e) {
                flash(`SRT 导入失败: ${e}`);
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
  }, [applySnap, flash]);

  useEffect(() => {
    if (!isPlaying) return;
    let raf = 0;
    let lastTs = performance.now();

    const step = (now: number) => {
      const dt = (now - lastTs) / 1000;
      lastTs = now;
      const maxDur = Math.max(0.1, durationRef.current);
      const next = playheadRef.current + dt;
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
    flash(`正在索引 ${paths.length} 个媒体文件...`);
    try {
      const s = await invoke<Snapshot>("import_media_files", { paths });
      applySnap(s);
      flash(`成功导入 ${paths.length} 个素材`);
    } catch (e) {
      flash(`导入失败: ${e}`);
    }
  }, [flash, applySnap]);

  const handleImportSrt = useCallback(async () => {
    const chosen = await open({
      multiple: false,
      filters: [{ name: "SubRip Subtitle", extensions: ["srt"] }],
    });
    if (!chosen || Array.isArray(chosen)) return;
    try {
      const s = await invoke<Snapshot>("import_srt_cmd", { path: chosen, append: false });
      applySnap(s);
      flash(`已导入 ${s.project.captions.length} 条字幕`);
    } catch (e) {
      flash(`SRT 导入失败: ${e}`);
    }
  }, [flash, applySnap]);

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
        flash(`添加失败: ${e}`);
      }
    },
    [flash, applySnap]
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
              flash(`已拖入 ${drop.trackName} @ ${drop.start.toFixed(2)}s`);
            });
          }
        }
      };

      window.addEventListener("mousemove", onMove);
      window.addEventListener("mouseup", onUp);
    },
    [handleAddClip, flash]
  );

  const handleSplitAtPlayhead = useCallback(async () => {
    if (!snap) return;
    const t = playheadRef.current;
    const candidate =
      snap.project.clips.find(
        (c) => c.id === selectedClipId && t > c.start + 0.04 && t < c.start + c.duration - 0.04
      ) ??
      snap.project.clips.find(
        (c) => t > c.start + 0.04 && t < c.start + c.duration - 0.04
      );
    if (!candidate) {
      flash("请将播放头移至片段内部后再分割");
      return;
    }
    try {
      const s = await invoke<Snapshot>("split_clip_cmd", {
        clipId: candidate.id,
        at: t,
      });
      applySnap(s);
    } catch (e) {
      flash(`分割失败: ${e}`);
    }
  }, [snap, selectedClipId, flash, applySnap]);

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
        flash(`删除失败: ${e}`);
      }
    },
    [selectedClipId, selectedCaptionId, flash, applySnap]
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
      flash("工程已保存");
    } catch (e) {
      flash(`保存失败: ${e}`);
    }
  }, [snap, flash, applySnap]);

  const handleOpenProject = useCallback(async () => {
    const chosen = await open({
      multiple: false,
      filters: [{ name: "CutRoom Project", extensions: ["cutroom", "json"] }],
    });
    if (!chosen || Array.isArray(chosen)) return;
    try {
      applySnap(await invoke<Snapshot>("load_project_cmd", { path: chosen }));
      seek(0);
      flash("工程已打开");
    } catch (e) {
      flash(`打开失败: ${e}`);
    }
  }, [flash, seek, applySnap]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;

      if (e.code === "Space") {
        e.preventDefault();
        setIsPlaying((p) => !p);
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
  }, [handleSplitAtPlayhead, handleDeleteSelected, handleUndo, handleRedo, handleSaveProject, snap, applySnap]);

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
        正在初始化 CutRoom Phase 3 硬件与特效引擎...
      </div>
    );
  }

  return (
    <div className="app-shell">
      <header className="topbar">
        <div className="topbar-group">
          <div className="brand">
            <div className="brand-mark">C</div>
            <span>CutRoom</span>
          </div>

          <div style={{ width: 1, height: 14, background: "var(--border)", margin: "0 4px" }} />

          <button
            className="btn-icon"
            title="新建工程"
            onClick={() => invoke<Snapshot>("new_project_cmd").then(applySnap)}
          >
            <FilePlus size={14} />
          </button>
          <button className="btn-icon" title="打开工程 (.cutroom)" onClick={handleOpenProject}>
            <FolderOpen size={14} />
          </button>
          <button className="btn-icon" title="保存工程 (Ctrl+S)" onClick={handleSaveProject}>
            <Save size={14} />
          </button>

          <div style={{ width: 1, height: 14, background: "var(--border)", margin: "0 4px" }} />

          <button className="btn-icon" title="撤销 (Ctrl+Z)" disabled={!snap.canUndo} onClick={handleUndo}>
            <Undo2 size={14} />
          </button>
          <button className="btn-icon" title="重做 (Ctrl+Y)" disabled={!snap.canRedo} onClick={handleRedo}>
            <Redo2 size={14} />
          </button>
        </div>

        <div className="topbar-center">
          <span style={{ color: "var(--text-primary)", fontWeight: 500 }}>
            {snap.project.name}
          </span>
          <span className="tabular" style={{ fontSize: 10.5, color: "var(--text-muted)" }}>
            {snap.project.width}×{snap.project.height} · {Math.round(snap.project.fps)}fps
          </span>
          {statusMsg && <span className="pill accent">{statusMsg}</span>}
        </div>

        <div className="topbar-right">
          <span
            className="pill ok"
            title={snap.runtime.ffmpegPath || "未检测到 FFmpeg"}
          >
            <span
              style={{
                width: 6,
                height: 6,
                borderRadius: 999,
                background: snap.runtime.nvencH264 ? "#34d399" : "#71717a",
              }}
            />
            {snap.runtime.nvencH264 ? "NVENC" : "CPU"}
          </span>
          <button
            className={`btn-agents-live ${agentCursors.length > 0 ? "has-active" : ""} ${!agentCursorsEnabled ? "is-muted" : ""}`}
            title={
              agentCursors.length > 0
                ? `${agentCursors.length} 个 AI 智能体多鼠标正在协同工作（点击切换显示/隐藏，右键体验演示）`
                : "多智能体多鼠标协同模式（点击开启演示或切换光标显示）"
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
                ? `${agentCursors.length} Agents Live`
                : agentCursorsEnabled
                ? "Multi-Cursor"
                : "Cursors Off"}
            </span>
          </button>
          <button
            className="btn-magic"
            data-agent-target="btn-mcp"
            title={`AI Agent MCP 协同服务 (${snap.runtime.mcpEndpoint} · 44个工具)`}
            onClick={() => setInspectorTab((t) => (t === "mcp" ? "inspector" : "mcp"))}
          >
            <Sparkles size={11} />
            <span>Magic MCP</span>
            <span className="tabular" style={{ opacity: 0.6, fontSize: 10 }}>
              44
            </span>
          </button>
          <button
            className="btn-export"
            data-agent-target="btn-export"
            onClick={() => {
              setActiveExportJobId(null);
              setExportOpen(true);
            }}
          >
            <span>Export</span>
          </button>
        </div>
      </header>

      <div className="workspace-upper">
        <aside className="panel-library" data-agent-target="media-bin">
          <div className="panel-header">
            <span>MEDIA ({snap.project.assets.length})</span>
            <div style={{ display: "flex", alignItems: "center", gap: 2 }}>
              <button
                className="btn-icon"
                style={{ width: 24, height: 24 }}
                title="导入视频 / 音频 / 图片"
                onClick={handleImportMedia}
              >
                <Upload size={13} />
              </button>
            </div>
          </div>
          <div className="panel-body">
            {snap.project.assets.length > 0 && (
              <div className="media-search">
                <Search size={12} />
                <input
                  type="text"
                  placeholder="搜索素材..."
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
                <div style={{ fontWeight: 500, fontSize: 12, marginBottom: 4 }}>导入或直接拖入本地素材</div>
                <div style={{ fontSize: 10.5, color: "var(--text-muted)", lineHeight: 1.5 }}>
                  MP4 · MOV · MKV · MP3 · WAV · PNG · JPG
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
                    title={`${asset.name}\n按住左键拖拽到下方轨道，或双击 / 点右上角 + 添加`}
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
                        className="media-add-btn"
                        onClick={(e) => {
                          e.stopPropagation();
                          handleAddClip(asset.id);
                        }}
                        title="追加到时间线"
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
            flash(`已选中放大焦点 (${Math.round(fx * 100)}%, ${Math.round(fy * 100)}%)`);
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
              flash(motion ? `已套用运镜：${motion.preset}` : "已清除运镜");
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
              flash("音效已铺入时间线");
            } catch (e) {
              flash(`音效插入失败: ${e}`);
            }
          }}
          onRefreshFonts={() =>
            invoke<Snapshot>("refresh_fonts_cmd").then((s) => {
              applySnap(s);
              flash(`已扫描 ${s.fonts.length} 款字体`);
            })
          }
          onOpenFontsFolder={() => {
            invoke("open_fonts_folder").catch(() => {});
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
              flash(`已添加 ${scale.toFixed(1)}x 平滑推拉放大`);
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
            flash("正在检测并剪除静音气口...");
            try {
              const s = await invoke<Snapshot>("cut_silences_cmd", {
                clipId,
                noiseDb: -34,
                minDuration: 0.45,
              });
              applySnap(s);
              flash("静音气口已自动剪除");
            } catch (e) {
              flash(`去静音失败: ${e}`);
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
          onGenerateVoiceover={async (req: TtsRequest) => {
            flash("正在生成配音...");
            try {
              const s = await invoke<Snapshot>("generate_voiceover_cmd", { request: req });
              applySnap(s);
              flash("配音已生成并铺入时间线");
            } catch (e) {
              flash(`配音失败: ${e}`);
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
        project={snap.project}
        mediaBaseUrl={snap.runtime.mediaBaseUrl}
        playhead={playhead}
        duration={snap.duration}
        selectedClipId={selectedClipId}
        selectedCaptionId={selectedCaptionId}
        draggingAsset={draggingAsset}
        pendingDropRef={pendingDropRef}
        onSelectClip={setSelectedClipId}
        onSelectCaption={setSelectedCaptionId}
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
        onDeleteSelected={handleDeleteSelected}
        onAddTitle={() =>
          invoke<Snapshot>("add_title_cmd", {
            text: "CutRoom 动效标题",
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
            text: "在这里输入字幕内容",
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
              {formatDurationShort(draggingAsset.asset.duration)} · 拖至轨道松开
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
          <div style={{ fontSize: 15, fontWeight: 600 }}>松开鼠标即可导入视频 / 音频 / 图片 / SRT 字幕</div>
        </div>
      )}

      {/* Live Multi-Agent Multiplayer Cursors Overlay (v0.5.0) */}
      <AgentCursorOverlay cursors={agentCursors} enabled={agentCursorsEnabled} />

      {exportOpen && (
        <ExportModal
          project={snap.project}
          runtime={snap.runtime}
          activeJob={activeExportJob}
          onClose={() => setExportOpen(false)}
          onStartExport={async (req: ExportRequest) => {
            const jobId = await invoke<string>("start_export_cmd", { request: req });
            setActiveExportJobId(jobId);
            await refresh();
          }}
          onOpenInExplorer={(path) => {
            invoke("open_in_explorer", { path }).catch(() => {});
          }}
        />
      )}
    </div>
  );
}
