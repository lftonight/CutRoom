import React, { useEffect, useMemo, useRef } from "react";
import {
  Play,
  Pause,
  SkipBack,
  SkipForward,
  ChevronLeft,
  ChevronRight,
  Flag,
  Crosshair,
} from "lucide-react";
import {
  Clip,
  FontInfo,
  LookPresetInfo,
  Project,
  RuntimeInfo,
  TextAnimation,
  Track,
  TransitionKind,
  buildCssFilterFromGrade,
  evaluateMotionAt,
  evaluateZoomAt,
  formatTimecode,
  resolveFontFamily,
} from "../types";
import { useI18n } from "../i18n";
import { mediaPosition } from "./Reframe";

interface PreviewPlayerProps {
  project: Project;
  runtime: RuntimeInfo;
  looks: LookPresetInfo[];
  fonts: FontInfo[];
  playhead: number;
  duration: number;
  isPlaying: boolean;
  pickingFocus: boolean;
  onPickFocusPoint?: (fx: number, fy: number) => void;
  onTogglePlay: () => void;
  onSeek: (t: number) => void;
  onSetInPoint: () => void;
  onSetOutPoint: () => void;
  onAddMarker: () => void;
}

interface TransitionPreviewEffect {
  opacity: number;
  clipPath?: string;
  extraTransform?: string;
  extraFilter?: string;
  flashWhiteAlpha: number;
}

function evaluateTransitionPreview(
  kind: TransitionKind | undefined,
  relT: number,
  dur: number
): TransitionPreviewEffect {
  if (!kind || dur <= 0.01 || relT >= dur) {
    return { opacity: 1, flashWhiteAlpha: 0 };
  }
  const p = Math.max(0, Math.min(1, relT / dur));
  const ease = 1 - Math.pow(1 - p, 2);

  switch (kind) {
    case "dissolve":
    case "fade":
      return { opacity: p, flashWhiteAlpha: 0 };
    case "dipToBlack":
      return { opacity: Math.max(0, (p - 0.35) / 0.65), flashWhiteAlpha: 0 };
    case "fadeWhite":
      return { opacity: Math.min(1, p * 1.4), flashWhiteAlpha: Math.sin(p * Math.PI) * 0.92 };
    case "fadeGrays":
      return {
        opacity: p,
        extraFilter: `grayscale(${((1 - p) * 100).toFixed(0)}%)`,
        flashWhiteAlpha: 0,
      };
    case "wipe":
      return { opacity: 1, clipPath: `inset(0 ${(1 - p) * 100}% 0 0)`, flashWhiteAlpha: 0 };
    case "wipeRight":
      return { opacity: 1, clipPath: `inset(0 0 0 ${(1 - p) * 100}%)`, flashWhiteAlpha: 0 };
    case "wipeUp":
      return { opacity: 1, clipPath: `inset(${(1 - p) * 100}% 0 0 0)`, flashWhiteAlpha: 0 };
    case "wipeDown":
      return { opacity: 1, clipPath: `inset(0 0 ${(1 - p) * 100}% 0)`, flashWhiteAlpha: 0 };
    case "diagTl": {
      const k = p * 200;
      return {
        opacity: 1,
        clipPath: `polygon(0 0, ${Math.min(100, k)}% 0, ${Math.max(0, k - 100)}% 100%, 0 100%)`,
        flashWhiteAlpha: 0,
      };
    }
    case "slideLeft":
    case "smoothLeft":
      return {
        opacity: kind === "smoothLeft" ? Math.min(1, p * 1.5) : 1,
        extraTransform: `translateX(${((1 - ease) * 100).toFixed(1)}%)`,
        flashWhiteAlpha: 0,
      };
    case "slideRight":
    case "smoothRight":
      return {
        opacity: kind === "smoothRight" ? Math.min(1, p * 1.5) : 1,
        extraTransform: `translateX(${(-(1 - ease) * 100).toFixed(1)}%)`,
        flashWhiteAlpha: 0,
      };
    case "slideUp":
      return {
        opacity: 1,
        extraTransform: `translateY(${((1 - ease) * 100).toFixed(1)}%)`,
        flashWhiteAlpha: 0,
      };
    case "slideDown":
      return {
        opacity: 1,
        extraTransform: `translateY(${(-(1 - ease) * 100).toFixed(1)}%)`,
        flashWhiteAlpha: 0,
      };
    case "circleOpen":
      return {
        opacity: 1,
        clipPath: `circle(${(p * 75).toFixed(1)}% at 50% 50%)`,
        flashWhiteAlpha: 0,
      };
    case "circleClose":
      return {
        opacity: p,
        clipPath: `circle(${((0.25 + p * 0.75) * 75).toFixed(1)}% at 50% 50%)`,
        flashWhiteAlpha: 0,
      };
    case "radial":
      return {
        opacity: Math.min(1, p * 1.4),
        clipPath: `circle(${(p * 78).toFixed(1)}% at 50% 50%)`,
        flashWhiteAlpha: 0,
      };
    case "horzOpen": {
      const m = ((1 - p) * 50).toFixed(1);
      return { opacity: 1, clipPath: `inset(0 ${m}% 0 ${m}%)`, flashWhiteAlpha: 0 };
    }
    case "vertOpen": {
      const m = ((1 - p) * 50).toFixed(1);
      return { opacity: 1, clipPath: `inset(${m}% 0 ${m}% 0)`, flashWhiteAlpha: 0 };
    }
    case "zoomIn":
      return {
        opacity: Math.min(1, p * 1.4),
        extraTransform: `scale(${(0.7 + 0.3 * ease).toFixed(3)})`,
        flashWhiteAlpha: 0,
      };
    case "pixelize":
      return {
        opacity: p,
        extraFilter: `blur(${((1 - p) * 6).toFixed(1)}px) contrast(${(100 + (1 - p) * 40).toFixed(0)}%)`,
        flashWhiteAlpha: 0,
      };
    case "hBlur":
      return {
        opacity: Math.min(1, p * 1.3),
        extraFilter: `blur(${((1 - p) * 14).toFixed(1)}px)`,
        flashWhiteAlpha: 0,
      };
    case "squeezeH":
      return {
        opacity: Math.min(1, p * 1.5),
        extraTransform: `scaleX(${Math.max(0.05, ease).toFixed(3)})`,
        flashWhiteAlpha: 0,
      };
    case "hlSlice":
      return {
        opacity: Math.min(1, p * 1.3),
        clipPath: `inset(0 ${(1 - p) * 100}% 0 0)`,
        flashWhiteAlpha: 0,
      };
    default:
      return { opacity: p, flashWhiteAlpha: 0 };
  }
}

