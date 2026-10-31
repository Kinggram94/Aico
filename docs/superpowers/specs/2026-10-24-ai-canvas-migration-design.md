# Auteur 原生模块化移植 AI-Canvas 设计规格

- 日期：2026-10-24
- 源项目：`D:\Auteur\AI-Canvas-tauri-0.10.15`
- 目标项目：`D:\Auteur\Auteur-tauri`
- 状态：设计规格已于 2026-10-24 确认
- 使用场景：个人或组织内部使用

## 1. 产品目标

Auteur 是本地优先的 AI 创作工作台，覆盖：

- 小说、大纲、剧本与其他长文档创作。
- 图像、视频与写真提示词生成和优化。
- 结构化分镜、逐镜提示词和参考素材管理。
- 本地 ComfyUI 图片、视频及后续音频工作流执行。
- 无限画布组织创作资料、生成节点与结果。
- 资产沉淀、项目归档和跨创作任务复用。
- 可启用的多 Agent、子智能体、任务中心与 MCP 控制。

默认界面保持 Codex/macOS 式简约，平台能力通过右侧 Dock、上下文面板和高级设置渐进展开，不把主界面变成 Agent 控制台。

## 2. 已确认决策

1. 采用原生模块化移植，不嵌入完整 AI-Canvas 前端。
2. 新画布以高层创作节点为主，原版 ComfyUI 保留为高级编辑器。
3. 保留 Auteur 的 Tauri 壳、React 18、SQLite、现有数据与应用标识 `com.koder.desktop`。
4. 不迁移到 AI-Canvas 的 IndexedDB，不建立第二套资产库。
5. 默认画布允许不绑定项目；删除节点不删除资产；生成结果自动进入资产库。
6. 多 Agent、子智能体和任务中心纳入移植范围，但在画布与 ComfyUI 闭环之后接入。
7. 产品不局限于视频，文档、写真和图片创作与视频共用创作、资产和画布基础能力。
8. AI-Canvas 的许可证、版权、来源和作者标识必须保留。

## 3. 范围

### 3.1 本期范围

- React Flow 无限画布及项目级持久化。
- 文本、文档、提示词、分镜、图片、视频、音频、笔记和分组节点。
- 节点选择、连线、框选、复制粘贴、拖放、撤销重做、分组、吸附、缩放、小地图和自动保存。
- 提示词引用、预设、工作流绑定和生成参数。
- ComfyUI 图片/视频执行、进度、取消、恢复、输出保存与资产入库。
- 小说、剧本、写真和分镜创作流程。
- 资产中心与 ComfyUI 输出图库整合。
- Agent Runtime、工具注册、权限、子智能体、任务中心和外部 MCP 控制。
- 全应用统一视觉和交互。

### 3.2 非目标

- 首版不实现 ComfyUI 底层计算图的完整可视化编辑器。
- 不迁移 AI-Canvas 的吉祥物、在线模型市场、导演台、Blender、插件运行时和短剧专属业务。
- 不为了画布升级 React 19，不引入 Konva、Three 或 GSAP。
- 不在首阶段重写现有聊天；新 Agent Runtime 达到对等后再统一切换。
- 不在首版建立逐节点关系型画布数据库或第二套媒体文件存储。
- 不自动重复提交恢复中的付费或高成本生成任务。

## 4. 目标架构

```text
Auteur App Shell
├── Creation 创作工作区
│   ├── Document / Novel / Script
│   ├── Prompt / Portrait / Storyboard
│   └── Skill 与创作配方
├── Canvas 无限画布
│   ├── Canvas Store
│   ├── React Flow Renderer
│   ├── Node Extensions
│   └── Canvas Repository
├── Assets 资产中心
│   ├── Asset / Attachment / Gallery
│   └── Asset Adapter
├── ComfyUI Runtime
│   ├── Workflow Adapter
│   ├── Generation Task Adapter
│   ├── Progress / Recovery
│   └── Advanced Editor Bridge
├── Agent Platform
│   ├── Agent Runtime / Tool Registry / Policy
│   ├── SubAgent / Context / AgentTask
│   └── MCP Control
└── Auteur Rust / SQLite / Provider / Connector / Files
```

