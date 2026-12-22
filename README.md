<p align="center">
  <img src="docs/brand/cutroom-logo.svg" alt="CutRoom Cinema-Lens C Trademark" width="128" height="128" />
</p>

<h1 align="center">CutRoom</h1>

<p align="center">
  <strong>English</strong> | <a href="README.zh-CN.md">简体中文</a>
</p>

> **Free, Public & Open-Source (MIT) · ~5 MB Native Windows Multi-Agent Video Studio**
>
> **CutRoom is an ultra-lightweight (~5 MB single executable, ~12 MB RAM `--headless`), 100% local, MIT open-source video editing studio for Windows built from the ground up for concurrent AI Agents and fast rough-to-final cuts.** Download directly from [GitHub Releases](https://github.com/lftonight/CutRoom/releases) — zero installation, zero cloud lock-in, no sign-in, no watermarks. Features **optional offline `whisper.cpp` 1-click auto-subtitles**, **Egolite-style multi-window pop-out with live Human Takeover / Hand Back to Agent**, **3-wheel color grading**, **4K multi-format NVENC export**, and **local MCP tools**. See [`CHANGELOG.md`](CHANGELOG.md) for full release history.

### Turn a landscape edit into a 3:4 or 9:16 portrait project

Open **Export**, select **3:4 Portrait** or **9:16 Vertical**, leave **Auto reframe by shot** on and click **Create portrait copy**. CutRoom samples footage locally to frame each shot and rearranges editable motion layers for the new canvas. Fine-tune individual shots, save the copy and export. Music and beat markers stay in sync.

This feature is available in the current source tree. If you use the v0.9.0 release, [build from source](scripts/build.ps1) to try it. See the [framing walkthrough](USAGE.md#auto-reframe) and [automation guide](docs/AGENT_GUIDE.md#auto-reframe). The [motion design](docs/motion/README.zh-CN.md) and [four-second example](docs/motion/HANDOFF.zh-CN.md) are available in Chinese.

![CutRoom v0.8.0 — Live 9-Agent Swarm Editing & Cinema-Lens Identity](docs/images/cutroom-v080-editor.png)

![CutRoom v0.8.0 — Egolite-Style Multi-Window Concurrent Workspaces & Live Human Takeover / Hand Back to Agent](docs/images/cutroom-v080-multiwindow.png)

![CutRoom v0.8.0 Studio Wall — Concurrent Multi-Agent Monitoring & 3/3 NVENC Parallel Exports](docs/images/cutroom-v080-studio-wall.png)

---

## 1. Original Author & Attribution

- **Original Author**: **Robbie Tilton** ([`@robbietilton`](https://github.com/robbietilton))
- **Original Project**: [**robbietilton/Editroom**](https://github.com/robbietilton/Editroom) (MIT License — lightweight macOS-native video editor)
- **Independent Windows Rewrite**: The original Editroom relies deeply on Apple-only frameworks (Swift, AppKit, AVFoundation, Metal, CoreAudio) and cannot run on Windows. **CutRoom** carries forward its core philosophy — *ultra-lightweight native editing, darkroom aesthetics, hardware-accelerated export, and AI MCP collaboration* — as a clean-room Windows 10/11 rewrite built with **Tauri v2 + Rust + React/TypeScript + FFmpeg/NVENC + Axum MCP**. Respecting the original author's trademark request in PR #34, this project uses the independent name **CutRoom** under the [MIT License](LICENSE).

### macOS Original → Windows Rewrite Stack

| Layer | Original Editroom (macOS) | CutRoom (Windows) |
|---|---|---|
| Desktop Shell & Size | Swift / AppKit (~7.5 MB) | **Tauri v2 + Rust + WebView2 (~4.84 MB single `.exe` + ~12 MB RAM `--headless` CLI)** |
| Interface Design | Darkroom Monochrome + 3 Color Wheels + Filmstrip Timeline | **Obsidian Darkroom UI (Multi-Session Tabs + Studio Wall + 1-click `EN \| 中文` toggle + 3-Wheel Color Grader + Filmstrip Timeline)** |
| Real-Time Playback | AVFoundation / Metal | Local HTTP 206 Range streaming + hardware video decode + 60fps compositing |
| Render & Export | VideoToolbox | **FFmpeg `-filter_complex_script` + NVENC / QSV / auto CPU fallback · MP4 / MOV (ProRes 422) / WebM (VP9) / MKV / GIF · 720p–4K & 8 Aspect Ratios + NVENC Concurrency Limiter** |
| Transitions & Motion | Metal Shaders | **26 native FFmpeg `xfade` zero-drift transitions + 15 RGBA Lanczos camera motions + smooth `Zoom Move` keyframes** |
| Voice, SFX & Mixing | CoreAudio / AVAudioEngine | **Multi-language offline Windows 11 TTS (`en-US`/`zh-CN`/`ja-JP`) + OpenAI-compatible TTS + 20 CC0 DSP SFX + auto-ducking** |
| Subtitles & Fonts | CoreText | **Dedicated `CC` track + `.srt` import & export + `libass` burn-in + 8 SIL OFL commercial-free fonts & 13 system fonts** |
| AI Agent Control | Local HTTP MCP | **Built-in Axum MCP (`http://127.0.0.1:47920/mcp`, tools + Multi-Session Concurrency + Auto-Launch Stdio Bridge + Live Swarm Cursors + Per-Session Atomic Autosave)** |

---

## 2. Why CutRoom (`v0.9.0`) — Built for Multi-Agent Video Studios

Most open-source AI video editors either bundle Electron into 250–720+ MB heavy apps, or offer headless FFmpeg CLIs with no visual timeline when a human needs to step in. **`CutRoom v0.9.0`** delivers a **~5 MB native Windows studio** uniting autonomous batch pipelines with instant human visual control (see [`docs/FRONTEND_UI.md`](docs/FRONTEND_UI.md)):

- **Optional Local `whisper.cpp` 1-Click Auto-Subtitles (`v0.9.0` · `transcribe_captions` / `whisper_status`)**: Keep `cutroom.exe` at ~5 MB while unlocking 100% offline speech-to-subtitle transcription. Run [`scripts/download-whisper.ps1`](scripts/download-whisper.ps1) once to install the official MIT `whisper-cli.exe` (~8.7 MB) + GGML model (`tiny`/`base`/`small`/`turbo`), then click **`Auto Transcribe to CC`** in the `Voice & CC` inspector or let AI Agents call `transcribe_captions` over MCP to generate clip-aligned timestamped captions with zero cloud APIs.
- **New Precision Cinema-Lens "C" Trademark (`docs/brand/cutroom-logo.svg`)**: Anodized matte-black cinema camera chassis + multi-coated optical aperture lens sculpted into a bold brushed-silver **"C"** with ruby REC tally dot — synced across the app topbar, dark Windows 11 native titlebar, multi-resolution `icon.ico`, and GitHub brand assets (rebuilt via [`scripts/build_brand_icons.mjs`](scripts/build_brand_icons.mjs)).
- **True Egolite-Style Multi-Window Concurrent Pop-Out (`Pop Out` / `POST /ui/open_window`)**: Click **`Pop Out`** on any Studio Wall card or top bar (or call `POST /ui/open_window` with `session_id`, `x`, `y`, `width`, `height`) to spawn real independent native CutRoom editor windows (`?session=<id>`) tiled side-by-side. Every popped-out window subscribes only to its own session events, flies its own live multi-cursor swarm, and adapts seamlessly via CSS Container Queries (`100cqw`/`100cqh`) and dark native Windows 11 chrome.
- **Egolite-Style `Take Over` / `Hand Back to Agent` Floating Control Dock (`POST /sessions/{id}/control`)**: Every workspace features a restrained frosted-glass control capsule at the bottom center plus subtle ambient perimeter edge lighting — **sky-blue glow** while AI Agents autonomously edit (`Take Over` button ready), flipping instantly to **warm amber glow** (`You're in control · Hand Back to Agent`) when a human steps in. While under human control, non-readonly MCP writes safely pause (`pausedByHuman: true`) so Agents never overwrite your manual tweaks until you click **`Hand Back to Agent`**.
- **Zero-Click Auto-Launch & Pure Headless Mode (`--headless` / `--background` / `--port-file`)**: Agents no longer need a human to double-click `cutroom.exe`. Run `cutroom.exe --headless --port 0 --port-file worker.json` for a pure-Rust zero-window server (~12 MB RAM!), `--background` to keep the Studio Monitor minimized without stealing focus, or connect via `scripts/mcp-bridge.mjs` which **automatically spawns `cutroom.exe`** on first call.
- **True Multi-Session Concurrency + Egolite-Style Studio Wall**: Run Antigravity, WorkBuddy, and N batch scripts simultaneously on one CutRoom Studio server (`POST /mcp?session=<id>`, `X-CutRoom-Session`, or `create_session`). Every session owns an isolated project, media bin, timeline, undo stack, per-session autosave, and parallel export pipeline protected by a configurable NVENC concurrency gate (`--max-nvenc`, default 3). Switch between live session tabs at the top bar, click `+` to open a new workspace, or toggle **`Studio Wall`** to monitor all concurrent Agents side-by-side.
- **Full Multi-Format & Multi-Aspect Export**: Export `16:9`, `9:16`, `3:4`, `4:3`, `4:5`, `1:1`, `21:9`, or custom `width×height` at `720p / 1080p / 2K / 4K` to **MP4 (H.264/HEVC NVENC & CPU)**, **MOV (ProRes 422 10-bit + PCM)**, **WebM (VP9 + Opus)**, **MKV**, or **Animated GIF**, with `high`, `web`, and ultrafast `draft` batch modes.
- **1-Click English / 简体中文 Switcher (`EN | 中文` · `Alt+L`)**: Right in the top bar (auto-detects OS locale on first run, remembers your choice). Instantly translates every toolbar, Studio Wall card, inspector, 26 transitions, 15 camera motions, 20 SFX, export modal, and live AI agent cursor labels.

- **Live Multi-Agent Swarm Cursors (`v0.5.0`)**: Just like Figma multiplayer — when AI agents call CutRoom over MCP (individually or in parallel), up to 5 color-coded specialist AI cursors (**Scout · Media**, **Director · Timeline**, **Color · Grade & Motion**, **Audio · Voice & SFX**, **Caption · Typography**, **Render · NVENC**) glide simultaneously across the `MEDIA` bin, exact timeline timestamps, preview focus points, 3-wheel Color Grader, and `Export` button with click ripples, subtle target halos, curved motion tethers, and live action badges. Your real mouse keeps working uninterrupted (`pointer-events: none`), and you can click **`Multi-Cursor`** in the top bar (or inside the `MCP` panel) to preview a 5-agent swarm demo or toggle cursors on/off.
- **Pure Obsidian Monochrome Chrome**: Cinema-black `#050506` preview stage, matte `#101013` panels, ultra-fine hairline borders, and restrained pure-white primary anchors (circular Play button, `Export` pill, and `✦ Magic MCP` toggle).
- **Interactive 3-Wheel Color Grader (`Shadows` / `Midtones` / `Highlights`)**: Built directly into the clip Inspector alongside thin-rail white-thumb sliders for Exposure, Contrast, Saturation, Temperature, and Tint (double-click any wheel to reset).
- **Filmstrip Timeline & Pro Visual Envelopes**:
  - Video tracks (`V1` / `V2`) tile clip thumbnails with dark top readability scrims;
  - Diagonal white fade-in / fade-out ramps on clip corners;
  - 45° diagonal hatched transition zones at `xfade` cut seams;
  - Obsidian audio tracks (`A1` / `A2`) with continuous silver area waveforms, dB gain readouts, and `↓A1` auto-ducking badges;
  - Hairline white playhead with SMPTE `HH:MM:SS:FF` timecode.
- **Smooth Drag-and-Drop**: Searchable borderless `MEDIA` bin with 60fps custom pointer drag-to-timeline (floating preview card + target track highlight + magnetic ghost drop block, immune to Windows WebView2 HTML5 DnD interception), plus native Windows File Explorer drag-and-drop import for media and `.srt` subtitles.

---

## 3. Replication & Automation Scripts

Every script needed to build from scratch, fetch free commercial fonts, bridge MCP clients, or run end-to-end export verification is included in this repository:

| Script | Purpose | Command |
|---|---|---|
| [`scripts/build.ps1`](scripts/build.ps1) | **One-click Windows build script**: builds frontend (`tsc` + Vite) and compiles a standalone Release binary with `--features custom-protocol` (auto-supports standard Visual Studio Build Tools or portable `xwin`) | `powershell -ExecutionPolicy Bypass -File .\scripts\build.ps1 -Mode release` |
| [`scripts/download-ofl-fonts.ps1`](scripts/download-ofl-fonts.ps1) | **Open-source font installer**: downloads 8 curated SIL OFL 1.1 free-for-commercial-use fonts (Smiley Sans, LXGW WenKai, ZCOOL KuaiLe/HuangYou/XiaoWei, Ma Shan Zheng, Zhi Mang Xing, JetBrains Mono) into `%LOCALAPPDATA%\CutRoom\fonts` | `powershell -ExecutionPolicy Bypass -File .\scripts\download-ofl-fonts.ps1` |
| [`scripts/download-whisper.ps1`](scripts/download-whisper.ps1) | **Optional local `whisper.cpp` installer**: downloads official MIT `whisper-cli.exe` (~8.7 MB) + GGML model (`tiny`/`base`/`small`/`turbo`) into `%LOCALAPPDATA%\CutRoom\whisper` for 100% offline 1-click auto-subtitles | `powershell -ExecutionPolicy Bypass -File .\scripts\download-whisper.ps1 -Model base` |
| [`scripts/mcp-bridge.mjs`](scripts/mcp-bridge.mjs) | **Auto-launch + multi-session MCP Stdio bridge**: automatically spawns `cutroom.exe` (`--background` or `--headless`) on first tool call and routes `--session <id>` / `--agent <name>` to `127.0.0.1:47920/mcp` | `node .\scripts\mcp-bridge.mjs --headless --session workbuddy` |
| [`scripts/verify_e2e.ps1`](scripts/verify_e2e.ps1) | **End-to-end verification suite**: launches `cutroom.exe` and tests MCP tools, two-clip real `xfade` transition, camera motion, rounded PiP, CC0 SFX, offline TTS, ASS subtitles, BGM ducking, and 1080p NVENC/x264 export | `powershell -ExecutionPolicy Bypass -File .\scripts\verify_e2e.ps1` |
| [`Launch-CutRoom.bat`](Launch-CutRoom.bat) | **Windows quick launcher**: double-click to start `cutroom.exe` (works in both unzipped portable packages and compiled source trees, forwards CLI flags) | Double-click or `Launch-CutRoom.bat --headless` |

---

## 4. Feature Highlights

- **26 Real FFmpeg `xfade` Transitions**: Dissolve, Fade, Dip to Black, Flash White, Fade Grays, 4-way Wipes & Diagonal, 4-way Slides & Smooth Slides, Circle Open/Close, Radial, Horizontal/Vertical Open, Zoom In, Pixelize, Motion Blur (`hblur`), Horizontal Squeeze, and Blinds Slice (`hlslice`) — rendered with **0.000s timeline drift** via tail-extension & `tpad`.
- **15 Camera Motion Presets + Focus `Zoom Move` + PiP Masks**: Ken Burns In/Out, Dramatic Push, 4-way Cinema Pans, Handheld Vlog, Gentle Float, Dutch Tilt, Punch Zoom In, Whip Zoom Out, Shake Impact, Heartbeat, and Vignette Pulse — plus click-to-pick focus zoom keyframes and Rounded/Circle PiP overlays.
- **20 Royalty-Free Studio SFX (CC0 / MIT)**: Synthesized on demand in pure Rust DSP at 48 kHz stereo WAV (zero binary bloat, zero copyright risk) — whooshes, risers, booms, reverse cymbals, pops, mouse clicks, mechanical typing, camera shutter, glitch zap, bells, chimes, sparkles, countdown ticks, vinyl scratch, and applause — with 1-click audition and smart track placement.
- **21 Open-Source & System Fonts**: 8 SIL OFL 1.1 fonts + 13 curated system fonts with live `@font-face` preview, `drawtext` title rendering, and `libass` subtitle burn-in. Drop any `.ttf`/`.otf` into `%LOCALAPPDATA%\CutRoom\fonts` and click refresh.
- **Built-in Voiceover, Subtitles, Silence Cutter & Auto-Ducking**: Offline Windows 11 TTS + OpenAI-compatible TTS endpoint support (CosyVoice, Kokoro, FishSpeech, OpenAI), `.srt` import, animated ASS subtitles, 1-click silence detection/removal, and broadcast `sidechaincompress` BGM auto-ducking.
- **MCP tools for concurrent editing**. Run parallel AI Agents (Antigravity, WorkBuddy, Claude Code, Codex, batch scripts) across isolated workspaces (`create_session` / `list_sessions` / `close_session` / `?session=<id>`), transcribe audio locally via `transcribe_captions`, export 4K/multi-aspect/multi-format videos concurrently with NVENC slot gating, and auto-launch CutRoom headlessly without manual clicks.

---

## 5. How to Use

### Option 1: Download the Portable Release (Recommended)

1. **Download**: Open [**GitHub Releases**](https://github.com/lftonight/CutRoom/releases) and download `CutRoom-v0.9.0-windows-x64.zip` (or standalone `cutroom.exe`, ~5.0 MB) and unzip anywhere.
2. **Install FFmpeg** (used for media probing, waveforms, and hardware export):
   ```powershell
   winget install Gyan.FFmpeg
   ```
   *(Or place `ffmpeg.exe` and `ffprobe.exe` next to `cutroom.exe`, add them to `PATH`, or set `CUTROOM_FFMPEG`.)*
3. **(Optional) Download 8 Free Commercial SIL OFL Fonts**:
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\download-ofl-fonts.ps1
   ```
4. **Launch & Edit**: Double-click `cutroom.exe`. Drag videos/audio/images/`.srt` directly from Windows Explorer into the window to import, then drag any card from the `MEDIA` bin onto the timeline tracks!

### Essential Shortcuts

| Shortcut | Action |
|---|---|
| `Space` / `J` `K` `L` | Play / Pause / Shuttle |
| `←` / `→` / `Home` / `End` | Step 1 frame (hold `Shift` for 1s) / Jump Start or End |
| `S` | Split clip at playhead (linked video + audio) |
| `Ctrl + D` | Duplicate selected clip immediately after |
| `Delete` / `Shift + Delete` | Delete / Ripple delete (close gap) |
| `Ctrl + Z` / `Ctrl + Y` | Undo / Redo (includes all AI MCP edits) |
| `I` / `O` / `M` | Mark In / Mark Out / Add Marker |
| `Alt + L` | Instant toggle between **English** and **简体中文** |
| `Ctrl + Scroll` | Zoom timeline (or click **Fit**) |

> See [`USAGE.md`](USAGE.md) for detailed desktop workflows and [`docs/FRONTEND_UI.md`](docs/FRONTEND_UI.md) for the UI architecture.

---

### Option 2: Connect AI Agents via MCP (Auto-Launch and Multi-Session Concurrency)

Agents can **auto-launch** CutRoom without any manual double-clicking, run **pure headless** (~12 MB RAM), or share one visible **Studio Wall** window across multiple concurrent agents:

- **Headless / Background CLI (for Scripts, Pipelines & Autonomous Agents)**:
  ```powershell
  # Pure Rust zero-window batch server (~12 MB RAM) with dynamic port discovery
  .\cutroom.exe --headless --port 0 --port-file worker.json --max-nvenc 3

  # Or launch the Studio GUI minimized in the background (never steals focus)
  .\cutroom.exe --background --port 47920
  ```
- **Streamable HTTP with Multi-Session Isolation (Antigravity, WorkBuddy, Claude Code, Cursor)**:
  Give each concurrent Agent its own `?session=<id>` query parameter so projects, timelines, and exports stay 100% isolated:
  ```json
  {
    "mcpServers": {
      "cutroom": {
        "url": "http://127.0.0.1:47920/mcp?session=antigravity"
      }
    }
  }
  ```
- **Auto-Launch Stdio Bridge (Claude Desktop, Codex CLI, WorkBuddy — Zero Pre-Launch Needed)**:
  ```json
  {
    "mcpServers": {
      "cutroom": {
        "command": "node",
        "args": ["<PATH_TO_CUTROOM>\\scripts\\mcp-bridge.mjs", "--session", "codex", "--agent", "Codex"]
      }
    }
  }
  ```
  *(Pass `--headless` in `args` for zero-window background editing; in unzipped portable releases the script is at `<PATH_TO_CUTROOM>\mcp-bridge.mjs`.)*
- **Direct HTTP JSON-RPC (No MCP client required)**: Tool usage, multi-session concurrency, multi-format 4K export options, and copy-paste PowerShell & Python helpers are in **[`docs/AGENT_GUIDE.md`](docs/AGENT_GUIDE.md)**.

> Full version-by-version release notes: **[`CHANGELOG.md`](CHANGELOG.md)**

---

### Option 3: Build from Source

**Prerequisites**: Windows 10/11 (Edge WebView2 pre-installed), Node.js 20+, Rust (`x86_64-pc-windows-msvc`), and Visual Studio Build Tools (C++ desktop workload + Windows SDK).

```powershell
# 1. Clone and install frontend dependencies
git clone https://github.com/lftonight/CutRoom.git
cd CutRoom
npm install

# 2. Build standalone Release executable (outputs src-tauri\target\release\cutroom.exe)
powershell -ExecutionPolicy Bypass -File .\scripts\build.ps1 -Mode release

# 3. (Optional) Download 8 SIL OFL fonts
powershell -ExecutionPolicy Bypass -File .\scripts\download-ofl-fonts.ps1

# 4. (Optional) Run full end-to-end verification
powershell -ExecutionPolicy Bypass -File .\scripts\verify_e2e.ps1
```

---

## License & Asset Credits

- **Source Code**: Released under the [MIT License](LICENSE).
- **Original Inspiration**: Inspired by [robbietilton/Editroom](https://github.com/robbietilton/Editroom) (MIT License), independently rewritten from scratch for Windows.
- **Built-in Assets**: All 20 procedural DSP SFX are CC0 / MIT royalty-free; fonts fetched by `scripts/download-ofl-fonts.ps1` are licensed under **SIL Open Font License 1.1** (free for commercial use).
