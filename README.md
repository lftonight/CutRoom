# CutRoom

**English** | [简体中文](README.zh-CN.md)

> **Free, Public & Open-Source (MIT) · Lightweight Native Windows Video Editor (~4.5 MB single executable)**
>
> **CutRoom is a 100% public, free, open-source video editor for Windows that anyone can download directly from [GitHub Releases](https://github.com/lftonight/CutRoom/releases)** — zero installation, no sign-in, no watermarks, no subscriptions, and 100% local execution. Fork it, customize it, or let AI agents edit videos with you over MCP.

![CutRoom Obsidian Darkroom UI](docs/assets/cutroom-ui-preview.png)

---

## 1. Original Author & Attribution

- **Original Author**: **Robbie Tilton** ([`@robbietilton`](https://github.com/robbietilton))
- **Original Project**: [**robbietilton/Editroom**](https://github.com/robbietilton/Editroom) (MIT License — lightweight macOS-native video editor)
- **Independent Windows Rewrite**: The original Editroom relies deeply on Apple-only frameworks (Swift, AppKit, AVFoundation, Metal, CoreAudio) and cannot run on Windows. **CutRoom** carries forward its core philosophy — *ultra-lightweight native editing, darkroom aesthetics, hardware-accelerated export, and AI MCP collaboration* — as a clean-room Windows 10/11 rewrite built with **Tauri v2 + Rust + React/TypeScript + FFmpeg/NVENC + Axum MCP**. Respecting the original author's trademark request in PR #34, this project uses the independent name **CutRoom** under the [MIT License](LICENSE).

### macOS Original → Windows Rewrite Stack

| Layer | Original Editroom (macOS) | CutRoom (Windows) |
|---|---|---|
| Desktop Shell & Size | Swift / AppKit (~7.5 MB) | **Tauri v2 + Rust + WebView2 (~4.5 MB single `.exe`)** |
| Interface Design | Darkroom Monochrome + 3 Color Wheels + Filmstrip Timeline | **Obsidian Darkroom UI (Cinema Black viewport + 3-Wheel Color Grader + Filmstrip Timeline)** |
| Real-Time Playback | AVFoundation / Metal | Local HTTP 206 Range streaming + hardware video decode + 60fps compositing |
| Render & Export | VideoToolbox | **FFmpeg + NVIDIA NVENC (`h264_nvenc` / `hevc_nvenc`) / Intel QSV / `libx264`** |
| Transitions & Motion | Metal Shaders | **26 native FFmpeg `xfade` zero-drift transitions + 15 camera motion presets + smooth `Zoom Move` keyframes** |
| Voice, SFX & Mixing | CoreAudio / AVAudioEngine | **Offline Windows 11 TTS + OpenAI-compatible TTS + 20 pure-Rust CC0 DSP SFX + `sidechaincompress` auto-ducking** |
| Subtitles & Fonts | CoreText | **Dedicated `CC` subtitle track + `.srt` import + `libass` burn-in + 8 SIL OFL commercial-free fonts & 13 system fonts** |
| AI Agent Control | Local HTTP MCP | **Built-in Axum MCP (`http://127.0.0.1:47920/mcp`, 44 tools + Stdio bridge + Live Multi-Agent Swarm Cursors)** |

---

## 2. Obsidian Darkroom UI & Live Multi-Agent Cursors

Even though CutRoom can be driven end-to-end by AI agents via MCP, humans still need a sharp, distraction-free workspace for review, trimming, color grading, and **watching AI collaborators work in real time**. Version `v0.5.0` pairs our **Obsidian Darkroom UI** with **Live Multi-Agent Swarm Cursors** (see [`docs/FRONTEND_UI.md`](docs/FRONTEND_UI.md)):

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
| [`scripts/mcp-bridge.mjs`](scripts/mcp-bridge.mjs) | **MCP Stdio-to-HTTP bridge**: connects stdio-only MCP clients (Claude Desktop, Codex CLI, etc.) to CutRoom's local HTTP MCP server (`127.0.0.1:47920/mcp`) | `node .\scripts\mcp-bridge.mjs` |
| [`scripts/verify_e2e.ps1`](scripts/verify_e2e.ps1) | **End-to-end verification suite**: launches `cutroom.exe` and tests all 42 MCP tools, two-clip real `xfade` transition, camera motion, rounded PiP, CC0 SFX, offline TTS, ASS subtitles, BGM ducking, and 1080p NVENC/x264 export | `powershell -ExecutionPolicy Bypass -File .\scripts\verify_e2e.ps1` |
| [`Launch-CutRoom.bat`](Launch-CutRoom.bat) | **Windows quick launcher**: double-click to start the compiled `cutroom.exe` | Double-click |

---

## 4. Feature Highlights

- **26 Real FFmpeg `xfade` Transitions**: Dissolve, Fade, Dip to Black, Flash White, Fade Grays, 4-way Wipes & Diagonal, 4-way Slides & Smooth Slides, Circle Open/Close, Radial, Horizontal/Vertical Open, Zoom In, Pixelize, Motion Blur (`hblur`), Horizontal Squeeze, and Blinds Slice (`hlslice`) — rendered with **0.000s timeline drift** via tail-extension & `tpad`.
- **15 Camera Motion Presets + Focus `Zoom Move` + PiP Masks**: Ken Burns In/Out, Dramatic Push, 4-way Cinema Pans, Handheld Vlog, Gentle Float, Dutch Tilt, Punch Zoom In, Whip Zoom Out, Shake Impact, Heartbeat, and Vignette Pulse — plus click-to-pick focus zoom keyframes and Rounded/Circle PiP overlays.
- **20 Royalty-Free Studio SFX (CC0 / MIT)**: Synthesized on demand in pure Rust DSP at 48 kHz stereo WAV (zero binary bloat, zero copyright risk) — whooshes, risers, booms, reverse cymbals, pops, mouse clicks, mechanical typing, camera shutter, glitch zap, bells, chimes, sparkles, countdown ticks, vinyl scratch, and applause — with 1-click audition and smart track placement.
- **21 Open-Source & System Fonts**: 8 SIL OFL 1.1 fonts + 13 curated system fonts with live `@font-face` preview, `drawtext` title rendering, and `libass` subtitle burn-in. Drop any `.ttf`/`.otf` into `%LOCALAPPDATA%\CutRoom\fonts` and click refresh.
- **Built-in Voiceover, Subtitles, Silence Cutter & Auto-Ducking**: Offline Windows 11 TTS + OpenAI-compatible TTS endpoint support (CosyVoice, Kokoro, FishSpeech, OpenAI), `.srt` import, animated ASS subtitles, 1-click silence detection/removal, and broadcast `sidechaincompress` BGM auto-ducking.
- **44 Built-in AI Agent MCP Tools + Multi-Cursor Swarm Presence**: Let Claude Code, Antigravity, Cursor, Codex, or parallel multi-agent swarms inspect frames, cut clips, apply motions/transitions, drop SFX, generate voiceovers, style fonts/captions, animate synchronized multi-agent cursors (`agent_cursor`), and trigger NVENC export — with full `Ctrl+Z` undo safety.

---

## 5. How to Use

### Option 1: Download the Portable Release (Recommended)

1. **Download**: Open [**GitHub Releases**](https://github.com/lftonight/CutRoom/releases) and download `CutRoom-v0.5.0-windows-x64.zip` (or standalone `cutroom.exe`) and unzip anywhere.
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
| `Space` | Play / Pause |
| `S` | Split clip at playhead (linked video + audio) |
| `Delete` / `Shift + Delete` | Delete / Ripple delete (close gap) |
| `Ctrl + Z` / `Ctrl + Y` | Undo / Redo (includes all AI MCP edits) |
| `I` / `O` / `M` | Mark In / Mark Out / Add Marker |
| `Ctrl + Scroll` | Zoom timeline |

> See [`USAGE.md`](USAGE.md) for detailed desktop workflows and [`docs/FRONTEND_UI.md`](docs/FRONTEND_UI.md) for the UI architecture.

---

### Option 2: Connect AI Agents via MCP (44 Tools + Multi-Cursor Swarm)

Whenever CutRoom is running, it serves MCP locally at `http://127.0.0.1:47920/mcp` (loopback-only). Click **`✦ Magic MCP`** in the top-right bar to copy the config or watch live AI edit logs.

- **Streamable HTTP (Claude Code, Antigravity, Cursor, etc.)**:
  ```json
  {
    "mcpServers": {
      "cutroom": {
        "url": "http://127.0.0.1:47920/mcp"
      }
    }
  }
  ```
- **Stdio Bridge (Claude Desktop, Codex CLI, etc.)**:
  ```json
  {
    "mcpServers": {
      "cutroom": {
        "command": "node",
        "args": ["<PATH_TO_CUTROOM>\\scripts\\mcp-bridge.mjs"]
      }
    }
  }
  ```
- **Direct HTTP JSON-RPC (No MCP client required)**: Full 42-tool reference plus copy-paste PowerShell & Python helpers are in **[`docs/AGENT_GUIDE.md`](docs/AGENT_GUIDE.md)**.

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