### 4.1 依赖方向

- UI 依赖领域 Store 和 Service 接口，不直接依赖 Rust 数据结构。
- Canvas 不直接实现 Provider、MCP 或文件读写。
- Agent 通过 Tool Registry 调用画布、资产和工作流服务，不绕过权限与项目校验。
- ComfyUI Adapter 复用 Auteur Rust 执行与文件能力，AI-Canvas 提供图变换、输出解析和恢复语义。
- 资产 ID 是画布、Agent、对话与项目之间共享媒体的身份，不共享绝对路径作为公共协议。

### 4.2 路由与替换点

- 保留 `SectionView` 现有路由分发，初始继续使用内部 `connectors` 路由 ID。
- 以新 React 工作区替换 `CanvasWorkspace` 中的原生 ComfyUI 子 WebView。
- `useComfyEmbeddedCanvas` 退出主画布路径。
- 独立 ComfyUI 窗口保留为高级编辑器，后续接入双格式工作流回存。
- 画布文档浏览与编辑不依赖 ComfyUI 在线，只有执行和节点声明查询需要连接。

## 5. 源码提取与适配边界

### 5.1 画布核心

| 源模块 | 提取内容 | 目标适配 |
|---|---|---|
| `src/components/Canvas.tsx` | React Flow 装配与核心交互 | 拆成容器、渲染器、工具栏、菜单和 Hook |
| `src/store/store.nodes.ts` | 节点、边、选择和连线 CRUD | 独立 Canvas Store，剥离业务分支 |
| `src/store/store.history.ts` | 图快照撤销与重做 | 文件副作用通过可选 Adapter |
| `src/store/store.groups.ts` | 分组、折叠、成员关系 | 去除剧集与目录联动 |
| `src/store/store.clipboard.ts` | 内部复制、外部粘贴、拖放 | 媒体处理接 Auteur Asset API |
| `src/hooks/useNodeSnap.ts` | 边、中线和等间距吸附 | 保留算法，替换 Store 类型 |
| `src/hooks/useKeyboardShortcuts.ts` | 画布快捷键 | 与 Auteur 全局快捷键统一 |
| `src/hooks/useNodeCreation.ts` | 文件拖入和节点创建 | 调用 Auteur 导入接口 |
| `src/hooks/useCanvasViewportPreferences.ts` | 缩放、锁定、自适应 | 使用本机视口偏好存储 |
| `src/utils/canvasRenderProjection.ts` | 渲染投影与缓存 | 性能阶段接入 |
| `src/components/noteNodes`、`useCanvasDrawing` | 笔记与绘图 | 可选画布扩展包 |

不得直接复制完整 `useAppStore`。目标 Canvas Store 只包含 nodes、edges、groups、clipboard、history、viewport 和最小 UI 状态。

### 5.2 ComfyUI 与媒体

提取：

- `comfyWorkflowService`：提示词、媒体、尺寸、帧率、时长和种子注入。
- `comfyPolling`、`comfyOutputs`：结果轮询、失败识别与媒体输出解析。
- `comfyProgress`：WebSocket 节点进度和降级。
- `pollManager`：断点续查、交付恢复和任务清理。
- `comfyUIWindowService`：IO 识别与高级编辑器回存。
- 视频封面、播放器、输出历史和恢复状态展示。

保留并复用 Auteur：

- Connector 生命周期与 `ensure_ready`。
- Rust MCP Client 和本地工作流扫描。
- 附件下载、媒体校验、缩略图和文件持久化。
- SQLite 资产、项目、对话和图库记录。
- ComfyUI output 目录扫描与去重导入。

职责划分：AI-Canvas 的纯图变换尽量保持为可测试函数；Auteur Rust 继续负责执行、取消、文件与本地数据。

### 5.3 提示词、文档与分镜

