# CutRoom AI Agent 自动化调用手册

[English](AGENT_GUIDE.md) | **简体中文**

> 本指南面向所有支持终端或 MCP 协议的 AI Agent（Claude Code / Antigravity / Cursor / Codex / WorkBuddy 等），帮助你零人工干预操控本地轻量开源视频编辑器 **CutRoom**，完成从素材导入、看帧理解、粗剪、运镜转场、音效配音、字幕字体到 NVENC 硬件导出的全流程。

---

## 1. 本地服务入口速查

| 端点 / 文件 | 地址 / 路径 | 说明 |
|---|---|---|
| 健康检查 | `GET http://127.0.0.1:47920/health` | 检测软件是否已运行、NVENC 状态与资产数 |
| MCP HTTP 端点 | `POST http://127.0.0.1:47920/mcp` | JSON-RPC 2.0 Streamable HTTP（仅限本机 Loopback） |
| MCP Stdio 桥接 | `node <CutRoom目录>/scripts/mcp-bridge.mjs` | 供仅支持 stdio 的 MCP 客户端接入 |
| 音效实时流 | `GET http://127.0.0.1:47920/sfx/{sfx_id}` | 按需合成/返回 48 kHz 立体声 WAV |
| 字体文件流 | `GET http://127.0.0.1:47920/font/{font_id}` | 返回对应 `.ttf`/`.otf`/`.ttc` 字体字节 |
| 自定义开源字体目录 | `%LOCALAPPDATA%\CutRoom\fonts` | 放入 `.ttf`/`.otf` 后调用 `list_fonts` 即生效 |

---

## 2. 第一步：检测并启动 CutRoom

调用工具前，先检测 `:47920/health`；若未在线则拉起 `cutroom.exe`（若已运行直接复用，不要重复启动）：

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

## 3. 两种调用方式

### 方式 A：标准 MCP 客户端配置

- **Streamable HTTP**：
  ```json
  {
    "mcpServers": {
      "cutroom": { "url": "http://127.0.0.1:47920/mcp" }
    }
  }
  ```
- **Stdio 桥接**：
  ```json
  {
    "mcpServers": {
      "cutroom": {
        "command": "node",
        "args": ["<CutRoom目录>\\scripts\\mcp-bridge.mjs"]
      }
    }
  }
  ```

### 方式 B：直接通过 HTTP JSON-RPC 2.0 调用（无需 MCP 客户端）

#### PowerShell（⚠️ 务必转成 UTF-8 字节数组，防止中文乱码）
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

<a id="auto-reframe"></a>

## 4. 从横版工程生成竖版副本

在同一会话调用 `scene_inspect`，把返回的 `projectId` 和 `projectRev` 分别填入下例。用 `tools/list` 核对当前运行版本支持的工具。

```json
{"name":"auto_reframe","arguments":{"project_id":"PROJECT_ID","expected_rev":7,"request_id":"plan-001","shape":"3:4","width":1080,"dry_run":true}}
```

- `shape` 可选 `3:4` 或 `9:16`，`width` 支持 720、1080（默认）、1440、2160。预检返回 `shots` 和 `plan`，其中 `analysisFallback` 为真表示素材抽帧分析失败，改用全图。预检时可传入动效片段的 `preview_clip_id` 和从零开始的 `preview_frame` 获取单帧预览。
- 确认方案后，换一个唯一的 `request_id` 并设置 `dry_run` 为 `false`。完成后用 `save_project` 保存到新路径。遇到 `REV_CONFLICT` 时重新读取工程并预检。
- 运行中可并发调用 `cancel_reframe` 并传入本次的 `request_id`。若已生成副本，可立即调用 `history`，参数为 `{"action":"undo"}`。用 [test-reframe.py](../scripts/test-reframe.py) 可在本机合成横片并验证两种比例。

### 时间单位与会话

> 时间线位置以秒计，动效场景使用从零开始的帧号，音乐拍点使用 48 kHz 采样位置。多 Agent 并发隔离只需将请求发到 `POST /mcp?session=<id>`（或传 `X-CutRoom-Session` 请求头 / `_session` 参数），系统会自动创建独立隔离工作区并显示在顶部多标签栏与并发监控墙中。

### ⓪ 多开并发会话管理（3 个）
- `create_session(session_id?, name?, agent_name?, color?, activate?)` — 创建独立并发工作区并返回专属 `mcp_endpoint`
- `list_sessions()` — 查看全部并发会话、所属 Agent、片段数、状态与实时导出进度
- `close_session(session_id)` — 关闭指定会话并中止该会话内的导出（不影响其他会话）

