# CutRoom AI Agent Automation Guide (44 MCP Tools + Multi-Cursor Swarm)

**English** | [简体中文](AGENT_GUIDE.zh-CN.md)

> This playbook is written for AI Agents (Claude Code, Antigravity, Cursor, Codex, WorkBuddy, or custom scripts) to launch and programmatically control **CutRoom** — handling media import, visual frame inspection, rough cuts, silence removal, smooth focus zooms, PiP masks, 15 camera motions, 26 real `xfade` transitions, 20 CC0 SFX, offline TTS voiceovers, 21 fonts, ASS captions, BGM auto-ducking, and NVENC hardware export.

---

## 1. Local Service Endpoints

| Endpoint / Path | URL / Location | Description |
|---|---|---|
| Health Check | `GET http://127.0.0.1:47920/health` | Checks if CutRoom is online, NVENC status, and catalog counts |
| MCP HTTP Endpoint | `POST http://127.0.0.1:47920/mcp` | JSON-RPC 2.0 Streamable HTTP (loopback-only) |
| MCP Stdio Bridge | `node <CUTROOM_DIR>/scripts/mcp-bridge.mjs` | Bridges stdio-only MCP clients to `:47920/mcp` |
| SFX Stream | `GET http://127.0.0.1:47920/sfx/{sfx_id}` | Synthesizes/returns cached 48 kHz stereo WAV |
| Font Stream | `GET http://127.0.0.1:47920/font/{font_id}` | Streams `.ttf` / `.otf` / `.ttc` bytes |
| Custom Fonts Folder | `%LOCALAPPDATA%\CutRoom\fonts` | Drop `.ttf`/`.otf` files here and call `list_fonts` |

---

## 2. Step 1: Ensure CutRoom Is Running

Always check `/health` first. Launch `cutroom.exe` only if it is not already running:

```powershell
function Ensure-CutRoomReady([string]$ExePath = ".\src-tauri\target\release\cutroom.exe") {
  try {
    $h = Invoke-RestMethod -Uri "http://127.0.0.1:47920/health" -TimeoutSec 2
    if ($h.ok) { return $h }
  } catch {}

  Start-Process -FilePath $ExePath
  for ($i = 0; $i -lt 30; $i++) {
    Start-Sleep -Milliseconds 400
    try {
      $h = Invoke-RestMethod -Uri "http://127.0.0.1:47920/health" -TimeoutSec 2
      if ($h.ok) { return $h }
    } catch {}
  }
  throw "CutRoom did not come online on 127.0.0.1:47920"
}
```

---

## 3. Two Ways to Call Tools

### Option A: Native MCP Client Config

- **Streamable HTTP**:
  ```json
  {
    "mcpServers": {
      "cutroom": { "url": "http://127.0.0.1:47920/mcp" }
    }
  }
  ```
- **Stdio Bridge**:
  ```json
  {
    "mcpServers": {
      "cutroom": {
        "command": "node",
        "args": ["<CUTROOM_DIR>\\scripts\\mcp-bridge.mjs"]
      }
    }
  }
  ```

### Option B: Direct HTTP JSON-RPC 2.0 (No MCP Plugin Needed)

#### PowerShell (Always send UTF-8 byte array to preserve Unicode/CJK text!)
```powershell
function Invoke-CutRoomTool {
  param(
    [Parameter(Mandatory)][string]$Name,
    [hashtable]$Arguments = @{}
  )
  $payload = @{
    jsonrpc = "2.0"
    id      = 1
    method  = "tools/call"
    params  = @{ name = $Name; arguments = $Arguments }
  } | ConvertTo-Json -Depth 12 -Compress
  $bytes = [System.Text.Encoding]::UTF8.GetBytes($payload)
  $resp = Invoke-RestMethod -Uri "http://127.0.0.1:47920/mcp" `
    -Method Post -ContentType "application/json; charset=utf-8" -Body $bytes -TimeoutSec 60
  if ($resp.error) { throw "RPC Error: $($resp.error.message)" }
  if ($resp.result.isError) { throw "Tool Error ($Name): $($resp.result.content[0].text)" }
  $txt = ($resp.result.content | Where-Object { $_.type -eq "text" } | Select-Object -First 1).text
  try { return ($txt | ConvertFrom-Json) } catch { return $txt }
}
```

#### Python
```python
import json, urllib.request