function computeClipFadeOpacity(clip: Clip, time: number): number {
  let op = 1;
  const rel = time - clip.start;
  const rem = clip.start + clip.duration - time;
  if (clip.fadeIn > 0.01 && rel < clip.fadeIn) {
    op = Math.min(op, Math.max(0, rel / clip.fadeIn));
  }
  if (clip.fadeOut > 0.01 && rem < clip.fadeOut) {
    op = Math.min(op, Math.max(0, rem / clip.fadeOut));
  }
  return op;
}

function computeTextAnimation(
  anim: TextAnimation,
  rel: number,
  dur: number,
  text: string,
  canvas: Project,
  caption = false
): { opacity: number; transform: string; visibleText: string } {
  const enter = Math.min(0.35, dur * 0.4);
  const exit = Math.min(0.25, dur * 0.3);
  const pIn = enter > 0.01 ? Math.max(0, Math.min(1, rel / enter)) : 1;
  const pOut = exit > 0.01 ? Math.max(0, Math.min(1, (dur - rel) / exit)) : 1;
  const easeOut = 1 - Math.pow(1 - pIn, 3);

  if (anim === "fade") {
    return { opacity: Math.min(pIn, pOut), transform: "", visibleText: text };
  }
  if (anim === "pop") {
    const scale = pIn < 1 ? 0.72 + 0.34 * easeOut : 1;
    const settled = pIn < 0.8 ? scale : 1 + (1 - pIn) * 0.25;
    return {
      opacity: Math.min(pIn * 1.4, pOut, 1),
      transform: `scale(${settled.toFixed(3)})`,
      visibleText: text,
    };
  }
  if (anim === "slideUp") {
    const dy = (1 - easeOut) * (caption ? 32 : 44) * 100 / canvas.height;
    return {
      opacity: Math.min(pIn, pOut),
      transform: `translateY(${dy.toFixed(3)}cqh)`,
      visibleText: text,
    };
  }
  if (anim === "slideLeft") {
    const dx = (1 - easeOut) * (caption ? 60 : 75) * 100 / canvas.width;
    return {
      opacity: Math.min(pIn, pOut),
      transform: `translateX(${dx.toFixed(3)}cqw)`,
      visibleText: text,
    };
  }
  if (anim === "typewriter") {
    const revealDur = Math.max(0.3, Math.min(dur * 0.75, text.length * 0.06));
    const count = Math.max(1, Math.ceil((Math.min(rel, revealDur) / revealDur) * text.length));
    return {
      opacity: pOut,
      transform: "",
      visibleText: Array.from(text).slice(0, count).join(""),
    };
  }
  return { opacity: 1, transform: "", visibleText: text };
}