### ① 工程、序列与媒体管理（11 个）
- `get_project()` — 获取工程配置、所有轨道/片段/字幕/标记/播放头
- `new_project(name?)` — 清空时间线并新建空白工程（可撤销）
- `save_project(path)` — 原子保存 `.cutroom` 工程文件
- `load_project(path)` — 加载 `.cutroom` 工程并返回缺失文件检查列表
- `set_sequence(width?, height?, fps?, name?)` — 设置分辨率（如 `1920x1080` / `1080x1920` / `3840x2160`）与帧率
- `list_media()` — 列出素材库资产
- `import_media(paths: string[])` — 导入本地视频/音频/图片
- `remove_media(asset_id)` — 从素材库移除资产并同步清理时间线引用片段
- `look_at_media(asset_id, frames?)` — 返回时间戳网格缩略图（Base64 JPEG）
- `get_frame(time?)` — 抽取时间线指定时间点预览帧（Base64 JPEG）
- `note_media(asset_id, notes)` — 为素材写入场景备注

### ② 时间线剪辑与控制（11 个）
- `add_clip(asset_id, start?, track?, source_start?, duration?)` — 铺轨（带音轨的视频自动联动到 `A1`）
- `move_clip(clip_id, start, track?)` — 移动片段（含联动音画）
- `trim_clip(clip_id, start?, end?)` — 裁剪片段头尾
- `split_clip(clip_id, at)` — 在指定时间点分割（音画联动）
- `delete_clips(clip_ids: string[], ripple?)` — 删除片段（`ripple: true` 波纹补齐）
- `remove_range(start, end, tracks?)` — 跨轨波纹删段（适合去口播静音）
- `set_speed(clip_id, speed)` — 变速 `0.1 ~ 16.0` 并自动推移后续片段
- `add_track(kind: "video"|"audio")` — 新增轨道
- `set_marker(time, label, color?)` — 添加时间标记
- `playback(action: "play"|"pause"|"seek", time?)` — 控制播放头
- `history(action: "undo"|"redo")` — 撤销 / 重做

### ③ 缩放、平滑聚焦、画中画遮罩与调色（6 个）
- `set_transform(clip_id, scale?, x?, y?, rotation?, reset?)` — 静态构图/画中画（`x, y` 相对中心 `-1..1`）
- `add_zoom(clip_id, start, duration, scale, focus_x?, focus_y?, ease?)` — 平滑推拉放大关键帧（`start` 相对片段起点，`focus_x/y` 为 `0..1` 绝对比例）
- `clear_zooms(clip_id, zoom_id?)` — 清除放大关键帧
- `set_mask(clip_id, enabled?, shape?: "rect"|"rounded"|"circle", corner_radius?, border_width?, border_color?, shadow?)` — 画中画遮罩
- `list_looks()` — 列出 6 套内置 Look（`Cinematic` / `Warm Film` / `Cool Teal` / `Noir` / `Vivid` / `Soft Matte`）
- `set_grade(clip_ids: string[], look?, look_intensity?, exposure?, contrast?, saturation?, temperature?, tint?, enabled?)` — 调色

### ④ 15 款运镜 & 26 款真 `xfade` 转场（4 个）
- `list_motions()` / `set_motion(clip_id, preset, intensity?, speed?)`
  - 可用 ID：`kenBurnsIn`, `kenBurnsOut`, `dramaticPush`, `panLeft`, `panRight`, `panUp`, `panDown`, `handheld`, `float`, `dutchTilt`, `punchZoomIn`, `whipZoomOut`, `shakeImpact`, `heartbeat`, `vigPulse`（或 `"none"`）
- `list_transitions()` / `set_transition(clip_id, kind, duration?)`
  - 可用 ID：`dissolve`, `fade`, `dipToBlack`, `fadeWhite`, `fadeGrays`, `wipe`, `wipeRight`, `wipeUp`, `wipeDown`, `diagTl`, `slideLeft`, `slideRight`, `slideUp`, `slideDown`, `smoothLeft`, `smoothRight`, `circleOpen`, `circleClose`, `radial`, `horzOpen`, `vertOpen`, `zoomIn`, `pixelize`, `hBlur`, `squeezeH`, `hlSlice`（或 `"none"`）

