# Aico 手机端（安卓）ComfyUI 客户端设计

- 日期：2026-10-28
- 状态：已确认，待实现
- 涉及仓库：`D:\Auteur\Auteur-tauri`（桌面端）、新建 `D:\Auteur\Aico-Android`（安卓端）

## 1. 背景

Aico 桌面端已经集成 ComfyUI：本地工作流以 UI 格式保存在 ComfyUI 便携包的 `user/default/workflows` 下，由 MCP（`comfyui-mcp`，`127.0.0.1:9100`）转换为 API 图并执行，结果进入会话与附件库。Aico 已有手写 HTTP 远程服务（`:4318`），支持 8 位配对码、30 天 session、局域网与 cloudflared 公网隧道，但接口目前只覆盖聊天。

目标是给 Aico 配一个原生安卓客户端：手机扫码连接电脑上的 Aico，浏览本地工作流、填写提示词与参考图、提交生成、查看进度与结果，并复用现有远程聊天能力。参考仓库 `comfy-workbench-android-0.5.0` 仅用于架构思路（任务先落库、以 ComfyUI 队列/历史对账、两文件工作流导入），它是 GPL-3.0 且没有扫码配对，不复制其代码。

## 2. 目标与非目标

**目标**

- 扫码（LAN 或公网隧道）配对 Aico，保存多个连接并可切换。
- 列出桌面端可运行的 ComfyUI 工作流及其能力（提示词、负面提示词、素材槽、分辨率）。
- 提交工作流运行，实时显示阶段、排队位次、耗时，支持取消。
- 查看结果图片/视频，保存到相册、分享、用原参数再次运行。
- 手机聊天：会话列表、消息流、发文本与图片、工具审批、取消运行。

**非目标（本期不做）**

- ComfyUI 节点编辑器、工作流导入/编辑、模型与 LoRA 管理。
- 手机直连 ComfyUI（8188）或 MCP（9100）。
- 独立图库页、提示词库、语音、多语言。
- 视频参考素材上传（视频槽位工作流提示到桌面端运行）。
- 前台服务与完成通知（切后台任务继续在电脑上跑，回前台刷新）。
- 自动化 CI、应用商店分发。

## 3. 名词

| 名词 | 含义 |
|---|---|
| 配对码 | Aico 远程服务生成的 8 位短码，5 分钟有效 |
| session | `POST /api/pair` 换取的 UUID，30 天有效 |
| 工作流 | ComfyUI 便携包 `user/default/workflows` 下的 UI 格式 JSON |
| 素材槽 | 工作流中需要图片/视频输入的节点，手机按 `nodeId` 指定 |
| 运行 | 一次工作流执行，`runId` 对应一条 assistant 消息 |

## 4. 总体架构

```
 Android (Kotlin / Jetpack Compose)
   │  HTTP(局域网) / HTTPS(cloudflared) + Bearer session
   ▼
 Aico 远程服务 :4318
   ├─ 现有  /api/pair  /api/status  /api/conversations…
   │        /api/runs/:id/events  /api/runs/:id/cancel
   │        /api/approvals/:id  /api/attachments/:id
   ├─ 新增  GET  /api/comfy/workflows
   ├─ 新增  POST /api/comfy/runs
   └─ 新增  POST /api/conversations/:id/attachments
        │ 进程内调用
        ▼
   workflows 工作流管线 → MCP :9100 → ComfyUI :8188
```

设计原则：

1. **Aico 是唯一事实源**：工作流、运行、结果、会话都存在桌面端；手机不保存生成状态。
2. **ComfyUI/MCP 永不对外暴露**：手机只访问 Aico 的鉴权接口。
3. **不复制 ComfyUI 协议解析**：工作流仍是 UI 格式，由桌面端 MCP 转换，手机只提供参数。
4. 复用现有配对、session、事件轮询、附件读取与隧道，不引入新服务、新端口、新数据库。

## 5. 扫码配对

二维码沿用桌面「远程访问」弹窗的 LAN / 公网两个 tab，仅追加参数：

```
http(s)://<host>:<port>/?token=<8位配对码>&v=2&cap=chat,comfy&name=<电脑名>
```

