import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  Bot,
  Cpu,
  Download,
  FilePlus,
  Film,
  FolderOpen,
  Image as ImageIcon,
  Music,
  Plus,
  Redo2,
  Save,
  Undo2,
  Upload,
} from "lucide-react";
import {
  CaptionStyle,
  ClipMask,
  ClipMotion,
  ClipTransform,
  ColorGrade,
  ExportRequest,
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
  const [draggingAsset, setDraggingAsset] = useState<{
    asset: MediaAsset;
    x: number;
    y: number;
  } | null>(null);
  const [osDropHover, setOsDropHover] = useState<boolean>(false);

  const playheadRef = useRef<number>(0);
  const durationRef = useRef<number>(0);
  const pendingDropRef = useRef<PendingAssetDrop | null>(null);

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

  useEffect(() => {
    let unlistenProj: (() => void) | undefined;
    let unlistenExp: (() => void) | undefined;
    let unlistenPlay: (() => void) | undefined;

    (async () => {
      unlistenProj = await listen("project-updated", () => {
        refresh();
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
    })();

    return () => {
      unlistenProj?.();
      unlistenExp?.();
      unlistenPlay?.();
    };
  }, [refresh]);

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

          <button
            className="btn-icon"
            title="新建工程"
            onClick={() => invoke<Snapshot>("new_project_cmd").then(applySnap)}
          >
            <FilePlus size={15} />
          </button>
          <button className="btn-icon" title="打开工程 (.cutroom)" onClick={handleOpenProject}>
            <FolderOpen size={15} />
          </button>
          <button className="btn-icon" title="保存工程 (Ctrl+S)" onClick={handleSaveProject}>
            <Save size={15} />
          </button>

          <div style={{ width: 1, height: 18, background: "var(--border)", margin: "0 4px" }} />

          <button className="btn-icon" title="撤销 (Ctrl+Z)" disabled={!snap.canUndo} onClick={handleUndo}>
            <Undo2 size={15} />
          </button>
          <button className="btn-icon" title="重做 (Ctrl+Y)" disabled={!snap.canRedo} onClick={handleRedo}>
            <Redo2 size={15} />
          </button>

          <span style={{ marginLeft: 8, color: "var(--text-primary)", fontWeight: 500 }}>
            {snap.project.name}
          </span>
          <span className="pill tabular">
            {snap.project.width}×{snap.project.height} · {Math.round(snap.project.fps)}fps
          </span>
        </div>

        <div className="topbar-group">
          {statusMsg && <span className="pill accent">{statusMsg}</span>}
          <span
            className={`pill ${snap.runtime.nvencH264 ? "ok" : ""}`}
            title={snap.runtime.ffmpegPath || "未检测到 FFmpeg"}
          >
            <Cpu size={12} />
            {snap.runtime.nvencH264 ? "NVENC GPU 就绪" : "CPU 编码"}
          </span>
          <span className="pill ok" title={`MCP 服务地址: ${snap.runtime.mcpEndpoint}`}>
            <Bot size={12} />
            MCP :{snap.runtime.serverPort} (42)
          </span>
          <button
            className="btn btn-primary"
            onClick={() => {
              setActiveExportJobId(null);
              setExportOpen(true);
            }}
          >
            <Download size={13} />
            <span>导出视频</span>
          </button>
        </div>
      </header>

      <div className="workspace-upper">
        <aside className="panel-library">
          <div className="panel-header">
            <span>素材库 ({snap.project.assets.length})</span>
            <button
              className="btn"
              style={{ padding: "2px 8px", fontSize: 11 }}
              onClick={handleImportMedia}
            >
              <Upload size={11} /> 导入
            </button>
          </div>
          <div className="panel-body">
            {snap.project.assets.length === 0 ? (
              <div
                onClick={handleImportMedia}
                style={{
                  border: "1px dashed var(--border-strong)",
                  borderRadius: 10,
                  padding: "28px 14px",
                  textAlign: "center",
                  color: "var(--text-secondary)",
                  cursor: "pointer",
                  marginTop: 8,
                }}
              >
                <Upload size={22} style={{ marginBottom: 8, opacity: 0.7 }} />
                <div style={{ fontWeight: 500, marginBottom: 4 }}>点击导入本地素材</div>
                <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                  支持 MP4 / MOV / MKV / WebM / MP3 / WAV / PNG / JPG
                </div>
              </div>
            ) : (
              <div className="media-grid">
                {snap.project.assets.map((asset) => (
                  <div
                    key={asset.id}
                    className="media-card"
                    onMouseDown={(e) => startAssetDrag(e, asset)}
                    onDoubleClick={() => handleAddClip(asset.id)}
                    style={{
                      cursor: "grab",
                      userSelect: "none",
                      opacity: draggingAsset?.asset.id === asset.id ? 0.55 : 1,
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
                        <Music size={24} color="var(--audio-clip)" />
                      ) : asset.kind === "image" ? (
                        <ImageIcon size={24} color="#818cf8" />
                      ) : (
                        <Film size={24} color="var(--video-clip)" />
                      )}
                      <span className="media-dur tabular">
                        {formatDurationShort(asset.duration)}
                      </span>
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          handleAddClip(asset.id);
                        }}
                        title="追加到时间线"
                        style={{
                          position: "absolute",
                          top: 4,
                          right: 4,
                          width: 20,
                          height: 20,
                          borderRadius: 4,
                          background: "rgba(0,0,0,0.72)",
                          color: "#fff",
                          display: "flex",
                          alignItems: "center",
                          justifyContent: "center",
                        }}
                      >
                        <Plus size={12} />
                      </button>
                    </div>
                    <div className="media-meta">
                      <div className="media-name">{asset.name}</div>
                      <div className="media-sub tabular">
                        {asset.kind === "audio"
                          ? `${asset.codec} · ${Math.round(asset.audioSampleRate / 1000)}kHz`
                          : `${asset.width}×${asset.height} · ${Math.round(asset.fps)}p`}
                      </div>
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
        />
      </div>

      <Timeline
        project={snap.project}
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
            width: 170,
            background: "rgba(22, 25, 34, 0.94)",
            border: "1.5px solid #fbbf24",
            borderRadius: 8,
            padding: 6,
            boxShadow: "0 12px 30px rgba(0,0,0,0.65)",
            display: "flex",
            alignItems: "center",
            gap: 8,
          }}
        >
          {draggingAsset.asset.thumbPath ? (
            <img
              src={`${snap.runtime.mediaBaseUrl}/thumb/${draggingAsset.asset.id}`}
              alt=""
              style={{ width: 42, height: 28, objectFit: "cover", borderRadius: 4, flexShrink: 0 }}
            />
          ) : draggingAsset.asset.kind === "audio" ? (
            <Music size={18} color="var(--audio-clip)" />
          ) : (
            <Film size={18} color="var(--video-clip)" />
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
            <div className="tabular" style={{ fontSize: 10, color: "#fde68a" }}>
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
            border: "2px dashed #fbbf24",
            background: "rgba(14, 15, 18, 0.72)",
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            gap: 10,
            color: "#fef3c7",
          }}
        >
          <Upload size={38} color="#fbbf24" />
          <div style={{ fontSize: 16, fontWeight: 700 }}>松开鼠标即可导入视频 / 音频 / 图片 / SRT 字幕</div>
        </div>
      )}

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
