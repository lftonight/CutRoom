<p align="center">
  <img src="docs/brand/cutroom-logo.svg" alt="CutRoom 电影镜头 C 品牌商标" width="128" height="128" />
</p>

<h1 align="center">CutRoom</h1>

<p align="center">
  <a href="README.md">English</a> | <strong>简体中文</strong>
</p>

> **公开免费 · MIT 开源 · 仅 ~5 MB 的 Windows 原生多 Agent 并发视频剪辑工作室**
>
> **CutRoom 是一款专为多 AI Agent 并发批量剪辑与人机协同而生的纯本地 Windows 原生视频剪辑室（单文件仅 ~5 MB，纯无头 `--headless` 仅占 ~12 MB 内存）**，可直接前往本仓库 [Releases](../../releases) 免费下载绿色版（免安装、无需登录、无水印、纯本地离线）。内置 **可选本地 `whisper.cpp` 一键转字幕**、**类 Egolite 多窗口并行与人工接管/交还 Agent**、**电影级三色轮**、**4K 多格式 NVENC 硬件导出** 与 **本地 MCP 工具**。完整更新日志见 [`CHANGELOG.md`](CHANGELOG.md)。

### 从横版生成 3:4 或 9:16 竖版

打开横版工程，在 **导出** 中选择 **视频号 3:4** 或 **竖屏 9:16**，保持 **逐镜自动构图** 开启，点击 **生成竖版副本**。CutRoom 在本机分析各镜头的画面，为普通视频选择取景位置，并按竖版画布重新排列分层动效。你可以逐镜微调、另存工程，再导出成片。音乐和拍点保持原位。

