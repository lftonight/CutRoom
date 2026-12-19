import React, { useMemo, useRef, useState } from "react";
import {
  Scissors,
  Trash2,
  Type,
  ZoomIn,
  ZoomOut,
  Eye,
  EyeOff,
  Volume2,
  VolumeX,
  Lock,
  Unlock,
  Plus,
  Sparkles,
  Captions,
  FileText,
} from "lucide-react";
import {
  CaptionItem,
  Clip,
  MediaAsset,
  Project,
  Track,
  TrackKind,
  formatTimecode,
} from "../types";

export interface PendingAssetDrop {
  trackId: string;
  trackName: string;
  start: number;
}

interface TimelineProps {
  project: Project;
  playhead: number;
  duration: number;
  selectedClipId: string | null;
  selectedCaptionId: string | null;
  draggingAsset: { asset: MediaAsset; x: number; y: number } | null;
  pendingDropRef: React.MutableRefObject<PendingAssetDrop | null>;
  onSelectClip: (clipId: string | null) => void;
  onSelectCaption: (captionId: string | null) => void;
  onSeek: (time: number) => void;
  onMoveClip: (clipId: string, start: number, trackId?: string) => void;
  onTrimClip: (clipId: string, start?: number, end?: number) => void;
  onSplitAtPlayhead: () => void;
  onDeleteSelected: (ripple: boolean) => void;
  onAddTitle: () => void;
  onAddCaptionAtPlayhead: () => void;
  onImportSrt: () => void;
  onToggleCaptionsHidden: () => void;
  onAddTrack: (kind: TrackKind) => void;
  onUpdateTrack: (trackId: string, patch: Partial<Track>) => void;
  onDropAssetOnTrack: (assetId: string, start: number, trackId: string) => void;
}

type DragState =
  | {
      mode: "move";
      clip: Clip;
      originX: number;
      originY: number;
      previewStart: number;
      previewTrackId: string;
    }
  | {
      mode: "trim-left";
      clip: Clip;
      originX: number;
      previewStart: number;
    }
  | {
      mode: "trim-right";
      clip: Clip;
      originX: number;
      previewEnd: number;
    };

const ROW_HEIGHT = 54;
const CAPTION_ROW_HEIGHT = 34;
const RULER_HEIGHT = 26;

