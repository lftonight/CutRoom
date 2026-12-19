# CutRoom Quick Usage Guide

**English** | [简体中文](USAGE.zh-CN.md)

## 1. Launch & Keyboard Shortcuts

- Run `cutroom.exe` (only ~4.5 MB, portable) or double-click `Launch-CutRoom.bat`.
- Core shortcuts:
  - `Space`: Play / Pause
  - `S`: Split clip at playhead (video + linked audio stay in sync)
  - `Delete` / `Shift + Delete`: Delete / Ripple delete (automatically closes gaps)
  - `Ctrl + Z` / `Ctrl + Y`: Undo / Redo (covers both human edits and AI MCP actions)
  - `I` / `O`: Mark export In / Out range
  - `M`: Add timeline marker at playhead
  - `Ctrl + Mouse Wheel`: Zoom timeline in/out

## 2. Importing & Timeline Editing

- **Import Media**: Click the upload icon in the `MEDIA` bin, or simply **drag video/audio/image/`.srt` files directly from Windows File Explorer** into the CutRoom window.
- **Place on Timeline**:
  - **Drag** any card from the left `MEDIA` bin onto `V1`, `V2`, `A1`, or `A2` (a floating preview card and magnetic ghost block show the exact landing time);
  - Or **double-click** a card / click the hover **`+`** button to append to the timeline.
- **Trim & Move**: Drag clips horizontally/vertically across tracks, or drag the left/right edges to trim.

## 3. Color Grading, Motions, Transitions, SFX & Fonts

- **3-Wheel Color Grading**: Select any video/image clip → use the **Shadows / Midtones / Highlights** wheels or Exposure/Contrast/Saturate/Temp/Tint sliders in the right Inspector (double-click any wheel to reset), or apply one of 6 built-in Look presets.
- **Camera Motions (15) & Transitions (26)**: Switch to the **FX & SFX** tab → apply motions (Ken Burns, Cinema Pans, Handheld, Shake Impact, Punch Zoom, Dutch Tilt, Vignette Pulse, etc.) with custom intensity/speed, or pick from 26 real FFmpeg `xfade` transitions. Adjacent full-frame clips on the same video track render with zero timeline drift.
- **Royalty-Free Studio SFX (20 CC0 WAVs)**: In **FX & SFX → SFX**, click **▶** to audition live and **+ Place** to drop at the playhead onto a free secondary audio track (without overwriting `A1` narration).
- **21 Open-Source & System Fonts**: Run `scripts/download-ofl-fonts.ps1` to install 8 SIL OFL 1.1 commercial-free fonts into `%LOCALAPPDATA%\CutRoom\fonts`, or drop any custom `.ttf`/`.otf` into that folder via the folder icon in the Font Picker.

## 4. Zoom Move, PiP, Voiceover, Captions & Auto-Ducking

- **Focus Zoom Move**: Select a clip → Inspector → click **Pick Focus** → click anywhere on the preview stage → click **+ Add Smooth Zoom**.
- **Picture-in-Picture (PiP)**: Place an overlay clip on `V2` → click **Bottom-Right PiP** or **Circle Avatar** preset.
- **Offline Voiceover + Subtitles + BGM Ducking**: Open the **Voice & Captions** tab → enter narration text → pick an offline Windows 11 voice (or configure an OpenAI-compatible TTS endpoint) → generate narration + synchronized `CC` subtitle in one click. Select your `A2` BGM clip and enable **Auto-Duck under A1** (`-14 dB`), or click **Detect & Cut Silences** on any voice track.

## 5. Exporting with NVENC

Click the white **Export** pill in the top-right corner to choose aspect ratio (`Original`, `9:16 Vertical`, `1:1 Square`, `4:5 Portrait`), resolution (`720p`–`4K`), hardware encoder (`h264_nvenc` / `hevc_nvenc` / `libx264`), loudness target (`-14 / -16 / -23 LUFS`), and burned-in ASS captions.

## 6. AI Agent Automation (42 MCP Tools)

While CutRoom is running, connect any MCP-compatible AI agent to `http://127.0.0.1:47920/mcp` (or use `scripts/mcp-bridge.mjs` for stdio clients). See [`docs/AGENT_GUIDE.md`](docs/AGENT_GUIDE.md) for the full 42-tool API reference and direct PowerShell/Python examples.
