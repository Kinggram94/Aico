# Aico 远程 ComfyUI API 实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 在 Aico 现有手写远程 HTTP 服务上增加工作流列表、工作流运行、图片上传三组接口，并把协议版本升到 2，供安卓客户端扫码连接后使用 ComfyUI。

**Architecture:** 全部逻辑放进现有 `remote.rs` 路由与新增 `remote_comfy.rs`，进程内复用 `local_workflows::scan`、`prepare_workflow_run`、`RemoteManager::push_event`；不新增端口、不新增 Rust 依赖、不改远程服务启停策略。

**Tech Stack:** Rust 1.99 / Tauri 2 / tokio / serde_json / 手写 HTTP/1.1 / React + TypeScript（二维码参数）。

**Spec:** `docs/superpowers/specs/2026-10-28-aico-android-comfy-design.md`

## Global Constraints

- Aico 版本升到 `1.3.0`，远程协议 `protocol: 2`。
- **不新增 Rust 依赖**（crates.io 不可用）；只使用仓库已有 crate。
- 不改变现有接口行为、鉴权、配对码、session、隧道逻辑。
- 新接口全部要求已鉴权（`authorized()` 之后）。
- 错误响应统一 `JSON {"error":"..."}` + 状态码；上传超限返回 413。
- JSON 字段 camelCase；工作流请求映射到现有 `WorkflowRunInput`。
- 上传 body 上限 25MB，图片业务上限 20MB（沿用 `AttachmentManager`），仅接受 `image/*`。
- 未获用户明确同意前不执行 `git commit`；每个任务的提交步骤先征求确认。

---

### Task 1: RemoteStatus 增加 deviceName，二维码写入协议参数

**Files:**
- Modify: `src-tauri/src/remote.rs:154-172`（`RemoteStatus` 结构体）
- Modify: `src-tauri/src/remote.rs`（`remote_status` 返回的 `status()` 构造处，约 240-260 行）
- Modify: `src/types/settings.ts:81`
- Modify: `src/components/remote/RemotePairDialog.tsx:54-60`

**Interfaces:**
- Produces: `RemoteStatus.deviceName: string`，值为 Windows `COMPUTERNAME`，回退 `HOSTNAME`，再回退 `"Aico"`。
- Produces: 二维码 URL `http(s)://host:port/?token=CODE&v=2&cap=chat,comfy&name=COMPUTER_NAME`。
- Consumes: 无。

- [ ] **Step 1: 在 Rust 里加设备名辅助函数与字段**

在 `remote.rs` 顶部 `use` 之后加：

```rust
fn device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Aico".into())
}
```

在 `pub struct RemoteStatus` 的末尾加：

```rust
    pub device_name: String,
```

在 `src-tauri/src/remote.rs` 的**两处** `RemoteStatus { ... }` 构造（约 240 行运行分支、约 277 行未运行分支）字段列表里各加：

```rust
            device_name: device_name(),
```

- [ ] **Step 2: 前端类型加字段**

`src/types/settings.ts` 的 `RemoteStatus` 接口末尾加：

```ts
  deviceName: string;
```

- [ ] **Step 3: 二维码 URL 追加协议参数**

把 `RemotePairDialog.tsx` 的 `pairUrl` useMemo 改为：

```ts
  const pairUrl = useMemo(() => {
    if (!baseUrl || !status?.pairCode) return "";
    const url = new URL(baseUrl);
    url.searchParams.set("token", status.pairCode);
    url.searchParams.set("v", "2");
    url.searchParams.set("cap", "chat,comfy");
    if (status.deviceName) url.searchParams.set("name", status.deviceName);
    return url.toString();
  }, [baseUrl, status?.pairCode, status?.deviceName]);
```

- [ ] **Step 4: 编译校验**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo check
cd /d/Auteur/Auteur-tauri && npm run build
```

Expected: 两条命令均成功；`npm run build` 会跑 `tsc --noEmit`。

- [ ] **Step 5: 提交（需用户确认）**

```bash
git add src-tauri/src/remote.rs src/types/settings.ts src/components/remote/RemotePairDialog.tsx
git commit -m "feat(remote): expose device name and protocol in pairing QR"
```

---

### Task 2: `/api/status` 返回协议版本与能力

**Files:**
- Modify: `src-tauri/src/remote.rs:907-910`（`GET /api/status` 路由）
- Test: `src-tauri/src/remote.rs` 文件末尾 `#[cfg(test)]` 模块

**Interfaces:**
- Produces: `status_payload() -> serde_json::Value`，字段 `ok / time / protocol / version / capabilities`。
- Consumes: `env!("CARGO_PKG_VERSION")`。

- [ ] **Step 1: 写失败测试**

在 `remote.rs` 的测试模块里加：

