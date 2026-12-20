# CutRoom Frontend & Visual Design Guide (Obsidian Darkroom UI)

**English** | [简体中文](FRONTEND_UI.zh-CN.md)

![CutRoom Obsidian Darkroom UI](assets/cutroom-ui-preview.png)

![CutRoom v0.7.0 Studio Wall — Concurrent Multi-Agent Monitoring](assets/cutroom-studio-wall.png)

CutRoom's frontend is built with **React 19 + TypeScript + Vite** running inside Tauri v2's native Windows WebView2. Its visual design takes direct inspiration from [robbietilton/Editroom](https://github.com/robbietilton/Editroom) and professional finishing suites (DaVinci Resolve / Final Cut Pro), extended in **`v0.7.0`** with an **Egolite-style multi-session tab strip & Studio Wall** for concurrent AI Agent batch workflows: **ultra-restrained obsidian monochrome chrome, zero visual noise, crisp typography, 1-click `EN | 中文` localization, and real-time visual feedback**.

---

## 1. Obsidian Darkroom Color & Typography Tokens ([`src/styles.css`](../src/styles.css))

| Role | Token / Value | Purpose |
|---|---|---|
| Cinema Viewport | `--bg-cinema: #050506` | Pure borderless black canvas so color & exposure grading stay unbiased |
| Chrome Panels | `--bg-panel: #101013` | Deep matte obsidian background for long editing sessions |
| Elevated Controls | `--bg-surface: #19191e` | Subtle elevation paired with `rgba(255,255,255,0.07)` hairline dividers |
| Primary Anchors | `#f4f4f5` white fill + `#09090b` ink | Reserved strictly for the circular **Play** button and top-right **Export** pill |
| Pro Sliders & Readouts | `2px` rail + `10px` white thumb + `tabular-nums` | Matches pro color-grading consoles with jitter-free numeric alignment |

---

## 2. Six Workspace Zones & Multi-Session Studio Architecture

### 0) Egolite-Style Multi-Session Tab Bar & Studio Wall ([`src/App.tsx`](../src/App.tsx), [`src/components/StudioWall.tsx`](../src/components/StudioWall.tsx))
- **Multi-Session Tab Strip**: Top bar lists every active isolated Agent workspace (`Launch Film 4K · Antigravity`, `Shorts Cut 9:16 · WorkBuddy`, `WeChat 3:4 MOV · Batch #3`, etc.) with live status dots (idle / editing / exporting / done), agent chips, `+` new workspace button, and 1-click close.
- **Studio Wall (`Studio Wall (N)`)**: Toggle between the active timeline editor and a concurrent darkroom monitoring grid. A single unified monochrome metrics bar reports active sessions, live exports, total clips, **NVENC slot usage (`N / 3`)**, and the base MCP endpoint; below it, equal-height session cards render live video preview frames, clip/caption counts, hardware encoder timing, **`Copy MCP URL`** (pre-bound to `?session=<id>`), and **`Inspect ↗`**.
- **Instant Bilingual Switcher (`EN | 中文` · `Alt+L`)**: Top-right segmented toggle instantly switches all UI copy, Studio Wall cards, FX/SFX catalogs, export dialogs, and live AI cursor labels between English and Simplified Chinese.

### 1) Editor Utility Row ([`src/App.tsx`](../src/App.tsx))
- **Left**: New / Open / Save / Undo / Redo ghost icon buttons.
- **Center**: Inline-editable project title + muted sequence spec (`3840×2160 · 30fps`) + transient toast pills.
- **Right**: Minimal `● NVENC` status dot + **`Multi-Cursor` / `N Agents Live`** multiplayer avatar pill (toggle live cursors or preview the 5-agent swarm demo) + **`✦ Magic MCP 53`** quick toggle + crisp white **`Export`** pill (supporting MP4 / MOV ProRes 422 / WebM VP9 / MKV / GIF across 720p–4K and 8 aspect ratios).

### 2) Borderless Searchable `MEDIA` Bin ([`src/App.tsx`](../src/App.tsx))
- Built-in instant **search filter** for large media bins.
- 2-column borderless 16:9 thumbnail cards with subtle duration badges and hover-reveal `+` append buttons.
- **Dual Drag-and-Drop Engine**:
  - **Library → Timeline**: Custom **60fps mouse-pointer drag** (`onMouseDown` → floating thumbnail ghost card + highlighted target track + magnetic dashed ghost clip block), completely bypassing Windows WebView2's HTML5 drag-drop interception.
  - **Windows Explorer → App**: Tauri v2 `onDragDropEvent` listener lets you drop `.mp4`, `.mov`, `.mkv`, `.mp3`, `.wav`, `.png`, `.jpg`, or `.srt` files directly onto the window to auto-import.

### 3) Cinema Preview & SMPTE Transport Bar ([`src/components/PreviewPlayer.tsx`](../src/components/PreviewPlayer.tsx))
- Edge-to-edge cinema black stage rendering multi-track PiP layers, rounded/circle masks, 60fps camera motions, 26 entry transitions, live `@font-face` custom OFL titles, and `CC` captions.
- Pro transport bar featuring crisp white **SMPTE timecode (`HH:MM:SS:FF`)**, a centered **circular white Play/Pause button**, frame stepping, and quiet `I` / `O` / Marker / `Fit` controls.

### 4) 4-Tab Darkroom Inspector ([`src/components/Inspector.tsx`](../src/components/Inspector.tsx))
Minimal bottom-underline tabs organize all pro controls cleanly:
1. **Inspector (`属性`)**: Immediately displays **`FADE`** and **`GRADE`** with an **Interactive 3-Wheel Color Grader (`Shadows` / `Midtones` / `Highlights`)** — drag any wheel puck to live-grade Exposure, Contrast, Saturation, Temperature, and Tint (double-click to reset) — followed by 6 Look presets, Motion/Transition quick pickers, PiP Transform presets, click-to-pick **Zoom Move**, Masks, Speed, and Audio Ducking.
2. **FX & SFX (`特效·音效`)**: Sub-tabs for **15 Camera Motions**, **26 `xfade` Transitions**, and **20 CC0 Studio SFX** (with 1-click live audition and smart playhead insertion).
3. **Voice & Captions (`配音·字幕`)**: Built-in offline Windows 11 TTS + OpenAI-compatible TTS endpoint, global caption styling, and a 21-font picker with 1-click folder open (`%LOCALAPPDATA%\CutRoom\fonts`) & refresh.
4. **MCP (`MCP`)**: 1-click MCP config copy and live scrolling feed of every AI Agent tool invocation.

### 5) Multi-Track Filmstrip Timeline ([`src/components/Timeline.tsx`](../src/components/Timeline.tsx))
- **Video Tracks (`V1` / `V2` / ...)**: Tiled thumbnail filmstrips with dark top title scrims, **45° diagonal hatched transition zones** at `xfade` seams, **white diagonal fade-in / fade-out ramps**, and zoom keyframe indicator bars.
- **Audio Tracks (`A1` / `A2` / ...)**: Obsidian dark clips with continuous **silver-white SVG area waveforms**, dB gain tags, diagonal fade envelopes, and `↓A1` sidechain ducking badges.
- **Caption Track (`CC`)**: Dedicated dark subtitle lane for instant scrubbing and inline editing.
- **White Hairline Playhead**: `1.5px` crisp white bar with slim chevron cap and zero-lag ruler scrubbing.

---

## 3. Live Multi-Agent Swarm Cursors (`src/components/AgentCursorOverlay.tsx`)

- **Automatic Specialist Personas**: Every MCP tool call emits a real-time `agent-cursor` event routed by specialty (`Scout · Media`, `Director · Timeline`, `Color · Grade & Motion`, `Audio · Voice & SFX`, `Caption · Typography`, `Render · NVENC`), or customized via `_agent: { id, name, color }` / `X-CutRoom-Agent-*` HTTP headers for true parallel multi-agent swarms.
- **Exact DOM & Timeline Anchoring**: Cursors glide smoothly via `cubic-bezier(0.22, 1, 0.36, 1)` directly onto exact media cards, timeline clips, exact `timeSec` coordinates on `V1`/`V2`/`A1`/`A2`/`CC`, preview focus coordinates, the 3-wheel Color Grader, and the `Export` button — complete with click ripple bursts, glowing target halos, and fading curved motion tethers.
- **Non-Blocking & One-Click Demo**: The overlay uses `pointer-events: none` so human editing works simultaneously alongside AI cursors. Click **`Multi-Cursor`** in the topbar or **Preview Swarm Demo** in the `MCP` tab to watch 5 agents collaborate live.
