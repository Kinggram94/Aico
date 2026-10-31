# ComfyUI Runtime Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 为 Auteur 无限画布接入可恢复的 ComfyUI 图片/视频生成、实时进度、输出资产入库和高级工作流编辑回存。

**Architecture:** 复用 Auteur 的 Connector、MCP Client、工作流图处理与 Attachment/Asset 基础设施，提取 AI-Canvas 的参数注入、输出解析和恢复语义。独立 `canvas_tasks` 运行时不伪造聊天 RunConfig，Rust 负责提交、查询、取消和交付，前端只投影任务状态。

**Tech Stack:** Rust、Tokio、reqwest、tokio-tungstenite、SQLite、Tauri Channel、React、Zustand、Vitest。

**Spec:** `docs/superpowers/specs/2026-10-24-ai-canvas-migration-design.md`

**Depends On:** `2026-10-24-canvas-core.md`，尤其是 v4、Canvas Store、Asset Adapter 和画布 UI。

## Global Constraints

- v4 之后只使用下一个顺序数据库版本；本计划独立应用时为 v5。
- 不调用需要伪造 conversation/message 的 `execute_local_workflow`。
- 提交响应未知时进入 `submit_unknown`，不得自动重投。
- resume 只能查询、下载和回写，绝不能 enqueue。
- 多输出按持久化 `output_key` 幂等交付。
- 进度不写 revision；结果写回校验 canvasId、nodeId、generationId、taskId。
- request_json 不含密钥、token、绝对路径或完整 ComfyUI Graph。
- 不放宽 CSP；WebSocket 进度在 Rust 中实现，HTTP 查询始终可降级。

---

### Task 1：v5 任务表与恢复状态机

**Files:**
- Create: `src/types/canvasTasks.ts`
- Create: `src-tauri/src/db/canvas_tasks.rs`
- Create: `src-tauri/src/commands/canvas_tasks.rs`
- Modify: `src/types/index.ts`
- Modify: `src-tauri/src/models.rs`
- Modify: `src-tauri/src/db/mod.rs`
- Modify: `src-tauri/src/commands/mod.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/lib/api.ts`
- Test: `src-tauri/src/db/canvas_tasks.rs` 内联测试

**Interfaces:**
- Produces: `CanvasGenerationRequest`、`CanvasTask`、`CanvasTaskEvent` 和 task commands。

- [ ] **Step 1：写恢复状态失败测试**

```rust
#[test]
fn interrupted_submission_requires_manual_review() {
    let db = open_v5_fixture();
    let task = db.create_canvas_task(request_without_prompt_id()).unwrap();
    db.repair_interrupted_canvas_tasks().unwrap();
    let repaired = db.get_canvas_task(&task.id).unwrap();
    assert_eq!(repaired.status, CanvasTaskStatus::Paused);
    assert_eq!(repaired.recovery_state, Some(CanvasRecoveryState::SubmitUnknown));
}
```

- [ ] **Step 2：运行并确认失败**

Run: `cargo test --manifest-path src-tauri/Cargo.toml interrupted_submission_requires_manual_review --lib`
Expected: FAIL，因为任务表和修复函数不存在。

- [ ] **Step 3：实现任务模型和迁移**

```ts
export interface CanvasGenerationRequest {
  canvasId: string;
  nodeId: string;
  generationId: string;
  binding: WorkflowBinding;
  prompt: string;
  negativePrompt?: string;
  parameters: GenerationParameters;
}

export interface CanvasTask {
  id: string;
  canvasId: string;
  nodeId: string;
  generationId: string;
  connectorId: string;
  workflowKey: string;
  promptId: string | null;
  status: "preparing" | "queued" | "running" | "succeeded" | "failed" | "paused" | "cancelled";
  submitted: boolean;
  recoveryState: "submit_unknown" | "query_pending" | "query_paused" | "delivery_pending" | "cancel_pending" | "orphaned" | null;
  request: CanvasGenerationRequest;
  outputAssetIds: string[];
  errorCode: string | null;
  createdAt: number;
  updatedAt: number;
}
```