```rust
    #[test]
    fn status_payload_reports_protocol_and_capabilities() {
        let value = status_payload();
        assert_eq!(value.get("protocol").and_then(Value::as_u64), Some(2));
        assert_eq!(
            value.get("version").and_then(Value::as_str),
            Some(env!("CARGO_PKG_VERSION"))
        );
        let capabilities: Vec<_> = value
            .get("capabilities")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(capabilities.contains(&"chat"));
        assert!(capabilities.contains(&"comfy"));
    }
```

- [ ] **Step 2: 运行测试确认失败**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo test status_payload_reports -- --nocapture
```

Expected: FAIL，`status_payload` 未定义。

- [ ] **Step 3: 实现**

在 `remote.rs` 的 `route` 函数外（`now_ms` 可用的位置）加：

```rust
fn status_payload() -> Value {
    json!({
        "ok": true,
        "time": now_ms(),
        "protocol": 2,
        "version": env!("CARGO_PKG_VERSION"),
        "capabilities": ["chat", "comfy"]
    })
}
```

把路由改为：

```rust
        ("GET", ["api", "status"]) => Ok(HttpResponse::json(200, status_payload())),
```

- [ ] **Step 4: 运行测试确认通过**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo test status_payload_reports -- --nocapture
```

Expected: PASS。

- [ ] **Step 5: 提交（需用户确认）**

```bash
git add src-tauri/src/remote.rs
git commit -m "feat(remote): advertise protocol v2 and capabilities"
```

---

### Task 3: 抽出可复用的工作流启动函数

**Files:**
- Modify: `src-tauri/src/commands/workflows.rs:63-93`（`run_workflow_from_card` / `retry_workflow_run`）
- Modify: `src-tauri/src/commands/workflows.rs:422` 之后（新增 `start_workflow_input`）

**Interfaces:**
- Consumes: 现有 `prepare_workflow_run(&AppState, WorkflowRunInput) -> AppResult<PreparedWorkflowRun>`、`launch_workflow_run(AppState, EventEmitter, PreparedWorkflowRun) -> AppResult<RunStart>`。
- Produces: `pub fn start_workflow_input(app: AppState, input: WorkflowRunInput, emitter_for: impl FnOnce(&str) -> EventEmitter) -> AppResult<RunStart>`；`emitter_for` 收到本次 `runId`，返回向该运行推送事件的 emitter。

- [ ] **Step 1: 新增共享函数**

在 `launch_workflow_run` 之前加：

```rust
pub fn start_workflow_input(
    app: AppState,
    input: WorkflowRunInput,
    emitter_for: impl FnOnce(&str) -> EventEmitter,
) -> AppResult<RunStart> {
    let prepared = prepare_workflow_run(&app, input)?;
    let emit = emitter_for(&prepared.run_id);
    launch_workflow_run(app, emit, prepared)
}
```

- [ ] **Step 2: 改写两个 Tauri 命令**

```rust
#[tauri::command]
pub fn run_workflow_from_card(
    state: State<'_, AppState>,
    input: WorkflowRunInput,
    channel: Channel<ChatEvent>,
) -> AppResult<RunStart> {
    let app = state.inner().clone();
    let channel = Arc::new(channel);
    start_workflow_input(app, input, move |_run_id| {
        let channel = channel.clone();
        Arc::new(move |event| channel.send(event).is_ok())
    })
}

/// 按失败消息里保存的 workflowRun 参数重跑，不重新调用 LLM。
#[tauri::command]
pub fn retry_workflow_run(
    state: State<'_, AppState>,
    assistant_message_id: String,
    channel: Channel<ChatEvent>,
) -> AppResult<RunStart> {
    let app = state.inner().clone();
    let input = workflow_retry_input(&app, &assistant_message_id)?;
    let channel = Arc::new(channel);
    start_workflow_input(app, input, move |_run_id| {
        let channel = channel.clone();
        Arc::new(move |event| channel.send(event).is_ok())
    })
}
```

`Arc` 已在文件顶部导入（`use std::sync::{Arc, Mutex};`），无需新增。

- [ ] **Step 3: 运行现有测试**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo test
```

Expected: 现有测试全部通过；`live_workflow_from_card_run` 仍为 ignored。

- [ ] **Step 4: 提交（需用户确认）**

```bash
git add src-tauri/src/commands/workflows.rs
git commit -m "refactor(workflows): share workflow launcher with remote API"
```

---

### Task 4: 工作流列表接口

**Files:**
- Create: `src-tauri/src/remote_comfy.rs`
- Modify: `src-tauri/src/lib.rs:16` 附近（声明 `mod remote_comfy;`）
- Modify: `src-tauri/src/remote.rs`（`mod` 可见性、`manager`/`HttpError`/`push_event` 可见性、挂路由）
- Test: `src-tauri/src/remote_comfy.rs` 文件末尾

**Interfaces:**
- Consumes: `local_workflows::scan(&str) -> Vec<LocalWorkflow>`；`AppState.inner.comfy.status()`。
- Produces: `pub fn workflows_json(app: &AppState) -> serde_json::Value`；路由 `GET /api/comfy/workflows`。

- [ ] **Step 1: 写失败测试**

创建 `src-tauri/src/remote_comfy.rs`，先只放测试和最小声明：

```rust
use serde::Serialize;
use serde_json::{json, Value};