- 浏览器扫码仍可打开移动网页（忽略追加参数）。
- 旧版 Aico 二维码没有 `v/cap`，安卓端按 v1 处理：只开放聊天，生成页提示升级桌面端。
- `v=2` 且 `cap` 含 `comfy` 才启用生成功能。
- `name` 为 URL 编码的电脑名，用于连接列表展示；缺失时用 host 代替。

配对流程：

1. 扫码或手动输入（地址 + 8 位配对码）。
2. `POST /api/pair {"token": "<配对码>"}` → `{"session": "<uuid>"}`。
3. `GET /api/status` 校验 `protocol >= 2`，读取版本与 capabilities。
4. 保存连接（名称、baseUrl、模式 LAN/公网、session）并进入首页。

约束：

- 最多保存 5 个连接；重复 baseUrl 覆盖。
- session 失效（401）时提示重新扫码，保留连接记录。
- 电脑端仍保持现有安全策略：每次启动远程服务默认关闭，需用户在「设置 → 远程访问」手动开启；安卓端只做错误引导，不自动开启。

## 6. 桌面端 API 契约

所有响应 JSON 使用 camelCase；错误响应为 `{"error":"<中文说明>"}` + 对应 HTTP 状态码（现有实现即如此）。鉴权沿用现有 `Authorization: Bearer <session>`、`?session=`、`?token=<accessToken>`。

### 6.1 `GET /api/status`（扩展）

在现有 `{ "ok": true, "time": ... }` 基础上追加：

```json
{
  "ok": true,
  "time": 1790000000000,
  "protocol": 2,
  "version": "1.3.0",
  "capabilities": ["chat", "comfy"]
}
```

### 6.2 `GET /api/comfy/workflows`

```json
{
  "comfy": { "state": "running", "detail": "" },
  "workflows": [
    {
      "filename": "图像编辑/Krea2 动漫转真人.json",
      "name": "Krea2 动漫转真人",
      "folder": "图像编辑",
      "kind": "image",
      "models": ["krea2.safetensors"],
      "promptMode": "simple",
      "hasNegative": true,
      "requiresMedia": true,
      "mediaTargets": [
        {
          "nodeId": "3",
          "inputName": "image",
          "title": "参考图",
          "kind": "image",
          "label": "参考图 #3"
        }
      ],
      "supportsResolution": true,
      "resolution": {
        "multiple": 64,
        "currentWidth": 1024,
        "currentHeight": 1024,
        "currentRatio": "1:1",
        "currentMegapixels": 1.0
      },
      "outputs": ["image"],
      "runnable": true,
      "runNote": null
    }
  ]
}
```

字段来源：

- `comfy.state/detail`：`AppState.comfy.status()`；`state` 取值 `idle / starting / running / stopping / stopped / error / external`。`running` 与 `external` 都视为可用，`starting/stopping` 显示过渡态。
- `filename/name/folder/kind/models/mediaTargets/outputs/runnable/runNote`：`local_workflows::scan(settings.comfyui.portable_path)` 的 `LocalWorkflow`。
- `promptMode`：有主正向提示词且非结构化为 `simple`；主提示词为结构化模板为 `structured`；没有可写提示词为 `none`。
- `hasNegative`：`LocalWorkflow::negative_prompt().is_some()`。
- `supportsResolution`：`resolution_targets` 非空；`resolution` 取第一个 target 的 `multiple/currentWidth/currentHeight/currentRatio/currentMegapixels`。
- `label`：`MediaTarget::label()`。
- `runnable=false` 时 `runNote` 必填（例如“素材在复合节点内部，当前不能自动填充”）。

### 6.3 `POST /api/comfy/runs`

请求：

```json
{
  "conversationId": null,
  "filename": "图像编辑/Krea2 动漫转真人.json",
  "prompt": "少女站在雨夜街头",
  "negativePrompt": "模糊，低质",
  "aspectRatio": "1:1",
  "megapixels": 1.0,
  "attachmentIds": ["att-1"],
  "media": [{ "attachmentId": "att-1", "slot": "3" }]
}
```

- `conversationId` 为空时新建会话（标题由现有自动标题逻辑生成），响应返回新 id。
- `conversationId` 为空且 `attachmentIds` 非空时返回 400：附件必须归属于某个会话。手机端在首次上传素材或提交时先调用现有 `POST /api/conversations` 创建会话，再上传、再运行，因此实际请求总会带 `conversationId`。
- `slot` 使用素材节点的 `nodeId`；不填由桌面端按图片/视频类型自动匹配。
- `attachmentIds` 中的图片会随本次运行挂到新创建的用户消息；`media` 只能引用这些附件或该会话已有附件。
- 请求体映射到现有 `WorkflowRunInput`，随后调用共享的工作流启动函数（见 7.1）。