const softBackdrop: React.CSSProperties = {
  position: "absolute", inset: 0, width: "100%", height: "100%",
  objectFit: "cover", transform: "scale(1.18)", filter: "blur(2.2cqmin)", pointerEvents: "none",
};

/** A tiny copy of the decoded frame keeps the background and foreground in sync. */
function useVideoBackdrop(ref: React.RefObject<HTMLVideoElement | null>, enabled: boolean, url: string) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const el = ref.current;
    const surface = canvas.current;
    const ctx = surface?.getContext("2d");
    if (!enabled || !el || !surface || !ctx) return;
    const paint = () => {
      if (!el.videoWidth || !el.videoHeight || el.readyState < HTMLMediaElement.HAVE_CURRENT_DATA) return;
      const scale = Math.min(1, 480 / Math.max(el.videoWidth, el.videoHeight));
      const w = Math.max(1, Math.round(el.videoWidth * scale));
      const h = Math.max(1, Math.round(el.videoHeight * scale));
      if (surface.width !== w || surface.height !== h) {
        surface.width = w;
        surface.height = h;
      }
      ctx.drawImage(el, 0, 0, w, h);
    };
    let handle: number | undefined;
    const repaint = () => {
      paint();
      handle = el.requestVideoFrameCallback?.(repaint);
    };
    repaint();
    el.addEventListener("seeked", paint);
    el.addEventListener("loadeddata", paint);
    if (handle === undefined) el.addEventListener("timeupdate", paint);
    return () => {
      if (handle !== undefined) el.cancelVideoFrameCallback(handle);
      el.removeEventListener("seeked", paint);
      el.removeEventListener("loadeddata", paint);
      el.removeEventListener("timeupdate", paint);
    };
  }, [ref, enabled, url]);
  return canvas;
}

/** Individual hardware-decoded video layer (allows true multi-track PiP!) */
const VideoLayerElement: React.FC<{
  clip: Clip;
  beatSync: boolean;
  mediaUrl: string;
  playhead: number;
  isPlaying: boolean;
  mediaStyle: React.CSSProperties;
  protect: boolean;
}> = ({ clip, mediaUrl, playhead, isPlaying, mediaStyle, protect, beatSync }) => {
  const ref = useRef<HTMLVideoElement | null>(null);
  const loadedUrl = useRef<string>("");

  useEffect(() => {
    const el = ref.current;
    if (!el || !mediaUrl) return;
    if (loadedUrl.current !== mediaUrl) {
      loadedUrl.current = mediaUrl;
      el.src = mediaUrl;
      el.load();
    }
    const desired = Math.max(
      0,
      clip.sourceStart + (playhead - clip.start) * clip.speed
    );
    el.playbackRate = Math.max(0.1, Math.min(16, clip.speed));
    const drift = Math.abs(el.currentTime - desired);
    if (!isPlaying) {
      if (!el.paused) el.pause();
      if (el.readyState < HTMLMediaElement.HAVE_METADATA) {
        // A freshly rendered proxy may not yet be seekable at the edited key.
        const seekKey = () => { el.currentTime = desired; };
        el.addEventListener("loadedmetadata", seekKey, { once: true });
        return () => el.removeEventListener("loadedmetadata", seekKey);
      }
      if (drift > 0.03) {
        try {
          el.currentTime = desired;
        } catch {
          /* wait for metadata */
        }
      }
    } else {
      if (drift > (beatSync ? (el.paused ? 0.001 : 0.090) : 0.18)) {
        try {
          el.currentTime = desired;
        } catch {
          /* ignore */
        }
      }
      if (el.paused) el.play().catch(() => {});
    }
  }, [clip, mediaUrl, playhead, isPlaying, beatSync]);

  const backdrop = useVideoBackdrop(ref, protect, mediaUrl);
  return (
    <>
      {protect && <canvas ref={backdrop} style={softBackdrop} aria-hidden />}
      <video ref={ref} muted playsInline preload="auto" style={mediaStyle} />
    </>
  );
};