提取：

- `MentionEditor`、`MentionPicker`：引用胶囊、搜索、预览与编辑器历史。
- `PromptPanel`：提示词、负面词、工作流、输入映射与参数。
- `store.presets.ts`：预设和快捷指令。
- `shotlistService`：剧本来源与分镜创建。
- 分镜节点、稳定镜头 ID、逐镜媒体绑定和制作提示词组装。
- 输出历史与应用指定结果。

保留 Auteur：

- Provider API、对话历史与提示词卡。
- 模型手册、559 条模块库、自定义 Skill 和导入编辑能力。
- 现有提示词、剧本、分镜、图片、视频和音频资产。

绑定资产后的文档正文以资产为唯一权威，节点只保存引用；未绑定节点可持有本地正文。分镜资产保存结构化镜头 JSON，普通文本视图与画布节点读取同一份内容。

Skill 按创作模式提供默认配方，高级用户可在上下文中调整；管理、导入和编辑收进设置。每轮只注入选中的必要内容，大型模块库按条目检索，不将整库展开到系统提示词。

### 5.4 Agent 平台

提取：

- `agentRuntime`：模型—工具多轮循环。
- `toolRegistry`、`policyEngine`：Schema、Effect、权限和审批。
- `agentTaskService`、`agentTaskControl`：后台任务、暂停、取消与恢复。
- `subAgentService`：只读领域子智能体。
- `contextManager`、`contextCompressionService`：上下文预算。
- 任务中心、时间线和审批 UI。
- 画布、资产、工作流和分镜工具。
- MCP 工具映射与审计。

适配：

- Provider 通过 Auteur Adapter 调用，不迁移 AI-Canvas 的厂商配置。
- AgentTask 与步骤存 SQLite。
- 子智能体默认只读，只访问用户明确授权的项目、文档和资产。
- 新 Runtime 与旧聊天并存仅作为迁移期状态；功能对等后切换并移除重复路径。
- MCP 默认采用协作审批模式，自主模式需要显式开启。

MCP 方向保持分离：

```text
Auteur → ComfyUI MCP：沿用现有 Rust Client 执行工作流。
外部 MCP → Auteur：通过新 MCP Control 调用受权限约束的 Auteur 工具。
```

## 6. 数据模型

### 6.1 画布文档

新增 `canvas_documents`：

| 字段 | 说明 |
|---|---|
| `id` | 画布 UUID |
| `project_id` | 可空项目外键 |
| `title` | 名称 |
| `schema_version` | 文档格式版本 |
| `revision` | 持久化内容版本 |
| `document_json` | nodes、edges、groups 完整快照 |
| `preview_path` | 可选缩略图 |
| `created_at`、`updated_at` | 时间信息 |

```ts
interface CanvasDocument {
  schemaVersion: 1;
  id: string;
  projectId: string | null;
  title: string;
  revision: number;
  nodes: CanvasNode[];
  edges: CanvasEdge[];
  groups: CanvasGroup[];
}
```

节点类型包括 `text`、`document`、`prompt`、`shotlist`、`image`、`video`、`audio`、`note` 和 `group`。

节点公共数据：

```ts
interface CanvasNodeData {
  title: string;
  role: "source" | "generation";
  body?: string;
  prompt?: string;
  negativePrompt?: string;
  assetIds: string[];
  activeAssetId?: string;
  workflow?: WorkflowBinding;
  parameters?: GenerationParameters;
}
```

- 图片、视频和音频保存资产 ID，不保存 Blob 或第二份文件。
- `assetIds + activeAssetId` 表示输出历史与当前使用结果。
- 连线表示创作引用，不冒充 ComfyUI 的 MODEL、LATENT 等底层类型端口。
- 绑定资产后，正文以资产为准；未绑定时才使用节点本地正文。

### 6.2 文档与分镜

