# CutRoom Quick Usage Guide

**English** | [简体中文](USAGE.zh-CN.md)

## 1. Launch, Headless CLI & Keyboard Shortcuts

- **Desktop GUI**: Run `cutroom.exe` (~4.84 MB, portable) or double-click `Launch-CutRoom.bat`.
- **Headless / Background CLI (for AI Agents & batch scripts)**:
  - `cutroom.exe --headless --port 0 --port-file worker.json --max-nvenc 3` — pure-Rust zero-window MCP server (~12 MB RAM)
  - `cutroom.exe --background --port 47920` — starts minimized without stealing focus
- **Core shortcuts**:
  - `Space` / `J` `K` `L`: Play / Pause / Shuttle
  - `←` / `→` / `Home` / `End`: Step 1 frame (`Shift` = 1s) / Jump Start or End
  - `S`: Split clip at playhead (video + linked audio stay in sync)
  - `Ctrl + D`: Duplicate selected clip immediately after
  - `Delete` / `Shift + Delete`: Delete / Ripple delete (automatically closes gaps)
  - `Ctrl + Z` / `Ctrl + Y`: Undo / Redo (covers both human edits and AI MCP actions)
  - `I` / `O` / `M`: Mark export In / Out range / Add timeline marker
  - `Alt + L`: Instant toggle between **English** and **简体中文**
  - `Ctrl + Mouse Wheel`: Zoom timeline in/out (or click **Fit**)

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

## 5. Multi-Format & 4K Export with NVENC Concurrency Gating

Click the white **Export** pill in the top-right corner to choose:
- **Aspect Ratios**: `Original`, `16:9 Landscape`, `9:16 Vertical`, `3:4 Portrait`, `4:3 Classic`, `4:5 Portrait`, `1:1 Square`, `21:9 Cinema`, or custom `width×height`
- **Resolutions**: `720p`, `1080p`, `1440p (2K)`, `2160p (4K)`
- **Containers & Codecs**: `MP4` (`h264_nvenc` / `hevc_nvenc` / `libx264`), `MOV` (`ProRes 422 10-bit` / `HEVC` / `H.264`), `WebM` (`VP9 + Opus`), `MKV`, and `GIF`
- **Quality Tiers**: `High`, `Web`, and ultrafast `Draft` rough-cut mode, plus loudness targeting (`-14 / -16 / -23 LUFS`), real-time cancel, and burned-in ASS captions.

<a id="auto-reframe"></a>

## 6. Auto reframe by shot

Use a desktop build from the current source. Save your landscape project first. Include at least one video, image or title on the timeline.

1. Open **Export** and choose **3:4 Portrait** or **9:16 Vertical**. At a width of 1080 pixels, these give you 1080 × 1440 and 1080 × 1920 respectively.
2. Leave **Auto reframe by shot** on and click **Create portrait copy**. The copy opens as an unsaved project in the current workspace. Turn the option off for a standard export.
3. Play through the cuts. Select a video or image in the timeline and open **Inspector → Framing**. Use **Fill frame** to adjust focus or **Fit with blur** to keep both edges visible. Motion scenes retain editable text, images, paths and follow links.
4. Use **Ctrl + S** to save to a new file, then select **Export**. Immediately after creating the copy, **Ctrl + Z** restores the landscape edit. Start from that edit for the other aspect ratio.

### Framing example

When a shot of a presenter on the left cuts to a product on the right, CutRoom can detect the hard cut inside a single clip and frame each shot separately. Focus stays fixed within each shot. If the subject crosses the frame in a long take, split the clip and adjust each part. Check two-person shots, wide tables and small text in screen recordings. Across multiple cuts within a clip with continuous camera effects, fades or transitions, CutRoom keeps the full view to avoid restarting the effect.

### Source media

Text and images baked into an MP4 move with the footage. Open the layered CutRoom project to adjust these elements individually. Audio clips, caption timing and music beats retain their timeline positions.

CutRoom samples up to 480 frames and creates up to 64 shots per video clip. It may miss quick cuts in long clips. If sampling fails, CutRoom keeps the full view and reports the number of affected clips when the copy opens.

## 7. Multi-Session Concurrency & AI Agent Automation

- **Top Multi-Session Tab Bar & Studio Wall**: Click `+` in the top tab bar to open parallel isolated workspaces, or click **Studio Wall** to monitor all concurrent AI Agent jobs side-by-side.
- **Zero-Click Auto-Launch**: Connect any MCP-compatible AI agent to `http://127.0.0.1:47920/mcp?session=<id>` (or use `scripts/mcp-bridge.mjs --session <id> --headless` for stdio clients — it spawns `cutroom.exe` automatically). See [`docs/AGENT_GUIDE.md`](docs/AGENT_GUIDE.md) for the reframing API and PowerShell and Python examples.