创建 `canvas_tasks` 与 `canvas_task_outputs(task_id, output_key, asset_id, created_at)`。任务保留原 canvas/node 身份，不因节点删除而级联删除。启动只自动续查 `submitted=true` 且非 paused 的记录；`submit_unknown/query_paused/cancel_pending` 需要显式操作。

- [ ] **Step 4：运行迁移与状态测试**

Run: `cargo test --manifest-path src-tauri/Cargo.toml db::canvas_tasks::tests --lib`
Expected: v4 数据保留、output_key 唯一、启动恢复规则和快照脱敏全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/types src/lib/api.ts src-tauri/src
git commit -m "feat: 增加画布生成任务持久化"
```

### Task 2：工作流输入映射与 object_info 校验

**Files:**
- Create: `src-tauri/src/canvas_workflow.rs`
- Create: `src-tauri/src/comfy_gateway.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/llm/agent.rs`
- Modify: `src-tauri/src/local_workflows.rs`
- Modify: `src/types/workflow.ts`
- Test: `src-tauri/src/canvas_workflow.rs` 内联测试

**Interfaces:**
- Produces: `ComfyGateway`、`PreparedCanvasWorkflow`、`apply_input_values`、`apply_generation_parameters`、`prepare_canvas_workflow`。

- [ ] **Step 1：写连线与 combo 失败测试**

```rust
#[test]
fn scalar_patch_never_overwrites_links_or_invalid_combo() {
    let mut graph = linked_width_graph();
    let specs = combo_specs("aspect_ratio", &["16:9", "9:16"]);
    apply_generation_parameters(&mut graph, &portrait_parameters(), &specs).unwrap();
    assert_eq!(graph["7"]["inputs"]["width"], json!(["2", 0]));
    assert!(apply_generation_parameters(&mut graph, &invalid_ratio_parameters(), &specs).is_err());
}
```

- [ ] **Step 2：运行并确认失败**

Run: `cargo test --manifest-path src-tauri/Cargo.toml scalar_patch_never_overwrites_links_or_invalid_combo --lib`
Expected: FAIL，因为参数注入尚未实现。

- [ ] **Step 3：实现纯图变换与共享 Gateway**

```rust
pub fn apply_input_values(
    graph: &mut Value,
    values: &Map<String, Value>,
    specs: &ObjectInfoMap,
) -> Result<(), String> {
    for (key, value) in values {
        let (node_id, input_name) = key.split_once('.').ok_or("输入键必须为 nodeId.inputName")?;
        let input = graph[node_id]["inputs"].get(input_name).ok_or("工作流输入不存在")?;
        if input.is_array() {
            return Err(format!("{key} 是连线输入，不能覆盖"));
        }
        validate_input_value(specs, graph[node_id]["class_type"].as_str().unwrap_or(""), input_name, value)?;
        graph[node_id]["inputs"][input_name] = value.clone();
    }
    Ok(())
}
```

复用 `local_workflows::find/prepare_graph/parse_media_inputs/match_media_targets/stage_media_file/patch_media_graph`。提取 Agent 私有 MCP JSON 解析为共享函数，旧聊天继续调用。`inputValues` 只接受 `nodeId.inputName`；尺寸、fps、frames、duration、seed 按规格白名单写入，受约束字段必须经 object_info。

- [ ] **Step 4：运行图变换回归**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml canvas_workflow::tests --lib
cargo test --manifest-path src-tauri/Cargo.toml local_workflows::tests --lib
```