export const Timeline: React.FC<TimelineProps> = ({
  project,
  playhead,
  duration,
  selectedClipId,
  selectedCaptionId,
  draggingAsset,
  pendingDropRef,
  onSelectClip,
  onSelectCaption,
  onSeek,
  onMoveClip,
  onTrimClip,
  onSplitAtPlayhead,
  onDeleteSelected,
  onAddTitle,
  onAddCaptionAtPlayhead,
  onImportSrt,
  onToggleCaptionsHidden,
  onAddTrack,
  onUpdateTrack,
  onDropAssetOnTrack,
}) => {
  const [pps, setPps] = useState<number>(64);
  const [drag, setDrag] = useState<DragState | null>(null);
  const [snapTime, setSnapTime] = useState<number | null>(null);
  const timelineBodyRef = useRef<HTMLDivElement | null>(null);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const headersRef = useRef<HTMLDivElement | null>(null);

  const orderedTracks = useMemo(() => {
    const videos = project.tracks.filter((t) => t.kind === "video").reverse();
    const audios = project.tracks.filter((t) => t.kind === "audio");
    return [...videos, ...audios];
  }, [project.tracks]);

  const trackNameMap = useMemo(
    () => new Map(project.tracks.map((t) => [t.id, t.name])),
    [project.tracks]
  );

  const assetMap = useMemo(
    () => new Map(project.assets.map((a) => [a.id, a])),
    [project.assets]
  );

  const totalSeconds = Math.max(30, Math.ceil(duration + 15));
  const canvasWidth = Math.max(900, totalSeconds * pps);

  const selectedClip = useMemo(
    () => project.clips.find((c) => c.id === selectedClipId) ?? null,
    [project.clips, selectedClipId]
  );

  const snapPoints = useMemo(() => {
    const pts = new Set<number>([0, playhead]);
    for (const c of project.clips) {
      pts.add(c.start);
      pts.add(c.start + c.duration);
    }
    for (const m of project.markers) pts.add(m.time);
    return Array.from(pts);
  }, [project.clips, project.markers, playhead]);

  const applySnap = (rawTime: number): number => {
    const thresholdSec = 8 / pps;
    let best = rawTime;
    let bestDist = thresholdSec;
    let snapped: number | null = null;
    for (const pt of snapPoints) {
      const d = Math.abs(rawTime - pt);
      if (d < bestDist) {
        bestDist = d;
        best = pt;
        snapped = pt;
      }
    }
    setSnapTime(snapped);
    return Math.max(0, best);
  };

  const tickStep = pps >= 110 ? 1 : pps >= 50 ? 2 : pps >= 24 ? 5 : 10;
  const ticks: number[] = [];
  for (let t = 0; t <= totalSeconds; t += tickStep) ticks.push(t);

  const xToTime = (clientX: number): number => {
    const el = scrollRef.current;
    if (!el) return 0;
    const rect = el.getBoundingClientRect();
    const x = clientX - rect.left + el.scrollLeft;
    return Math.max(0, x / pps);
  };

  // Compute live pointer drop preview when dragging an asset from the Media Library
  const assetDropPreview = useMemo(() => {
    if (!draggingAsset) {
      pendingDropRef.current = null;
      return null;
    }
    const bodyEl = timelineBodyRef.current;
    const scrollEl = scrollRef.current;
    if (!bodyEl || !scrollEl) {
      pendingDropRef.current = null;
      return null;
    }
    const bodyRect = bodyEl.getBoundingClientRect();
    const scrollRect = scrollEl.getBoundingClientRect();

    // Generous hit area covering the whole timeline body + 18px above ruler
    if (
      draggingAsset.x < bodyRect.left ||
      draggingAsset.x > bodyRect.right ||
      draggingAsset.y < bodyRect.top - 18 ||
      draggingAsset.y > bodyRect.bottom + 8
    ) {
      pendingDropRef.current = null;
      return null;
    }

    const rawTime = Math.max(
      0,
      (draggingAsset.x - scrollRect.left + scrollEl.scrollLeft) / pps
    );
    const thresholdSec = 10 / pps;
    let snapped = rawTime;
    let bestDist = thresholdSec;
    for (const pt of snapPoints) {
      const d = Math.abs(rawTime - pt);
      if (d < bestDist) {
        bestDist = d;
        snapped = pt;
      }
    }

    const desiredKind: TrackKind =
      draggingAsset.asset.kind === "audio" ? "audio" : "video";
    const relY =
      draggingAsset.y -
      scrollRect.top +
      scrollEl.scrollTop -
      RULER_HEIGHT -
      CAPTION_ROW_HEIGHT;
    const rowIdx = Math.floor(relY / ROW_HEIGHT);
    const hoveredTrack =
      rowIdx >= 0 && rowIdx < orderedTracks.length
        ? orderedTracks[rowIdx]
        : undefined;

    const targetTrack =
      hoveredTrack &&
      hoveredTrack.kind === desiredKind &&
      !hoveredTrack.locked
        ? hoveredTrack
        : project.tracks.find((t) => t.kind === desiredKind && !t.locked) ??
          null;

    if (!targetTrack) {
      pendingDropRef.current = null;
      return null;
    }

    const start = Math.max(0, snapped);
    pendingDropRef.current = {
      trackId: targetTrack.id,
      trackName: targetTrack.name,
      start,
    };
    const previewDur =
      draggingAsset.asset.kind === "image"
        ? 5.0
        : Math.max(0.5, draggingAsset.asset.duration);
    return {
      trackId: targetTrack.id,
      trackName: targetTrack.name,
      start,
      duration: previewDur,
      name: draggingAsset.asset.name,
    };
  }, [draggingAsset, orderedTracks, pps, project.tracks, snapPoints, pendingDropRef]);

  const handleRulerMouseDown = (e: React.MouseEvent) => {
    e.preventDefault();
    onSeek(xToTime(e.clientX));
    const onMove = (ev: MouseEvent) => onSeek(xToTime(ev.clientX));
    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  const startClipDrag = (
    e: React.MouseEvent,
    clip: Clip,
    mode: "move" | "trim-left" | "trim-right"
  ) => {
    e.stopPropagation();
    e.preventDefault();
    onSelectCaption(null);
    onSelectClip(clip.id);

    const originX = e.clientX;
    const originY = e.clientY;
    const initialTrackIdx = orderedTracks.findIndex((t) => t.id === clip.trackId);

    const initial: DragState =
      mode === "move"
        ? {
            mode: "move",
            clip,
            originX,
            originY,
            previewStart: clip.start,
            previewTrackId: clip.trackId,
          }
        : mode === "trim-left"
        ? { mode: "trim-left", clip, originX, previewStart: clip.start }
        : {
            mode: "trim-right",
            clip,
            originX,
            previewEnd: clip.start + clip.duration,
          };

    let latest = initial;
    setDrag(initial);

    const onMove = (ev: MouseEvent) => {
      const dxSec = (ev.clientX - originX) / pps;
      if (mode === "move") {
        const rawStart = Math.max(0, clip.start + dxSec);
        const snappedStart = applySnap(rawStart);
        const rowDelta = Math.round((ev.clientY - originY) / ROW_HEIGHT);
        const targetIdx = Math.max(
          0,
          Math.min(orderedTracks.length - 1, initialTrackIdx + rowDelta)
        );
        const candidateTrack = orderedTracks[targetIdx];
        const validTrackId =
          candidateTrack &&
          candidateTrack.kind === (clip.kind === "audio" ? "audio" : "video") &&
          !candidateTrack.locked
            ? candidateTrack.id
            : clip.trackId;
        latest = {
          mode: "move",
          clip,
          originX,
          originY,
          previewStart: snappedStart,
          previewTrackId: validTrackId,
        };
      } else if (mode === "trim-left") {
        const maxStart = clip.start + clip.duration - 0.1;
        const raw = Math.max(0, Math.min(maxStart, clip.start + dxSec));
        latest = {
          mode: "trim-left",
          clip,
          originX,
          previewStart: applySnap(raw),
        };
      } else {
        const minEnd = clip.start + 0.1;
        const raw = Math.max(minEnd, clip.start + clip.duration + dxSec);
        latest = {
          mode: "trim-right",
          clip,
          originX,
          previewEnd: applySnap(raw),
        };
      }
      setDrag(latest);
    };

    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      setDrag(null);
      setSnapTime(null);
      if (latest.mode === "move") {
        if (
          Math.abs(latest.previewStart - clip.start) > 0.005 ||
          latest.previewTrackId !== clip.trackId
        ) {
          onMoveClip(clip.id, latest.previewStart, latest.previewTrackId);
        }
      } else if (latest.mode === "trim-left") {
        if (Math.abs(latest.previewStart - clip.start) > 0.005) {
          onTrimClip(clip.id, latest.previewStart, undefined);
        }
      } else if (latest.mode === "trim-right") {
        if (Math.abs(latest.previewEnd - (clip.start + clip.duration)) > 0.005) {
          onTrimClip(clip.id, undefined, latest.previewEnd);
        }
      }
    };

    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  const handleWheel = (e: React.WheelEvent) => {
    if (e.ctrlKey) {
      e.preventDefault();
      setPps((prev) =>
        Math.max(12, Math.min(240, prev * (e.deltaY < 0 ? 1.18 : 0.85)))
      );
    }
  };

  const handleScrollSync = () => {
    if (scrollRef.current && headersRef.current) {
      headersRef.current.scrollTop = scrollRef.current.scrollTop;
    }
  };

  return (
    <div className="timeline-dock" style={{ height: 324 }} onWheel={handleWheel}>
      <div className="timeline-toolbar">
        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
          <button className="btn" title="在播放头位置分割片段 (S)" onClick={onSplitAtPlayhead}>
            <Scissors size={13} />
            <span>分割</span>
          </button>
          <button
            className="btn"
            title="删除选中片段 (Delete)"
            disabled={!selectedClip}
            onClick={() => onDeleteSelected(false)}
          >
            <Trash2 size={13} />
            <span>删除</span>
          </button>
          <button
            className="btn"
            title="波纹删除并自动补齐空隙 (Shift+Delete)"
            disabled={!selectedClip}
            onClick={() => onDeleteSelected(true)}
          >
            <span>波纹删除</span>
          </button>
          <div style={{ width: 1, height: 18, background: "var(--border)", margin: "0 2px" }} />
          <button className="btn" title="添加带入场动效的文字标题" onClick={onAddTitle}>
            <Type size={13} />
            <span>标题</span>
          </button>
          <button className="btn" title="在播放头添加字幕" onClick={onAddCaptionAtPlayhead}>
            <Captions size={13} />
            <span>+字幕</span>
          </button>
          <button className="btn" title="导入本地 .srt 字幕文件" onClick={onImportSrt}>
            <FileText size={13} />
            <span>SRT</span>
          </button>
          <div style={{ width: 1, height: 18, background: "var(--border)", margin: "0 2px" }} />
          <button className="btn" onClick={() => onAddTrack("video")} title="新增视频轨">
            <Plus size={12} /> V
          </button>
          <button className="btn" onClick={() => onAddTrack("audio")} title="新增音频轨">
            <Plus size={12} /> A
          </button>
        </div>

        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <span style={{ fontSize: 11, color: "var(--text-muted)" }}>
            Space 播放 · S 分割 · Del 删除 · Ctrl+滚轮 缩放
          </span>
          <button
            className="btn-icon"
            onClick={() => setPps((p) => Math.max(12, p / 1.25))}
            title="缩小时间线"
          >
            <ZoomOut size={14} />
          </button>
          <input
            type="range"
            min={12}
            max={220}
            value={pps}
            onChange={(e) => setPps(Number(e.target.value))}
            style={{ width: 84 }}
          />
          <button
            className="btn-icon"
            onClick={() => setPps((p) => Math.min(220, p * 1.25))}
            title="放大时间线"
          >
            <ZoomIn size={14} />
          </button>
        </div>
      </div>

      <div ref={timelineBodyRef} className="timeline-body">
        <div className="track-headers">
          <div className="ruler-corner">
            <span>轨道</span>
            <span>{orderedTracks.length + 1}</span>
          </div>
          <div ref={headersRef} style={{ flex: 1, overflow: "hidden" }}>
            {/* Dedicated CC Caption Track Header */}
            <div
              className="track-header-row"
              style={{ height: CAPTION_ROW_HEIGHT, background: "#141720" }}
            >
              <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                <span
                  style={{
                    width: 6,
                    height: 16,
                    borderRadius: 3,
                    background: "#06b6d4",
                  }}
                />
                <span style={{ fontWeight: 700, fontSize: 11, color: "#67e8f9" }}>
                  CC 字幕
                </span>
                <span style={{ fontSize: 10, color: "var(--text-muted)" }}>
                  ({project.captions.length})
                </span>
              </div>
              <button
                className={`btn-icon ${project.captionsHidden ? "active" : ""}`}
                style={{ width: 22, height: 22 }}
                title={project.captionsHidden ? "显示字幕轨" : "隐藏字幕轨"}
                onClick={onToggleCaptionsHidden}
              >
                {project.captionsHidden ? <EyeOff size={12} /> : <Eye size={12} />}
              </button>
            </div>

            {orderedTracks.map((tr) => (
              <div key={tr.id} className="track-header-row">
                <div style={{ display: "flex", alignItems: "center", gap: 6, minWidth: 0 }}>
                  <span
                    style={{
                      width: 6,
                      height: 22,
                      borderRadius: 3,
                      background:
                        tr.kind === "video" ? "var(--video-clip)" : "var(--audio-clip)",
                      flexShrink: 0,
                    }}
                  />
                  <span
                    style={{
                      fontWeight: 600,
                      fontSize: 12,
                      color:
                        tr.hidden || tr.muted
                          ? "var(--text-muted)"
                          : "var(--text-primary)",
                    }}
                  >
                    {tr.name}
                  </span>
                  {tr.duckUnder && (
                    <span
                      title={`人声闪避: 低于 ${trackNameMap.get(tr.duckUnder) || ""} (${tr.duckDb}dB)`}
                      style={{
                        fontSize: 9.5,
                        padding: "0 4px",
                        borderRadius: 3,
                        background: "rgba(245,158,11,0.18)",
                        color: "#fcd34d",
                      }}
                    >
                      ↓{trackNameMap.get(tr.duckUnder) || "A1"}
                    </span>
                  )}
                </div>
                <div style={{ display: "flex", alignItems: "center", gap: 2 }}>
                  {tr.kind === "video" ? (
                    <button
                      className={`btn-icon ${tr.hidden ? "active" : ""}`}
                      style={{ width: 22, height: 22 }}
                      title={tr.hidden ? "显示轨道" : "隐藏轨道"}
                      onClick={() => onUpdateTrack(tr.id, { hidden: !tr.hidden })}
                    >
                      {tr.hidden ? <EyeOff size={12} /> : <Eye size={12} />}
                    </button>
                  ) : (
                    <>
                      <button
                        className={`btn-icon ${tr.muted ? "active" : ""}`}
                        style={{ width: 22, height: 22 }}
                        title="静音 (M)"
                        onClick={() => onUpdateTrack(tr.id, { muted: !tr.muted })}
                      >
                        {tr.muted ? <VolumeX size={12} /> : <Volume2 size={12} />}
                      </button>
                      <button
                        className={`btn-icon ${tr.solo ? "active" : ""}`}
                        style={{ width: 22, height: 22, fontSize: 10, fontWeight: 700 }}
                        title="独奏 (S)"
                        onClick={() => onUpdateTrack(tr.id, { solo: !tr.solo })}
                      >
                        S
                      </button>
                    </>
                  )}
                  <button
                    className={`btn-icon ${tr.locked ? "active" : ""}`}
                    style={{ width: 22, height: 22 }}
                    title={tr.locked ? "解锁轨道" : "锁定轨道"}
                    onClick={() => onUpdateTrack(tr.id, { locked: !tr.locked })}
                  >
                    {tr.locked ? <Lock size={11} /> : <Unlock size={11} />}
                  </button>
                </div>
              </div>
            ))}
          </div>
        </div>

        <div
          ref={scrollRef}
          className="track-scroll"
          onScroll={handleScrollSync}
          onClick={() => {
            onSelectClip(null);
            onSelectCaption(null);
          }}
        >
          <div style={{ width: canvasWidth, position: "relative", minHeight: "100%" }}>
            {/* Time Ruler */}
            <div
              onMouseDown={handleRulerMouseDown}
              style={{
                height: RULER_HEIGHT,
                position: "sticky",
                top: 0,
                zIndex: 20,
                background: "#13161d",
                borderBottom: "1px solid var(--border)",
                cursor: "ew-resize",
              }}
            >
              {project.inPoint != null &&
                project.outPoint != null &&
                project.outPoint > project.inPoint && (
                  <div
                    style={{
                      position: "absolute",
                      top: 0,
                      bottom: 0,
                      left: project.inPoint * pps,
                      width: (project.outPoint - project.inPoint) * pps,
                      background: "rgba(245, 158, 11, 0.22)",
                      borderLeft: "2px solid var(--accent)",
                      borderRight: "2px solid var(--accent)",
                      pointerEvents: "none",
                    }}
                  />
                )}

              {ticks.map((t) => (
                <div
                  key={t}
                  style={{
                    position: "absolute",
                    left: t * pps,
                    top: 0,
                    bottom: 0,
                    borderLeft: "1px solid #2b303e",
                    paddingLeft: 4,
                    fontSize: 10,
                    color: "#7c8498",
                    lineHeight: "22px",
                    pointerEvents: "none",
                  }}
                  className="tabular"
                >
                  {Math.floor(t / 60)}:{String(t % 60).padStart(2, "0")}
                </div>
              ))}

              {project.markers.map((m) => (
                <div
                  key={m.id}
                  title={`${m.label} (${m.time.toFixed(2)}s)`}
                  style={{
                    position: "absolute",
                    left: m.time * pps - 4,
                    top: 3,
                    width: 8,
                    height: 10,
                    background: m.color || "#f59e0b",
                    clipPath: "polygon(0 0, 100% 0, 100% 65%, 50% 100%, 0 65%)",
                  }}
                />
              ))}
            </div>

            {/* CC Caption Track Lane */}
            <div
              style={{
                height: CAPTION_ROW_HEIGHT,
                borderBottom: "1px solid #1e293b",
                position: "relative",
                background: "#0d131a",
                opacity: project.captionsHidden ? 0.4 : 1,
              }}
            >
              {project.captions.map((cap: CaptionItem) => {
                const isSel = cap.id === selectedCaptionId;
                return (
                  <div
                    key={cap.id}
                    onClick={(e) => {
                      e.stopPropagation();
                      onSelectClip(null);
                      onSelectCaption(cap.id);
                      onSeek(cap.start + 0.05);
                    }}
                    title={`${cap.text} (${cap.start.toFixed(2)}s - ${cap.end.toFixed(2)}s)`}
                    style={{
                      position: "absolute",
                      left: cap.start * pps,
                      width: Math.max(18, (cap.end - cap.start) * pps),
                      top: 4,
                      bottom: 4,
                      borderRadius: 5,
                      background: isSel ? "#0e7490" : "#153644",
                      border: isSel
                        ? "1.5px solid #22d3ee"
                        : "1px solid rgba(34, 211, 238, 0.35)",
                      padding: "2px 6px",
                      fontSize: 10.5,
                      color: "#ecfeff",
                      whiteSpace: "nowrap",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      cursor: "pointer",
                      lineHeight: "20px",
                    }}
                  >
                    {cap.text}
                  </div>
                );
              })}
            </div>

            {/* Video & Audio Track Lanes */}
            {orderedTracks.map((tr) => {
              const clipsInTrack = project.clips.filter((c) => {
                if (drag && drag.mode === "move" && drag.clip.id === c.id) {
                  return drag.previewTrackId === tr.id;
                }
                return c.trackId === tr.id;
              });
              const isDropTarget = assetDropPreview?.trackId === tr.id;

              return (
                <div
                  key={tr.id}
                  onDragOver={(e) => {
                    e.preventDefault();
                    e.dataTransfer.dropEffect = "copy";
                  }}
                  onDrop={(e) => {
                    e.preventDefault();
                    const assetId = e.dataTransfer.getData("application/x-cutroom-asset");
                    if (assetId) {
                      onDropAssetOnTrack(assetId, xToTime(e.clientX), tr.id);
                    }
                  }}
                  style={{
                    height: ROW_HEIGHT,
                    borderBottom: isDropTarget
                      ? "1px solid rgba(245, 158, 11, 0.75)"
                      : "1px solid #1c202a",
                    position: "relative",
                    background: isDropTarget
                      ? "rgba(245, 158, 11, 0.13)"
                      : tr.locked
                      ? "repeating-linear-gradient(-45deg, #101217, #101217 8px, #14171e 8px, #14171e 16px)"
                      : tr.kind === "audio"
                      ? "#0d1112"
                      : "#0f1117",
                    transition: "background 80ms ease",
                  }}
                >
                  {/* Live Ghost Clip Preview when dragging from Media Library */}
                  {isDropTarget && assetDropPreview && (
                    <div
                      style={{
                        position: "absolute",
                        left: assetDropPreview.start * pps,
                        width: Math.max(40, assetDropPreview.duration * pps),
                        top: 4,
                        bottom: 4,
                        borderRadius: 6,
                        background: "rgba(245, 158, 11, 0.25)",
                        border: "1.5px dashed #fbbf24",
                        color: "#fef3c7",
                        fontSize: 11,
                        fontWeight: 600,
                        padding: "4px 8px",
                        display: "flex",
                        alignItems: "center",
                        gap: 6,
                        whiteSpace: "nowrap",
                        overflow: "hidden",
                        pointerEvents: "none",
                        zIndex: 15,
                      }}
                    >
                      <span>
                        + {assetDropPreview.name} · {assetDropPreview.trackName} @{" "}
                        {formatTimecode(assetDropPreview.start, project.fps)}
                      </span>
                    </div>
                  )}
                  {clipsInTrack.map((c) => {
                    let displayStart = c.start;
                    let displayDur = c.duration;
                    if (drag && drag.clip.id === c.id) {
                      if (drag.mode === "move") {
                        displayStart = drag.previewStart;
                      } else if (drag.mode === "trim-left") {
                        displayDur = c.start + c.duration - drag.previewStart;
                        displayStart = drag.previewStart;
                      } else if (drag.mode === "trim-right") {
                        displayDur = drag.previewEnd - c.start;
                      }
                    }

                    const leftPx = displayStart * pps;
                    const widthPx = Math.max(10, displayDur * pps);
                    const isSelected = c.id === selectedClipId;
                    const isLinkedToSelected =
                      !isSelected &&
                      !!selectedClip?.linkId &&
                      selectedClip.linkId === c.linkId;

                    const bg =
                      c.kind === "audio"
                        ? "var(--audio-clip-bg)"
                        : c.kind === "text"
                        ? "var(--text-clip-bg)"
                        : "var(--video-clip-bg)";
                    const accentBar =
                      c.kind === "audio"
                        ? "var(--audio-clip)"
                        : c.kind === "text"
                        ? "var(--text-clip)"
                        : "var(--video-clip)";

                    const asset = c.assetId ? assetMap.get(c.assetId) : undefined;
                    const waveform = c.kind === "audio" ? asset?.waveform ?? [] : [];
                    const zooms = c.transform?.zoomMoves ?? [];

                    return (
                      <div
                        key={c.id}
                        onClick={(e) => {
                          e.stopPropagation();
                          onSelectCaption(null);
                          onSelectClip(c.id);
                        }}
                        onMouseDown={(e) => startClipDrag(e, c, "move")}
                        style={{
                          position: "absolute",
                          left: leftPx,
                          width: widthPx,
                          top: 4,
                          bottom: 4,
                          borderRadius: 6,
                          background: bg,
                          border: isSelected
                            ? "1.5px solid #fbbf24"
                            : isLinkedToSelected
                            ? "1px dashed #fbbf24"
                            : "1px solid rgba(255,255,255,0.12)",
                          boxShadow: isSelected
                            ? "0 0 0 1px rgba(245,158,11,0.35)"
                            : undefined,
                          overflow: "hidden",
                          cursor: "grab",
                        }}
                      >
                        <div style={{ height: 3, background: accentBar, width: "100%" }} />

                        {waveform.length > 0 && (
                          <svg
                            viewBox={`0 0 ${waveform.length} 28`}
                            preserveAspectRatio="none"
                            style={{
                              position: "absolute",
                              left: 0,
                              right: 0,
                              bottom: 2,
                              height: 26,
                              width: "100%",
                              opacity: 0.55,
                              pointerEvents: "none",
                            }}
                          >
                            {waveform.map((v, idx) => {
                              const h = Math.max(1.5, v * 26);
                              return (
                                <rect
                                  key={idx}
                                  x={idx}
                                  y={28 - h}
                                  width={0.75}
                                  height={h}
                                  fill="#34d399"
                                />
                              );
                            })}
                          </svg>
                        )}

                        {/* ZoomMove Keyframe Indicator Bars */}
                        {zooms.map((z) => (
                          <div
                            key={z.id}
                            title={`平滑放大 ${z.scale.toFixed(1)}x (${z.start.toFixed(1)}s~${(z.start + z.duration).toFixed(1)}s)`}
                            style={{
                              position: "absolute",
                              left: z.start * pps,
                              width: Math.max(8, z.duration * pps),
                              bottom: 3,
                              height: 11,
                              borderRadius: 3,
                              background: "rgba(245, 158, 11, 0.72)",
                              color: "#111317",
                              fontSize: 8.5,
                              fontWeight: 700,
                              lineHeight: "11px",
                              paddingLeft: 3,
                              overflow: "hidden",
                              pointerEvents: "none",
                            }}
                          >
                            {z.scale.toFixed(1)}x
                          </div>
                        ))}

                        <div
                          style={{
                            position: "relative",
                            zIndex: 2,
                            padding: "2px 8px",
                            display: "flex",
                            alignItems: "center",
                            justifyContent: "space-between",
                            gap: 4,
                            fontSize: 11,
                            fontWeight: 500,
                            whiteSpace: "nowrap",
                            overflow: "hidden",
                          }}
                        >
                          <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>
                            {c.name}
                          </span>
                          <span style={{ display: "flex", alignItems: "center", gap: 3, flexShrink: 0 }}>
                            {c.speed !== 1 && (
                              <span
                                style={{
                                  fontSize: 9.5,
                                  background: "rgba(0,0,0,0.45)",
                                  padding: "0 4px",
                                  borderRadius: 3,
                                  color: "#fde68a",
                                }}
                              >
                                {c.speed.toFixed(1)}x
                              </span>
                            )}
                            {c.mask?.enabled && (
                              <span
                                style={{
                                  fontSize: 9,
                                  background: "rgba(56,189,248,0.3)",
                                  padding: "0 3px",
                                  borderRadius: 2,
                                  color: "#7dd3fc",
                                }}
                              >
                                PiP
                              </span>
                            )}
                            {c.motion && c.motion.preset !== "none" && (
                              <span
                                title={`运镜: ${c.motion.preset} (${c.motion.intensity.toFixed(1)}x)`}
                                style={{
                                  fontSize: 9,
                                  background: "rgba(167,139,250,0.3)",
                                  padding: "0 3px",
                                  borderRadius: 2,
                                  color: "#ddd6fe",
                                }}
                              >
                                运镜
                              </span>
                            )}
                            {c.grade?.enabled && <Sparkles size={10} color="#fbbf24" />}
                            {c.transitionIn && (
                              <span
                                title={`转场: ${c.transitionIn.kind} (${c.transitionIn.duration.toFixed(2)}s)`}
                                style={{
                                  fontSize: 9,
                                  background: "rgba(245,158,11,0.3)",
                                  padding: "0 3px",
                                  borderRadius: 2,
                                  color: "#fde68a",
                                }}
                              >
                                T
                              </span>
                            )}
                          </span>
                        </div>

                        <div
                          onMouseDown={(e) => startClipDrag(e, c, "trim-left")}
                          style={{
                            position: "absolute",
                            left: 0,
                            top: 0,
                            bottom: 0,
                            width: 7,
                            cursor: "ew-resize",
                            zIndex: 5,
                          }}
                        />
                        <div
                          onMouseDown={(e) => startClipDrag(e, c, "trim-right")}
                          style={{
                            position: "absolute",
                            right: 0,
                            top: 0,
                            bottom: 0,
                            width: 7,
                            cursor: "ew-resize",
                            zIndex: 5,
                          }}
                        />
                      </div>
                    );
                  })}
                </div>
              );
            })}

            {snapTime !== null && (
              <div
                style={{
                  position: "absolute",
                  top: 0,
                  bottom: 0,
                  left: snapTime * pps,
                  width: 1,
                  background: "rgba(251, 191, 36, 0.7)",
                  pointerEvents: "none",
                  zIndex: 25,
                }}
              />
            )}

            <div
              style={{
                position: "absolute",
                top: 0,
                bottom: 0,
                left: playhead * pps,
                width: 1.5,
                background: "var(--accent)",
                pointerEvents: "none",
                zIndex: 30,
              }}
            >
              <div
                style={{
                  position: "absolute",
                  top: 0,
                  left: -5.5,
                  width: 12,
                  height: 14,
                  background: "var(--accent)",
                  clipPath: "polygon(0 0, 100% 0, 100% 55%, 50% 100%, 0 55%)",
                }}
              />
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