### ⑤ 离线配音、20 款 CC0 音效与混音（7 个）
- `list_voices()` — 列出 Windows 11 本地离线音色
- `generate_voiceover(text, voice?, rate?, start?, track?, add_caption?, api_endpoint?, api_key?, api_model?)` — 生成配音并铺轨（可选同步写字幕，兼容外部 OpenAI TTS）
- `list_sfx()` / `add_sfx(sfx_id, start?, track?, gain_db?)` — 合成并铺入 20 款 CC0 无版权音效：
  - `whoosh_fast`, `whoosh_soft`, `whoosh_deep`, `swoosh_zoom`, `riser_cinematic`, `boom_impact`, `reverse_cymbal`, `pop_bubble`, `pop_soft`, `click_mouse`, `keyboard_type`, `camera_shutter`, `glitch_zap`, `ding_bell`, `chime_success`, `sparkle_magic`, `error_buzz`, `tick_countdown`, `vinyl_scratch`, `applause_warm`
- `set_audio(clip_id, gain_db?, fade_in?, fade_out?)` — 音量与淡入淡出
- `set_track_ducking(track, duck_under, duck_db?)` — 侧链压限自动闪避（例：`track="A2", duck_under="A1", duck_db=-14`）
- `detect_silences(clip_id?, asset_id?, noise_db?, min_duration?)` — 检测静音停顿

### ⑥ 标题、字幕与 21 款字体（6 个）
- `list_fonts()` — 列出所有已安装开源商用与系统字体
- `add_title(text, start?, duration?, track?)` — 添加动效标题（自动选上方空闲视频轨，避免覆盖 `V2` 画中画）
- `set_title_style(clip_id, text?, font_id?, font_size?, color?, x?, y?, animation?, bg_box?, bg_color?)` — 标题样式与字体
- `set_captions(items?, append?, hidden?, font_id?, font_size?, color?, bg_color?, bg_opacity?, y?, animation?)` — `CC` 字幕与全局烧录样式
- `import_srt(path, append?)` — 导入 `.srt` 字幕
- `export_srt(output_path)` — 导出 `CC` 字幕轨为 UTF-8 `.srt` 字幕文件

### ⑦ 多格式硬件导出（3 个）
- `export(output_path, shape?, width?, height?, fps?, format?, codec?, quality?, loudness_lufs?, range_only?, burn_captions?)` — 支持全比例（`16:9`/`9:16`/`3:4`/`4:3`/`4:5`/`1:1`/`21:9`/自定义）、`720p/1080p/2K/4K`、全格式（`mp4`/`mov`/`mkv`/`webm`/`gif`）、`draft` 极速粗剪与 NVENC 并发限流保护
- `export_status(job_id?)` — 轮询状态（`queued`/`running`/`done`/`cancelled`/`failed`）与进度
- `cancel_export(job_id)` — 实时中止运行中或排队中的导出任务并清理半成品文件

### ⑧ 多智能体多鼠标协同可视化（2 个）
- `agent_cursor(agent_id?, agent_name?, color?, action?, target_kind?, target_id?, time_sec?, norm_x?, norm_y?, click?, dragging?, select_clip_id?, inspector_tab?, ttl_ms?, cursors?)` — 实时显示或批量编排多个 AI 光标在素材库、时间轴精确时间戳、预览画布与三色轮上的同步操作
- `clear_agent_cursors(agent_id?)` — 清除单个或全部虚拟 AI 光标
- **全工具自动联动**：任意 MCP 调用均会自动触发对应专职光标；并发多智能体时可在 `arguments` 中附带 `_agent: { id, name, color }` 或 HTTP 请求头 `X-CutRoom-Agent-Id/Name/Color` 区分不同智能体。

---

## 5. 关键避坑清单
1. **坐标系区分**：`set_transform(x, y)` 相对画面中心（`-1.0 ~ 1.0`，`0,0` 为居中）；`add_zoom(focus_x, focus_y)` 与 `set_title_style(x, y)` 为画面绝对比例（`0.0 ~ 1.0`，`0,0` 为左上角）。
2. **真 `xfade` 触发条件**：相邻两个全屏片段位于同一视频轨且接缝误差 `≤ 0.08s`，给后段设置 `set_transition` 即可触发零漂移原生 `xfade` 渲染。
3. **去静音顺序**：用 `detect_silences` 获取区间后，请**从后往前**调用 `remove_range` 以避免时间戳位移。
4. **PowerShell 5.1 编码**：发 HTTP JSON 时务必用 `[System.Text.Encoding]::UTF8.GetBytes(...)` 发送字节体。
