# 数据、接口与渲染约定

[方案总览](README.zh-CN.md) · [开发交接](HANDOFF.zh-CN.md) · [场景样例](pulse.scene.json)

本文定义候选协议。`scene_*` 工具、场景表和渲染任务均待开发。标注“现有”的名称来自 [v0.9.0 注册表](https://github.com/lftonight/CutRoom/blob/1aadd2a4c8908c1aea9eeeecbb565065debc3041/src-tauri/src/mcp.rs#L588)。命名与默认值可在首个实现 PR 讨论，变更须同时更新样例、约定和测试。

## A　工程结构与不变量

| 存储位置 | 建议字段 | 规则 |
|---|---|---|
| `Project` | `motionScenes?: {schemaVersion: 1, scenes: SceneV1[]}` | 缺失即空。空表不写出。场景 ID 在工程内唯一 |
| `Clip` | `sceneId?: string` | P0 仅允许视频片段。`assetId` 指向最近一次可播放的不透明代理，`sceneId` 指向权威源数据。旧 `motion` 继续表示整段运镜 |
| `SceneV1` | `schemaVersion, id, width, height, fps, durationFrames, background, layers` | 宽高为正整数，原点在左上，X 向右、Y 向下。帧率表示为正整数分子与分母 |
| `RingLayer` | `id, type: "ring", keys` | 数组顺序从底到顶。ID 在镜头内唯一，名称只用于展示。每个关键帧包含完整值 |
| `Key` | `id, frame, x, y, rx, ry, hole, rgb, ease` | 帧号在层内严格递增，首键为 0。半径为正，孔径比例在 [0,1)，RGB 为三个 0–255 整数。插值规则由左键决定 |
| 运行时会话 | `sessionId, projectId, projectRev, renderJobs` | `projectRev` 独立于撤销栈。载入、恢复、撤销、重做和任一成功修改均递增。工作进程重启后重新获取版本与会话实例标识 |
| 生成文件索引 | `renderKey, spec, frameRange, checksum, state` | 在本地缓存维护，工程只保留可迁移引用和源数据。代理丢失可再生，依赖缺失须明确报错 |

工程序列化用 camelCase，MCP 的顶层调用参数和编辑操作用 snake_case。`scene` 对象直接采用工程格式。Rust 与 TypeScript 保持同一可选性。示例 [pulse.scene.json](pulse.scene.json) 是单个场景，不是可直接打开的 `.cutroom` 工程。

**兼容路径**

1. 统一 GUI 保存、MCP 保存、自动保存、恢复和另存为所使用的读取与校验函数。Rust 新字段加 `serde(default)` 并跳过空值。读旧工程后原样导出，不能要求先转换全部素材。
2. 未知版本或节点以只读方式保留原始数据，显示“需要更新版本”。有兼容代理时允许回放，正式导出要求显式选择使用展平副本。禁止静默丢层再覆盖原件。
3. 保存时用唯一临时文件，写完再原子替换，按工程串行提交。遇到只读目录、空间不足或替换失败，保留上一次成功文件并显示恢复路径。缓存绝对路径、任务句柄与凭据不写入便携包。
4. P0 新建时先生成可播放的低清代理，成功后一次提交场景、素材和片段。后续编辑可立即提交参数，旧代理标为过期，界面显示“重新生成中”。生成结果只更新派生索引，不增加用户撤销项。保存时对快照解析与当前源一致的代理，失败时可保留可恢复草稿，禁止悄悄打包过期文件。
5. “供旧版使用”另存一份无场景字段的纯片段工程，包含最新展平视频和独立音频、字幕。旧软件可能在保存时丢弃未知字段，不能用旧软件覆盖唯一可编辑源。

## B　时间模型与可重复渲染

以输出帧编号 `i` 取 `t = i × fpsDen / fpsNum`。项目仍以秒存片段区间。可见范围为 `start ≤ t < start + duration`。统一把秒边界转成整数时间刻度，回归用例要求 4 秒处不重复也不漏帧。

```text
localTime = sourceStart + (t - start) × speed
localFrame = floor(localTime × sceneFpsNum / sceneFpsDen)
sampleIndex = round(timeSeconds × sampleRate)
```

- 用有理数或足够精度的整数刻度计算绝对时刻，禁止循环累加小数帧长。P0 要求同帧率、正向 1 倍速、整帧起止和不超出源范围。修剪改变 `sourceStart` 和时长，拆分共享源并调整右段入点。变速、异帧率、反向和转场延伸在完善映射前明确拒绝，不能读到越界帧。
- P0 局部坐标以设计画布像素表示。圆环像素中心在 `(x+0.5,y+0.5)`。椭圆归一距离平方满足 `hole² ≤ d² ≤ 1` 时填色。`hole=0` 为实心。颜色在示例中按 sRGB 通道插值并四舍五入，几何保持浮点到光栅化。
- `hold` 保留左键，`linear` 取归一进度 u，`smoothstep` 取 `u²(3−2u)`。恰好位于关键帧时使用本键，末键之后保持。每帧可直接定位，禁止依赖前一次播放位置、系统时钟或未固定种子的随机值。
- 对象效果用局部时钟，进度条等全局叠层用项目时钟。P1 的全片进度按 `i / max(1, totalFrames−1)` 算，单帧项目直接显示完成。改变片长只使依赖片长的结果失效。
- 120 BPM 的一拍为 0.5 秒，半拍为 0.25 秒。0.125 秒是四分之一拍，对应 48 kHz 的 6000 个采样点或 30 fps 的 3.75 帧。只改重音时按采样点处理。若画面也要跟拍，直接量化目标绝对帧并报告误差，不把 3.75 帧的差反复累加。
- P0 在 16∶9 下等比缩放同一设计画布。P1 扩展时显式区分 contain、cover 和独立重排。预览与导出共用锚点、裁切矩形、像素中心和取整规则。

## C　四秒样例与一次修改

[参考程序](reference.mjs) 使用 Node.js 20+ 内置模块，只覆盖单圆环、单次批量修改和最小像素测试。它不连接 CutRoom，不执行自然语言，也不接收任意脚本。

| 局部帧 | 原始状态 | 修改后 |
|---|---|---|
| 0–29 | 黑色椭圆环，中心 (960,490)，半径 (156,212) | 保持 |
| 37 | 横向半径 89.5，内孔比例 0.18 | 保持 |
| 45 | (960,530) 处蓝点，半径 23、无内孔 | 保持 |
| 46–89 | 蓝点朝终点移动 | 终点影响插值，同步改动 |
| 90–119 | 保持在 (1540,740) | 保持在 (1300,740) |
| 120 | 已超出区间 | 两版均拒绝 |

改第 90 帧的 X 坐标会改变前一段插值。参数实际变化区间是 `[46,120)`。像素量化可能使相邻帧完全相同。按 30 帧分块时可以重算块 1、2、3，块 0 必须复用。上表定义的是局部帧，若镜头从第 4 秒开始，全局帧号再加 120。

在仓库根目录运行 `node docs/motion/reference.mjs`。下例供 Windows 命令提示符或支持原始二进制管道的终端使用。两次输出分别使用不同文件名，FFmpeg 默认不覆盖现有文件。

```sh
node docs/motion/reference.mjs --rgba | ffmpeg -n -v error -f rawvideo -pixel_format rgba -video_size 1920x1080 -framerate 30 -i pipe:0 -an -vf "scale=out_color_matrix=bt709,format=yuv420p" -colorspace bt709 -color_primaries bt709 -color_trc bt709 -c:v libx264 -crf 15 before.mp4
node docs/motion/reference.mjs --rgba --after | ffmpeg -n -v error -f rawvideo -pixel_format rgba -video_size 1920x1080 -framerate 30 -i pipe:0 -an -vf "scale=out_color_matrix=bt709,format=yuv420p" -colorspace bt709 -color_primaries bt709 -color_trc bt709 -c:v libx264 -crf 15 after.mp4
```

## D　建议的 MCP 接口

保留原有 `set_motion`、`set_transform`、`add_zoom`、`get_frame`、`history`、`export`。注册新工具时同步更新工具定义、实际分派、接管白名单、自描述、客户端类型和文档。可用性从 `tools/list` 协商，不能仅凭应用版本猜测。

| 拟新增工具 | 最少请求字段 | 返回值与约束 |
|---|---|---|
| `scene_inspect` | 已绑定会话，可选 `project_id, clip_id` | 首次返回当前工程 ID、工程版本、会话实例、选区与可用能力。指定片段时再返回场景摘要、对象 ID 和可修改字段。只读并分页 |
| `scene_create` | `project_id, expected_rev, request_id, track_id, start_frame, scene` | 先查视频轨、占用、画幅、帧率和资源。返回准备任务 ID，成功后附片段和场景 ID |
| `scene_patch` | `project_id, expected_rev, request_id, clip_id, scene_id, scope, ops, dry_run` | 预演返回差异、引用和受影响区间。提交原子执行，返回新版本及需要重算的块 |
| `scene_preview` | `project_id, expected_rev, clip_id, frames, mode`，可选预演操作 | `mode=isolated` 为场景帧，`mode=composite` 为时间线合成帧。返回有界预览句柄、版本及实际帧号。两种模式都用全局帧号 |
| `scene_render` | `project_id, expected_rev, clip_id, quality` | 生成或预热本地代理，返回任务 ID。正式导出仍调用现有 `export` |
| `scene_job` | `project_id, job_id, action` | `status` 只读，`cancel` 改变任务。返回进度、所用版本、缓存统计、错误码和可重试性 |

### 示例调用

调用者绑定已有会话。基线的 `get_project` 可取时间线和片段 ID，但没有工程 ID 与版本。先用新接口 `scene_inspect` 取回身份和版本，提交时校验会话实例仍有效。下面只演示 MCP 的 `tools/call` 参数，所有 ID 为固定测试数据。示例把该场景放在项目第 4 秒，单个片段独占引用。

```json
{
  "name": "scene_patch",
  "arguments": {
    "project_id": "demo",
    "expected_rev": 7,
    "request_id": "try-01",
    "clip_id": "intro-02",
    "scene_id": "intro-orbit",
    "scope": "instance",
    "dry_run": true,
    "ops": [
      {"op":"set_key_value","layer_id":"dot","key_id":"d","field":"x","value":1300}
    ]
  }
}
```

```json
{
  "ok": true,
  "dryRun": true,
  "projectRev": 7,
  "changedClips": ["intro-02"],
  "localFrames": [[46,120]],
  "timelineFrames": [[166,240]],
  "dirtyChunks": [1,2,3],
  "audioChanged": false,
  "diff": [{"layerId":"dot","keyId":"d","field":"x","before":1540,"after":1300}]
}
```

使用相同操作调用 `scene_preview` 预览全局帧 165、190、210。用户接受后改为 `dry_run=false` 和新的 `request_id=apply-01`，仍要求版本 7。若期间有编辑，返回 `REV_CONFLICT`，先重读再决定。成功提交的版本为 8。用现有 `history` 做一次撤销，恢复原终点，工程版本继续递增。重试已成功的同一请求返回原结果，不再入栈。

### 编辑服务和错误处理

- 预演、预览和提交共用相同的操作解析与校验。P0 允许 `set_key_value` 改 x、y、rx、ry、hole，分量必须有限，半径有上限。新建和批量提交只接受声明的节点和字段。P1 再加入增删关键帧、改字、图层重排和重定时操作。
- 先在快照副本上应用全批操作并校验，再短时锁住目标会话，复核会话实例、工程、版本与接管状态，成功后仅调用一次 `push_undo`。调用图形界面及 MCP 时传递相同的会话和工程标识。长时间的解码、渲染、磁盘操作都放在锁外。
- 在同会话、同工程实例内按 `request_id` 与规范化载荷摘要去重。校验会话访问后，先查已提交记录再比对旧版本。相同 ID 不同载荷返回 `REQUEST_ID_REUSED`。失败、无变化及预演不能清空 redo。实例变更、记录过期后重新 inspect。
- 默认 `scope=instance`。共享源的片段只改一个时复制场景、重新绑定当前片段，返回新的场景 ID。`scope=all_refs` 显示所有引用和可见区间，再一次性提交。对话中的“稍微大一点”等模糊程度先预演，多个目标无法定位时交由用户选。
- 接管下只开放查询。`scene_job` 须按 action 分流。新写工具不接受隐式强制接管。用户中途接手时，已有后台结果只可成为不绑定的缓存，不能替用户改工程或切换当前镜头。
- 最小错误集还包括 `NO_TARGET`、`TRACK_OCCUPIED`、`INVALID_KEY`、`MISSING_ASSET`、`UNSUPPORTED_VERSION`、`HUMAN_CONTROL`、`STALE_JOB`、`CACHE_FULL`、`ENCODE_FAILED`。返回具体对象、字段、失败阶段与建议操作，不输出绝对路径和素材内容。

## E　渲染、缓存与导出

1. **快照。** 将局部场景、资源指纹、帧区间、目标规格和渲染器版本编译为只读计划。一次导出全程绑定同一快照。在导出中编辑得到新版本，两次结果不能混合。
2. **预览。** 拖动时先画请求帧。连续请求合并，优先最新播放头，之前的结果可存入缓存但不能覆盖新画面。低清代理只用于交互。暂停时生成目标帧，合成检查要包含下层背景、上层文字、遮罩和已开启的字幕。
3. **缓存。** P0 可先整镜头缓存，分块在后续 PR 完成。分块后，键应包括渲染器版本、像素格式、色彩与 Alpha 约定、字体与素材内容摘要、输出规格、帧区间、影响该块的关键帧和相邻控制点。禁止把全工程版本或全场景摘要无条件放入每个块的键。全局时钟只加入实际依赖它的节点。缓存缺失只影响等待时间。
4. **失效。** 修改关键帧须覆盖其左右插值段。三次曲线、模糊、拖尾和转场按前后依赖扩展，不能精确判断时回退到整段。单纯移动无全局依赖的片段只使合成缓存失效。音频缓存和画面缓存分开。
5. **存储。** 首版使用本地内容寻址、按会话隔离的目录，先写临时文件，校验后发布索引。相同请求合并，正在播放或导出的文件计引用，按最近使用次序清理无引用文件。损坏文件重新生成，磁盘不足时保留原工程和已有输出。
6. **编码。** 1080p RGBA 每帧 8,294,400 字节，30 fps 约 249 MB/s。流式写入，有背压，初始最多排队 3 帧并限制并发。任务取消后关闭输入、回收本任务的子进程和临时文件。不能把整部片的原始帧保存在内存里。
7. **接入已有导出。** 在 `export_project` 建滤镜图前，根据导出快照和 `compute_output_dimensions` 解析动效引用，准备足分辨率的无音轨中间源。首选无损中间帧或无损视频并实测兼容性，播放代理单独编码。传给 `build_visual_clip_stream` 的源要明确是否已修剪，避免二次应用 `sourceStart`、缩放或淡入淡出。交互用低清代理不得进入最终导出。
8. **透明与边缘。** P1 定义内部预乘 Alpha 与交给合成器的直通 Alpha 转换点，透明黑、半透明白、细红线、蓝色发光字分别测试。输入源有 Alpha、合成正确、输出带 Alpha 分开验收。先支持叠加到普通成片，透明视频输出另立选项。
9. **声音。** 先识别混音、纯音乐、操作音与配音。加载混音时默认关闭另两条重复声轨。仅当音频内容、选区、时间戳和目标容器都兼容才复制既有音频流。否则无损保留源 WAV，重新编码并校验解码后的采样对齐、响度和真峰值。不要承诺所有导出都能无损拼接。
10. **隔离与离线。** 工程文件只带数据。资源通过已导入的 ID 解析，限制帧数、分辨率、节点数和递归深度。禁用脚本表达式和隐式联网。外部生成服务独立配置，默认不发送项目。发布前扫描换机包内路径、文字、原图、代理、缩略图与元数据，生成遮罩后逐帧核对可见范围。