use crate::local_workflows::LocalWorkflow;
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoteMediaTarget {
    node_id: String,
    input_name: String,
    title: String,
    kind: String,
    label: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoteResolution {
    multiple: u32,
    current_width: Option<u32>,
    current_height: Option<u32>,
    current_ratio: Option<String>,
    current_megapixels: Option<f64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoteWorkflowView {
    filename: String,
    name: String,
    folder: String,
    kind: String,
    models: Vec<String>,
    prompt_mode: String,
    has_negative: bool,
    requires_media: bool,
    media_targets: Vec<RemoteMediaTarget>,
    supports_resolution: bool,
    resolution: Option<RemoteResolution>,
    outputs: Vec<String>,
    runnable: bool,
    run_note: Option<String>,
}

fn workflow_view(workflow: &LocalWorkflow) -> RemoteWorkflowView {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_workflows::{MediaTarget, PromptTarget, ResolutionTarget};

    fn sample_workflow(structured: bool) -> LocalWorkflow {
        LocalWorkflow {
            filename: "图像编辑/a.json".into(),
            name: "A".into(),
            folder: "图像编辑".into(),
            kind: "image".into(),
            models: vec!["m.safetensors".into()],
            prompt_targets: vec![PromptTarget {
                node_id: "6".into(),
                class_type: "CLIPTextEncode".into(),
                input_name: "text".into(),
                title: "正向".into(),
                role: "positive".into(),
                primary: true,
                confident: true,
                structured,
                current: String::new(),
            }],
            media_inputs: vec!["image".into()],
            media_targets: vec![MediaTarget {
                node_id: "3".into(),
                class_type: "LoadImage".into(),
                input_name: "image".into(),
                title: "参考图".into(),
                kind: "image".into(),
                current: String::new(),
            }],
            resolution_targets: vec![ResolutionTarget {
                node_id: "5".into(),
                class_type: "EmptyLatentImage".into(),
                title: "尺寸".into(),
                kind: "latent".into(),
                multiple: 64,
                current_width: Some(1024),
                current_height: Some(1024),
                current_ratio: Some("1:1".into()),
                current_megapixels: Some(1.0),
            }],
            outputs: vec!["image".into()],
            requires_media: true,
            runnable: true,
            run_note: None,
        }
    }

    #[test]
    fn maps_simple_prompt_media_and_resolution() {
        let mut workflow = sample_workflow(false);
        workflow.prompt_targets.push(PromptTarget {
            node_id: "7".into(),
            class_type: "CLIPTextEncode".into(),
            input_name: "text".into(),
            title: "负向".into(),
            role: "negative".into(),
            primary: false,
            confident: true,
            structured: false,
            current: String::new(),
        });
        let view = workflow_view(&workflow);
        assert_eq!(view.prompt_mode, "simple");
        assert!(view.has_negative);
        assert_eq!(view.media_targets[0].node_id, "3");
        assert_eq!(view.media_targets[0].label, "参考图 #3");
        assert!(view.supports_resolution);
        assert_eq!(view.resolution.as_ref().unwrap().multiple, 64);
        assert_eq!(view.run_note, None);
    }

    #[test]
    fn marks_structured_and_missing_prompt_modes() {
        let structured = workflow_view(&sample_workflow(true));
        assert_eq!(structured.prompt_mode, "structured");

        let mut no_prompt = sample_workflow(false);
        no_prompt.prompt_targets.clear();
        assert_eq!(workflow_view(&no_prompt).prompt_mode, "none");
    }

    #[test]
    fn falls_back_to_block_reason_when_not_runnable() {
        let mut workflow = sample_workflow(false);
        workflow.runnable = false;
        workflow.outputs.clear();
        let view = workflow_view(&workflow);
        assert_eq!(view.run_note.as_deref(), Some("未识别到图片或视频输出节点"));
    }
}
```

- [ ] **Step 2: 运行测试确认失败**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo test remote_comfy:: -- --nocapture
```

Expected: FAIL（`todo!()` panic）。

- [ ] **Step 3: 实现映射**

把 `workflow_view` 替换为：

```rust
fn workflow_view(workflow: &LocalWorkflow) -> RemoteWorkflowView {
    let prompt_mode = match workflow.primary_prompt() {
        None => "none",
        Some(target) if target.structured => "structured",
        Some(_) => "simple",
    };
    let resolution = workflow
        .resolution_targets
        .first()
        .map(|target| RemoteResolution {
            multiple: target.multiple,
            current_width: target.current_width,
            current_height: target.current_height,
            current_ratio: target.current_ratio.clone(),
            current_megapixels: target.current_megapixels,
        });
    RemoteWorkflowView {
        filename: workflow.filename.clone(),
        name: workflow.name.clone(),
        folder: workflow.folder.clone(),
        kind: workflow.kind.clone(),
        models: workflow.models.clone(),
        prompt_mode: prompt_mode.into(),
        has_negative: workflow.negative_prompt().is_some(),
        requires_media: workflow.requires_media,
        media_targets: workflow
            .media_targets
            .iter()
            .map(|target| RemoteMediaTarget {
                node_id: target.node_id.clone(),
                input_name: target.input_name.clone(),
                title: target.title.clone(),
                kind: target.kind.clone(),
                label: target.label(),
            })
            .collect(),
        supports_resolution: !workflow.resolution_targets.is_empty(),
        resolution,
        outputs: workflow.outputs.clone(),
        runnable: workflow.runnable,
        run_note: workflow
            .run_note
            .clone()
            .or_else(|| workflow.run_block_reason()),
    }
}

pub fn workflows_json(app: &AppState) -> Value {
    let settings = app.inner.settings.public();
    let status = app.inner.comfy.status();
    let workflows = crate::local_workflows::scan(&settings.comfyui.portable_path);
    json!({
        "comfy": { "state": status.state, "detail": status.detail },
        "workflows": workflows.iter().map(workflow_view).collect::<Vec<_>>()
    })
}
```

- [ ] **Step 4: 运行测试确认通过**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo test remote_comfy:: -- --nocapture
```

Expected: 3 tests PASS。

- [ ] **Step 5: 挂路由与模块**

`src-tauri/src/lib.rs` 加：

```rust
mod remote_comfy;
```

`remote.rs` 中把 `manager()`、`push_event`、`HttpError` 提升为 `pub(crate)`：

```rust
pub(crate) type HttpError = (u16, String);

pub(crate) fn manager() -> &'static RemoteManager { ... } // 只加 pub(crate)

    pub(crate) fn push_event(&self, run_id: &str, event: &ChatEvent) { ... } // 只加 pub(crate)
```

在 `route()` 的 `match` 里加：

```rust
        ("GET", ["api", "comfy", "workflows"]) => {
            Ok(HttpResponse::json(200, remote_comfy::workflows_json(app)))
        }
```

- [ ] **Step 6: 编译并验证未授权**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo check
curl -s -o /dev/null -w "%{http_code}\n" http://127.0.0.1:4318/api/comfy/workflows
```

Expected: 编译成功；未启动远程时 curl 连接失败（正常），启动远程后未带 session 返回 `401`。

- [ ] **Step 7: 提交（需用户确认）**

```bash
git add src-tauri/src/lib.rs src-tauri/src/remote.rs src-tauri/src/remote_comfy.rs
git commit -m "feat(remote): list ComfyUI workflows over remote API"
```

---

### Task 5: 提交工作流运行

**Files:**
- Modify: `src-tauri/src/remote_comfy.rs`
- Modify: `src-tauri/src/remote.rs`（`POST /api/comfy/runs`）

**Interfaces:**
- Consumes: `crate::commands::workflows::start_workflow_input`。
- Produces: `RemoteRunRequest`、`start_remote_workflow(&AppState, RemoteRunRequest) -> Result<(String, String), HttpError>`。

- [ ] **Step 1: 写失败测试**

在 `remote_comfy.rs` 测试模块加：

```rust
    #[test]
    fn rejects_attachments_without_conversation() {
        let request = RemoteRunRequest {
            conversation_id: None,
            filename: "a.json".into(),
            prompt: String::new(),
            negative_prompt: None,
            aspect_ratio: None,
            megapixels: None,
            attachment_ids: vec!["att-1".into()],
            media: Vec::new(),
        };
        assert!(validate_run_request(&request).is_err());
    }

    #[test]
    fn rejects_media_without_source() {
        let request = RemoteRunRequest {
            conversation_id: Some("c1".into()),
            filename: "a.json".into(),
            prompt: String::new(),
            negative_prompt: None,
            aspect_ratio: None,
            megapixels: None,
            attachment_ids: Vec::new(),
            media: vec![crate::models::WorkflowRunMedia {
                attachment_id: None,
                asset_id: None,
                slot: Some("3".into()),
            }],
        };
        assert!(validate_run_request(&request).is_err());
    }

    #[test]
    fn accepts_text_run_without_conversation() {
        let request = RemoteRunRequest {
            conversation_id: None,
            filename: "a.json".into(),
            prompt: "hi".into(),
            negative_prompt: None,
            aspect_ratio: Some("1:1".into()),
            megapixels: Some(1.0),
            attachment_ids: Vec::new(),
            media: Vec::new(),
        };
        assert!(validate_run_request(&request).is_ok());
    }
```

- [ ] **Step 2: 运行测试确认失败**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo test remote_comfy::rejects_ -- --nocapture
```

Expected: FAIL，类型/函数未定义。

- [ ] **Step 3: 实现请求类型与校验**

在 `remote_comfy.rs` 顶部补充 `use serde::Deserialize;`、`use crate::models::{WorkflowRunInput, WorkflowRunMedia};`、`use crate::remote::{manager, HttpError};`，并加：

```rust
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteRunRequest {
    #[serde(default)]
    pub conversation_id: Option<String>,
    pub filename: String,
    #[serde(default)]
    pub prompt: String,
    #[serde(default)]
    pub negative_prompt: Option<String>,
    #[serde(default)]
    pub aspect_ratio: Option<String>,
    #[serde(default)]
    pub megapixels: Option<f64>,
    #[serde(default)]
    pub attachment_ids: Vec<String>,
    #[serde(default)]
    pub media: Vec<WorkflowRunMedia>,
}

fn validate_run_request(request: &RemoteRunRequest) -> Result<(), String> {
    if request.filename.trim().is_empty() {
        return Err("请选择工作流".into());
    }
    if request.conversation_id.as_deref().unwrap_or("").trim().is_empty()
        && !request.attachment_ids.is_empty()
    {
        return Err("附件必须归属于会话".into());
    }
    if request.megapixels.is_some_and(|value| !value.is_finite() || value <= 0.0) {
        return Err("分辨率参数无效".into());
    }
    for media in &request.media {
        if media.attachment_id.is_some() == media.asset_id.is_some() {
            return Err("每个素材需要且只能提供一个 attachmentId 或 assetId".into());
        }
    }
    Ok(())
}

pub fn start_remote_workflow(
    app: &AppState,
    request: RemoteRunRequest,
) -> Result<(String, String), HttpError> {
    validate_run_request(&request).map_err(|message| (400, message))?;
    let conversation_id = match request
        .conversation_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(id) => id.to_string(),
        None => app
            .inner
            .db
            .create_conversation(Default::default())
            .map_err(|error| (500, error.to_string()))?
            .id,
    };
    let input = WorkflowRunInput {
        conversation_id: conversation_id.clone(),
        filename: request.filename.trim().to_string(),
        prompt: request.prompt,
        negative_prompt: request.negative_prompt,
        media: request.media,
        attachment_ids: request.attachment_ids,
        aspect_ratio: request.aspect_ratio,
        megapixels: request.megapixels,
        retry: false,
    };
    let start = crate::commands::workflows::start_workflow_input(app.clone(), input, |run_id| {
        let run_id = run_id.to_string();
        std::sync::Arc::new(move |event| {
            manager().push_event(&run_id, &event);
            true
        })
    })
    .map_err(|error| (500, error.to_string()))?;
    Ok((start.run_id, start.conversation_id))
}
```

- [ ] **Step 4: 运行测试确认通过**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo test remote_comfy:: -- --nocapture
```

Expected: 全部 PASS。

- [ ] **Step 5: 挂路由**

在 `remote.rs` 的 `match` 中加：

```rust
        ("POST", ["api", "comfy", "runs"]) => {
            let body = req.json()?;
            let request: remote_comfy::RemoteRunRequest =
                serde_json::from_value(body).map_err(|_| (400, "参数格式错误".into()))?;
            let (run_id, conversation_id) =
                remote_comfy::start_remote_workflow(app, request)?;
            Ok(HttpResponse::json(
                200,
                json!({ "runId": run_id, "conversationId": conversation_id }),
            ))
        }
```

- [ ] **Step 6: 编译校验**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo check
```

Expected: 编译成功。

- [ ] **Step 7: 提交（需用户确认）**

```bash
git add src-tauri/src/remote_comfy.rs src-tauri/src/remote.rs
git commit -m "feat(remote): submit ComfyUI workflow runs"
```

---

### Task 6: 图片上传与按路由放宽请求体上限

**Files:**
- Modify: `src-tauri/src/remote.rs:29`（常量）、`read_request`（约 781-841 行）、`serve_connection`（约 767-779 行）、路由（约 980 行）
- Modify: `src-tauri/src/remote_comfy.rs`（上传保存函数）
- Test: 两个文件的测试模块

**Interfaces:**
- Consumes: `AttachmentManager::save_bytes`、`Db::insert_attachment`。
- Produces: `pub fn save_upload(&AppState, conversation_id, content_type, filename, bytes) -> Result<Attachment, HttpError>`；`POST /api/conversations/:id/attachments`。

- [ ] **Step 1: 写失败测试**

`remote_comfy.rs` 测试模块加：

```rust
    #[test]
    fn decodes_percent_encoded_filename() {
        assert_eq!(decode_component("my%20image.png"), "my image.png");
        assert_eq!(decode_component("plain.png"), "plain.png");
        assert_eq!(decode_component("a%3Db.png"), "a=b.png");
    }
```

`remote.rs` 测试模块加：

```rust
    #[test]
    fn upload_route_has_larger_body_limit() {
        assert_eq!(body_limit("/api/conversations/c1/attachments"), MAX_UPLOAD_BYTES);
        assert_eq!(body_limit("/api/comfy/runs"), MAX_BODY_BYTES);
        assert_eq!(body_limit("/api/conversations/c1/messages"), MAX_BODY_BYTES);
    }
```

- [ ] **Step 2: 运行测试确认失败**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo test upload_route_has_larger decodes_percent -- --nocapture
```

Expected: FAIL，`MAX_UPLOAD_BYTES` / `body_limit` / `decode_component` 未定义。

- [ ] **Step 3: 实现请求体上限**

`remote.rs` 常量区：

```rust
const MAX_BODY_BYTES: usize = 1_000_000;
const MAX_UPLOAD_BYTES: usize = 25 * 1024 * 1024;

fn body_limit(path: &str) -> usize {
    let segments: Vec<&str> = path.trim_matches('/').split('/').collect();
    if segments.len() == 4
        && segments[0] == "api"
        && segments[1] == "conversations"
        && segments[3] == "attachments"
    {
        MAX_UPLOAD_BYTES
    } else {
        MAX_BODY_BYTES
    }
}
```

把 `read_request` 的返回类型改为 `Result<RemoteRequest, HttpError>`，所有 IO `?` 改为 `.map_err(|error| (400, error.to_string()))?`，读取 body 前：

```rust
    let limit = body_limit(path);
    if length > limit {
        return Err((413, "请求体过大".into()));
    }
```

`serve_connection` 改为：

```rust
    let request = match read_request(&mut reader).await {
        Ok(request) => request,
        Err((status, message)) => {
            let response = HttpResponse::json(status, json!({ "error": message }));
            let _ = write_response(&mut write_half, response).await;
            return Ok(());
        }
    };
```

- [ ] **Step 4: 实现上传保存**

`remote_comfy.rs` 顶部补：

```rust
use crate::models::Attachment;
```

加：

```rust
fn decode_component(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'%' && index + 2 < bytes.len() {
            if let (Some(high), Some(low)) = (hex_value(bytes[index + 1]), hex_value(bytes[index + 2])) {
                out.push(high * 16 + low);
                index += 3;
                continue;
            }
        }
        out.push(if byte == b'+' { b' ' } else { byte });
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

pub fn save_upload(
    app: &AppState,
    conversation_id: &str,
    content_type: &str,
    filename: &str,
    bytes: &[u8],
) -> Result<Attachment, HttpError> {
    if !content_type.to_ascii_lowercase().starts_with("image/") {
        return Err((400, "只支持图片素材".into()));
    }
    app.inner
        .db
        .get_conversation(conversation_id)
        .map_err(|_| (404, "会话不存在".into()))?;
    let decoded = decode_component(filename);
    let name = decoded
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("upload")
        .trim();
    let name = if name.is_empty() { "upload" } else { name };
    let attachment = app
        .inner
        .attachments
        .save_bytes(name, bytes)
        .map_err(|error| (400, error.to_string()))?;
    app.inner
        .db
        .insert_attachment(Some(conversation_id), None, &attachment)
        .map_err(|error| (500, error.to_string()))?;
    Ok(attachment)
}
```

- [ ] **Step 5: 挂上传路由**

在 `remote.rs` 的 `match` 中加：

```rust
        ("POST", ["api", "conversations", id, "attachments"]) => {
            let content_type = req.header("content-type").unwrap_or("").to_string();
            let filename = req.header("x-filename").unwrap_or("upload").to_string();
            let attachment =
                remote_comfy::save_upload(app, id, &content_type, &filename, &req.body)?;
            Ok(HttpResponse::json(200, json!(attachment)))
        }
```

- [ ] **Step 6: 运行测试确认通过**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo test upload_route_has_larger decodes_percent -- --nocapture
```

Expected: PASS。

- [ ] **Step 7: 编译并手工验证 413**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo check
```

启动 Aico、开启远程并配对后，用超过 25MB 的文件 POST 到 `/api/conversations/<id>/attachments`，确认返回 `413 {"error":"请求体过大"}`。

- [ ] **Step 8: 提交（需用户确认）**

```bash
git add src-tauri/src/remote.rs src-tauri/src/remote_comfy.rs
git commit -m "feat(remote): upload reference images with per-route body limit"
```

---

### Task 7: 聊天消息支持附件

**Files:**
- Modify: `src-tauri/src/remote.rs:931-949`（`POST /api/conversations/:id/messages`）
- Modify: `src-tauri/src/remote.rs:1027-1049`（`start_remote_run`）

**Interfaces:**
- Consumes: 现有 `SendMessageInput.attachment_ids`。
- Produces: 请求体 `{"content": "...", "attachmentIds": ["..."]}`；`parse_attachment_ids(&Value) -> Vec<String>`。

- [ ] **Step 1: 写失败测试**

`remote.rs` 测试模块加：

```rust
    #[test]
    fn parses_attachment_ids_from_message_body() {
        let body = json!({ "attachmentIds": ["a", "b", 3] });
        assert_eq!(parse_attachment_ids(&body), vec!["a".to_string(), "b".to_string()]);
        assert!(parse_attachment_ids(&json!({})).is_empty());
    }
```

- [ ] **Step 2: 运行测试确认失败**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo test parses_attachment_ids -- --nocapture
```

Expected: FAIL。

- [ ] **Step 3: 实现**

加：

```rust
fn parse_attachment_ids(body: &Value) -> Vec<String> {
    body.get("attachmentIds")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}
```

路由改为：

```rust
        ("POST", ["api", "conversations", id, "messages"]) => {
            let body = req.json()?;
            let content = body
                .get("content")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            let attachment_ids = parse_attachment_ids(&body);
            if content.is_empty() && attachment_ids.is_empty() {
                return Err((400, "消息不能为空".into()));
            }
            let run_id =
                start_remote_run(app, id, content, attachment_ids).map_err(internal)?;
            Ok(HttpResponse::json(
                200,
                json!({ "runId": run_id, "conversationId": id }),
            ))
        }
```

`start_remote_run` 签名与输入：

```rust
fn start_remote_run(
    app: &AppState,
    conversation_id: &str,
    content: &str,
    attachment_ids: Vec<String>,
) -> AppResult<String> {
    let input = SendMessageInput {
        conversation_id: conversation_id.to_string(),
        content: content.to_string(),
        attachment_ids,
        provider_id: None,
        model: None,
        role_id: None,
        reasoning_effort: None,
        stream: Some(true),
        agent_mode: Some(true),
        skill_ids: None,
    };
    // 其余保持原样
}
```

- [ ] **Step 4: 运行测试确认通过**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo test parses_attachment_ids -- --nocapture && cargo check
```

Expected: PASS + 编译成功。

- [ ] **Step 5: 提交（需用户确认）**

```bash
git add src-tauri/src/remote.rs
git commit -m "feat(remote): allow chat messages with attachments"
```

---

### Task 8: 版本号、冒烟脚本与真实端到端验证

**Files:**
- Modify: `src-tauri/Cargo.toml:3`
- Modify: `package.json:4`
- Modify: `src-tauri/tauri.conf.json:4`
- Create: `scripts/remote-comfy-smoke.py`

**Interfaces:**
- Consumes: Task 1-7 的全部接口。
- Produces: 可重复的端到端冒烟脚本。

- [ ] **Step 1: 版本号升到 1.3.0**

三处都改为：

```toml
version = "1.3.0"
```

```json
"version": "1.3.0",
```

```json
"version": "1.3.0",
```

- [ ] **Step 2: 写冒烟脚本**

创建 `scripts/remote-comfy-smoke.py`：

```python
#!/usr/bin/env python3
"""Aico 远程 ComfyUI API 冒烟测试（仅标准库）。"""
import argparse
import json
import mimetypes
import os
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request

def api(base, path, method="GET", body=None, session=None, raw=None, headers=None):
    url = base.rstrip("/") + path
    data = raw
    if data is None and body is not None:
        data = json.dumps(body).encode("utf-8")
    request = urllib.request.Request(url, data=data, method=method)
    if body is not None:
        request.add_header("Content-Type", "application/json")
    if session:
        request.add_header("Authorization", "Bearer " + session)
    for key, value in (headers or {}).items():
        request.add_header(key, value)
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            content = response.read()
            if response.headers.get_content_type() == "application/json":
                return json.loads(content.decode("utf-8"))
            return content
    except urllib.error.HTTPError as error:
        detail = error.read().decode("utf-8", "replace")
        raise SystemExit(f"HTTP {error.code}: {detail}")

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--base", default="http://127.0.0.1:4318")
    parser.add_argument("--pair", required=True)
    parser.add_argument("--workflow", default="")
    parser.add_argument("--prompt", default="一只猫坐在窗台上，电影感")
    parser.add_argument("--image", default="")
    parser.add_argument("--poll", type=int, default=2)
    args = parser.parse_args()

    session = api(args.base, "/api/pair", "POST", {"token": args.pair})["session"]
    status = api(args.base, "/api/status", session=session)
    print("status:", status)
    if status.get("protocol", 0) < 2:
        raise SystemExit("Aico 未升级到 protocol 2")

    workflows = api(args.base, "/api/comfy/workflows", session=session)
    runnable = [item for item in workflows["workflows"] if item["runnable"]]
    if not runnable:
        raise SystemExit("没有可运行工作流")
    workflow = next(
        (item for item in runnable if item["filename"] == args.workflow),
        runnable[0],
    )
    print("workflow:", workflow["name"], "| requiresMedia:", workflow["requiresMedia"])

    conversation = api(args.base, "/api/conversations", "POST", {}, session=session)
    conversation_id = conversation["id"]

    attachment_ids = []
    media = []
    if args.image:
        with open(args.image, "rb") as handle:
            payload = handle.read()
        mime = mimetypes.guess_type(args.image)[0] or "application/octet-stream"
        attachment = api(
            args.base,
            f"/api/conversations/{conversation_id}/attachments",
            "POST",
            session=session,
            raw=payload,
            headers={
                "Content-Type": mime,
                "X-Filename": urllib.parse.quote(os.path.basename(args.image)),
            },
        )
        attachment_ids.append(attachment["id"])
        target = (workflow.get("mediaTargets") or [{}])[0]
        media.append(
            {
                "attachmentId": attachment["id"],
                "slot": target.get("nodeId"),
            }
        )
        print("uploaded:", attachment["id"], attachment.get("width"), attachment.get("height"))

    if workflow.get("requiresMedia") and not media:
        raise SystemExit("该工作流需要素材，请传 --image")

    request = {
        "conversationId": conversation_id,
        "filename": workflow["filename"],
        "prompt": args.prompt,
        "attachmentIds": attachment_ids,
        "media": media,
    }
    if workflow.get("supportsResolution") and workflow.get("resolution"):
        request["aspectRatio"] = workflow["resolution"].get("currentRatio") or "1:1"
        request["megapixels"] = workflow["resolution"].get("currentMegapixels") or 1.0
    run = api(args.base, "/api/comfy/runs", "POST", request, session=session)
    print("run:", run)

    since = 0
    attachments = []
    deadline = time.time() + 600
    while time.time() < deadline:
        events = api(
            args.base,
            f"/api/runs/{run['runId']}/events?since={since}",
            session=session,
        )
        for event in events["events"]:
            kind = event.get("type")
            if kind == "status":
                print("status:", event.get("message"))
            elif kind == "generation":
                print("generation:", event.get("phase"), event.get("queuePosition"))
            elif kind == "artifact":
                attachments = event.get("attachments") or attachments
            elif kind == "done":
                assistant = event.get("assistantMessage") or {}
                metadata = assistant.get("metadata") or {}
                attachments = metadata.get("attachments") or attachments
            elif kind in ("error", "cancelled"):
                print("finished:", kind, event.get("message", ""))
        since = events["next"]
        if events["finished"]:
            break
        time.sleep(args.poll)

    if attachments:
        target = attachments[0]
        data = api(
            args.base,
            f"/api/attachments/{target['id']}",
            session=session,
        )
        path = os.path.join(tempfile.gettempdir(), target.get("name") or "aico-result")
        with open(path, "wb") as handle:
            handle.write(data)
        print("saved:", path)
    else:
        print("no artifact event; check conversation messages")

if __name__ == "__main__":
    main()
```

- [ ] **Step 3: 编译并启动桌面端**

Run:

```bash
cd /d/Auteur/Auteur-tauri/src-tauri && cargo check
cd /d/Auteur/Auteur-tauri && npm run build
```

启动 Aico（`npm run tauri:dev` 或已安装版本），在「设置 → 远程访问」开启 LAN，复制 8 位配对码。

- [ ] **Step 4: 跑冒烟脚本**

纯文生图：

```bash
cd /d/Auteur/Auteur-tauri
python scripts/remote-comfy-smoke.py --base http://127.0.0.1:4318 --pair <配对码>
```

带参考图：

```bash
python scripts/remote-comfy-smoke.py --base http://127.0.0.1:4318 --pair <配对码> \
  --workflow "图像编辑/Krea2 动漫转真人.json" --image "E:/test.png"
```

Expected: 打印 status/workflow/run/阶段事件，最终 `saved: <路径>`；Aico 会话里出现结果消息。

- [ ] **Step 5: 验证鉴权与错误**

```bash
curl -s -o /dev/null -w "%{http_code}\n" http://127.0.0.1:4318/api/comfy/workflows
curl -s -X POST http://127.0.0.1:4318/api/comfy/runs -H "Content-Type: application/json" -d '{}' -w "\n%{http_code}\n"
```

Expected: 无 session 时均 `401`。用脚本的 session 手工请求非法工作流应返回 400/500 且带中文 error。

- [ ] **Step 6: 提交（需用户确认）**

```bash
git add src-tauri/Cargo.toml package.json src-tauri/tauri.conf.json scripts/remote-comfy-smoke.py
git commit -m "chore: release 1.3.0 with remote ComfyUI API"
```

---

## 完成标准

- [ ] `cargo test` 全绿（live 测试除外）。
- [ ] `npm run build` 通过。
- [ ] 冒烟脚本能在真实 Aico + ComfyUI 上完成：配对 → 列表 → 上传 → 运行 → 事件 → 取图。
- [ ] 所有新接口未授权时返回 401；上传超限返回 413；错误体为 `{"error": ...}`。
- [ ] 二维码包含 `v=2&cap=chat,comfy&name=...`，浏览器扫码仍可打开移动网页。