```ts
interface DocumentData {
  kind: "novel" | "script" | "outline" | "markdown";
  assetId?: string;
  content?: string;
}

interface ShotRow {
  id: string;
  index: number;
  duration?: number;
  shotType?: string;
  cameraMovement?: string;
  visual: string;
  dialogue?: string;
  audio?: string;
  prompt?: string;
  referenceAssetIds: string[];
  imageAssetId?: string;
  videoAssetId?: string;
}
```

首版复用现有 `script` 与 `storyboard` 资产记录，通过既有 tags 标识 `document:novel`、`document:outline` 等文档分类，不建立平行文档库。稳定 `shotId` 不随排序变化，镜头重排只改变 `index`。

### 6.3 工作流绑定

```ts
interface WorkflowBinding {
  workflowKey: string;
  connectorId: string;
  inputMap: {
    prompt?: string;
    negativePrompt?: string;
    media: Record<string, string>;
  };
  inputValues: Record<string, unknown>;
}

interface GenerationParameters {
  aspectRatio?: string;
  megapixels?: number;
  width?: number;
  height?: number;
  fps?: number;
  duration?: number;
  frames?: number;
  seed?: number;
}
```

- 工作流正文由现有工作流库管理，节点不复制整份 API Graph。
- API JSON 用于执行，UI JSON 用于高级编辑器，两者不可混用。
- `/object_info` 用于字段、范围和 combo 校验。
- 连线类型输入不得被标量参数覆盖。
- 提示词引用使用 `@{id:label}`，ID 为身份，label 只用于展示。
- 显式 `@` 输入优先，生成前可查看实际输入。

### 6.4 生成任务

新增 `canvas_tasks`，记录：

- 任务、画布、节点和 `generationId`。
- Connector、工作流和可空 `prompt_id`。
- 不含凭据的请求快照。
- preparing、queued、running、succeeded、failed、paused 状态。
- submitted、recovery_state、output_asset_ids 和脱敏 error_code。
- 创建与更新时间。

提交前创建任务，取得 `prompt_id` 后更新。重启只恢复查询、下载或回写，不自动重新提交。

### 6.5 资产引用索引

新增派生表 `canvas_asset_refs`：

- `canvas_id`
- `node_id`
- `asset_id`
- `usage`
- 组合唯一约束

该表不是内容权威，在画布文档保存的同一事务中重建当前画布的引用投影，用于资产删除检查、反向定位与引用计数。

### 6.6 Agent 数据

新增：

- `agent_tasks`：任务、模式、项目、会话、预算与状态。
- `agent_steps`：模型、工具、审批与结果摘要。
- `subagent_profiles`：领域、读取范围和预算。
- `agent_packages`：可选复合 Agent 包及版本。

任务中心通过统一 `TaskView` 投影 AgentTask、SubAgentTask 和 CanvasGenerationTask，不强迫不同执行语义共用一张表。

### 6.7 历史、保存与视口

- 撤销快照只包含 nodes、edges、groups，内存最多 50 步。
- 选择、悬停、缩放和进度不进入撤销历史。
- 内容变化后 2 秒防抖保存；页面切换、项目切换与关闭前 flush。
- revision 仅由持久化内容变化递增。
- 视口按 canvasId 保存本机偏好，不进入撤销和项目导出。
- 结果写回校验 canvasId、nodeId、generationId 和 taskId；无关节点移动不使结果失效。

### 6.8 迁移

- 使用下一个顺序 SQLite schema 版本进行增量迁移。
- 不删除或重命名现有表，不清空配置，不改变应用标识。
- 迁移前创建可恢复备份。
- 旧剧本和分镜资产保持原 ID，按既有格式读取。
- 不自动导入 AI-Canvas 的 IndexedDB 项目；如需导入，另做显式导入功能。

## 7. UI 与交互设计

### 7.1 应用框架

主导航：

```text
创作
画布
资产
项目
────
ComfyUI 状态
设置
```