响应：

```json
{ "runId": "uuid", "conversationId": "uuid" }
```

### 6.4 运行事件与取消（复用）

- `GET /api/runs/:id/events?since=N`：返回 `{ events, finished, next }`，事件为 `ChatEvent` 序列化结果（`{"type":"generation",...}`）。
- 手机关注的事件：
  - `status {message}`：启动 ComfyUI、连接 MCP、准备运行等阶段文案。
  - `generation {phase, promptId, elapsedMs, queuePosition}`：`phase` 为 `queued / running / done`。
  - `artifact {attachments}`：结果附件（可用于提前出缩略图）。
  - `done {assistantMessage, conversation}`、`error {message, assistantMessage?, conversation}`、`cancelled {...}`：终态。
  - `approvalRequested / approvalResolved`：聊天时的工具审批。
- `POST /api/runs/:id/cancel`：调用现有 `AppState::cancel_run`，工作流运行复用同一取消令牌。
- 工作流运行的事件通过现有 `RemoteManager::push_event` 写入，轮询游标 `since` 与聊天一致。

### 6.5 `POST /api/conversations/:id/attachments`

- 请求体：原始图片二进制。
- 请求头：`Content-Type: image/png|image/jpeg|image/webp|image/gif`，`X-Filename: <URL 编码文件名>`。
- 处理：`AttachmentManager::save_bytes` + `Db::insert_attachment(conversation_id, None, ...)`。
- 响应：附件 JSON（与桌面 `Attachment` 结构一致，含 `id/name/mime/kind/size/width/height`）。
- 限制：图片 ≤ 20MB；该路由请求体上限 25MB（其他路由仍为 1MB）。非图片返回 400。
- 用途：工作流参考图、聊天发图。上传后由后续运行/消息把附件挂到具体消息。

### 6.6 `POST /api/conversations/:id/messages`（扩展）

请求体追加可选字段：

```json
{ "content": "看看这张图", "attachmentIds": ["att-1"] }
```

`attachmentIds` 映射到现有 `SendMessageInput.attachment_ids`，其余行为不变。

## 7. 桌面端改动

### 7.1 工作流启动函数复用

在 `src-tauri/src/commands/workflows.rs` 中抽出：

```rust
pub fn launch_workflow_input(
    app: AppState,
    input: WorkflowRunInput,
    emit: EventEmitter,
) -> AppResult<RunStart>
```

内部复用现有 `prepare_workflow_run` + `launch_workflow_run`。Tauri 命令 `run_workflow_from_card` 只负责把 `Channel<ChatEvent>` 包装成 `EventEmitter` 后调用该函数；HTTP 路由用远程 emitter：

```rust
let emitter: EventEmitter = Arc::new(move |event| {
    manager().push_event(&run_id, &event);
    true
});
```

不改变现有桌面行为。

### 7.2 新路由与上传

- `src-tauri/src/remote.rs`：在 `route()` 中挂载三个新接口；上传路由单独放宽 body 上限；错误映射沿用 `HttpError`。
- 新增 `src-tauri/src/remote_comfy.rs`：
  - `workflows(app) -> Value`：扫描工作流并映射为 6.2 的 DTO；组装 `comfy` 状态。
  - `start_run(app, body) -> (runId, conversationId)`：解析、校验、必要时建会话，调用 `launch_workflow_input`。
  - `upload(app, conversation_id, content_type, filename, bytes) -> Attachment`：保存并入库。
- 上传解析：现有 `read_request` 读取 `Content-Length` 后一次性读入内存。改为按 path 传入上限（`/api/conversations/:id/attachments` 为 25MB，其余 1MB），超限返回 413 + `{"error":"请求体过大"}`，不再直接断开连接。
- 文件名安全：只保留 basename，`AttachmentManager` 内部使用 UUID 命名，拒绝路径分隔符。

### 7.3 二维码与版本