Expected: UI Graph 拒绝、prompt/negative、媒体槽、视频参数、非法 combo 和结构变化错误全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/types/workflow.ts src-tauri/src
git commit -m "feat: 增加画布工作流参数适配"
```

### Task 3：独立提交、轮询、取消和只续查 Runtime

**Files:**
- Create: `src-tauri/src/canvas_runtime.rs`
- Modify: `src-tauri/src/comfy_gateway.rs`
- Modify: `src-tauri/src/commands/canvas_tasks.rs`
- Modify: `src-tauri/src/state.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/Cargo.toml`
- Test: `src-tauri/src/canvas_runtime.rs` 内联测试

**Interfaces:**
- Produces: `submit_canvas_task`、`resume_canvas_task`、`cancel_canvas_task`、独立 CancellationToken。

- [ ] **Step 1：写 resume 不重投失败测试**

```rust
#[tokio::test]
async fn resume_never_enqueues_again() {
    let gateway = Arc::new(MockGateway::with_completed_history("prompt-1"));
    let task = paused_query_task("prompt-1");
    resume_canvas_task(&state(), task, gateway.clone(), noop_emitter()).await.unwrap();
    assert_eq!(gateway.enqueue_calls(), 0);
    assert_eq!(gateway.history_calls(), 1);
}
```

- [ ] **Step 2：运行并确认失败**

Run: `cargo test --manifest-path src-tauri/Cargo.toml resume_never_enqueues_again --lib`
Expected: FAIL，因为独立 runtime 不存在。

- [ ] **Step 3：实现 Gateway 和任务执行**

```rust
#[async_trait]
pub trait ComfyGateway: Send + Sync {
    async fn get_workflow(&self, filename: &str) -> AppResult<Value>;
    async fn object_info(&self, class_type: &str) -> AppResult<Value>;
    async fn enqueue(&self, graph: Value) -> AppResult<EnqueuedPrompt>;
    async fn queue_status(&self, prompt_id: &str) -> AppResult<Value>;
    async fn history(&self, prompt_id: &str) -> AppResult<Value>;
    async fn download(&self, media: &HistoryMedia) -> AppResult<Vec<u8>>;
    async fn cancel(&self, prompt_id: &str) -> AppResult<()>;
    fn base_url(&self) -> &str;
}
```

workflow/enqueue/queue/cancel 走 MCP，object_info/history/view 走 reqwest，URL 从任务 connector 配置解析。收到 promptId 后先持久化再发 queued event。enqueue 已发出但响应丢失且无 ID 时进入 submit_unknown；查询超时进入 query_paused；取消未确认保留 cancel_pending。

- [ ] **Step 4：运行 Runtime 状态测试**

Run: `cargo test --manifest-path src-tauri/Cargo.toml canvas_runtime::tests --lib`
Expected: 提交前后崩溃、断网、迟到响应、取消竞争、等待上限和只续查全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src-tauri/src src-tauri/Cargo.toml src-tauri/Cargo.lock
git commit -m "feat: 增加独立 ComfyUI 任务运行时"
```

### Task 4：Rust WebSocket 进度与 HTTP 降级

**Files:**
- Create: `src-tauri/src/canvas_progress.rs`
- Modify: `src-tauri/src/canvas_runtime.rs`
- Modify: `src-tauri/src/comfy_gateway.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/Cargo.toml`
- Test: `src-tauri/src/canvas_progress.rs` 内联测试

**Interfaces:**
- Produces: `CanvasProgress`、`parse_comfy_progress_event`、`run_progress_session`。

- [ ] **Step 1：写进度解析失败测试**

```rust
#[test]
fn parses_real_progress_without_treating_finished_nodes_as_task_completion() {
    let progress = parse_comfy_progress_event("task-1", &progress_state_with_finished_nodes()).unwrap();
    assert_eq!(progress.stage, "running");
    assert_ne!(progress.stage, "succeeded");
    assert_eq!(parse_percent(&progress_7_of_20()), Some(35));
}
```

- [ ] **Step 2：运行并确认失败**

Run: `cargo test --manifest-path src-tauri/Cargo.toml parses_real_progress_without_treating_finished_nodes_as_task_completion --lib`
Expected: FAIL，因为解析器不存在。

