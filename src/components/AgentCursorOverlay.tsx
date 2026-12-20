import React from "react";
import { AgentCursorPayload, LiveAgentCursor } from "../types";
import { Lang, useI18n } from "../i18n";

const EN_PERSONA_NAMES: Record<string, string> = {
  "Scout · 素材库": "Scout · Media",
  "Director · 剪辑": "Director · Cut",
  "Color · 调色运镜": "Color · Grade",
  "Audio · 配音音效": "Audio · Mix",
  "Caption · 字幕排版": "Caption · CC",
  "Render · NVENC": "Render · NVENC",
};

function localizeAgentName(name: string, lang: Lang): string {
  if (lang !== "en") return name;
  return EN_PERSONA_NAMES[name] || name;
}

function localizeAgentAction(action: string, lang: Lang): string {
  if (lang !== "en" || !action) return action;
  const rules: Array<[RegExp, string]> = [
    [/正在索引 (\d+) 个素材\.\.\./, "Indexing $1 asset(s)..."],
    [/\+ 已导入 (\d+) 个素材/, "+ Imported $1 asset(s)"],
    [/分析视频关键帧/, "Inspecting keyframe"],
    [/检索媒体库素材/, "Searching media bin"],
    [/铺入轨道 (.+?) @ (.+)/, "Placing on $1 @ $2"],
    [/分割片段 @ (.+)/, "Splitting clip @ $1"],
    [/精修片段入出点/, "Trimming clip edges"],
    [/变速 (.+)/, "Speed $1"],
    [/调整时间线位置/, "Moving clip on timeline"],
    [/清理多余片段/, "Cleaning up clips"],
    [/电影调色 · 自定义调色/, "Custom Color Grade"],
    [/电影调色 · (.+)/, "Color Grade · $1"],
    [/套用运镜 · (.+)/, "Camera Motion · $1"],
    [/xfade 转场 · (.+)/, "xfade Transition · $1"],
    [/聚焦推拉 (.+)/, "Focus Zoom $1"],
    [/画中画遮罩/, "PiP Mask"],
    [/画面构图缩放/, "Transform & Scale"],
    [/正在合成 TTS 配音\.\.\./, "Synthesizing TTS voiceover..."],
    [/TTS 配音落轨 (.+)/, "TTS placed on $1"],
    [/铺设音效 · (.+)/, "Placing SFX · $1"],
    [/BGM 侧链自动闪避/, "BGM Auto-Ducking"],
    [/检测静音气口/, "Detecting silences"],
    [/混音音量淡入淡出/, "Audio gain & fades"],
    [/添加动效标题/, "Adding animated title"],
    [/更新标题样式/, "Styling title"],
    [/写入 (\d+) 条字幕/, "Writing $1 subtitles"],
    [/导入 SRT 字幕/, "Importing SRT subtitles"],
    [/启动 NVENC 硬件导出/, "Starting NVENC export"],
    [/监测 NVENC 导出进度/, "Monitoring NVENC export"],
    [/定位播放头 (.+)/, "Seeking playhead $1"],
    [/预览播放/, "Playing preview"],
    [/暂停播放/, "Paused preview"],
  ];
  // Strip leading emoji/symbol prefix if a rule matches so English tags look razor-clean
  for (const [re, rep] of rules) {
    const m = action.match(re);
    if (m) {
      return m[0].replace(re, rep);
    }
  }
  return action;
}

interface AgentCursorOverlayProps {
  cursors: LiveAgentCursor[];
  enabled: boolean;
}

function hashAgentOffset(agentId: string): { dx: number; dy: number } {
  let h = 2166136261;
  for (let i = 0; i < agentId.length; i++) {
    h ^= agentId.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  const angle = ((h >>> 0) % 360) * (Math.PI / 180);
  const mag = 12 + ((h >>> 8) % 18);
  return {
    dx: Math.round(Math.cos(angle) * mag),
    dy: Math.round(Math.sin(angle) * (mag * 0.65)),
  };
}

function clamp(v: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, v));
}