/** Individual audio track stream (enables simultaneous voice + BGM + real-time auto-ducking!) */
const AudioTrackPlayer: React.FC<{
  beatSync: boolean;
  clip: Clip | null;
  track: Track;
  mediaBaseUrl: string;
  playhead: number;
  isPlaying: boolean;
  isDucked: boolean;
}> = ({ clip, track, mediaBaseUrl, playhead, isPlaying, isDucked, beatSync }) => {
  const ref = useRef<HTMLAudioElement | null>(null);
  const loadedUrl = useRef<string>("");

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    if (!clip || !clip.assetId) {
      if (!el.paused) el.pause();
      return;
    }
    const url = `${mediaBaseUrl}/media/${clip.assetId}`;
    if (loadedUrl.current !== url) {
      loadedUrl.current = url;
      el.src = url;
      el.load();
    }
    const desired = Math.max(
      0,
      clip.sourceStart + (playhead - clip.start) * clip.speed
    );
    const duckPenalty = isDucked ? track.duckDb : 0;
    const totalDb = clip.gainDb + track.gainDb + duckPenalty;
    const linearVol = Math.pow(10, totalDb / 20) * computeClipFadeOpacity(clip, playhead);
    el.volume = Math.max(0, Math.min(1, linearVol));
    el.playbackRate = Math.max(0.25, Math.min(4, clip.speed));

    const drift = Math.abs(el.currentTime - desired);
    if (!isPlaying) {
      if (!el.paused) el.pause();
    } else {
      // A 125 ms accent move must not fall inside the old resume tolerance.
      // Do not keep seeking a decoder while it is still buffering.
      if (drift > (beatSync ? (el.paused ? 0.001 : 0.090) : 0.16) && (!beatSync || !el.seeking || el.paused)) {
        try {
          el.currentTime = desired;
        } catch {
          /* ignore */
        }
      }
      if (el.paused) el.play().catch(() => {});
    }
  }, [clip, track, mediaBaseUrl, playhead, isPlaying, isDucked, beatSync]);

  return <audio ref={ref} preload="auto" />;
};