- [ ] **Step 3：实现白名单事件和有界重连**

```rust
pub struct CanvasProgress {
    pub task_id: String,
    pub prompt_id: String,
    pub stage: String,
    pub value: Option<f64>,
    pub max: Option<f64>,
    pub percent: Option<u8>,
    pub executing_node_id: Option<String>,
    pub queue_position: Option<u32>,
    pub transport: String,
}
```

仅接收 taskId + promptId 匹配的 progress/progress_state/execution_* 白名单字段；限制消息体积。连接失败最多重连三次，随后只用 queue/history 展示不确定进度，不影响主执行。

- [ ] **Step 4：运行进度测试**

Run: `cargo test --manifest-path src-tauri/Cargo.toml canvas_progress::tests --lib`
Expected: 进度百分比、节点切换、finalizing、迟到事件、异任务过滤和 WS 降级全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src-tauri/src src-tauri/Cargo.toml src-tauri/Cargo.lock
git commit -m "feat: 增加 ComfyUI 原生进度通道"
```

### Task 5：输出解析、自动资产入库与幂等交付

**Files:**
- Create: `src-tauri/src/comfy_outputs.rs`
- Create: `src-tauri/src/canvas_delivery.rs`
- Modify: `src-tauri/src/canvas_runtime.rs`
- Modify: `src-tauri/src/llm/agent.rs`
- Modify: `src-tauri/src/commands/assets.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/src/comfy_outputs.rs` 内联测试
- Test: `src-tauri/src/canvas_delivery.rs` 内联测试

**Interfaces:**
- Produces: `HistoryMedia`、`extract_history_media`、`deliver_canvas_outputs`、`apply_canvas_delivery`。

- [ ] **Step 1：写多输出部分失败恢复测试**

```rust
#[tokio::test]
async fn retry_does_not_duplicate_already_delivered_outputs() {
    let gateway = Arc::new(MockGateway::with_two_images_second_fails_once());
    let task = delivery_pending_task();
    deliver_canvas_outputs(&state(), &task, gateway.clone(), noop_emitter()).await.unwrap_err();
    resume_canvas_task(&state(), task, gateway.clone(), noop_emitter()).await.unwrap();
    assert_eq!(count_assets_for_task(&task.id), 2);
    assert_eq!(gateway.enqueue_calls(), 0);
}
```

- [ ] **Step 2：运行并确认失败**

Run: `cargo test --manifest-path src-tauri/Cargo.toml retry_does_not_duplicate_already_delivered_outputs --lib`
Expected: FAIL，因为 output_key 交付尚未实现。

- [ ] **Step 3：实现输出识别和事务写回**

```rust
pub fn history_output_key(prompt_id: &str, media: &HistoryMedia) -> String {
    format!("{prompt_id}:{}:{}:{}:{}", media.storage, media.subfolder, media.filename, media.media_kind)
}
```

图片和视频按扩展名识别，即使都位于 `images`；视频优先 `type=output`，不把临时 WebP 当成片。下载成功后，在同一 DB 事务写 asset、task_output、节点 assetIds/activeAssetId 和引用投影。写回校验 task + generation；旧 generation 只入资产，不覆盖新结果。所有输出交付后才 succeeded。

- [ ] **Step 4：运行输出与交付测试**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml comfy_outputs::tests --lib
cargo test --manifest-path src-tauri/Cargo.toml canvas_delivery::tests --lib
```