function queryTargetEl(selector: string): HTMLElement | null {
  try {
    return document.querySelector(selector) as HTMLElement | null;
  } catch {
    return null;
  }
}

export function resolveAgentCursorTarget(
  payload: AgentCursorPayload
): {
  x: number;
  y: number;
  highlightRect: { left: number; top: number; width: number; height: number } | null;
} {
  const vw = window.innerWidth || 1440;
  const vh = window.innerHeight || 900;
  const off = hashAgentOffset(payload.agentId);

  const makeBox = (r: DOMRect) => ({
    left: r.left,
    top: r.top,
    width: r.width,
    height: r.height,
  });

  // 1. Custom normalized screen position
  if (
    payload.targetKind === "custom" &&
    typeof payload.normX === "number" &&
    typeof payload.normY === "number"
  ) {
    return {
      x: clamp(payload.normX * vw, 18, vw - 140),
      y: clamp(payload.normY * vh, 46, vh - 40),
      highlightRect: null,
    };
  }

  // 2. Specific timeline clip
  if (payload.targetKind === "timeline-clip" && payload.targetId) {
    const clipEl = queryTargetEl(`[data-agent-target="timeline-clip:${CSS.escape(payload.targetId)}"]`);
    const scrollEl = queryTargetEl(`[data-timeline-scroll="true"]`);
    if (clipEl) {
      const r = clipEl.getBoundingClientRect();
      if (scrollEl) {
        const sr = scrollEl.getBoundingClientRect();
        if (r.right < sr.left + 20 || r.left > sr.right - 20) {
          const targetLeft = clipEl.offsetLeft - sr.width * 0.35;
          scrollEl.scrollTo({ left: Math.max(0, targetLeft), behavior: "smooth" });
        }
        const cx = clamp(r.left + r.width * 0.45, sr.left + 24, sr.right - 28);
        const cy = clamp(r.top + r.height * 0.5, sr.top + 28, sr.bottom - 16);
        return {
          x: cx,
          y: cy,
          highlightRect: r.width > 4 && r.right > sr.left && r.left < sr.right ? makeBox(r) : null,
        };
      }
      return {
        x: clamp(r.left + r.width * 0.45, 24, vw - 140),
        y: clamp(r.top + r.height * 0.5, 48, vh - 40),
        highlightRect: makeBox(r),
      };
    }
  }

  // 3. Timeline track lane (V1 / V2 / A1 / A2 / CC) or ruler at exact timestamp
  if (payload.targetKind === "timeline-track" || payload.targetKind === "timeline-ruler") {
    const scrollEl = queryTargetEl(`[data-timeline-scroll="true"]`);
    const trackKey = payload.targetId || "V1";
    const laneEl =
      payload.targetKind === "timeline-ruler"
        ? queryTargetEl(`[data-agent-target="timeline-ruler"]`)
        : queryTargetEl(`[data-agent-target="timeline-track:${CSS.escape(trackKey)}"]`) ||
          queryTargetEl(`[data-track-id="${CSS.escape(trackKey)}"]`) ||
          queryTargetEl(`[data-agent-target="timeline-track:V1"]`);

    if (laneEl) {
      const lr = laneEl.getBoundingClientRect();
      const sr = scrollEl ? scrollEl.getBoundingClientRect() : lr;
      const pps = Number(scrollEl?.dataset.pps || "64") || 64;
      const scrollLeft = scrollEl ? scrollEl.scrollLeft : 0;

      let xPx: number;
      if (typeof payload.timeSec === "number" && Number.isFinite(payload.timeSec)) {
        const rawLocalX = Math.max(0, payload.timeSec) * pps;
        if (scrollEl && (rawLocalX < scrollLeft + 20 || rawLocalX > scrollLeft + sr.width - 40)) {
          scrollEl.scrollTo({
            left: Math.max(0, rawLocalX - sr.width * 0.38),
            behavior: "smooth",
          });
        }
        xPx = sr.left + (rawLocalX - scrollLeft);
        xPx = clamp(xPx, sr.left + 26, sr.right - 36);
      } else {
        xPx = clamp(sr.left + sr.width * 0.36 + off.dx * 2, sr.left + 32, sr.right - 48);
      }
      const yPx = clamp(lr.top + lr.height * 0.52, 48, vh - 24);
      return {
        x: xPx,
        y: yPx,
        highlightRect:
          payload.targetKind === "timeline-track"
            ? {
                left: Math.max(sr.left, xPx - 46),
                top: lr.top + 3,
                width: Math.min(110, sr.right - Math.max(sr.left, xPx - 46) - 6),
                height: Math.max(16, lr.height - 6),
              }
            : null,
      };
    }
  }

  // 4. Media library card or bin
  if (payload.targetKind === "media-item" || payload.targetKind === "media-bin") {
    const itemEl = payload.targetId
      ? queryTargetEl(`[data-agent-target="media-item:${CSS.escape(payload.targetId)}"]`)
      : null;
    const binEl = itemEl || queryTargetEl(`[data-agent-target="media-bin"]`);
    if (binEl) {
      const r = binEl.getBoundingClientRect();
      return {
        x: clamp(r.left + r.width * 0.52 + (itemEl ? 0 : off.dx), 20, vw - 140),
        y: clamp(r.top + (itemEl ? r.height * 0.5 : Math.min(180, r.height * 0.38)) + (itemEl ? 0 : off.dy), 56, vh - 40),
        highlightRect: makeBox(r),
      };
    }
  }

  // 5. Preview viewport (supports normalized focus point!)
  if (payload.targetKind === "viewport") {
    const vpEl = queryTargetEl(`[data-agent-target="viewport"]`);
    if (vpEl) {
      const r = vpEl.getBoundingClientRect();
      const fx = typeof payload.normX === "number" ? clamp(payload.normX, 0.08, 0.92) : 0.5;
      const fy = typeof payload.normY === "number" ? clamp(payload.normY, 0.1, 0.9) : 0.5;
      return {
        x: r.left + r.width * fx + (typeof payload.normX === "number" ? 0 : off.dx),
        y: r.top + r.height * fy + (typeof payload.normY === "number" ? 0 : off.dy),
        highlightRect: makeBox(r),
      };
    }
  }

  // 6. Named inspector & topbar anchors
  const directSelectors: Record<string, string[]> = {
    "inspector-wheels": [
      `[data-agent-target="inspector-wheels"]`,
      `[data-agent-target="inspector-grade"]`,
      `[data-agent-target="inspector"]`,
    ],
    "inspector-grade": [
      `[data-agent-target="inspector-grade"]`,
      `[data-agent-target="inspector"]`,
    ],
    "inspector-fx": [
      `[data-agent-target="inspector-fx"]`,
      `[data-agent-target="inspector"]`,
    ],
    "inspector-voice": [
      `[data-agent-target="inspector-voice"]`,
      `[data-agent-target="inspector"]`,
    ],
    "inspector-mcp": [
      `[data-agent-target="inspector-mcp"]`,
      `[data-agent-target="inspector"]`,
    ],
    "btn-export": [`[data-agent-target="btn-export"]`],
    "btn-mcp": [`[data-agent-target="btn-mcp"]`],
  };

  const candidates = directSelectors[payload.targetKind] || [`[data-agent-target="${payload.targetKind}"]`];
  for (const sel of candidates) {
    const el = queryTargetEl(sel);
    if (el) {
      const r = el.getBoundingClientRect();
      if (r.width > 0 && r.height > 0) {
        const fx = typeof payload.normX === "number" ? clamp(payload.normX, 0.12, 0.88) : 0.5;
        const fy = typeof payload.normY === "number" ? clamp(payload.normY, 0.15, 0.85) : 0.48;
        return {
          x: clamp(r.left + r.width * fx + (payload.targetKind === "btn-export" ? 0 : off.dx * 0.6), 20, vw - 140),
          y: clamp(r.top + r.height * fy + (payload.targetKind === "btn-export" ? 0 : off.dy * 0.5), 14, vh - 36),
          highlightRect: makeBox(r),
        };
      }
    }
  }

  return {
    x: clamp(vw * 0.5 + off.dx * 2, 40, vw - 160),
    y: clamp(vh * 0.42 + off.dy * 2, 60, vh - 60),
    highlightRect: null,
  };
}

