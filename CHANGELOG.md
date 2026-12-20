# Changelog

All notable changes to **CutRoom** are documented in this file.

> Original inspiration: [Robbie Tilton — `robbietilton/Editroom`](https://github.com/robbietilton/Editroom) (macOS, MIT License). CutRoom is an independent, public, free & open-source (MIT) Windows 10/11 rewrite built with Tauri v2 + Rust + React/TypeScript + FFmpeg/NVENC + Axum MCP.

---

## [v0.9.0] — 2026-12-20 — Optional Local `whisper.cpp` 1-Click Auto-Subtitles (55 MCP Tools)

### Highlights / 核心升级

- **Optional Local Offline `whisper.cpp` Speech-to-Subtitle Engine** (`src-tauri/src/whisper.rs`, `scripts/download-whisper.ps1`, `src/components/Inspector.tsx`, `src-tauri/src/mcp.rs`)
  - Keeps standalone `cutroom.exe` ultra-lightweight (~5.0 MB) with zero bundled gigabyte weights.
  - Added auto-discovery of `whisper-cli.exe` (`CUTROOM_WHISPER`, `%LOCALAPPDATA%\CutRoom\whisper\bin\`, sibling folder, or `PATH`) and GGML models (`*.bin` in `%LOCALAPPDATA%\CutRoom\whisper\models\`, prioritized `turbo > small > base > medium > tiny`).
  - Added 1-click PowerShell installer [`scripts/download-whisper.ps1`](scripts/download-whisper.ps1) fetching official MIT `ggml-org/whisper.cpp` Windows x64 binary (~8.7 MB) + GGML model with automatic HuggingFace mirror fallback.
  - Extracts clean 16 kHz mono WAV from any clip slice (or auto-picked speech/video timeline clip) via FFmpeg, runs local `whisper-cli.exe` with Simplified Chinese prompt guidance when `language=zh`, aligns SRT timestamps to clip timeline offsets, and commits captions directly to the `CC` track with undo history.
  - Added 2 new MCP tools (**55 tools total**): **`whisper_status`** and **`transcribe_captions`** (with live `Caption · Whisper` AI cursor choreography), plus Tauri commands `transcribe_captions_cmd`, `refresh_whisper_cmd`, and `open_whisper_folder`.
  - Added monochrome darkroom **"Local Whisper.cpp Auto-Subtitle"** panel in the `Voice & CC` inspector tab (EN + 中文) with model/language pickers, replace-existing toggle, 1-click transcribe button, and copyable setup command when not installed.

---

## [v0.8.0] — 2026-12-20 — Cinema-Lens "C" Brand Identity, Multi-Window Pop-Out & Egolite-Style Agent Control Handoff

### Highlights / 核心升级

- **New Signature Cinema-Lens "C" Trademark & Native Icon Suite** (`docs/brand/cutroom-logo.svg`, `src/components/BrandMark.tsx`, `src-tauri/icons/*`, `scripts/build_brand_icons.mjs`)
  - Designed an anodized matte-black cinema camera squircle with ruby REC tally indicator, radial focus barrel markings, multi-coated 6-blade optical aperture glass core, and a bold brushed-silver **"C"** cinema lens barrel.
  - Synchronized across the in-app React chrome, HTML SVG favicon, multi-resolution Windows `icon.ico` (`16px`–`256px`), GitHub README hero, and dark Windows 11 native window titlebars.

- **True Multi-Window Concurrent Pop-Out (`?session=<id>` + `POST /ui/open_window`)** (`src-tauri/src/session.rs`, `src-tauri/src/mcp.rs`, `src-tauri/src/lib.rs`, `src-tauri/capabilities/default.json`, `src/App.tsx`, `src/components/StudioWall.tsx`)
  - Pop out any isolated session into its own real native CutRoom editor window via the topbar/Studio Wall **`Pop Out`** button or HTTP `POST /ui/open_window` (`session_id`, `x`, `y`, `width`, `height`) and `POST /ui/close_windows`.
  - Upgraded Tauri event broadcasts (`project-updated`, `agent-cursor`, `agent-cursor-clear`, `playback-command`, `export-progress`, `session-control`) with per-session routing so multiple tiled native editor windows run independent live multi-cursor swarms simultaneously with zero cross-talk.
  - Enabled dark native Windows 11 titlebars (`theme: Dark`) and upgraded `PreviewPlayer` to CSS Container Queries (`100cqw`/`100cqh`) + compact responsive layout so 16:9, 9:16, 3:4, and 21:9 viewports stay crisp in 2×2 tiled multi-window grids.

- **Egolite-Style `Take Over` / `Hand Back to Agent` Floating Control Dock & MCP Human Lock** (`src-tauri/src/session.rs`, `src-tauri/src/mcp.rs`, `src/App.tsx`, `src/styles.css`)
  - Added per-session `controlMode` (`"agent"` | `"human"`) with Tauri command `set_session_control_cmd` and REST endpoint `POST /sessions/{id}/control`.
  - Added frosted-glass bottom-center floating control dock + subtle ambient perimeter glow (sky-blue during autonomous Agent editing with **`Take Over`**, warm amber during manual fine-tuning with **`You're in control · Hand Back to Agent`**).
  - Non-readonly MCP tool calls automatically pause safely (`pausedByHuman: true`) while a human holds control, resuming instantaneously the moment control is handed back to the Agent.

---

## [v0.7.0] — 2026-12-20 — CutRoom Studio: Multi-Session Concurrency, Headless Auto-Launch, Multi-Format 4K Export & EN/中文 UI

### Highlights / 核心升级

- **Agent-First Zero-Click Auto-Launch & Pure Headless CLI** (`src-tauri/src/session.rs`, `src-tauri/src/lib.rs`, `scripts/mcp-bridge.mjs`)
  - Agents no longer need a user to double-click `cutroom.exe` or keep a window focused.
  - Added pure-Rust **`--headless`** mode (~12 MB RAM, zero GUI/WebView2 process) for servers, CI, and background batch pipelines.
  - Added **`--background` / `--minimized`** (opens Studio Monitor minimized without stealing focus), **`--port <N>`** (supports `--port 0` dynamic port allocation), **`--port-file <path>`** (atomic JSON endpoint discovery), **`--max-nvenc <N>`** (default `3`), and **`--session <id>`**.
  - Upgraded `scripts/mcp-bridge.mjs` to auto-locate and auto-spawn `cutroom.exe` on the first MCP tool request, with `--session <id>`, `--agent <name>`, and `--headless` flags.

- **True Multi-Session Concurrency + Egolite-Style Studio Wall** (`src-tauri/src/session.rs`, `src-tauri/src/mcp.rs`, `src/components/StudioWall.tsx`, `src/App.tsx`)
  - Multiple AI Agents (e.g., Antigravity, WorkBuddy, Claude Code, Codex, and custom batch workers) can simultaneously edit and export separate videos through a single CutRoom Studio server with zero interference.
  - Route isolated sessions via `POST /mcp?session=<id>`, HTTP header `X-CutRoom-Session: <id>`, or tool arg `_session` (sessions auto-create on first call), plus 3 new Studio MCP tools (`create_session`, `list_sessions`, `close_session` → **53 MCP tools total**) and REST endpoints (`GET/POST /sessions`, `DELETE /sessions/{id}`, `POST /sessions/{id}/activate`, `POST /ui/view`, `POST /ui/lang`).
  - Each session owns an independent project state, media bin, timeline, undo/redo history, isolated autosave (`%LOCALAPPDATA%\CutRoom\sessions\<id>.cutroom`), and export job queue.
  - Global **NVENC Concurrency Limiter** (default 3 concurrent GPU encodes) cleanly queues overflow renders (`queued → running`) without VRAM crashes.
  - New **Multi-Session Tab Bar** at the top of the window (`+` to open a workspace, live status dots, agent chips, export progress) and 1-click **Studio Wall / 并发总览** monitoring grid with live frame previews, monochrome KPI bar, per-session MCP URL copy, and direct inspect/cancel controls.

- **Full Multi-Format, Multi-Aspect & 4K Batch Export** (`src-tauri/src/ffmpeg.rs`, `src/components/ExportModal.tsx`)
  - Aspect ratios: `original`, `16:9` (`landscape`), `9:16` (`vertical`), `3:4` (`portrait34`), `4:3` (`classic43`), `4:5` (`portrait`), `1:1` (`square`), `21:9` (`cinema`), plus custom `width`×`height` & `fps`.
  - Resolutions: `720p`, `1080p`, `1440p` (2K), and `2160p` (4K).
  - Containers & codecs: **MP4** (H.264/HEVC NVENC & CPU), **MOV** (ProRes 422 10-bit + PCM 48kHz / HEVC / H.264), **WebM** (VP9 + Opus 48kHz), **MKV**, and **Animated GIF** (2-pass palette).
  - Quality tiers: `high`, `web`, and new ultrafast **`draft`** preset for high-throughput rough cuts.

- **1-Click English / 简体中文 Bilingual UI & Engine Hardening** (includes `v0.6.0` milestone)
  - Instant **`EN | 中文`** topbar segmented switcher + **`Alt+L`** shortcut + OS locale auto-detection + `localStorage` persistence; translates 100% of chrome, Studio Wall, 26 transitions, 15 motions, 20 SFX, export modal, and live AI cursor badges.
  - Switched FFmpeg filter graphs to UTF-8 **`-filter_complex_script`** (eliminating Windows 32 KB `os error 206` crashes on complex multi-track projects).
  - Fixed `loudnorm` 96 kHz sample-rate bug via explicit `aresample=48000` + `-ar 48000`; added pre-flight missing media validation; upgraded camera motion/zoom scaling to RGBA Lanczos for jitter-free sharpness; implemented real-time FFmpeg export cancellation (`cancel_export`) with partial output cleanup and automatic hardware → CPU fallback.
  - Multi-language offline Windows 11 TTS SSML auto-detection (`en-US`, `zh-CN`, `ja-JP`).
  - Added 6 workflow MCP tools (`new_project`, `save_project`, `load_project`, `export_srt`, `remove_media`, `cancel_export`) plus desktop pro shortcuts (`J/K/L` shuttle, `Ctrl+D` duplicate, `←/→/Home/End` stepping, Fit timeline, inline project rename, SRT export, missing-FFmpeg & autosave recovery banners).

---

## [v0.5.0] — 2026-12-19 — Live Multi-Agent Swarm Cursors (44 MCP Tools)

- Added Figma-style **Live Multi-Agent Swarm Cursors** (`src/components/AgentCursorOverlay.tsx`): specialist color-coded AI cursors (`Scout · Media`, `Director · Timeline`, `Color · Grade & Motion`, `Audio · Voice & SFX`, `Caption · Typography`, `Render · NVENC`) glide in real time over exact DOM & timeline targets with click ripples, halos, curved motion tethers, and live action badges without blocking your mouse (`pointer-events: none`).
- Added `agent_cursor` and `clear_agent_cursors` MCP tools (44 total) plus `_agent` payload & `X-CutRoom-Agent-*` header overrides and 1-click **Multi-Cursor** topbar demo toggle.
- Added bilingual GitHub documentation (English default `README.md`, `USAGE.md`, `docs/FRONTEND_UI.md`, `docs/AGENT_GUIDE.md` + full `.zh-CN.md` translations).

---

## [v0.4.0] — 2026-12-19 — Obsidian Darkroom Studio Redesign

- Complete visual overhaul inspired by macOS Editroom and finishing suites: cinema-black `#050506` viewport, matte `#101013` obsidian panels, hairline dividers, and pure-white Play / Export anchors.
- Added interactive **3-Wheel Color Grader** (`Shadows` / `Midtones` / `Highlights`) directly inside the Inspector.
- Upgraded timeline with tiled video filmstrips, 45° diagonal hatched `xfade` transition zones, diagonal fade-in/fade-out ramps, continuous silver SVG audio waveforms, and SMPTE `HH:MM:SS:FF` timecode.
- Published `docs/FRONTEND_UI.md` and `docs/FRONTEND_UI.zh-CN.md`.

---

## [v0.3.1] — 2026-12-19 — Smooth Pointer Drag-to-Timeline & Windows Explorer Drop

- Replaced WebView2-blocked HTML5 DnD with a custom **60fps mouse-pointer drag-to-timeline** engine featuring floating thumbnail ghost cards, target track highlights, and magnetic ghost drop blocks.
- Added native Tauri v2 `onDragDropEvent` listener to drag videos, audio, images, and `.srt` files straight from Windows File Explorer into CutRoom.

---

## [v0.3.0] — 2026-12-19 — Initial Public Windows Open-Source Release

- First public MIT release of CutRoom (~4.5 MB standalone Windows x64 executable built with Tauri v2 + Rust + FFmpeg/NVENC + Axum MCP).
- Included 26 zero-drift FFmpeg `xfade` transitions, 15 camera motion presets + focus `Zoom Move`, 20 procedural CC0 Rust DSP studio SFX, 21 open-source (SIL OFL) & system fonts, offline Windows 11 TTS + OpenAI-compatible TTS, `CC` subtitle track + `libass` burn-in, silence cutter, BGM auto-ducking, and 42 AI MCP tools.
- Open-sourced full build & replication scripts (`scripts/build.ps1`, `scripts/download-ofl-fonts.ps1`, `scripts/mcp-bridge.mjs`, `scripts/verify_e2e.ps1`, `Launch-CutRoom.bat`).