- 侧栏默认约 232px，可折叠至 64px。
- 项目切换位于侧栏顶部。
- Agent、Skill 和 Connector 不占一级导航。
- 任务中心从右上角打开右侧 Dock。
- 默认浅色，支持深色和跟随系统。
- 使用现有 Radix、Tailwind、Lucide 与设计 token。
- 主圆角 10px，控件 6–8px；优先分隔线，减少阴影和卡片嵌套。
- 动效 120–180ms，支持减少动态效果。

### 7.2 创作工作区

对话创作包含：

- 创作、小说、剧本、分镜、提示词和写真模式。
- 当前项目、模型与 Skill 配方。
- 对话与结构化成果。
- `@` 资产引用、`/` Skill 选择和执行开关。
- 成果操作：保存资产、发送到画布、继续优化、选择工作流生成。

文档创作包含：

- 中央文档编辑器。
- 可收起的右侧 AI 助手。
- 保存、版本、发送到画布和生成提示词。
- 分镜使用结构化表格，不要求从 Markdown 复制镜头。

### 7.3 无限画布

- 顶栏：画布名称、保存状态、撤销重做、ComfyUI 状态和高级编辑器。
- 左侧轻量工具栏：选择、文本、文档、媒体、分镜和笔记。
- 中央无限画布。
- 右侧检查器：节点内容、提示词、引用、工作流和参数。
- 底部悬浮工具：网格、连线、分组、对齐、缩放和锁定。
- 小地图位于右下角，检查器打开时自动避让。
- Agent 与检查器共用右侧 Dock，避免多层浮窗。
- 生成状态显示在节点内部，不用阻断式弹窗。

### 7.4 资产中心

- 页签：已收藏、ComfyUI 输出。
- 筛选：类型、项目、模型/工作流、时间与关键词。
- 内容区：图片/视频网格或文档列表。
- 右侧检查器：预览、提示词、生成参数、来源、引用和项目。
- 操作：发送到画布、用于参考、绑定镜头、打开原文件和归档。

### 7.5 Agent 与任务中心

- 右上角仅在有活动时强调任务数量。
- Dock 分为运行中、等待审批和历史。
- 媒体任务定位画布节点，文本任务定位会话或文档。
- 子智能体显示为父任务下的步骤，不占一级页面。
- Agent 目录、子智能体、权限与 MCP 位于设置 → Agent 平台。

## 8. 错误处理与恢复

- ComfyUI 离线不阻止画布编辑，只在执行时提示连接。
- 工作流缺失节点、模型、输入槽或非法参数在提交前给出具体错误。
- 提交响应丢失且未取得 prompt_id 时标记人工核对，不自动重投。
- history 查询中断保留原任务并允许继续查询。
- 远端完成但下载或回写失败时只重试交付，不重新生成。
- 项目或节点已删除时保留产物资产和任务记录，不写入其他节点。
- 节点删除默认不删除资产；资产删除存在画布引用时明确提示。
- 项目删除必须列出关联画布、文档和资产的处理范围并经用户确认，不后台静默级联删除。
- 保存失败保留当前画布和未保存状态，不切换项目或关闭文档。
- Agent 重启后未完成任务恢复为 paused，不自动继续写入或生成。
- 子智能体失败不阻断父任务已有结果，父任务可重试或降级。

## 9. 安全与许可

- API Key 与 MCP 令牌不进入画布文档、任务快照、消息、日志或导出文件。
- 不为了本地 ComfyUI 放宽 Tauri CSP、路径校验或通用网络权限。
- MCP 工具继续使用 Schema 和 Effect 权限分类。
- 读操作可自动执行；画布写、资产写、文件写、永久删除和媒体生成默认需要审批。
- 自主模式必须显式开启，user_choice 始终等待用户。
- 子智能体只读，不继承父任务的写入权限。
- 外部网页、文档、Skill 和 MCP 输入均视为不可信，不得提升权限。
- AI-Canvas 采用源码可用许可证，不按 OSI 开源处理。
- 当前仅内部使用；保留 LICENSE、版权、来源和作者标识。
- 若未来公开商业分发、收费交付或白标授权，须先取得版权方书面授权并重新审查范围。