export const AgentCursorOverlay: React.FC<AgentCursorOverlayProps> = ({
  cursors,
  enabled,
}) => {
  const { lang } = useI18n();
  if (!enabled || cursors.length === 0) return null;
  const now = Date.now();

  return (
    <div className="agent-cursor-layer" aria-hidden="true">
      {/* Subtle target region highlight halos */}
      {cursors.map((c) => {
        if (!c.highlightRect || now > c.highlightUntil) return null;
        return (
          <div
            key={`halo-${c.agentId}-${c.clickSeq}`}
            className="agent-target-halo"
            style={{
              left: c.highlightRect.left,
              top: c.highlightRect.top,
              width: c.highlightRect.width,
              height: c.highlightRect.height,
              borderColor: `${c.color}aa`,
              boxShadow: `0 0 0 1px ${c.color}44, 0 0 22px ${c.color}30, inset 0 0 14px ${c.color}18`,
            }}
          />
        );
      })}

      {/* Graceful SVG motion tethers for simultaneous multi-cursor glide */}
      <svg className="agent-tether-svg" width="100%" height="100%">
        {cursors.map((c) => {
          const dist = Math.hypot(c.x - c.prevX, c.y - c.prevY);
          if (dist < 64 || now > c.tetherUntil) return null;
          const mx = (c.prevX + c.x) / 2;
          const my = (c.prevY + c.y) / 2 - Math.min(48, dist * 0.14);
          return (
            <path
              key={`tether-${c.agentId}-${c.updatedAt}`}
              d={`M ${c.prevX.toFixed(1)} ${c.prevY.toFixed(1)} Q ${mx.toFixed(1)} ${my.toFixed(1)} ${c.x.toFixed(1)} ${c.y.toFixed(1)}`}
              fill="none"
              stroke={c.color}
              strokeWidth="1.6"
              strokeDasharray="5 5"
              strokeLinecap="round"
              className="agent-tether-path"
            />
          );
        })}
      </svg>

      {/* Live Figma/Linear-style Multiplayer AI Cursors */}
      {cursors.map((c) => {
        const remaining = c.expiresAt - now;
        const fading = remaining < 750;
        const flipLeft = c.x > (window.innerWidth || 1440) - 210;
        const flipUp = c.y > (window.innerHeight || 900) - 82;

        return (
          <div
            key={c.agentId}
            className={`agent-cursor-node ${c.dragging ? "is-dragging" : ""} ${fading ? "is-fading" : ""}`}
            style={{
              transform: `translate3d(${c.x.toFixed(1)}px, ${c.y.toFixed(1)}px, 0)`,
            }}
          >
            {/* Click ripple bursts */}
            {c.clickSeq > 0 && (
              <span
                key={`ripple-${c.clickSeq}`}
                className="agent-click-ripple"
                style={{ borderColor: c.color, boxShadow: `0 0 12px ${c.color}88` }}
              />
            )}

            {/* Crisp vector pointer */}
            <svg
              className="agent-pointer-svg"
              width="22"
              height="24"
              viewBox="0 0 22 24"
              fill="none"
              style={{
                filter: `drop-shadow(0 2px 8px ${c.color}99) drop-shadow(0 1px 2px rgba(0,0,0,0.85))`,
              }}
            >
              <path
                d="M3.2 2.4L18.4 10.6L11.5 12.6L8.4 19.6L3.2 2.4Z"
                fill={c.color}
                stroke="#ffffff"
                strokeWidth="1.65"
                strokeLinejoin="round"
              />
            </svg>

            {/* Floating Agent Name + Live Action Pill */}
            <div
              className="agent-cursor-tag"
              style={{
                left: flipLeft ? undefined : 16,
                right: flipLeft ? 10 : undefined,
                top: flipUp ? -42 : 16,
                borderColor: `${c.color}88`,
                boxShadow: `0 8px 24px rgba(0,0,0,0.68), 0 0 14px ${c.color}30`,
              }}
            >
              <div className="agent-tag-header">
                <span
                  className="agent-tag-dot"
                  style={{
                    background: c.color,
                    boxShadow: `0 0 8px ${c.color}`,
                  }}
                />
                <span className="agent-tag-name" style={{ color: "#ffffff" }}>
                  {localizeAgentName(c.agentName, lang)}
                </span>
              </div>
              {c.action && (
                <div className="agent-tag-action" style={{ color: c.color }}>
                  {localizeAgentAction(c.action, lang)}
                </div>
              )}
            </div>
          </div>
        );
      })}
    </div>
  );
};