- `src/components/remote/RemotePairDialog.tsx`：`pairUrl` 追加 `v=2&cap=chat,comfy&name=<encodeURIComponent(deviceName)>`。
- `RemoteStatus` 增加只读字段 `deviceName`（Rust 里取 `COMPUTERNAME`，回退 `HOSTNAME`，再回退 `Aico`），前端用它生成二维码与连接名称。
- 版本升到 **1.3.0**：`src-tauri/Cargo.toml`、`package.json`、`src-tauri/tauri.conf.json`。
- 不改远程服务的启停策略与隧道实现。

### 7.4 桌面端测试

- 新路由未带 session 返回 401。
- 工作流列表字段映射（含不可运行原因、结构化提示词、素材槽）。
- 运行请求校验：未知工作流、缺少必需素材、附件不属于会话、非法分辨率。
- 上传：超 25MB 拒绝、非图片拒绝、成功入库并可被运行引用。
- `/api/status` 含 protocol/version/capabilities。
- 现有 `cargo test` 全绿。

## 8. 安卓端设计

### 8.1 工程

- 目录：`D:\Auteur\Aico-Android`。
- 包名 `com.aico.mobile`，应用名 **Aico**，versionName `0.1.0`，versionCode `1`。
- minSdk 26，compileSdk/targetSdk 35，Kotlin 2.0，AGP 8.9，Gradle 8.11，JDK 21。
- 依赖：OkHttp、kotlinx-serialization-json、Coil 3、CameraX（camera2 + lifecycle + view）、ZXing core、Media3 ExoPlayer、Navigation Compose、DataStore Preferences、lifecycle-runtime-compose（session 加密使用 Android Keystore + AES-GCM 自行实现）。
- 单模块，按职责分包：

```
data/api      AicoClient、Bearer 拦截器、ApiError、错误映射
data/dto      DTO（camelCase，忽略未知字段）
data/store    ConnectionStore（DataStore JSON）、SecureSession（Keystore AES-GCM）
util          PairQrParser、BaseUrls、Resolution、MediaSaver、ShareUtil
AppGraph      连接状态、当前会话、选中工作流
ui/scan       ScanScreen、QrAnalyzer（CameraX + ZXing）
ui/pair       PairScreen、ConnectionsScreen
ui/comfy      WorkflowListScreen、RunScreen、ResultViewer
ui/chat       ConversationListScreen、ChatScreen
ui/settings   SettingsScreen
ui/theme      Aico 深色 token
```

页面直接调用 `ActiveSession.client`，运行/消息轮询在页面生命周期内完成；不为每个接口额外包一层 repository。

### 8.2 页面

**配对 / 连接**

- 首启全屏：品牌、说明、「扫码连接电脑上的 Aico」、手动输入入口。
- 扫码页：CameraX 预览 + 取景框 + 手电筒；识别后解析 URL；失败提示“不是 Aico 二维码”。
- 手动输入：baseUrl（默认补 `http://`，缺省端口 4318）+ 8 位配对码。
- 配对中显示进度；成功写入连接并进入首页。
- 连接列表：名称、LAN/公网标签、地址；切换、删除、重新扫码。
- 全局 401 横幅：「连接已过期，请重新扫码」。

**生成（工作流列表）**

- 顶部 Aico/ComfyUI 状态条：`运行中 / 未启动 / 错误 / 外部实例`，可刷新。
- 搜索框；按 `folder` 分组；卡片显示名称、标签（需素材、可调分辨率、结构化提示词）、模型名。
- 不可运行卡片置灰并显示 `runNote`。
- 顶部刷新按钮（v1 不做下拉刷新）；空态引导到桌面端配置 ComfyUI 路径。

**运行页**

- 提示词、负面提示词：`simple` 可编辑；`structured` 只读说明“此工作流沿用保存的提示词”；`none` 隐藏。
- 素材槽：按 `mediaTargets` 生成卡片；图片用系统 Photo Picker（无需存储权限）选择，上传前本地校验 ≤20MB 且为图片，显示上传进度、缩略图、删除；视频槽显示“视频素材请在桌面端运行”。
- 分辨率：比例 chips（1:1、4:3、3:2、16:9、9:16、2:3、3:4）+ 像素档（0.5、1、2，含当前值）+ 计算出的 W×H（按 `multiple` 取整）。
- 运行按钮：校验必需素材；有素材未上传完成时禁用。
- 运行中：阶段条（启动 ComfyUI → 连接 MCP → 排队 → 生成中 → 完成）、排队位次、计时、取消按钮；结果缩略图随 `artifact` 出现。
- 结果：图片网格 → 全屏查看；保存到相册（MediaStore，Android 10+ 无需权限，8~9 用 `WRITE_EXTERNAL_STORAGE`）；分享（FileProvider）；再次运行（保留表单）。视频用 Media3 播放，可保存/分享。
- 错误卡片：显示服务端中文原因，可重试。