## 10. 分阶段交付

### 阶段 0：基线与保护

- 建立版本控制和回滚检查点。
- 备份 SQLite 与配置。
- 记录当前构建和核心链路基线。
- 统一前后端 Role 定义来源。
- 加入 AI-Canvas 许可证与来源说明。

### 阶段 1：画布闭环

- 新增 `@xyflow/react`，保持 React 18。
- 建立 Canvas Store、文档类型、SQLite repository 和引用索引。
- 完成基础节点、连线、分组、复制、撤销、拖放、缩放与自动保存。
- 替换主窗口子 WebView。
- 应用 Auteur 主题。

验收：重启后节点、位置、分组、正文和资产引用完整恢复。

### 阶段 2：ComfyUI 图片与视频

- 工作流选择、输入映射、提示词与媒体注入。
- 提交、进度、取消、history、下载与资产入库。
- 断点续查、输出历史与高级编辑器入口。

验收：文生图、图生图、文/图生视频、失败恢复和重启续查可用。

### 阶段 3：创作、Skill 与分镜

- 文档、写真、剧本和分镜节点。
- 引用编辑器、提示词预设与创作配方。
- 文档编辑器和结构化分镜。
- 资产生成参数、来源和反向定位。

验收：创意 → 剧本 → 分镜 → 逐镜图片/视频链路可完成；小说和写真不依赖分镜流程也能独立完成。

### 阶段 4：Agent 平台

- Agent Runtime、Registry、Policy 与上下文预算。
- 任务中心、审批、子智能体和 MCP Control。
- 画布、资产、分镜和工作流工具注册。
- 功能对等后迁移旧聊天。

验收：任务可暂停、取消和恢复；越权写入被拒绝；子智能体无法越界读取；媒体恢复不重复提交。

### 阶段 5：性能与视觉收尾

- 渲染投影、LOD、可见节点渲染与边层优化。
- 媒体缓存、播放器释放和大文档虚拟化。
- 统一侧栏、菜单、弹窗、空状态和快捷键。
- 完成深浅主题、窗口缩放、减少动效和安装升级验证。

## 11. 验证策略

### 11.1 自动化

- Canvas Store：CRUD、分组、剪贴板、历史和 revision。
- Repository：保存原子性、迁移、引用索引和项目删除。
- Workflow：API/UI 格式、参数注入、槽位、object_info 和不可写连线。
- Task：提交前后状态、取消、续查、下载失败和 generationId 防覆盖。
- Agent：Schema、Policy、审批、预算、暂停恢复和子智能体范围。
- UI：快捷键、菜单、检查器、任务定位与主题状态。

### 11.2 真实桌面验收

- Tauri 主窗口与安装包，不以 Web 测试替代桌面验收。
- 本地真实 ComfyUI 文生图、图生图、视频与输出回传。
- 关闭应用、断网、ComfyUI 重启和结果下载失败后的恢复。
- 小说、剧本、写真、分镜四条主流程。
- 大画布平移缩放、媒体内存、长文档和任务中心交互。
- 覆盖安装后旧聊天、项目、Skill、资产和配置保留。

### 11.3 完成定义

每个阶段必须同时满足：

1. 功能路径可用。
2. 数据保存和重启恢复正确。
3. 相关异常不造成重复生成或数据丢失。
4. 浅色与深色 UI 可读且无原生 WebView 遮挡。
5. 自动化结果与真实桌面验收分别记录，不把未执行项目标为通过。

## 12. 实施约束

- 遵循 Auteur 现有组件 200 行检查，将大型源组件拆成单一职责单元。
- 每次只引入当前阶段所需依赖，优先复用现有 Radix、Zustand 和 Tauri API。
- 不修改构建产物、`node_modules` 或 Rust `target`。
- 大规模修改前保留用户已有文件与数据，不以覆盖或删除作为迁移手段。
- 每阶段保持可回滚，不以“最终统一”为由留下不可用的中间版本。
