# CutRoom

[English](README.md) | **简体中文**

> **公开免费下载 · MIT 开源协议 · Windows 轻量原生视频编辑器（单文件仅 ~4.5 MB）**
>
> **CutRoom 是一个完全公开、开源免费的本地 Windows 视频剪辑软件，任何人都可以直接前往本仓库 [Releases](../../releases) 页面免费下载绿色单文件版（免安装、无需登录账号、无水印、无会员付费墙、纯本地运行），也欢迎自由 Fork、研究或二次开发。**

![CutRoom Obsidian Darkroom UI](docs/assets/cutroom-ui-preview.png)

---

## 1. 原作者与开源致谢（Original Author）

- **原作者**：**Robbie Tilton**（[`@robbietilton`](https://github.com/robbietilton)）
- **原开源项目**：[**robbietilton/Editroom**](https://github.com/robbietilton/Editroom)（MIT License，macOS 原生轻量视频编辑器）
- **复刻与独立重构说明**：原项目 Editroom 深度依赖 macOS 专属框架（Swift / AppKit / AVFoundation / Metal / CoreAudio），无法直接在 Windows 上编译运行。**CutRoom** 秉持原项目“极致轻量 + 暗房美学 + 本地剪辑 + AI MCP 协同”的核心理念，使用 **Tauri v2 + Rust + React/TypeScript + FFmpeg/NVENC + Axum MCP** 面向 Windows 10/11 平台进行了 100% 独立原生重写，并尊重原作者在 PR #34 中的商标命名建议，采用独立名称 **CutRoom** 遵循 [MIT License](LICENSE) 开源发布。

### macOS 原版 → Windows 复刻技术栈对照

| 模块 | 原版 Editroom (macOS) | 复刻版 CutRoom (Windows) |
|---|---|---|
| 桌面壳与体积 | Swift / AppKit (~7.5 MB) | **Tauri v2 + Rust + WebView2 (~4.5 MB 单文件)** |
| 前端界面美学 | Darkroom Monochrome + 三色轮 + 胶片时间线 | **Obsidian Darkroom UI（纯黑影院画布 + 三色轮交互调色盘 + 缩略图胶片时间线）** |
| 实时预览解码 | AVFoundation / Metal | 本地 HTTP 206 Range 流 + 硬件解码 + 60fps 实时滤镜/运镜/转场叠层 |
| 渲染与导出 | VideoToolbox | **FFmpeg + NVIDIA NVENC (`h264_nvenc` / `hevc_nvenc`) / Intel QSV / `libx264`** |
| 转场与运镜 | Metal Shader | **26 款真 FFmpeg `xfade` 零漂移转场 + 15 款运镜预设 + 平滑推拉放大 (`Zoom Move`)** |
| 配音、音效与混音 | CoreAudio / AVAudioEngine | **Windows 11 离线 TTS + OpenAI 兼容 TTS + 20 款纯 Rust DSP CC0 音效 + `sidechaincompress` 侧链闪避** |
| 字幕与字体 | CoreText | **专属 `CC` 字幕轨 + `.srt` 导入 + `libass` 烧录 + 8 款 SIL OFL 免费商用开源字体 & 13 款系统字体** |
| AI Agent 协同 | 本地 HTTP MCP | **本地 Axum MCP (`http://127.0.0.1:47920/mcp`，内置 44 个工具 + Stdio 桥接 + 多智能体多鼠标实时协同光标)** |

---

## 2. 界面美学、前端改造与多智能体多鼠标协同（Obsidian Darkroom UI + v0.5.0）

虽然 CutRoom 支持通过 44 个 MCP 工具交给 AI Agent 全自动剪辑，但面向人类创作者审片、精修与**实时围观 AI 多智能体协同剪辑**，我们在 `v0.4.0`–`v0.5.0` 对整个前端页面进行了**对齐原版 Editroom 暗黑暗房审美**与**多鼠标并发协同可视化**的深度升级（详见 [`docs/FRONTEND_UI.zh-CN.md`](docs/FRONTEND_UI.zh-CN.md)）：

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
| [`scripts/mcp-bridge.mjs`](scripts/mcp-bridge.mjs) | **MCP Stdio 桥接脚本**：将本地 HTTP MCP (`127.0.0.1:47920/mcp`) 桥接为 Stdio 协议，供 Claude Desktop、Codex CLI 等仅支持 stdio 的 AI 客户端接入 | `node .\scripts\mcp-bridge.mjs` |
| [`scripts/verify_e2e.ps1`](scripts/verify_e2e.ps1) | **全链路端到端验证脚本**：自动拉起 `cutroom.exe`，通过 MCP 验证 42 个工具、双镜头真 `xfade` 转场、运镜、画中画、开源音效、离线配音、BGM 自动闪避与 1080p NVENC 导出 | `powershell -ExecutionPolicy Bypass -File .\scripts\verify_e2e.ps1` |
| [`Launch-CutRoom.bat`](Launch-CutRoom.bat) | **Windows 一键启动器**：双击直接启动编译好的 `cutroom.exe` | 双击运行 |

---

## 4. 核心功能一览

- **26 款真 FFmpeg `xfade` 转场特效**：基础淡变（叠化/淡化/黑场/闪白/灰度）、四向擦除与斜切、四向推入与丝滑滑动、几何镜头（圆形展开/闭合/雷达旋转/左右拉开/上下拉开）、创意特效（放大切换/像素化/动感模糊/横向挤压/百叶窗切片），导出阶段通过尾帧延展实现整条时间线 **0.000s 零漂移**。
- **15 款开源运镜特效 + 平滑推拉放大（Zoom Move）**：缓慢推近/拉远（Ken Burns）、纪录片深推、四向电影摇镜、手持 Vlog 呼吸感、柔和悬浮、荷式微旋、急推冲击、急拉回弹、重击震动、心跳律动、暗角聚焦推；支持点击预览画面取焦添加平滑推拉放大关键帧，以及圆角/圆形画中画遮罩。
- **20 款 CC0 开源无版权工作室音效库**：纯 Rust DSP 实时合成 48 kHz 立体声 WAV（零版权隐患、不膨胀主程序体积），支持右侧面板 **实时试听 + 一键铺轨**。
- **21 款开源商用 + 系统字体**：8 款 SIL OFL 1.1 免费商用中英文字体 + 13 款系统字体，`@font-face` 所见即所得预览 + `drawtext`/`libass` 高清导出，支持将任意 `.ttf`/`.otf` 拖入 `%LOCALAPPDATA%\CutRoom\fonts` 刷新生效。
- **一键离线配音 + CC 字幕轨 + BGM 自动闪避 + 去静音气口**：内置 Windows 11 离线中英文音色并支持外接任意 OpenAI 兼容 TTS（CosyVoice / Kokoro / FishSpeech）；支持 `.srt` 导入、烧录动效 ASS 字幕与广播级侧链压限自动闪避。
- **内置 44 个 AI Agent MCP 工具 + 多鼠标协同可视化**：支持 AI 全自动看帧、剪辑、套运镜与转场、铺音效、配音加字幕、调色、多智能体光标可视化 (`agent_cursor`) 与硬件导出，每一步均支持 `Ctrl+Z` 撤销。

---

## 5. 使用方法（Usage Guide）

### 方式一：直接下载绿色版开箱即用（推荐普通用户）

1. **下载 CutRoom**：前往本仓库右侧 **[Releases](../../releases)** 页面，下载最新版 `CutRoom-v0.5.0-windows-x64.zip`（或单文件 `cutroom.exe`）并解压到任意目录。
2. **准备 FFmpeg**（用于媒体索引、波形生成与硬件导出）：
   - 在终端执行 `winget install Gyan.FFmpeg` 并重开终端（或将 `ffmpeg.exe` 与 `ffprobe.exe` 放在 `cutroom.exe` 同目录 / 写入系统 `PATH` / 设置环境变量 `CUTROOM_FFMPEG`）。
3. **（可选）一键安装 8 款免费商用中英文字体**：
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\download-ofl-fonts.ps1
   ```
   *(若 GitHub 访问较慢，可附加 `-Proxy http://127.0.0.1:7890`)*
4. **启动剪辑**：双击 `cutroom.exe`（仅 ~4.5 MB）即可进入完整剪辑界面；直接从 Windows 文件夹把视频拖入窗口导入，再按住素材卡片拖到下方轨道即可开始剪辑。

### 桌面端常用快捷键

| 快捷键 | 功能 |
|---|---|
| `Space` | 播放 / 暂停 |
| `S` | 在播放头分割片段（音画同步分割） |
| `Delete` / `Shift + Delete` | 删除 / 波纹删除（自动前移补齐空隙） |
| `Ctrl + Z` / `Ctrl + Y` | 撤销 / 重做（覆盖所有人工与 AI 操作） |
| `I` / `O` / `M` | 标记导出入点 / 出点 / 添加时间标记 |
| `Ctrl + 滚轮` | 缩放时间线 |

> 更多操作细节请参阅 [`USAGE.zh-CN.md`](USAGE.zh-CN.md) 与前端界面说明 [`docs/FRONTEND_UI.zh-CN.md`](docs/FRONTEND_UI.zh-CN.md)。

---

### 方式二：接入 AI Agent 自动剪辑（MCP 44 工具 + 多鼠标协同）

启动 CutRoom 后，本地服务自动监听 `http://127.0.0.1:47920/mcp`（仅限本机回环）。点击右上角 **`✦ Magic MCP`** 可随时查看连接配置与实时 AI 剪辑日志。

- **Streamable HTTP 客户端（Claude Code / Antigravity / Cursor / WorkBuddy 等）**：
  ```json
  {
    "mcpServers": {
      "cutroom": {
        "url": "http://127.0.0.1:47920/mcp"
      }
    }
  }
  ```
- **Stdio 客户端（Claude Desktop / Codex CLI 等）**：
  ```json
  {
    "mcpServers": {
      "cutroom": {
        "command": "node",
        "args": ["<你的CutRoom目录>\\scripts\\mcp-bridge.mjs"]
      }
    }
  }
  ```
- **无 MCP 插件时也可直接通过 HTTP JSON-RPC 调用**：完整的 42 工具参数手册、PowerShell / Python 调用脚本与端到端剪片 SOP 请查阅 **[`docs/AGENT_GUIDE.zh-CN.md`](docs/AGENT_GUIDE.zh-CN.md)**。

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