/** Built-in non-destructive multi-cursor showcase choreography (lets any user preview 5 AI cursors working simultaneously) */
export function buildMultiCursorSwarmDemoSteps(lang: Lang = "zh"): Array<{
  delayMs: number;
  cursors: AgentCursorPayload[];
}> {
  const en = lang === "en";
  return [
    {
      delayMs: 0,
      cursors: [
        {
          agentId: "scout",
          agentName: en ? "Scout · Media" : "Scout · 素材库",
          color: "#818CF8",
          action: en ? "Indexing 6 source shots" : "🔎 扫描导入 6 个镜头素材",
          targetKind: "media-bin",
          click: true,
          dragging: true,
          ttlMs: 6500,
        },
        {
          agentId: "director",
          agentName: en ? "Director · Cut" : "Director · 剪辑",
          color: "#38BDF8",
          action: en ? "Assembling V1 rough cut" : "＋ 铺轨 V1 粗剪节奏",
          targetKind: "timeline-track",
          targetId: "V1",
          timeSec: 1.5,
          click: true,
          dragging: false,
          ttlMs: 6500,
        },
        {
          agentId: "colorist",
          agentName: en ? "Color · Grade" : "Color · 调色运镜",
          color: "#C084FC",
          action: en ? "3-Wheel Cinema Grade" : "🎨 三轮电影调色 · Cinematic",
          targetKind: "inspector-wheels",
          normX: 0.3,
          normY: 0.5,
          click: true,
          dragging: true,
          ttlMs: 6500,
        },
        {
          agentId: "audio",
          agentName: en ? "Audio · Mix" : "Audio · 配音音效",
          color: "#34D399",
          action: en ? "TTS Voice + BGM Ducking" : "🎙️ TTS 配音 + BGM 自动闪避",
          targetKind: "timeline-track",
          targetId: "A1",
          timeSec: 3.0,
          click: true,
          dragging: false,
          ttlMs: 6500,
        },
        {
          agentId: "caption",
          agentName: en ? "Caption · CC" : "Caption · 字幕排版",
          color: "#F59E0B",
          action: en ? "Syncing CC subtitle track" : "CC 同步时间轴字幕轨",
          targetKind: "timeline-track",
          targetId: "CC",
          timeSec: 2.2,
          click: true,
          dragging: false,
          ttlMs: 6500,
        },
      ],
    },
    {
      delayMs: 1200,
      cursors: [
        {
          agentId: "scout",
          agentName: en ? "Scout · Media" : "Scout · 素材库",
          color: "#818CF8",
          action: en ? "Inspecting frame in-point" : "👁 抽帧分析最佳入点",
          targetKind: "viewport",
          normX: 0.34,
          normY: 0.42,
          click: true,
          dragging: false,
          ttlMs: 6500,
        },
        {
          agentId: "director",
          agentName: en ? "Director · Cut" : "Director · 剪辑",
          color: "#38BDF8",
          action: en ? "Precision split + xfade" : "✂ 精准切镜 + xfade 叠化",
          targetKind: "timeline-track",
          targetId: "V1",
          timeSec: 5.8,
          click: true,
          dragging: true,
          ttlMs: 6500,
        },
        {
          agentId: "colorist",
          agentName: en ? "Color · Grade" : "Color · 调色运镜",
          color: "#C084FC",
          action: en ? "1.35x Focus Zoom" : "🔍 推拉聚焦 1.35x Ken Burns",
          targetKind: "viewport",
          normX: 0.64,
          normY: 0.48,
          click: true,
          dragging: false,
          ttlMs: 6500,
        },
        {
          agentId: "audio",
          agentName: en ? "Audio · Mix" : "Audio · 配音音效",
          color: "#34D399",
          action: en ? "Placing whoosh_fast SFX" : "🔊 铺设 whoosh_fast 转场音效",
          targetKind: "timeline-track",
          targetId: "A2",
          timeSec: 5.8,
          click: true,
          dragging: false,
          ttlMs: 6500,
        },
        {
          agentId: "caption",
          agentName: en ? "Caption · CC" : "Caption · 字幕排版",
          color: "#F59E0B",
          action: en ? "Placing animated V2 title" : "✨ 叠加醒目金句标题 V2",
          targetKind: "timeline-track",
          targetId: "V2",
          timeSec: 4.5,
          click: true,
          dragging: true,
          ttlMs: 6500,
        },
      ],
    },
    {
      delayMs: 2500,
      cursors: [
        {
          agentId: "director",
          agentName: en ? "Director · Cut" : "Director · 剪辑",
          color: "#38BDF8",
          action: en ? "Reviewing pacing on ruler" : "▶ 播放头回看成片节奏",
          targetKind: "timeline-ruler",
          timeSec: 8.4,
          click: true,
          dragging: false,
          ttlMs: 5500,
        },
        {
          agentId: "colorist",
          agentName: en ? "Color · Grade" : "Color · 调色运镜",
          color: "#C084FC",
          action: en ? "Balancing highlights" : "🎨 微调高光与对比度",
          targetKind: "inspector-wheels",
          normX: 0.78,
          normY: 0.45,
          click: true,
          dragging: false,
          ttlMs: 5500,
        },
        {
          agentId: "audio",
          agentName: en ? "Audio · Mix" : "Audio · 配音音效",
          color: "#34D399",
          action: en ? "-14 LUFS loudness lock" : "🎚️ -14 LUFS 响度对齐",
          targetKind: "timeline-track",
          targetId: "A2",
          timeSec: 9.2,
          click: true,
          dragging: false,
          ttlMs: 5500,
        },
        {
          agentId: "caption",
          agentName: en ? "Caption · CC" : "Caption · 字幕排版",
          color: "#F59E0B",
          action: en ? "Verifying safe-area CC" : "Aa 校验双语字幕居中安全区",
          targetKind: "viewport",
          normX: 0.5,
          normY: 0.84,
          click: true,
          dragging: false,
          ttlMs: 5500,
        },
        {
          agentId: "render",
          agentName: "Render · NVENC",
          color: "#FB7185",
          action: en ? "Ready for NVENC H.264" : "🚀 准备 RTX NVENC 硬件渲染",
          targetKind: "btn-export",
          click: true,
          dragging: false,
          ttlMs: 5500,
        },
      ],
    },
  ];
}