Expected: 正式视频选择、部分交付、旧任务防覆盖、节点删除保留资产、无关节点移动不阻塞全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src-tauri/src
git commit -m "feat: 完成 ComfyUI 输出资产交付"
```

### Task 6：前端任务 Store 与恢复投影

**Files:**
- Create: `src/features/canvas/services/canvasTaskService.ts`
- Create: `src/features/canvas/store/canvasTaskStore.ts`
- Create: `src/features/canvas/hooks/useCanvasTaskRecovery.ts`
- Modify: `src/features/canvas/store/useCanvasStore.ts`
- Test: `tests/canvas/taskStore.test.ts`
- Test: `tests/canvas/taskRecovery.test.tsx`

**Interfaces:**
- Produces: `CanvasTaskService`、`CanvasTaskStore`、`startGeneration/resumeGeneration/cancelGeneration/applyTaskEvent`。

- [ ] **Step 1：写进度不污染文档的失败测试**

```ts
it("keeps progress out of revision and history", () => {
  const store = canvasTaskStoreFixture();
  const before = useCanvasStore.getState().document?.revision;
  store.getState().applyTaskEvent(progressEvent("task-1", 40));
  expect(useCanvasStore.getState().document?.revision).toBe(before);
  expect(useCanvasStore.getState().history).toHaveLength(0);
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/canvas/taskStore.test.ts`
Expected: FAIL，因为任务 Store 不存在。

- [ ] **Step 3：实现 Tauri Channel 与事件过滤**

```ts
export function applyTaskEvent(event: CanvasTaskEvent): void {
  const task = useCanvasTaskStore.getState().tasks[event.taskId];
  if (!task || task.generationId !== event.generationId) return;
  if (event.type === "progress") {
    useCanvasTaskStore.setState((state) => ({ tasks: { ...state.tasks, [event.taskId]: event.task } }));
    return;
  }
  if (event.type === "output") {
    useCanvasStore.getState().applyGeneratedAsset(event);
  }
}
```

同节点活动任务禁止重复提交；路由切换只解绑 Channel，不取消远端任务。启动调用 resumeAll；submit_unknown 和 query_paused 不自动恢复。delivery_pending 的按钮只调用 resume。

- [ ] **Step 4：运行任务前端测试**

Run: `pnpm exec vitest run tests/canvas/taskStore.test.ts tests/canvas/taskRecovery.test.tsx`
Expected: 双击去重、旧事件过滤、输出资产去重、卸载重挂只 resume、失败按钮语义全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/features/canvas tests/canvas/taskStore.test.ts tests/canvas/taskRecovery.test.tsx
git commit -m "feat: 接入画布任务状态与恢复"
```

### Task 7：工作流检查器与生成 UI

**Files:**
- Create: `src/features/canvas/components/WorkflowBindingPanel.tsx`
- Create: `src/features/canvas/components/GenerationPanel.tsx`
- Create: `src/features/canvas/components/OutputHistoryPanel.tsx`
- Modify: `src/features/canvas/components/CanvasInspector.tsx`
- Modify: `src/features/canvas/components/nodes/MediaNode.tsx`
- Modify: `src/features/canvas/components/CanvasEditor.tsx`
- Modify: `src/components/titlebar/CanvasTopBar.tsx`
- Modify: `src/types/workflow.ts`
- Test: `tests/canvas/WorkflowBindingPanel.test.tsx`
- Test: `tests/canvas/GenerationPanel.test.tsx`

**Interfaces:**
- Consumes: `api.listLocalWorkflows/connectorsList/comfyLocalStatus` 与 Task 6 task service。
- Produces: 可选工作流、输入槽、参数、生成、取消、恢复和输出历史 UI。

- [ ] **Step 1：写缺少输入不提交失败测试**

```tsx
it("blocks generation when a required media slot is empty", async () => {
  const start = vi.fn();
  renderCanvas(<GenerationPanel workflow={imageToImageWorkflow()} onStart={start} />);
  await userEvent.click(screen.getByRole("button", { name: "生成" }));
  expect(start).not.toHaveBeenCalled();
  expect(screen.getByText("请选择输入图片")).toBeInTheDocument();
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/canvas/GenerationPanel.test.tsx`
Expected: FAIL，因为面板尚未实现。

- [ ] **Step 3：实现绑定、预览和节点状态**

```ts
const request: CanvasGenerationRequest = {
  canvasId,
  nodeId,
  generationId: createId("generation"),
  binding: {
    workflowKey: workflow.filename,
    connectorId: selectedConnectorId,
    inputMap: buildInputMap(workflow, slots),
    inputValues,
  },
  prompt: resolvedPrompt.text,
  negativePrompt,
  parameters,
};
```

执行前显示实际 prompt、媒体槽和参数；显式 connector 不静默回落。节点内部展示 queued/running/progress/paused/error；输出历史只切换 activeAssetId；离线只禁用执行。

- [ ] **Step 4：运行 UI 和阶段全量验证**

Run:

```bash
pnpm exec vitest run tests/canvas
pnpm run test:typecheck
pnpm run lint:lines
cargo test --manifest-path src-tauri/Cargo.toml --lib
```

Expected: 全部 PASS；真实桌面验收文生图、图生图、文/图生视频、取消、断网、下载失败和重启续查。

- [ ] **Step 5：提交**

```bash
git add src/features/canvas src/components/titlebar src/types/workflow.ts tests/canvas
git commit -m "feat: 完成画布 ComfyUI 生成界面"
```

### Task 8：高级编辑器 API/UI 双格式回存

**Files:**
- Create: `src-tauri/src/comfy_editor.rs`
- Create: `src-tauri/src/comfy_editor_bridge.js`
- Create: `src/features/canvas/services/comfyEditorService.ts`
- Modify: `src-tauri/src/commands/connectors.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/lib/api.ts`
- Modify: `src/features/canvas/components/WorkflowBindingPanel.tsx`
- Test: `src-tauri/src/comfy_editor.rs` 内联测试
- Test: `tests/canvas/comfyEditorService.test.ts`

**Interfaces:**
- Produces: `openComfyWorkflowEditor(request)`、`ComfyWorkflowSavePayload`、同源保存事件和 IO 重提取。

- [ ] **Step 1：写保存身份与格式失败测试**

```rust
#[test]
fn rejects_cross_origin_or_oversized_workflow_save() {
    assert!(validate_save_payload(&valid_save_payload(), &origin("http://127.0.0.1:8188")).is_ok());
    assert!(validate_save_payload(&valid_save_payload(), &origin("https://example.com")).is_err());
    assert!(validate_save_payload(&oversized_save_payload(), &origin("http://127.0.0.1:8188")).is_err());
}
```

- [ ] **Step 2：运行并确认失败**

Run: `cargo test --manifest-path src-tauri/Cargo.toml rejects_cross_origin_or_oversized_workflow_save --lib`
Expected: FAIL，因为编辑器桥尚未实现。

- [ ] **Step 3：实现 graphToPrompt 与身份绑定**

```javascript
const { output, workflow } = await app.graphToPrompt();
const payload = {
  requestId: window.__AUTEUR_EDITOR_REQUEST_ID__,
  workflowId: window.__AUTEUR_WORKFLOW_ID__,
  fileContent: JSON.stringify(output),
  editableContent: JSON.stringify(workflow),
};
window.__AUTEUR_PENDING_SAVE_PAYLOAD__ = payload;
```

Rust 只向配置地址同源的顶层页面注入桥，限制两份 JSON 各 16 MiB；保存事件绑定 requestId、workflowId 和真实标签身份。前端更新已有工作流并重新提取 IO，未知标签只新建，不覆盖同名工作流。

- [ ] **Step 4：运行桥接与全阶段测试**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml comfy_editor::tests --lib
pnpm exec vitest run tests/canvas/comfyEditorService.test.ts
pnpm run test
cargo test --manifest-path src-tauri/Cargo.toml --lib
```

Expected: 自动化 PASS；桌面验收指定工作流载入、布局保留、API/UI 双格式保存、跨源拒绝和高级编辑器独立窗口。

- [ ] **Step 5：提交**

```bash
git add src src-tauri/src tests/canvas/comfyEditorService.test.ts
git commit -m "feat: 支持 ComfyUI 高级编辑与工作流回存"
```