**对话**

- 会话列表：新建、搜索、最近消息摘要、时间；工作流结果会话也在列表内。
- 聊天页：消息流支持文本、图片、视频、生成进度、工具审批卡片；`delta` 流式文本；发送文本 + 最多 4 张图（先按 6.5 上传，再按 6.6 带 `attachmentIds`）。
- 审批：同意/拒绝 → `POST /api/approvals/:id`；取消运行 → `POST /api/runs/:id/cancel`。
- 附件点击进入查看器；长按复制文本。
- 运行结束后刷新会话消息，保证与桌面一致。

**设置**

- 当前连接、切换连接、重新扫码、删除；协议版本、App 版本；帮助文案：电脑端 Aico → 设置 → 远程访问 → 开启 → 手机扫码。
- 深色主题固定，不提供主题切换。

### 8.3 状态与轮询

- `ConnectionRepository` 持有 `StateFlow<ConnectionState>`；OkHttp 拦截器为每个请求加 `Authorization: Bearer <session>`；收到 401 时发出全局事件。
- 工作流提交前先确保会话存在：用户首次选择素材或点运行时调用 `POST /api/conversations` 建会话并缓存 id，后续上传、运行、结果查询都复用它；再次运行沿用同一会话。
- 运行页与聊天页在 `repeatOnLifecycle(RESUMED)` 内轮询：1.2s 拉取 `/api/runs/:id/events?since=next`；网络错误指数退避到 5s；`finished=true` 停止；离开页面或切后台自动暂停。
- 聊天页可见时每 3s 刷新消息；运行中结合事件流。
- App 每次只跟踪一个工作流运行；再次提交前允许取消或等待。桌面端可同时排队多个任务。
- 进程被杀后不恢复轮询；任务仍在 Aico 执行，重新打开会话可见结果。

### 8.4 网络与媒体

- OkHttp：连接超时 5s，读超时 120s（覆盖 20MB 上传与视频下载）；不跟随跨 host 重定向。
- baseUrl 归一化：补协议、去尾部 `/`、缺省端口 4318；仅允许 `http/https`。
- 上传：原始 `RequestBody` + `X-Filename`（URL 编码）+ 正确 Content-Type；客户端先拒绝 >20MB 或非图片。
- 图片加载：Coil 3 的 `ImageRequest` 附加 `Authorization: Bearer <session>` 头。
- 视频：Media3 `DefaultHttpDataSource.Factory` 设置 `Authorization` 头；不使用 `?session=` 以避免 URL 泄露。
- 明文流量：`network_security_config` 允许 cleartext（局域网 IP 不固定），HTTPS 仍优先；界面对 LAN 连接标注“局域网明文，仅信任你的 Wi-Fi”。

### 8.5 存储与安全

- 连接列表：DataStore Preferences 存 JSON（id、name、baseUrl、mode、lastUsedAt）。
- session：每条连接独立，用 Android Keystore AES-GCM 加密后存 SharedPreferences；密钥不可导出。
- 不记录配对码、session、请求体到日志；崩溃日志不含敏感字段。
- 分享结果通过 FileProvider 临时授权，不暴露附件目录。
- 权限：`CAMERA`（扫码）、`INTERNET`、`POST_NOTIFICATIONS` 不申请（本期无通知）、Android 9 及以下才申请存储写权限。

### 8.6 视觉

- 直接用 Aico 桌面现有的深色 token（取自 `src/index.css`）：背景 `#121213`、卡片 `#1C1C1E`、浮层 `#222224`、描边 `#2C2C2F`、主文字 `#F5F5F7`、次要 `#98989E`、危险 `#EB6A6A`、成功 `#6EBE96`、警告 `#D6A64E`、开关蓝 `#0091FF`；卡片圆角 16dp。
- 系统字体；底部导航（生成 / 对话 / 设置）；手机端重排，不缩放桌面布局；中文文案，风格与 Aico 一致。
- 启动图标使用 Aico 现有图标资源生成自适应图标。

