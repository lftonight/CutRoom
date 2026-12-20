# CutRoom 前端界面与暗房视觉设计说明（Obsidian Darkroom UI）

[English](FRONTEND_UI.md) | **简体中文**

![CutRoom Obsidian Darkroom UI](assets/cutroom-ui-preview.png)

![CutRoom v0.7.0 Studio Wall — 多智能体并发监控墙](assets/cutroom-studio-wall.png)

CutRoom 前端基于 **React 19 + TypeScript + Vite** 构建，以 Tauri v2 原生 WebView2 呈现，整体视觉体系对标 macOS 原版 [Editroom](https://github.com/robbietilton/Editroom) 与专业电影暗房工作站（DaVinci Resolve / Final Cut Pro），并在 **`v0.7.0`** 中加入 **类 Egolite 多会话标签栏与并发监控墙（Studio Wall）** 专为多 AI Agent 批量并发剪辑打造，坚持**极简暗房单色美学、一键中英切换、零视觉噪音与所见即所得**。

---

## 1. 色彩与排版系统（[`src/styles.css`](../src/styles.css)）

| 层级 | Token / 色值 | 设计意图 |
|---|---|---|
| 影院预览底色 | `--bg-cinema: #050506` | 纯黑无边框影院背景，避免灰框干扰调色与曝光判断 |
| 主面板底色 | `--bg-panel: #101013` | 哑光黑曜石深灰，长时间剪片不刺眼 |
| 控件表面色 | `--bg-surface: #19191e` | 与面板拉开微弱层次，配合 `rgba(255,255,255,0.07)` 极细发丝描边 |
| 核心强调操作 | `#f4f4f5` 白底 + `#09090b` 黑字 | 仅用于**圆形播放键**与右上角 **`Export`** 胶囊按钮，杜绝廉价彩虹色噪音 |
| 滑块与数值 | `2px` 细轨 + `10px` 纯白圆点 + `tabular-nums` | 对齐专业后期调色控制台，数值变动不抖动 |

---

## 2. 六大核心区域布局与多会话工作室架构

### ⓪ 类 Egolite 多会话标签栏与并发监控墙（[`src/App.tsx`](../src/App.tsx)、[`src/components/StudioWall.tsx`](../src/components/StudioWall.tsx)）
- **顶部多会话标签栏**：实时展示每个独立隔离的 Agent 工作区（如 `Launch Film 4K · Antigravity`、`Shorts Cut 9:16 · WorkBuddy`、`WeChat 3:4 MOV · Batch #3`），带状态圆点（空闲/剪辑/导出中/完成）、Agent 身份标签、`+` 新建工作区与一键关闭。
- **并发总览 / Studio Wall**：右上角一键切换全景监控网格——顶部采用统一单色暗房指标条汇总会话数、导出中数量、总片段数、**NVENC 硬件插槽占用（`N / 3`）**与基础 MCP 入口；下方等高暗房卡片实时展示各会话画面缩略图、片段/字幕统计、编码器耗时、**复制独立 MCP 地址（`?session=<id>`）**与 **进入详情 / 取消导出**。
- **顶栏一键双语切换（`EN | 中文` · `Alt+L`）**：瞬时翻译全界面、监控墙、特效/音效库、导出弹窗与多智能体实时光标标签。

### ① 编辑器工具栏（[`src/App.tsx`](../src/App.tsx)）
- **左侧**：新建 / 打开 / 保存 / 撤销 / 重做图标按钮。
- **居中**：支持点击原位重命名的工程名与序列规格（`3840×2160 · 30fps`），状态提示胶囊即时反馈操作结果。
- **右侧**：极简 `● NVENC` 硬件加速绿点指示 + **`Multi-Cursor` / `N Agents Live`** 多智能体在线头像胶囊 + **`✦ Magic MCP 53`** 控制台按钮 + 纯白胶囊 **`Export`** 导出按钮（支持 MP4 / MOV ProRes 422 / WebM VP9 / MKV / GIF、720p–4K 及 8 种画幅）。

### ② 左侧无边框 `MEDIA` 素材库（[`src/App.tsx`](../src/App.tsx)）
- 内置即时 **搜索过滤框**（`搜索素材...`），素材多时一秒定位。
- 2 列无边框 16:9 缩略图卡片，底部极简时长标签，悬停时浮现右上角圆形 `+` 快速追加按钮。
- **双模式无缝拖放**：
  - **库内 → 时间线**：采用 **60fps 原生鼠标指针拖拽**（`onMouseDown` → 浮动缩略图预览卡 + 目标轨道高亮 + 磁吸幽灵落点块），完全绕开 Windows WebView2 对 HTML5 DnD 的拦截；
  - **系统 → 软件**：接入 Tauri v2 `onDragDropEvent`，支持直接从 Windows 资源管理器拖入音视频、图片与 `.srt` 字幕。

### ③ 中央纯黑影院预览与播控条（[`src/components/PreviewPlayer.tsx`](../src/components/PreviewPlayer.tsx)）
- 无多余边框的纯黑影院画布，支持多轨画中画、圆角/圆形遮罩、60fps 实时运镜、26 款入场转场预览、动态 `@font-face` 开源字体标题与 `CC` 字幕叠层。
- 播控栏左侧为大号等宽 **SMPTE 时间码（`HH:MM:SS:FF`）**，正中为纯白圆形 **Play / Pause** 按钮，右侧提供入出点 (`I`/`O`)、时间标记与 `Fit` 视图状态。

### ④ 右侧四页签暗房检查器（[`src/components/Inspector.tsx`](../src/components/Inspector.tsx)）
采用极简白底线切换四个功能页签：
1. **属性（Inspector）**：选中视频片段顶部即呈现 **`FADE · 淡入淡出`** 与 **`GRADE · 电影调色`**——内置 **交互式三色轮（`Shadows` / `Midtones` / `Highlights`）**，支持鼠标拖拽实时驱动曝光/对比度/饱和度/色温/色调（双击色轮复位），下方紧接 6 套 Look 预设、运镜/转场快捷切换、缩放画中画、点击预览取焦的 **Zoom Move**、遮罩形状与变速。
2. **特效·音效（FX & SFX）**：分栏聚合 **15 款运镜**、**26 款真 `xfade` 转场**与 **20 款 CC0 无版权音效**（每条音效支持即点试听 + 一键铺至当前播放头）。
3. **配音·字幕（Voice & Captions）**：内置 Windows 11 离线 TTS 与外部 OpenAI 兼容 TTS、全局字幕样式及 21 款开源/系统字体选择器（支持一键打开 `%LOCALAPPDATA%\CutRoom\fonts` 拖入新字体）。
4. **MCP（AI Console）**：一键复制 MCP 配置与实时滚动查看 AI Agent 每次工具调用记录。

### ⑤ 底部多轨胶片时间线（[`src/components/Timeline.tsx`](../src/components/Timeline.tsx)）
- **视频轨 (`V1` / `V2` / ...)**：片段铺满重复缩略图胶片条 + 顶部暗角可读渐变层；带转场的片段在左边缘自动呈现 **45° 斜纹转场区**；淡入/淡出绘制**白色对角斜线包络**；缩放关键帧在底部以高亮条展示。
- **音频轨 (`A1` / `A2` / ...)**：黑曜石深灰底色 + 连续**银白面积 SVG 波形** + 分贝增益显示 + 淡入淡出斜线 + BGM 闪避标识 (`↓A1`)。
- **字幕轨 (`CC`)**：独立低饱和暗色字幕胶囊，单击即跳转预览并进入右侧编辑。
- **白发丝播放头**：`1.5px` 纯白竖线 + 极简顶部尖角游标，拖拽标尺零延迟实时 Scrubbing。

---

## 3. 多智能体多鼠标实时协同层（`src/components/AgentCursorOverlay.tsx`）

- **专职 AI 光标自动路由**：每次 MCP 工具调用都会实时广播 `agent-cursor` 事件，自动按分工分配专属颜色与角色光标（`Scout · 素材库`、`Director · 剪辑`、`Color · 调色运镜`、`Audio · 配音音效`、`Caption · 字幕排版`、`Render · NVENC`）；并发多 Agent 协作时也可通过参数 `_agent: { id, name, color }` 或 HTTP 请求头 `X-CutRoom-Agent-*` 传入自定义身份。
- **精准 DOM 与时间轴坐标定位**：虚拟光标以丝滑贝塞尔缓动直接滑向正在编辑的素材卡片、具体视频/音频片段、`V1`/`V2`/`A1`/`A2`/`CC` 的精确秒数位置、预览画面取焦点、三色轮调色盘或 `Export` 按钮，同时渲染点击波纹、目标区域柔光边框与渐隐运动曲线轨迹。
- **零侵入并发体验 + 一键演示**：光标层全程 `pointer-events: none`，与人类物理鼠标无缝共存；点击顶栏 **`Multi-Cursor`** 或 `MCP` 面板中的 **「多鼠标协同演示」** 即可零成本体验 5 光标并发协同效果。