export const PreviewPlayer: React.FC<PreviewPlayerProps> = ({
  project,
  runtime,
  looks,
  fonts,
  playhead,
  duration,
  isPlaying,
  pickingFocus,
  onPickFocusPoint,
  onTogglePlay,
  onSeek,
  onSetInPoint,
  onSetOutPoint,
  onAddMarker,
}) => {
  const { t } = useI18n();
  const frameRef = useRef<HTMLDivElement | null>(null);

  const visibleVideoTracks = useMemo(
    () => project.tracks.filter((t) => t.kind === "video" && !t.hidden),
    [project.tracks]
  );

  // All active visual layers from bottom (V1) to top (V2, V3...) for true PiP compositing!
  const activeVisualLayers = useMemo(() => {
    const out: Clip[] = [];
    for (const tr of visibleVideoTracks) {
      const hit = project.clips.find(
        (c) =>
          c.trackId === tr.id &&
          (c.kind === "video" || c.kind === "image" || c.kind === "solid") &&
          playhead >= c.start - 0.001 &&
          (playhead < c.start + c.duration - 1e-7 ||
            (playhead === duration && Math.abs(c.start + c.duration - duration) < 1e-7))
      );
      if (hit) out.push(hit);
    }
    return out;
  }, [project.clips, visibleVideoTracks, playhead, duration]);

  const activeTitles = useMemo(() => {
    const out: Clip[] = [];
    for (const tr of visibleVideoTracks) {
      for (const c of project.clips) {
        if (
          c.trackId === tr.id &&
          c.kind === "text" &&
          playhead >= c.start &&
          playhead <= c.start + c.duration
        ) {
          out.push(c);
        }
      }
    }
    return out;
  }, [project.clips, visibleVideoTracks, playhead]);

  const activeCaption = useMemo(() => {
    if (project.captionsHidden) return null;
    return (
      project.captions.find((c) => playhead >= c.start && playhead <= c.end) ??
      null
    );
  }, [project.captions, project.captionsHidden, playhead]);

  // Audible audio tracks + their active clips + ducking state
  const audibleAudioLanes = useMemo(() => {
    const audioTracks = project.tracks.filter((t) => t.kind === "audio");
    const anySolo = audioTracks.some((t) => t.solo);
    const activeByTrackId = new Map<string, Clip | null>();

    const lanes = audioTracks
      .filter((tr) => !tr.muted && (!anySolo || tr.solo))
      .map((tr) => {
        const hit =
          project.clips.find(
            (c) =>
              c.trackId === tr.id &&
              c.kind === "audio" &&
              playhead >= c.start &&
              playhead < c.start + c.duration
          ) ?? null;
        activeByTrackId.set(tr.id, hit);
        return { track: tr, clip: hit };
      });

    return lanes.map((lane) => ({
      ...lane,
      isDucked: !!(
        lane.track.duckUnder && activeByTrackId.get(lane.track.duckUnder)
      ),
    }));
  }, [project.clips, project.tracks, playhead]);

  const handleStageClick = (e: React.MouseEvent) => {
    if (!pickingFocus || !onPickFocusPoint || !frameRef.current) return;
    const rect = frameRef.current.getBoundingClientRect();
    const fx = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    const fy = Math.max(0, Math.min(1, (e.clientY - rect.top) / rect.height));
    onPickFocusPoint(
      Math.round(fx * 100) / 100,
      Math.round(fy * 100) / 100
    );
  };

  const aspectRatio = project.width / Math.max(1, project.height);
  const frameStep = 1 / Math.max(1, project.fps);

  return (
    <div className="panel-preview">
      <div className="preview-stage">
        <div
          ref={frameRef}
          className="preview-frame"
          data-agent-target="viewport"
          onClick={handleStageClick}
          style={{
            aspectRatio: `${project.width} / ${project.height}`,
            containerType: "size",
            width: `min(100cqw, calc(100cqh * ${aspectRatio.toFixed(4)}))`,
            height: `min(100cqh, calc(100cqw / ${aspectRatio.toFixed(4)}))`,
            cursor: pickingFocus ? "crosshair" : "default",
          }}
        >
          {/* Multi-layer visual compositing (V1 bottom -> V2/V3 PiP overlays) */}
          {activeVisualLayers.map((clip, idx) => {
            const tf = clip.transform;
            const staticScale = tf?.scale ?? 1;
            const posX = (tf?.x ?? 0) * 100;
            const posY = (tf?.y ?? 0) * 100;
            const rot = tf?.rotation ?? 0;

            const relT = Math.max(0, playhead - clip.start);
            const { zoomScale, focusX, focusY } = evaluateZoomAt(tf, relT);
            const motion = evaluateMotionAt(clip.motion, relT, clip.duration);
            const trFx = evaluateTransitionPreview(
              clip.transitionIn?.kind,
              relT,
              clip.transitionIn?.duration ?? 0
            );
            const opacity = computeClipFadeOpacity(clip, playhead) * trFx.opacity;
            const gradeFilter = buildCssFilterFromGrade(clip.grade, looks);
            const filterCss = [
              gradeFilter !== "none" ? gradeFilter : "",
              trFx.extraFilter || "",
            ]
              .filter(Boolean)
              .join(" ") || "none";

            const mask = clip.mask?.enabled ? clip.mask : null;
            const isCircle = mask?.shape === "circle";
            const squareX = isCircle ? Math.min(1, 1 / aspectRatio) : 1;
            const squareY = isCircle ? Math.min(1, aspectRatio) : 1;
            const borderRadius = isCircle
              ? "50%"
              : mask?.shape === "rounded"
              ? `${Math.max(4, mask.cornerRadius * 0.45)}px`
              : undefined;

            // Combine camera motion + dynamic ZoomMove cleanly
            const combinedScale = zoomScale * motion.scale;
            const innerTransforms: string[] = [];
            if (Math.abs(motion.txPct) > 0.01 || Math.abs(motion.tyPct) > 0.01) {
              innerTransforms.push(
                `translate(${motion.txPct.toFixed(2)}%, ${motion.tyPct.toFixed(2)}%)`
              );
            }
            if (Math.abs(motion.rotDeg) > 0.01) {
              innerTransforms.push(`rotate(${motion.rotDeg.toFixed(2)}deg)`);
            }
            if (Math.abs(combinedScale - 1) > 0.001) {
              innerTransforms.push(`scale(${combinedScale.toFixed(4)})`);
            }
            const zoomStyle: React.CSSProperties =
              innerTransforms.length > 0
                ? {
                    transform: innerTransforms.join(" "),
                    transformOrigin:
                      zoomScale > 1.001
                        ? `${(focusX * 100).toFixed(1)}% ${(focusY * 100).toFixed(1)}%`
                        : "50% 50%",
                  }
                : {};

            const mediaUrl = clip.assetId
              ? `${runtime.mediaBaseUrl}/media/${clip.assetId}`
              : "";
            const asset = project.assets.find(a => a.id === clip.assetId);
            const protect = !clip.sceneId && !!tf?.reframe?.protect;
            const mediaStyle: React.CSSProperties = {
              position: "absolute", inset: 0, width: "100%", height: "100%",
              objectFit: protect ? "contain" : "cover",
              objectPosition: clip.sceneId ? "50% 50%" : mediaPosition(clip, asset, aspectRatio),
            };

            return (
              <div
                key={clip.id}
                style={{
                  position: "absolute",
                  left: `${50 + posX}%`,
                  top: `${50 + posY}%`,
                  width: `${staticScale * 100 * squareX}%`,
                  height: `${staticScale * 100 * squareY}%`,
                  transform: `translate(-50%, -50%) rotate(${rot}deg) ${trFx.extraTransform ?? ""}`,
                  overflow: "hidden",
                  borderRadius,
                  border:
                    mask && mask.borderWidth > 0
                      ? `${Math.max(1, mask.borderWidth * 0.5)}px solid ${mask.borderColor}`
                      : undefined,
                  boxShadow:
                    mask && mask.shadow
                      ? "0 10px 28px rgba(0,0,0,0.65)"
                      : undefined,
                  opacity,
                  clipPath: trFx.clipPath,
                  zIndex: idx + 1,
                }}
              >
                {(clip.kind === "video" || clip.kind === "image") && mediaUrl && (
                  <div style={{
                    width: `${100 / squareX}%`, height: `${100 / squareY}%`,
                    left: `${50 - 50 / squareX}%`, top: `${50 - 50 / squareY}%`,
                    position: "absolute", overflow: "hidden",
                    containerType: "size", filter: filterCss, ...zoomStyle,
                  }}>
                    {clip.kind === "video" ? (
                      <VideoLayerElement
                        beatSync={!!project.beats?.length}
                        key={clip.sceneId ? clip.assetId : undefined}
                        clip={clip}
                        mediaUrl={mediaUrl}
                        playhead={playhead}
                        isPlaying={isPlaying}
                        mediaStyle={mediaStyle}
                        protect={protect}
                      />
                    ) : (
                      <>
                        {protect && <img src={mediaUrl} alt="" style={softBackdrop} />}
                        <img src={mediaUrl} alt={clip.name} style={mediaStyle} />
                      </>
                    )}
                  </div>
                )}
                {clip.kind === "solid" && (
                  <div
                    style={{
                      width: "100%",
                      height: "100%",
                      background: clip.color || "#1f2937",
                      ...zoomStyle,
                    }}
                  />
                )}
                {/* Vignette overlay for VigPulse motion */}
                {motion.vignetteAlpha > 0.01 && (
                  <div
                    style={{
                      position: "absolute",
                      inset: 0,
                      pointerEvents: "none",
                      background: `radial-gradient(circle, rgba(0,0,0,0) 42%, rgba(0,0,0,${motion.vignetteAlpha.toFixed(2)}) 100%)`,
                    }}
                  />
                )}
                {/* Flash white overlay for fadeWhite transition */}
                {trFx.flashWhiteAlpha > 0.01 && (
                  <div
                    style={{
                      position: "absolute",
                      inset: 0,
                      pointerEvents: "none",
                      background: `rgba(255,255,255,${trFx.flashWhiteAlpha.toFixed(2)})`,
                    }}
                  />
                )}
              </div>
            );
          })}

          {activeVisualLayers.length === 0 &&
            activeTitles.length === 0 &&
            !activeCaption && (
              <div
                style={{
                  color: "#4b5263",
                  fontSize: 13,
                  textAlign: "center",
                  padding: 20,
                }}
              >
                {project.clips.length === 0
                  ? t.previewEmptyNoClips
                  : t.previewEmptyNoFrame}
              </div>
            )}

          {/* Animated Text Titles */}
          {activeTitles.map((tClip) => {
            const st = tClip.text;
            if (!st) return null;
            const rel = Math.max(0, playhead - tClip.start);
            const anim = computeTextAnimation(
              st.animation || "none",
              rel,
              tClip.duration,
              st.text,
              project
            );
            const op = computeClipFadeOpacity(tClip, playhead) * anim.opacity;
            // drawtext uses (canvas - text bounds) * anchor on each axis.
            const x = Math.max(0, Math.min(1, st.x)) * 100;
            const y = Math.max(0, Math.min(1, st.y)) * 100;
            const fontPx = Math.max(16, Math.round(st.fontSize * project.height / 1080));
            return (
              <div
                key={tClip.id}
                style={{
                  position: "absolute",
                  left: `${x}%`,
                  top: `${y}%`,
                  transform: `translate(-${x}%, -${y}%) ${anim.transform}`,
                  color: st.color,
                  fontFamily: resolveFontFamily(fonts, st.fontId),
                  fontSize: `${100 * fontPx / project.height}cqh`,
                  fontWeight: st.bold ? 700 : 400,
                  opacity: op,
                  whiteSpace: "pre",
                  lineHeight: 1.12,
                  pointerEvents: "none",
                  zIndex: 40,
                  boxShadow: st.bgBox ? `0 0 0 ${1400 / project.height}cqh ${st.bgColor}b0` : undefined,
                  background: st.bgBox ? `${st.bgColor}b0` : undefined,
                  textShadow: [
                    st.outline
                      ? "-1px -1px 0 rgba(0,0,0,0.88), 1px -1px 0 rgba(0,0,0,0.88), -1px 1px 0 rgba(0,0,0,0.88), 1px 1px 0 rgba(0,0,0,0.88)"
                      : "",
                    st.shadow ? "0 2px 10px rgba(0,0,0,0.85)" : "",
                  ]
                    .filter(Boolean)
                    .join(", ") || undefined,
                }}
              >
                {anim.visibleText}
              </div>
            );
          })}

          {/* Real-time Styled Caption Overlay (CC Track) */}
          {activeCaption && (() => {
            const cs = project.captionStyle;
            const rel = Math.max(0, playhead - activeCaption.start);
            const dur = Math.max(0.1, activeCaption.end - activeCaption.start);
            const anim = computeTextAnimation(
              cs.animation || "fade",
              rel,
              dur,
              activeCaption.text,
              project,
              true
            );
            const centered = cs.animation === "slideUp" || cs.animation === "slideLeft";
            const fontPx = Math.max(18, Math.round(cs.fontSize * project.height / 1080));
            const bgAlphaHex = Math.round(
              Math.max(0, Math.min(1, cs.bgOpacity)) * 255
            )
              .toString(16)
              .padStart(2, "0");
            return (
              <div
                style={{
                  position: "absolute",
                  left: "50%",
                  top: `${Math.max(0.1, Math.min(0.96, cs.y)) * 100}%`,
                  transform: `translate(-50%, ${centered ? "-50%" : "-100%"}) ${anim.transform}`,
                  maxWidth: `calc(100% - ${9600 / project.width}cqw)`,
                  width: "max-content", whiteSpace: "pre-wrap", overflowWrap: "anywhere",
                  padding: cs.bgOpacity > 0.02 ? `${1000 / project.height}cqh` : undefined,
                  borderRadius: 8,
                  background:
                    cs.bgOpacity > 0.02
                      ? `${cs.bgColor}${bgAlphaHex}`
                      : "transparent",
                  color: cs.color,
                  fontFamily: resolveFontFamily(fonts, cs.fontId),
                  fontSize: `${100 * fontPx / project.height}cqh`,
                  fontWeight: 700,
                  textAlign: "center",
                  lineHeight: 1.35,
                  opacity: anim.opacity,
                  pointerEvents: "none",
                  zIndex: 45,
                  textShadow: cs.outline
                    ? "0 1px 6px rgba(0,0,0,0.95)"
                    : undefined,
                }}
              >
                {anim.visibleText}
              </div>
            );
          })()}

          {/* Interactive Focus Picker Banner */}
          {pickingFocus && (
            <div
              style={{
                position: "absolute",
                top: 10,
                left: "50%",
                transform: "translateX(-50%)",
                background: "rgba(245, 158, 11, 0.92)",
                color: "#111317",
                fontWeight: 700,
                fontSize: 12,
                padding: "5px 12px",
                borderRadius: 999,
                display: "flex",
                alignItems: "center",
                gap: 6,
                zIndex: 60,
                pointerEvents: "none",
              }}
            >
              <Crosshair size={14} /> {t.pickFocusBanner}
            </div>
          )}

          {/* Simultaneous Audio Track Players with Live Ducking */}
          {audibleAudioLanes.map((lane) => (
            <AudioTrackPlayer
              beatSync={!!project.beats?.length}
              key={lane.track.id}
              clip={lane.clip}
              track={lane.track}
              mediaBaseUrl={runtime.mediaBaseUrl}
              playhead={playhead}
              isPlaying={isPlaying}
              isDucked={lane.isDucked}
            />
          ))}
        </div>
      </div>

      <div className="transport-bar">
        <div
          className="tabular"
          style={{
            fontSize: 14,
            fontWeight: 500,
            color: "#f4f4f5",
            letterSpacing: "0.04em",
          }}
        >
          {formatTimecode(playhead, project.fps)}
          <span style={{ color: "#52525b", marginLeft: 8, fontSize: 11.5 }}>
            / {formatTimecode(duration, project.fps)}
          </span>
        </div>

        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <button
            className="btn-icon"
            title={t.jumpStart}
            onClick={() => onSeek(0)}
          >
            <SkipBack size={14} />
          </button>
          <button
            className="btn-icon"
            title={t.prevFrame}
            onClick={() => onSeek(Math.max(0, playhead - frameStep))}
          >
            <ChevronLeft size={15} />
          </button>
          <button
            className="btn-play-circle"
            title={t.playPause}
            onClick={onTogglePlay}
          >
            {isPlaying ? (
              <Pause size={14} fill="#09090b" />
            ) : (
              <Play size={14} fill="#09090b" style={{ marginLeft: 1.5 }} />
            )}
          </button>
          <button
            className="btn-icon"
            title={t.nextFrame}
            onClick={() =>
              onSeek(
                Math.min(
                  Math.max(duration, playhead + frameStep),
                  playhead + frameStep
                )
              )
            }
          >
            <ChevronRight size={15} />
          </button>
          <button
            className="btn-icon"
            title={t.jumpEnd}
            onClick={() => onSeek(duration)}
          >
            <SkipForward size={14} />
          </button>
        </div>

        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: 4,
            justifyContent: "flex-end",
          }}
        >
          <button
            className="btn-ghost tabular"
            style={{ padding: "3px 7px", fontSize: 11 }}
            title={t.markIn}
            onClick={onSetInPoint}
          >
            I
          </button>
          <button
            className="btn-ghost tabular"
            style={{ padding: "3px 7px", fontSize: 11 }}
            title={t.markOut}
            onClick={onSetOutPoint}
          >
            O
          </button>
          <button
            className="btn-icon"
            title={t.addMarker}
            onClick={onAddMarker}
          >
            <Flag size={13} />
          </button>
          <span
            className="pill"
            style={{ fontSize: 10, padding: "2px 7px", marginLeft: 4 }}
          >
            Fit
          </span>
        </div>
      </div>
    </div>
  );
};