此功能已整合到当前源码。使用 v0.9.0 发布包的用户需先[从源码编译](scripts/build.ps1)。参阅[操作步骤与取景示例](USAGE.zh-CN.md#auto-reframe)、[自动化接口](docs/AGENT_GUIDE.zh-CN.md#auto-reframe)、[动效设计](docs/motion/README.zh-CN.md)和[四秒样例](docs/motion/HANDOFF.zh-CN.md)。

![CutRoom v0.8.0 — 9 光标多智能体实时并发剪辑与全新电影镜头商标](docs/images/cutroom-v080-editor.png)

![CutRoom v0.8.0 — 类 Egolite 多窗口原生并发剪辑与人工接管 / 交还给 Agent](docs/images/cutroom-v080-multiwindow.png)

![CutRoom v0.8.0 Studio Wall — 多智能体并发监控墙与 3 路 NVENC 并行导出](docs/images/cutroom-v080-studio-wall.png)

---

## 1. 原作者与开源致谢（Original Author）

- **原作者**：**Robbie Tilton**（[`@robbietilton`](https://github.com/robbietilton)）
- **原开源项目**：[**robbietilton/Editroom**](https://github.com/robbietilton/Editroom)（MIT License，macOS 原生轻量视频编辑器）
- **复刻与独立重构说明**：原项目 Editroom 深度依赖 macOS 专属框架（Swift / AppKit / AVFoundation / Metal / CoreAudio），无法直接在 Windows 上编译运行。**CutRoom** 秉持原项目“极致轻量 + 暗房美学 + 本地剪辑 + AI MCP 协同”的核心理念，使用 **Tauri v2 + Rust + React/TypeScript + FFmpeg/NVENC + Axum MCP** 面向 Windows 10/11 平台进行了 100% 独立原生重写，并尊重原作者在 PR #34 中的商标命名建议，采用独立名称 **CutRoom** 遵循 [MIT License](LICENSE) 开源发布。

### macOS 原版 → Windows 复刻技术栈对照

| 模块 | 原版 Editroom (macOS) | 复刻版 CutRoom (Windows) |
|---|---|---|
| 桌面壳与体积 | Swift / AppKit (~7.5 MB) | **Tauri v2 + Rust + WebView2 (~4.84 MB 单文件 + 仅 ~12 MB 内存的 `--headless` 无头模式)** |
| 前端界面美学 | Darkroom Monochrome + 三色轮 + 胶片时间线 | **Obsidian Darkroom UI（多会话标签栏 + 并发监控墙 + 顶栏 `EN \| 中文` 瞬时切换 + 三色轮调色盘 + 胶片时间线）** |
| 实时预览解码 | AVFoundation / Metal | 本地 HTTP 206 Range 流 + 硬件解码 + 60fps 实时滤镜/运镜/转场叠层 |
| 渲染与导出 | VideoToolbox | **FFmpeg `-filter_complex_script` + NVENC / QSV / 自动软编降级 · MP4 / MOV (ProRes 422) / WebM (VP9) / MKV / GIF · 720p–4K & 8 种画幅 + NVENC 并发限流** |
| 转场与运镜 | Metal Shader | **26 款真 FFmpeg `xfade` 零漂移转场 + 15 款 RGBA Lanczos 丝滑运镜 + 平滑推拉放大 (`Zoom Move`)** |
| 配音、音效与混音 | CoreAudio / AVAudioEngine | **Windows 11 多语种离线 TTS (`zh-CN`/`en-US`/`ja-JP`) + OpenAI 兼容 TTS + 20 款 CC0 DSP 音效 + 自动闪避** |
| 字幕与字体 | CoreText | **专属 `CC` 字幕轨 + `.srt` 导入与导出 + `libass` 烧录 + 8 款 SIL OFL 商用开源字体 & 13 款系统字体** |
| AI Agent 协同 | 本地 HTTP MCP | **本地 Axum MCP (`http://127.0.0.1:47920/mcp`，内置工具 + 原生多开并发隔离 + 自动拉起 Stdio 桥接 + 多鼠标光标 + 分会话自动备份)** |

---

## 2. 为什么选择 CutRoom（`v0.9.0`）——专为多 Agent 并发打造的轻量原生工作室

市面上大多数开源 AI 剪辑软件要么打包了 250～720 MB+ 的 Electron 重客户端，要么是完全看不到时间线的纯命令行黑盒。**`CutRoom v0.9.0`** 用仅 **~5 MB** 的纯原生 Windows 单文件同时补齐了“多 Agent 并发批处理”与“随时可视化接管微调”的完整闭环（详见 [`docs/FRONTEND_UI.zh-CN.md`](docs/FRONTEND_UI.zh-CN.md)）：

- **可选本地 `whisper.cpp` 一键离线转字幕（`v0.9.0` · `transcribe_captions` / `whisper_status`）**：主程序体积不膨胀，按需运行 [`scripts/download-whisper.ps1`](scripts/download-whisper.ps1) 即可下载官方 MIT `whisper-cli.exe`（~8.7 MB）与 GGML 模型（`tiny`/`base`/`small`/`turbo`）；在右侧 `配音字幕` 面板点击 **「一键识别生成字幕」**，或让 AI Agent 直接调用 MCP `transcribe_captions`，即可纯离线将任意音视频片段自动转成精确对齐时间轴的简体中文/多语种 CC 字幕（零云端、零 API 费）。
- **全新「电影摄像机镜头 × C」高级感商标（`docs/brand/cutroom-logo.svg`）**：以哑光阳极氧化黑电影摄像机机身、右上角红点 REC 指示灯、多镀膜六叶光圈玻璃镜组，与大开口拉丝银白字母 **「C」** 镜筒融为一体，同步更新至应用顶栏、深色 Windows 11 原生标题栏、多分辨率 `icon.ico` 及 GitHub 品牌资产（内置一键生成脚本 [`scripts/build_brand_icons.mjs`](scripts/build_brand_icons.mjs)）。
- **类 Egolite 原生多窗口并发弹出（`独立多开 / Pop Out` · `POST /ui/open_window`）**：点击顶栏或 Studio Wall 任意卡片的 **「独立多开」**（或调用 HTTP 接口 `POST /ui/open_window`），即可将多个隔离会话弹出为**多个独立原生编辑窗口**（`?session=<id>`）并排平铺。每个窗口独立渲染各自的视频预览、时间线、导出进度与多鼠标光标群，内置深色 Windows 11 原生标题栏与 CSS 容器查询自适应画布（`100cqw`/`100cqh`），多窗平铺依然清晰不裁切。
- **底部悬浮「人工接管 / 交还给 Agent」控制条（`POST /sessions/{id}/control`）**：每个编辑工作区底部均内置极简磨砂玻璃悬浮控制胶囊与边缘光晕指示——Agent 自动剪辑时呈现**柔和冷蓝呼吸光边**并支持一键 **「人工接管」**；人工接管后切为**暖琥珀高亮光边**（显示 **「你正在控制」** + 白色 **「交还给 Agent」** 按钮），此时该会话的非只读 MCP 写入自动进入安全暂停锁（`pausedByHuman: true`），避免 Agent 覆盖人工微调，点击 **「交还给 Agent」** 即刻无缝恢复自动剪辑。
- **Agent 零人工主动拉起 & 纯无头模式（`--headless` / `--background` / `--port-file`）**：彻底告别手动双击与挂前台——Agent 可直接运行 `cutroom.exe --headless --port 0 --port-file worker.json` 启动纯 Rust 无窗口引擎（仅占 **~12 MB 内存**），或 `--background` 静默后台不抢焦点；新版 `scripts/mcp-bridge.mjs` 会在首次收到 MCP 请求时**自动拉起 `cutroom.exe`**。
- **原生多开并发隔离 + 类 Egolite 并发监控墙（Studio Wall）**：多个 Agent 通过 `POST /mcp?session=<id>`、`X-CutRoom-Session` 或 `create_session` 各自独占完全隔离的工程、素材库、时间线、撤销栈、独立自动备份与并行导出管线，互不干扰；内置 NVENC 并发限流器（`--max-nvenc`，默认 3 路并行，超出自动排队且随时可取消）。顶部标签栏支持 `+` 一键多开与切换，右上角一键切换 **「并发总览 / Studio Wall」** 全景监控所有并发 Agent 进度。
- **全格式与多画幅导出**：支持 `16:9 / 9:16 / 3:4 / 4:3 / 4:5 / 1:1 / 21:9` 及自定义分辨率、`720p / 1080p / 2K / 4K`，输出 **MP4 (H.264/HEVC NVENC & CPU)**、**MOV (ProRes 422 10-bit)**、**WebM (VP9 + Opus)**、**MKV** 与 **GIF**，提供 `high` / `web` / 极速粗剪 `draft` 三档。
- **顶栏一键中英双语切换（`EN | 中文` · 快捷键 `Alt+L`）**：首次启动自动匹配系统语言并记忆，点击瞬时切换整个工具栏、监控墙、属性面板、26 转场、15 运镜、20 音效、导出弹窗与多智能体实时光标标签。

- **多智能体多鼠标同步工作模式（`v0.5.0` Live Swarm Cursors）**：类 Figma 多人协作体验——每当 AI Agent 通过 MCP 并发或依次操作 CutRoom 时，多达 5 个不同配色的专职 AI 光标（`Scout · 素材库`、`Director · 剪辑`、`Color · 调色运镜`、`Audio · 配音音效`、`Caption · 字幕排版`、`Render · NVENC`）会**同步滑翔到对应的素材卡片、精确时间轴时间戳、预览画布焦点、三色轮调色盘与导出按钮**，并伴随点击涟漪、区域高光框、运动虚线轨迹与实时动作胶囊；全程 `pointer-events: none` 不抢占你的物理鼠标。点击顶栏 **`Multi-Cursor`** 或右侧 `MCP` 面板中的 **「多鼠标协同演示」** 即可零门槛一键体验 5 个 AI 光标同时协作。
- **纯黑暗房单色体系（Obsidian Monochrome）**：采用 `#050506` 影院画布与 `#101013` 哑光面板 + 超细发丝分割线，去除杂乱高饱和色块，仅在核心操作（白色圆形播放键、右上角白色 `Export` 胶囊、`✦ Magic MCP` 开关）上保留高对比视觉锚点，让目光 100% 聚焦画面本身。
- **右侧交互式三色轮调色盘（`Shadows` / `Midtones` / `Highlights`）**：在选中视频片段的 `属性` 面板顶部直接集成专业电影级三色轮与细轨白点滑块，拖拽即可实时微调曝光、对比度、饱和度、色温与色调（双击任意色轮一键复位）。
- **胶片缩略图时间线 + 专业包络可视化**：
  - 视频轨 (`V1` / `V2`) 片段平铺真实缩略图胶片条，叠加顶部暗角标题渐变；
  - 淡入/淡出在片段首尾实时绘制**白色对角斜线包络**；
  - 带转场的切点自动显示原版同款 **45° 斜纹转场标记区**；
  - 音频轨 (`A1` / `A2`) 渲染连续**银白面积波形**、分贝增益与自动闪避标记 (`↓A1`)；
  - 细白发丝播放头 + 顶部尖角游标，配大号等宽 **SMPTE 时间码 (`00:00:02:00`)**。
- **丝滑鼠标拖拽与系统拖放**：左侧 `MEDIA` 素材库内置实时搜索框与无边框双列缩略图卡片，支持 **60fps 原生鼠标指针拖拽落轨**（含浮动预览卡、目标轨道高亮与磁吸幽灵落点块，彻底解决 Windows WebView2 HTML5 拖拽拦截问题），并支持直接从 **Windows 资源管理器拖入** 音视频/图片/`.srt` 自动导入。

---

## 3. 复刻与工程脚本说明（Replication & Automation Scripts）

本仓库包含从零编译、拉取免费商用字体、AI Agent 桥接到端到端自动化验收的全部开源脚本：

| 脚本文件 | 用途 | 运行命令 |
|---|---|---|
| [`scripts/build.ps1`](scripts/build.ps1) | **一键复刻编译脚本**：构建前端（`tsc` + Vite）并编译带 `--features custom-protocol` 的单文件原生 Release 可执行程序（自动兼容标准 Visual Studio Build Tools 与便携 `xwin` MSVC 环境） | `powershell -ExecutionPolicy Bypass -File .\scripts\build.ps1 -Mode release` |
| [`scripts/download-ofl-fonts.ps1`](scripts/download-ofl-fonts.ps1) | **开源商用字体一键安装脚本**：下载 8 款 SIL OFL 1.1 免费商用中英文字体（得意黑、霞鹜文楷、站酷三件套、马善政毛笔楷书、钟齐志莽行书、JetBrains Mono）至 `%LOCALAPPDATA%\CutRoom\fonts` | `powershell -ExecutionPolicy Bypass -File .\scripts\download-ofl-fonts.ps1` |
| [`scripts/download-whisper.ps1`](scripts/download-whisper.ps1) | **可选本地 `whisper.cpp` 一键安装脚本**：自动下载官方 MIT `whisper-cli.exe`（~8.7 MB）与 GGML 模型（`tiny`/`base`/`small`/`turbo`）至 `%LOCALAPPDATA%\CutRoom\whisper`，解锁 100% 离线语音转字幕 | `powershell -ExecutionPolicy Bypass -File .\scripts\download-whisper.ps1 -Model base` |
| [`scripts/mcp-bridge.mjs`](scripts/mcp-bridge.mjs) | **自动拉起 + 多会话 MCP Stdio 桥接脚本**：首次收到请求时自动拉起 `cutroom.exe`（支持 `--background` / `--headless`），并支持 `--session <id>` / `--agent <name>` 独立隔离通道 | `node .\scripts\mcp-bridge.mjs --headless --session workbuddy` |
| [`scripts/verify_e2e.ps1`](scripts/verify_e2e.ps1) | **全链路端到端验证脚本**：自动拉起 `cutroom.exe`，通过 MCP 验证多工具、双镜头真 `xfade` 转场、运镜、画中画、开源音效、离线配音、BGM 自动闪避与 1080p NVENC 导出 | `powershell -ExecutionPolicy Bypass -File .\scripts\verify_e2e.ps1` |
| [`Launch-CutRoom.bat`](Launch-CutRoom.bat) | **Windows 一键启动器**：双击直接启动 `cutroom.exe`（同时兼容绿色压缩包目录与源码编译目录，并透传 CLI 参数） | 双击运行或 `Launch-CutRoom.bat --headless` |

---

## 4. 核心功能一览

- **26 款真 FFmpeg `xfade` 转场特效**：基础淡变（叠化/淡化/黑场/闪白/灰度）、四向擦除与斜切、四向推入与丝滑滑动、几何镜头（圆形展开/闭合/雷达旋转/左右拉开/上下拉开）、创意特效（放大切换/像素化/动感模糊/横向挤压/百叶窗切片），导出阶段通过尾帧延展实现整条时间线 **0.000s 零漂移**。
- **15 款开源运镜特效 + 平滑推拉放大（Zoom Move）**：缓慢推近/拉远（Ken Burns）、纪录片深推、四向电影摇镜、手持 Vlog 呼吸感、柔和悬浮、荷式微旋、急推冲击、急拉回弹、重击震动、心跳律动、暗角聚焦推；支持点击预览画面取焦添加平滑推拉放大关键帧，以及圆角/圆形画中画遮罩。
- **20 款 CC0 开源无版权工作室音效库**：纯 Rust DSP 实时合成 48 kHz 立体声 WAV（零版权隐患、不膨胀主程序体积），支持右侧面板 **实时试听 + 一键铺轨**。
- **21 款开源商用 + 系统字体**：8 款 SIL OFL 1.1 免费商用中英文字体 + 13 款系统字体，`@font-face` 所见即所得预览 + `drawtext`/`libass` 高清导出，支持将任意 `.ttf`/`.otf` 拖入 `%LOCALAPPDATA%\CutRoom\fonts` 刷新生效。
- **一键离线配音 + CC 字幕轨 + BGM 自动闪避 + 去静音气口**：内置 Windows 11 离线中英文音色并支持外接任意 OpenAI 兼容 TTS（CosyVoice / Kokoro / FishSpeech）；支持 `.srt` 导入、烧录动效 ASS 字幕与广播级侧链压限自动闪避。
- **AI Agent 协作与会话隔离**。多个 AI Agent 可在独立工作区并行剪辑，调用 `transcribe_captions` 离线生成字幕，或批量导出多种格式。使用 `create_session`、`list_sessions` 和 `close_session` 管理会话。

---

## 5. 使用方法（Usage Guide）

### 方式一：直接下载绿色版开箱即用（推荐普通用户）

1. **下载 CutRoom**：前往本仓库右侧 **[Releases](../../releases)** 页面，下载最新版 `CutRoom-v0.9.0-windows-x64.zip`（或独立单文件 `cutroom.exe`，仅 ~5.0 MB）并解压到任意目录。
2. **准备 FFmpeg**（用于媒体索引、波形生成与硬件导出）：
   - 在终端执行 `winget install Gyan.FFmpeg` 并重开终端（或将 `ffmpeg.exe` 与 `ffprobe.exe` 放在 `cutroom.exe` 同目录 / 写入系统 `PATH` / 设置环境变量 `CUTROOM_FFMPEG`）。
3. **（可选）一键安装 8 款免费商用中英文字体**：
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\download-ofl-fonts.ps1
   ```
   *(若 GitHub 访问较慢，可附加 `-Proxy http://127.0.0.1:7890`)*
4. **启动剪辑**：双击 `cutroom.exe`（仅 ~4.84 MB）即可进入完整剪辑界面；直接从 Windows 文件夹把视频拖入窗口导入，再按住素材卡片拖到下方轨道即可开始剪辑。

### 桌面端常用快捷键

| 快捷键 | 功能 |
|---|---|
| `Space` / `J` `K` `L` | 播放 / 暂停 / 穿梭控制 |
| `←` / `→` / `Home` / `End` | 逐帧微调（按住 `Shift` 跳 1 秒）/ 跳到开头或结尾 |
| `S` | 在播放头分割片段（音画同步分割） |
| `Ctrl + D` | 复制选中片段并紧随其后放置 |
| `Delete` / `Shift + Delete` | 删除 / 波纹删除（自动前移补齐空隙） |
| `Ctrl + Z` / `Ctrl + Y` | 撤销 / 重做（覆盖所有人工与 AI 操作） |
| `I` / `O` / `M` | 标记导出入点 / 出点 / 添加时间标记 |
| `Alt + L` | 瞬时切换 **English / 简体中文** 界面 |
| `Ctrl + 滚轮` | 缩放时间线（或点工具栏「适配全片」） |

> 更多操作细节请参阅 [`USAGE.zh-CN.md`](USAGE.zh-CN.md) 与前端界面说明 [`docs/FRONTEND_UI.zh-CN.md`](docs/FRONTEND_UI.zh-CN.md)。

---

### 方式二：接入 AI Agent 批量并发自动剪辑（自动拉起与多开隔离）

Agent 无需人工双击或把软件挂在前台，既可以**纯无头模式**在后台批量跑剪辑，也可以共用同一个**并发监控墙（Studio Wall）**并行剪辑不同视频：

- **无头 / 后台主动拉起（适合批处理脚本与自主 Agent）**：
  ```powershell
  # 纯 Rust 无窗口批处理服务（仅占 ~12 MB 内存），自动分配空闲端口并写入发现文件
  .\cutroom.exe --headless --port 0 --port-file worker.json --max-nvenc 3

  # 或静默最小化启动桌面监控墙（绝不抢占当前窗口焦点）
  .\cutroom.exe --background --port 47920
  ```
- **Streamable HTTP 多开隔离（Antigravity / WorkBuddy / Claude Code / Cursor）**：
  不同 Agent 只需各自指定不同的 `?session=<id>` 参数，即可在同一台机器上同时剪辑、导出完全隔离的视频项目：
  ```json
  {
    "mcpServers": {
      "cutroom": {
        "url": "http://127.0.0.1:47920/mcp?session=antigravity"
      }
    }
  }
  ```
- **自动拉起 Stdio 桥接（Claude Desktop / Codex CLI / WorkBuddy — 零前置启动）**：
  ```json
  {
    "mcpServers": {
      "cutroom": {
        "command": "node",
        "args": ["<你的CutRoom目录>\\scripts\\mcp-bridge.mjs", "--session", "workbuddy", "--agent", "WorkBuddy"]
      }
    }
  }
  ```
  *（附加 `"--headless"` 即可零窗口纯后台运行；在绿色解压包中桥接脚本位于 `<你的CutRoom目录>\mcp-bridge.mjs`。）*
- **无 MCP 插件时也可直接通过 HTTP JSON-RPC 调用**：工具参数说明、多会话并发架构、多画幅/4K 导出指南与 PowerShell / Python 调用脚本请查阅 **[`docs/AGENT_GUIDE.zh-CN.md`](docs/AGENT_GUIDE.zh-CN.md)**。

> 完整更新日志请参阅 **[`CHANGELOG.md`](CHANGELOG.md)**

---

### 方式三：从源码一键复刻编译（开发者）

**前置环境**：Windows 10/11（自带 Edge WebView2）、Node.js 20+、Rust (`x86_64-pc-windows-msvc`)、Visual Studio Build Tools（含 C++ 桌面开发组件与 Windows SDK）。

```powershell
# 1. 克隆仓库并安装前端依赖
git clone https://github.com/lftonight/CutRoom.git
cd CutRoom
npm install

# 2. 一键编译单文件 Release 程序（输出至 src-tauri\target\release\cutroom.exe）
powershell -ExecutionPolicy Bypass -File .\scripts\build.ps1 -Mode release

# 3. （可选）下载 8 款免费商用 SIL OFL 字体
powershell -ExecutionPolicy Bypass -File .\scripts\download-ofl-fonts.ps1

# 4. （可选）运行全链路自动化验收测试
powershell -ExecutionPolicy Bypass -File .\scripts\verify_e2e.ps1
```

---

## 开源许可与素材声明（License）

- **代码许可**：本项目采用 [MIT License](LICENSE) 开源。
- **原作者致谢**：设计理念与暗房美学受 [robbietilton/Editroom](https://github.com/robbietilton/Editroom)（MIT License）启发，面向 Windows 平台独立重构。
- **素材版权**：内置 20 款纯 Rust DSP 合成音效为 CC0 / MIT 无版权素材；`scripts/download-ofl-fonts.ps1` 下载的 8 款字体均遵循各自 **SIL Open Font License 1.1** 开源免费商用协议。