## 9. 错误处理

| 场景 | 表现与处理 |
|---|---|
| Aico 未开远程 / 不同 Wi-Fi / 隧道失联 | 连接卡片三步自查：同一网络、桌面已开启远程、隧道状态；可重试 |
| 401 session 过期 | 全局横幅“请重新扫码”，保留历史 |
| `protocol < 2` | 生成页禁用，提示升级 Aico 桌面端 |
| ComfyUI 未配置/启动失败/MCP 异常 | 展示服务端中文错误 + “请在电脑上检查” |
| 工作流不可运行 | 列表置灰，展示 `runNote` |
| 缺素材/类型不符 | 运行前本地校验，禁止提交 |
| 上传超限/非图片 | 本地拦截，提示大小与格式 |
| 运行失败/取消 | 结果卡片显示原因，可重试 |
| 轮询失败 | 指数退避；顶部连接状态变黄；恢复后按 `since` 续传 |
| App 被杀/切后台 | 任务在 Aico 继续；回前台刷新会话与结果 |

## 10. 测试与验收

**桌面端**

1. `cargo test`：新增路由鉴权、列表映射、运行校验、上传限制、status 扩展；现有测试不回归。
2. 启动 Aico 开发版，开启远程，用 curl 脚本跑通：配对 → 工作流列表 → 上传图片 → 提交运行 → 轮询事件 → 取回附件 → 取消。
3. 校验未授权访问新接口全部 401。

**安卓端**

1. 单元测试：二维码解析（v2、旧版、非法 URL、缺 token）、baseUrl 归一化、DTO 反序列化（忽略未知字段）、比例/像素→W×H 计算、事件映射。
2. 构建：`assembleDebug` 与自签名 `assembleRelease`，lint 无错误；APK 可安装。
3. 端到端（模拟器 Android 35）：用 `10.0.2.2:4318` 手动连接，跑通工作流列表 → 文生图 → 进度 → 结果保存/分享 → 图生图上传 → 聊天文本/图片 → 401 重扫提示。
4. 扫码：二维码解析由单测覆盖；模拟器无法可靠模拟电脑屏幕扫码，扫码实机体验由用户在真机上验证。
5. 验收清单：
   - 扫码（真机）或手动连接成功，连接列表可切换。
   - 工作流列表与桌面一致性（数量、不可运行原因）。
   - 文生图完整阶段与排队位次显示正确。
   - 结果图可保存相册、分享。
   - 参考图上传后可成功运行。
   - 聊天收发文本/图片，工具审批可处理。
   - 关闭电脑远程后出现可理解的错误提示。
   - 401 后重扫可恢复。

## 11. 交付

- Aico 桌面端：1.3.0 源码改动 + 安装包（NSIS 流程不变）。
- 安卓端：完整工程 + `debug.apk` + 自签名 `release.apk` + 安装说明。
- 工具链安装位置：JDK 21 与 Android SDK 装在 `D:\Android` 下，工程通过 `local.properties` 指向；签名 keystore 放 `D:\Android\keys`，不进仓库。
- 设计文档：本文件。

## 12. 风险与规避

| 风险 | 规避 |
|---|---|
| 桌面手写 HTTP 服务一次连接只处理一个请求 | 手机只做短轮询，不复用长连接；上传单次完成 |
| 25MB 上传在内存中解析 | 仅图片、上限 20MB；服务端先校验 Content-Length |
| 模拟器无法验证扫码 | 扫码解析单测 + 真机自测说明；其余流程模拟器验证 |
| 依赖下载慢/失败 | 已验证 Google Maven、Maven Central、Gradle 可达；失败时切阿里云镜像 |
| Aico 每次启动远程默认关闭 | 保持现状；设置页与错误卡片明确引导 |
| 工作流能力受桌面运行弹窗限制 | 明确非目标；后续如需节点参数再扩展接口 |

## 13. 后续（非本期）

- 完成通知/前台服务。
- 视频参考素材上传。
- Aico 图库浏览与下载。
- 工作流收藏、最近使用、按模型筛选。
- 深链/系统分享入口（分享图片直接进入参考图运行）。
