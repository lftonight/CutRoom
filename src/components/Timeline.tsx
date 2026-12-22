import React, { useMemo, useRef, useState } from "react";
import {
  Scissors,
  Trash2,
  Type,
  ZoomIn,
  ZoomOut,
  Eye,
  EyeOff,
  VolumeX,
  Lock,
  Unlock,
  Plus,
  Diamond,
  Music2,
  Sparkles,
  Captions,
  FileText,
  CopyPlus,
  Download,
  Maximize2,
} from "lucide-react";
import {
  CaptionItem,
  BEAT_RATE,
  Clip,
  MediaAsset,
  Project,
  Track,
  TrackKind,
  formatTimecode,
} from "../types";
import { useI18n } from "../i18n";

export interface PendingAssetDrop {
  trackId: string;
  trackName: string;
  start: number;
}

interface TimelineProps {
  project: Project;
  mediaBaseUrl: string;
  playhead: number;
  duration: number;
  activeBeat?: string;
  onOpenBeat: (id?: string) => void;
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
  onDuplicateSelected: () => void;
  onDeleteSelected: (ripple: boolean) => void;
  onAddTitle: () => void;
  onAddCaptionAtPlayhead: () => void;
  onImportSrt: () => void;
  onExportSrt: () => void;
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
const CAPTION_ROW_HEIGHT = 30;

export const Timeline: React.FC<TimelineProps> = ({
  project,
  mediaBaseUrl,
  playhead,
  duration,
  activeBeat,
  onOpenBeat,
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
  onDuplicateSelected,
  onDeleteSelected,
  onAddTitle,
  onAddCaptionAtPlayhead,
  onImportSrt,
  onExportSrt,
  onToggleCaptionsHidden,
  onAddTrack,
  onUpdateTrack,
  onDropAssetOnTrack,
}) => {
  const { t, trMotion, trTransition } = useI18n();
  const [pps, setPps] = useState<number>(64);
  const [drag, setDrag] = useState<DragState | null>(null);
  const [snapTime, setSnapTime] = useState<number | null>(null);
  const timelineBodyRef = useRef<HTMLDivElement | null>(null);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const headersRef = useRef<HTMLDivElement | null>(null);
  const hasBeats = !!project.beats?.length;
  const rulerHeight = hasBeats ? 40 : 24;
  const beat = project.beats?.find(b => b.id === activeBeat);
  const beatX = beat && beat.sample * pps / BEAT_RATE;
  React.useEffect(() => {
    const el = scrollRef.current;
    if (!el || beatX == null) return;
    if (beatX < el.scrollLeft + 10 || beatX > el.scrollLeft + el.clientWidth - 10) {
      el.scrollLeft = Math.max(0, beatX - el.clientWidth / 2);
    }
  }, [beatX]);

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
    for (const b of project.beats ?? []) pts.add(b.sample / BEAT_RATE);
    return Array.from(pts);
  }, [project.clips, project.markers, project.beats, playhead]);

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
      rulerHeight -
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
  }, [draggingAsset, orderedTracks, pps, project.tracks, snapPoints, pendingDropRef, rulerHeight]);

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

  const handleFitTimeline = () => {
    const el = scrollRef.current;
    if (!el) return;
    const avail = Math.max(320, el.clientWidth - 48);
    const targetDur = Math.max(5, duration + 1);
    const next = Math.max(12, Math.min(220, Math.round(avail / targetDur)));
    setPps(next);
    el.scrollTo({ left: 0, behavior: "smooth" });
  };

  return (
    <div className="timeline-dock" onWheel={handleWheel}>
      <div className="timeline-toolbar">
        <div style={{ display: "flex", alignItems: "center", gap: 2 }}>
          <button className="btn-ghost" title={t.splitTitle} onClick={onSplitAtPlayhead}>
            <Scissors size={12.5} />
            <span>{t.split}</span>
          </button>
          <button
            className="btn-ghost"
            title={t.duplicateTitle}
            disabled={!selectedClip}
            onClick={onDuplicateSelected}
          >
            <CopyPlus size={12.5} />
            <span>{t.duplicate}</span>
          </button>
          <button
            className="btn-ghost"
            title={t.delTitle}
            disabled={!selectedClip}
            onClick={() => onDeleteSelected(false)}
          >
            <Trash2 size={12.5} />
            <span>{t.del}</span>
          </button>
          <button
            className="btn-ghost"
            title={t.rippleTitle}
            disabled={!selectedClip}
            onClick={() => onDeleteSelected(true)}
          >
            <span>{t.ripple}</span>
          </button>
          <div style={{ width: 1, height: 14, background: "var(--border)", margin: "0 4px" }} />
          <button className="btn-ghost" title={t.titleBtnTitle} onClick={onAddTitle}>
            <Type size={12.5} />
            <span>{t.titleBtn}</span>
          </button>
          <button className="btn-ghost" title={t.addCapBtnTitle} onClick={onAddCaptionAtPlayhead}>
            <Captions size={12.5} />
            <span>{t.addCapBtn}</span>
          </button>
          <button className="btn-ghost" title={t.importSrtTitle} onClick={onImportSrt}>
            <FileText size={12.5} />
            <span>{t.importSrtBtn}</span>
          </button>
          <button
            className="btn-ghost"
            title={t.exportSrtTitle}
            disabled={project.captions.length === 0}
            onClick={onExportSrt}
          >
            <Download size={12} />
            <span>{t.exportSrtBtn}</span>
          </button>
          <div style={{ width: 1, height: 14, background: "var(--border)", margin: "0 4px" }} />
          <button className="btn-ghost" onClick={() => onAddTrack("video")} title={t.addVideoTrack}>
            <Plus size={11} /> Video
          </button>
          <button className="btn-ghost" onClick={() => onAddTrack("audio")} title={t.addAudioTrack}>
            <Plus size={11} /> Audio
          </button>
        </div>

        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
          <span className="timeline-shortcuts-hint" style={{ fontSize: 10.5, color: "var(--text-muted)", marginRight: 4 }}>
            {t.shortcutsHint}
          </span>
          <button
            className="btn-ghost"
            style={{ padding: "2px 6px", fontSize: 10.5 }}
            onClick={handleFitTimeline}
            title={t.fitTimelineTitle}
          >
            <Maximize2 size={11} />
            <span>{t.fitTimeline}</span>
          </button>
          <button
            className="btn-icon"
            style={{ width: 22, height: 22 }}
            onClick={() => setPps((p) => Math.max(12, p / 1.25))}
            title={t.zoomOutTimeline}
          >
            <ZoomOut size={13} />
          </button>
          <input
            type="range"
            min={12}
            max={220}
            value={pps}
            onChange={(e) => setPps(Number(e.target.value))}
            style={{ width: 72 }}
          />
          <button
            className="btn-icon"
            style={{ width: 22, height: 22 }}
            onClick={() => setPps((p) => Math.min(220, p * 1.25))}
            title={t.zoomInTimeline}
          >
            <ZoomIn size={13} />
          </button>
        </div>
      </div>

      <div ref={timelineBodyRef} className="timeline-body">
        <div className="track-headers">
          <div className="ruler-corner" style={{height: rulerHeight}}>
            <span>{t.tracksLabel} {orderedTracks.length + 1}</span>
            <button data-agent-target="beat-open" className="beat-open" title={t.beat.title}
              aria-pressed={activeBeat != null} onClick={() => onOpenBeat()}>
              <Music2 size={12} aria-hidden /> {t.beat.open}
            </button>
          </div>
          <div ref={headersRef} style={{ flex: 1, overflow: "hidden" }}>
            {/* Dedicated CC Caption Track Header */}
            <div
              className="track-header-row"
              style={{ height: CAPTION_ROW_HEIGHT, background: "#0e0e12" }}
            >
              <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                <span style={{ fontWeight: 600, fontSize: 10.5, color: "#a1a1aa", letterSpacing: "0.04em" }}>
                  CC
                </span>
                <span className="tabular" style={{ fontSize: 9.5, color: "var(--text-muted)" }}>
                  {project.captions.length}
                </span>
              </div>
              <button
                className={`btn-icon ${project.captionsHidden ? "active" : ""}`}
                style={{ width: 20, height: 20 }}
                title={t.toggleCapVis}
                onClick={onToggleCaptionsHidden}
              >
                {project.captionsHidden ? <EyeOff size={11} /> : <Eye size={11} />}
              </button>
            </div>

            {orderedTracks.map((tr) => (
              <div key={tr.id} className="track-header-row">
                <div style={{ display: "flex", alignItems: "center", gap: 5, minWidth: 0 }}>
                  <span
                    className="tabular"
                    style={{
                      fontWeight: 600,
                      fontSize: 11,
                      color:
                        tr.hidden || tr.muted
                          ? "var(--text-muted)"
                          : "#d4d4d8",
                    }}
                  >
                    {tr.name}
                  </span>
                  {tr.duckUnder && (
                    <span
                      title={t.duckBadgeTitle(trackNameMap.get(tr.duckUnder) || "", tr.duckDb)}
                      className="tabular"
                      style={{
                        fontSize: 9,
                        padding: "0 4px",
                        borderRadius: 3,
                        background: "rgba(255,255,255,0.08)",
                        color: "#e4e4e7",
                      }}
                    >
                      ↓{trackNameMap.get(tr.duckUnder) || "A1"}
                    </span>
                  )}
                </div>
                <div style={{ display: "flex", alignItems: "center", gap: 1 }}>
                  {tr.kind === "video" ? (
                    <button
                      className={`btn-icon ${tr.hidden ? "active" : ""}`}
                      style={{ width: 21, height: 21 }}
                      title={tr.hidden ? t.showTrack : t.hideTrack}
                      onClick={() => onUpdateTrack(tr.id, { hidden: !tr.hidden })}
                    >
                      {tr.hidden ? <EyeOff size={11} /> : <Eye size={11} />}
                    </button>
                  ) : (
                    <>
                      <button
                        className={`btn-icon ${tr.muted ? "active" : ""}`}
                        style={{ width: 21, height: 21, fontSize: 10, fontWeight: 600 }}
                        title={t.muteTrack}
                        onClick={() => onUpdateTrack(tr.id, { muted: !tr.muted })}
                      >
                        {tr.muted ? <VolumeX size={11} /> : "M"}
                      </button>
                      <button
                        className={`btn-icon ${tr.solo ? "active" : ""}`}
                        style={{ width: 21, height: 21, fontSize: 10, fontWeight: 600 }}
                        title={t.soloTrack}
                        onClick={() => onUpdateTrack(tr.id, { solo: !tr.solo })}
                      >
                        S
                      </button>
                    </>
                  )}
                  <button
                    className={`btn-icon ${tr.locked ? "active" : ""}`}
                    style={{ width: 21, height: 21 }}
                    title={tr.locked ? t.unlockTrack : t.lockTrack}
                    onClick={() => onUpdateTrack(tr.id, { locked: !tr.locked })}
                  >
                    {tr.locked ? <Lock size={10.5} /> : <Unlock size={10.5} />}
                  </button>
                </div>
              </div>
            ))}
          </div>
        </div>

        <div
          ref={scrollRef}
          className="track-scroll"
          data-timeline-scroll="true"
          data-pps={pps}
          onScroll={handleScrollSync}
          onClick={() => {
            onSelectClip(null);
            onSelectCaption(null);
          }}
        >
          <div style={{ width: canvasWidth, position: "relative", minHeight: "100%" }}>
            {/* Time Ruler */}
            <div
              data-agent-target="timeline-ruler"
              onMouseDown={handleRulerMouseDown}
              style={{
                height: rulerHeight,
                position: "sticky",
                top: 0,
                zIndex: 20,
                background: "#0d0d10",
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
              {hasBeats && <div className="beat-strip">
                {project.beats!.map((b, i) => {
                  const name = [b.label, (b.sample / BEAT_RATE).toFixed(3) + "s",
                    b.strong && t.beat.strong, b.locked && t.beat.locked].filter(Boolean).join(" · ");
                  return <button key={b.id} data-beat-id={b.id} className="beat-pin"
                    aria-pressed={b.id === activeBeat} aria-label={name} title={name}
                    data-strong={b.strong} tabIndex={(beat ? b.id === beat.id : i === 0) ? 0 : -1}
                    style={{left: Math.max(0, b.sample * pps / BEAT_RATE - 6)}}
                    onMouseDown={e => e.stopPropagation()}
                    onKeyDown={e => {
                      if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
                      e.stopPropagation();
                      e.preventDefault();
                      const next = e.key === "ArrowLeft" ? e.currentTarget.previousElementSibling : e.currentTarget.nextElementSibling;
                      if (next instanceof HTMLButtonElement) { next.focus(); next.click(); }
                    }}
                    onClick={e => { e.stopPropagation(); onOpenBeat(b.id); }}
                  ><Diamond size={10} aria-hidden /></button>;
                })}
              </div>}
            </div>
            {beatX != null && <div className="beat-guide" style={{left:beatX}} aria-hidden />}

            {/* CC Caption Track Lane */}
            <div
              data-agent-target="timeline-track:CC"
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
                      borderRadius: 4,
                      background: isSel ? "#2a2a34" : "#18181f",
                      border: isSel
                        ? "1.5px solid #ffffff"
                        : "1px solid rgba(255, 255, 255, 0.14)",
                      padding: "1px 6px",
                      fontSize: 10,
                      color: "#e4e4e7",
                      whiteSpace: "nowrap",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      cursor: "pointer",
                      lineHeight: "18px",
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
                  data-agent-target={`timeline-track:${tr.name}`}
                  data-track-id={tr.id}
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
                      ? "1px solid rgba(255, 255, 255, 0.55)"
                      : "1px solid var(--border)",
                    position: "relative",
                    background: isDropTarget
                      ? "rgba(255, 255, 255, 0.06)"
                      : tr.locked
                      ? "repeating-linear-gradient(-45deg, #0b0b0e, #0b0b0e 8px, #101014 8px, #101014 16px)"
                      : tr.kind === "audio"
                      ? "#0a0a0d"
                      : "#0c0c10",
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
                        borderRadius: 5,
                        background: "rgba(255, 255, 255, 0.14)",
                        border: "1.5px dashed rgba(255, 255, 255, 0.8)",
                        color: "#ffffff",
                        fontSize: 10.5,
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
                    const widthPx = Math.max(12, displayDur * pps);
                    const isSelected = c.id === selectedClipId;
                    const isLinkedToSelected =
                      !isSelected &&
                      !!selectedClip?.linkId &&
                      selectedClip.linkId === c.linkId;

                    const asset = c.assetId ? assetMap.get(c.assetId) : undefined;
                    const waveform = c.kind === "audio" ? asset?.waveform ?? [] : [];
                    const sourceOffset = c.sourceStart + (drag?.mode === "trim-left" && drag.clip.id === c.id
                      ? (displayStart - c.start) * c.speed : 0);
                    const waveView = asset && asset.duration > 0 && displayDur > 0 && c.speed > 0
                      ? `${100 * sourceOffset / asset.duration} 0 ${100 * displayDur * c.speed / asset.duration} 28`
                      : "0 0 100 28";
                    const zooms = c.transform?.zoomMoves ?? [];
                    const hasFilmstrip =
                      (c.kind === "video" || c.kind === "image") && !!asset?.thumbPath;
                    const thumbUrl = hasFilmstrip
                      ? `${mediaBaseUrl}/thumb/${asset!.id}`
                      : undefined;

                    const bg =
                      c.kind === "audio"
                        ? "#141519"
                        : c.kind === "text"
                        ? "#1c1c23"
                        : "#1a1c22";

                    // Build continuous silver area waveform path (Editroom A1/A2 aesthetic!)
                    const wavePolygon =
                      waveform.length > 1
                        ? `0,28 ${waveform
                            .map((v, i) => {
                              const x = (i / (waveform.length - 1)) * 100;
                              const y = 28 - Math.max(1.2, v * 23);
                              return `${x.toFixed(2)},${y.toFixed(2)}`;
                            })
                            .join(" ")} 100,28`
                        : "";

                    const fadeInPx = Math.min(widthPx * 0.48, (c.fadeIn || 0) * pps);
                    const fadeOutPx = Math.min(widthPx * 0.48, (c.fadeOut || 0) * pps);
                    const trWidthPx = c.transitionIn
                      ? Math.max(14, Math.min(widthPx * 0.45, c.transitionIn.duration * pps))
                      : 0;

                    return (
                      <div
                        key={c.id}
                        data-agent-target={`timeline-clip:${c.id}`}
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
                          borderRadius: 5,
                          backgroundColor: bg,
                          backgroundImage: thumbUrl ? `url("${thumbUrl}")` : undefined,
                          backgroundRepeat: thumbUrl ? "repeat-x" : undefined,
                          backgroundSize: thumbUrl ? "auto 100%" : undefined,
                          border: isSelected
                            ? "1.5px solid #ffffff"
                            : isLinkedToSelected
                            ? "1px dashed rgba(255,255,255,0.55)"
                            : "1px solid rgba(255,255,255,0.14)",
                          boxShadow: isSelected
                            ? "0 0 0 1px rgba(255,255,255,0.22), 0 4px 14px rgba(0,0,0,0.5)"
                            : "0 2px 6px rgba(0,0,0,0.35)",
                          overflow: "hidden",
                          cursor: "grab",
                        }}
                      >
                        {/* Dark top readability scrim over filmstrip thumbnails */}
                        {hasFilmstrip && (
                          <div
                            style={{
                              position: "absolute",
                              inset: 0,
                              background:
                                "linear-gradient(180deg, rgba(0,0,0,0.72) 0%, rgba(0,0,0,0.12) 48%, rgba(0,0,0,0.28) 100%)",
                              pointerEvents: "none",
                            }}
                          />
                        )}

                        {/* Editroom-style hatched transition zone on left cut edge */}
                        {trWidthPx > 0 && (
                          <div
                            title={t.transitionTooltip(
                              trTransition(c.transitionIn!.kind, c.transitionIn!.kind),
                              c.transitionIn!.duration.toFixed(2)
                            )}
                            style={{
                              position: "absolute",
                              left: 0,
                              top: 0,
                              bottom: 0,
                              width: trWidthPx,
                              background:
                                "repeating-linear-gradient(-45deg, rgba(255,255,255,0.24), rgba(255,255,255,0.24) 3px, rgba(0,0,0,0.55) 3px, rgba(0,0,0,0.55) 6px)",
                              borderRight: "1px solid rgba(255,255,255,0.35)",
                              pointerEvents: "none",
                              zIndex: 2,
                            }}
                          />
                        )}

                        {/* Silver area waveform for Audio clips */}
                        {wavePolygon && (
                          <svg
                            viewBox={waveView}
                            preserveAspectRatio="none"
                            style={{
                              position: "absolute",
                              left: 0,
                              right: 0,
                              bottom: 0,
                              height: 28,
                              width: "100%",
                              pointerEvents: "none",
                            }}
                          >
                            <polygon
                              points={wavePolygon}
                              fill="rgba(212, 212, 216, 0.42)"
                              stroke="rgba(244, 244, 245, 0.55)"
                              strokeWidth="0.35"
                            />
                          </svg>
                        )}

                        {/* Diagonal white Fade-In / Fade-Out curves (like Editroom!) */}
                        {(fadeInPx > 2 || fadeOutPx > 2) && (
                          <svg
                            width={widthPx}
                            height={46}
                            viewBox={`0 0 ${widthPx} 46`}
                            preserveAspectRatio="none"
                            style={{
                              position: "absolute",
                              inset: 0,
                              width: "100%",
                              height: "100%",
                              pointerEvents: "none",
                              zIndex: 3,
                            }}
                          >
                            {fadeInPx > 2 && (
                              <>
                                <polygon
                                  points={`0,0 ${fadeInPx},0 0,46`}
                                  fill="rgba(0,0,0,0.38)"
                                />
                                <line
                                  x1="0"
                                  y1="46"
                                  x2={fadeInPx}
                                  y2="0"
                                  stroke="rgba(255,255,255,0.8)"
                                  strokeWidth="1.2"
                                />
                              </>
                            )}
                            {fadeOutPx > 2 && (
                              <>
                                <polygon
                                  points={`${widthPx - fadeOutPx},0 ${widthPx},0 ${widthPx},46`}
                                  fill="rgba(0,0,0,0.38)"
                                />
                                <line
                                  x1={widthPx - fadeOutPx}
                                  y1="0"
                                  x2={widthPx}
                                  y2="46"
                                  stroke="rgba(255,255,255,0.8)"
                                  strokeWidth="1.2"
                                />
                              </>
                            )}
                          </svg>
                        )}

                        {/* ZoomMove Keyframe Indicator Bars */}
                        {zooms.map((z) => (
                          <div
                            key={z.id}
                            title={t.zoomBadgeTooltip(
                              z.scale.toFixed(1),
                              z.start.toFixed(1),
                              (z.start + z.duration).toFixed(1)
                            )}
                            style={{
                              position: "absolute",
                              left: z.start * pps,
                              width: Math.max(8, z.duration * pps),
                              bottom: 3,
                              height: 11,
                              borderRadius: 3,
                              background: "rgba(244, 244, 245, 0.85)",
                              color: "#09090b",
                              fontSize: 8.5,
                              fontWeight: 700,
                              lineHeight: "11px",
                              paddingLeft: 3,
                              overflow: "hidden",
                              pointerEvents: "none",
                              zIndex: 4,
                            }}
                          >
                            {z.scale.toFixed(1)}x
                          </div>
                        ))}

                        <div
                          style={{
                            position: "relative",
                            zIndex: 4,
                            padding: "3px 7px",
                            display: "flex",
                            alignItems: "center",
                            justifyContent: "space-between",
                            gap: 4,
                            fontSize: 10.5,
                            fontWeight: 500,
                            color: "#f4f4f5",
                            textShadow: "0 1px 3px rgba(0,0,0,0.9)",
                            whiteSpace: "nowrap",
                            overflow: "hidden",
                          }}
                        >
                          <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>
                            {c.sceneId && (
                              <Diamond size={10} aria-label={t.sceneTitle} style={{ verticalAlign: "middle", marginRight: 4 }} />
                            )}
                            {c.kind === "text" ? `Text: ${c.name}` : c.name}
                            {c.kind === "audio" && Math.abs(c.gainDb) > 0.05 && (
                              <span
                                className="tabular"
                                style={{ marginLeft: 5, opacity: 0.65, fontSize: 9.5 }}
                              >
                                {c.gainDb > 0 ? `+${c.gainDb.toFixed(1)}` : c.gainDb.toFixed(1)} dB
                              </span>
                            )}
                          </span>
                          <span style={{ display: "flex", alignItems: "center", gap: 3, flexShrink: 0 }}>
                            {c.speed !== 1 && (
                              <span
                                className="tabular"
                                style={{
                                  fontSize: 9,
                                  background: "rgba(0,0,0,0.65)",
                                  padding: "0 4px",
                                  borderRadius: 3,
                                  color: "#f4f4f5",
                                }}
                              >
                                {c.speed.toFixed(1)}x
                              </span>
                            )}
                            {c.mask?.enabled && (
                              <span
                                style={{
                                  fontSize: 8.5,
                                  background: "rgba(0,0,0,0.65)",
                                  padding: "0 3px",
                                  borderRadius: 2,
                                  color: "#d4d4d8",
                                }}
                              >
                                PiP
                              </span>
                            )}
                            {c.motion && c.motion.preset !== "none" && (
                              <span
                                title={t.motionTooltip(
                                  trMotion(c.motion.preset, c.motion.preset),
                                  c.motion.intensity.toFixed(1)
                                )}
                                style={{
                                  fontSize: 8.5,
                                  background: "rgba(0,0,0,0.65)",
                                  padding: "0 3px",
                                  borderRadius: 2,
                                  color: "#e4e4e7",
                                }}
                              >
                                {t.motionBadge}
                              </span>
                            )}
                            {c.grade?.enabled && <Sparkles size={9.5} color="#f4f4f5" />}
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
                            zIndex: 6,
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
                            zIndex: 6,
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
                  background: "rgba(255, 255, 255, 0.55)",
                  pointerEvents: "none",
                  zIndex: 25,
                }}
              />
            )}

            {/* Crisp White Studio Playhead */}
            <div
              style={{
                position: "absolute",
                top: 0,
                bottom: 0,
                left: playhead * pps,
                width: 1.5,
                background: "#f4f4f5",
                pointerEvents: "none",
                zIndex: 30,
              }}
            >
              <div
                style={{
                  position: "absolute",
                  top: 0,
                  left: -4.5,
                  width: 10,
                  height: 11,
                  background: "#f4f4f5",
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