def cutroom(tool_name: str, args: dict | None = None):
    body = json.dumps({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": tool_name, "arguments": args or {}}
    }).encode("utf-8")
    req = urllib.request.Request(
        "http://127.0.0.1:47920/mcp", data=body,
        headers={"Content-Type": "application/json; charset=utf-8"}
    )
    with urllib.request.urlopen(req, timeout=60) as r:
        res = json.loads(r.read().decode("utf-8"))
    if res.get("error"):
        raise RuntimeError(res["error"]["message"])
    result = res["result"]
    if result.get("isError"):
        raise RuntimeError(result["content"][0]["text"])
    text = next((c["text"] for c in result["content"] if c["type"] == "text"), "{}")
    try:
        return json.loads(text)
    except Exception:
        return text
```

---

## 4. Complete 44-Tool Reference

> All timestamps are in **seconds**. Video tracks are `V1, V2, V3...` (higher overlays lower); audio tracks are `A1, A2, A3...`; subtitles live on the `CC` track. Every mutation pushes an undo step (`history(action="undo")`).

### Project & Media Inspection (7)
- `get_project()` — Full sequence state, tracks, clips, captions, markers, playhead
- `set_sequence(width?, height?, fps?, name?)` — Update resolution/FPS/project name
- `list_media()` — List all imported assets and their IDs
- `import_media(paths: string[])` — Probe and index local video/audio/image files
- `look_at_media(asset_id, frames?)` — Return timestamped JPEG contact sheet (base64)
- `get_frame(time?)` — Extract 640px JPEG preview frame at timeline timestamp
- `note_media(asset_id, notes)` — Attach notes to a library asset

### Timeline Editing & Transport (11)
- `add_clip(asset_id, start?, track?, source_start?, duration?)` — Place clip on timeline (auto-links video audio to `A1`)
- `move_clip(clip_id, start, track?)` — Move clip (and linked pair)
- `trim_clip(clip_id, start?, end?)` — Trim clip start/end edges
- `split_clip(clip_id, at)` — Split clip (and linked pair) at timestamp
- `delete_clips(clip_ids: string[], ripple?)` — Delete clips (`ripple: true` closes gaps)
- `remove_range(start, end, tracks?)` — Ripple-remove `[start, end]` across unlocked tracks
- `set_speed(clip_id, speed)` — Speed `0.1..16.0` with ripple shift
- `add_track(kind: "video"|"audio")` — Append new video or audio track
- `set_marker(time, label, color?)` — Add timeline marker
- `playback(action: "play"|"pause"|"seek", time?)` — Control playhead
- `history(action: "undo"|"redo")` — Undo or redo last edit

### Framing, Zoom Move, PiP Masks & Color Grading (6)
- `set_transform(clip_id, scale?, x?, y?, rotation?, reset?)` — Static transform (`x, y` offset from center in `-1.0..1.0`)
- `add_zoom(clip_id, start, duration, scale, focus_x?, focus_y?, ease?)` — Smooth ease-in/hold/ease-out zoom (`start` relative to clip start; `focus_x, focus_y` in `0.0..1.0`)
- `clear_zooms(clip_id, zoom_id?)` — Remove one or all zoom moves
- `set_mask(clip_id, enabled?, shape?: "rect"|"rounded"|"circle", corner_radius?, border_width?, border_color?, shadow?)` — Rounded/Circle PiP mask
- `list_looks()` — List 6 built-in looks (`Cinematic`, `Warm Film`, `Cool Teal`, `Noir`, `Vivid`, `Soft Matte`)
- `set_grade(clip_ids: string[], look?, look_intensity?, exposure?, contrast?, saturation?, temperature?, tint?, enabled?)` — Color grading

### 15 Camera Motions & 26 Native `xfade` Transitions (4)
- `list_motions()` / `set_motion(clip_id, preset, intensity?, speed?)`
  - Presets: `kenBurnsIn`, `kenBurnsOut`, `dramaticPush`, `panLeft`, `panRight`, `panUp`, `panDown`, `handheld`, `float`, `dutchTilt`, `punchZoomIn`, `whipZoomOut`, `shakeImpact`, `heartbeat`, `vigPulse` (or `"none"`)
- `list_transitions()` / `set_transition(clip_id, kind, duration?)`
  - Kinds: `dissolve`, `fade`, `dipToBlack`, `fadeWhite`, `fadeGrays`, `wipe`, `wipeRight`, `wipeUp`, `wipeDown`, `diagTl`, `slideLeft`, `slideRight`, `slideUp`, `slideDown`, `smoothLeft`, `smoothRight`, `circleOpen`, `circleClose`, `radial`, `horzOpen`, `vertOpen`, `zoomIn`, `pixelize`, `hBlur`, `squeezeH`, `hlSlice` (or `"none"`)

### Voiceover, 20 CC0 SFX & Mixing (7)
- `list_voices()` — List installed Windows 11 offline voices
- `generate_voiceover(text, voice?, rate?, start?, track?, add_caption?, api_endpoint?, api_key?, api_model?)` — Synthesize speech, place on audio track, optionally add synchronized `CC` caption
- `list_sfx()` / `add_sfx(sfx_id, start?, track?, gain_db?)` — Synthesize/reuse cached 48 kHz WAV SFX and place on a free audio track:
  - IDs: `whoosh_fast`, `whoosh_soft`, `whoosh_deep`, `swoosh_zoom`, `riser_cinematic`, `boom_impact`, `reverse_cymbal`, `pop_bubble`, `pop_soft`, `click_mouse`, `keyboard_type`, `camera_shutter`, `glitch_zap`, `ding_bell`, `chime_success`, `sparkle_magic`, `error_buzz`, `tick_countdown`, `vinyl_scratch`, `applause_warm`
- `set_audio(clip_id, gain_db?, fade_in?, fade_out?)` — Clip gain & fades
- `set_track_ducking(track, duck_under, duck_db?)` — Broadcast sidechain compression (e.g., `track="A2", duck_under="A1", duck_db=-14`)
- `detect_silences(clip_id?, asset_id?, noise_db?, min_duration?)` — Detect silent pauses for dead-air removal

### Titles, Subtitles & Fonts (5)
- `list_fonts()` — Discover custom SIL OFL fonts + curated system fonts
- `add_title(text, start?, duration?, track?)` — Place animated title on a free upper video track
- `set_title_style(clip_id, text?, font_id?, font_size?, color?, x?, y?, animation?, bg_box?, bg_color?)` — Style title content, font, position (`0..1`), animation, and background pill
- `set_captions(items?, append?, hidden?, font_id?, font_size?, color?, bg_color?, bg_opacity?, y?, animation?)` — Manage `CC` subtitles & global ASS burn-in styling
- `import_srt(path, append?)` — Import `.srt` file onto `CC` track

### Hardware Export (2)
- `export(output_path, shape?, height?, codec?, quality?, loudness_lufs?, range_only?, burn_captions?)` — Start background NVENC/QSV/x264 export
- `export_status(job_id?)` — Poll progress (`0.0..1.0`) until `state == "done"`

### Live Multi-Agent Swarm Cursors (2)
- `agent_cursor(agent_id?, agent_name?, color?, action?, target_kind?, target_id?, time_sec?, norm_x?, norm_y?, click?, dragging?, select_clip_id?, inspector_tab?, ttl_ms?, cursors?)` — Animate one or a batch of live virtual AI cursors across CutRoom panels & exact timeline timestamps
- `clear_agent_cursors(agent_id?)` — Dismiss one or all active AI cursors
- **Auto-presence on every tool**: Every MCP call automatically shows a specialist cursor; pass `_agent: { id, name, color }` in `arguments` or `X-CutRoom-Agent-Id` / `X-CutRoom-Agent-Name` / `X-CutRoom-Agent-Color` HTTP headers to distinguish parallel swarm workers.

---

## 5. Key Tips & Pitfalls
1. **Coordinate Conventions**: `set_transform(x, y)` is centered (`-1.0..1.0`, `0,0` = center), while `add_zoom(focus_x, focus_y)` and `set_title_style(x, y)` are normalized top-left (`0.0..1.0`, `0.5,0.5` = center).
2. **Real `xfade` Transitions**: Place two full-frame clips back-to-back on the same video track (`gap <= 0.08s`) and call `set_transition` on the second clip for zero-drift native FFmpeg `xfade`.
3. **Silence Cutting Order**: After `detect_silences`, always call `remove_range` **from latest to earliest** so earlier timestamps stay valid.
4. **PowerShell 5.1 Encoding**: Always UTF-8 encode request JSON bytes before `Invoke-RestMethod`.
