use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};

use serde_json::{json, Value};
use tauri::ipc::Channel;
use tauri::State;
use tokio_util::sync::CancellationToken;

use crate::error::{AppError, AppResult};
use crate::llm::agent::{
    execute_local_workflow, prompt_id_from_text, should_fail_empty_generation,
    wait_for_generation,
};
use crate::llm::run::{EventEmitter, RunConfig};
use crate::local_workflows::{self, LocalWorkflow};
use crate::mcp::McpClient;
use crate::models::{
    now_ms, Attachment, ChatEvent, ProviderConfig, Role, RunStart, WorkflowPreflight,
    WorkflowRunInput, WorkflowRunMedia, WorkflowRunSource,
};
use crate::state::AppState;
use crate::workflows::{self, PresetInfo, SyncReport};

struct PreparedWorkflowRun {
    start: RunStart,
    run_id: String,
    conversation_id: String,
    assistant_message_id: String,
    cancel: CancellationToken,
    filename: String,
    workflow_name: String,
    prompt: String,
    negative: Option<String>,
    media_json: Vec<Value>,
    attachments: Vec<Attachment>,
    aspect_ratio: Option<String>,
    megapixels: Option<f64>,
    title_update: Option<String>,
    source: Option<WorkflowRunSource>,
    project_id: Option<String>,
    save_to_assets: bool,
    seed: Option<i64>,
    steps: Option<u32>,
    cfg: Option<f64>,
    batch: Option<u32>,
    prompt_id: Option<String>,
}

#[tauri::command]
pub fn workflow_presets() -> Vec<PresetInfo> {
    workflows::presets()
}

#[tauri::command]
pub async fn sync_local_workflows(
    state: State<'_, AppState>,
) -> AppResult<SyncReport> {
    let settings = state.inner.settings.public();
    let connector_id = settings.agent.connector_id.trim().to_string();
    if connector_id.is_empty() {
        return Err(AppError::msg("还没有配置 ComfyUI MCP，请到「设置 → 连接器」连接"));
    }
    let endpoint = state
        .inner
        .connectors
        .ensure_ready(&connector_id, std::time::Duration::from_secs(30))
        .await?;
    let mcp = McpClient::from_endpoint(&endpoint)?;
    mcp.initialize().await?;
    workflows::ensure_local_workflows(&mcp, &settings.gallery.output_dir).await
}

#[tauri::command]
pub fn list_local_workflows(state: State<'_, AppState>) -> Vec<LocalWorkflow> {
    let settings = state.inner.settings.public();
    local_workflows::scan(&settings.comfyui.portable_path)
}

fn collect_combo_strings(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Array(items) => {
            for item in items {
                collect_combo_strings(item, out);
            }
        }
        Value::String(text) => out.push(text.clone()),
        Value::Object(map) => {
            for item in map.values() {
                collect_combo_strings(item, out);
            }
        }
        _ => {}
    }
}

#[tauri::command]
pub async fn preflight_local_workflow(
    state: State<'_, AppState>,
    filename: String,
) -> AppResult<WorkflowPreflight> {
    let settings = state.inner.settings.public();
    let workflows = local_workflows::scan(&settings.comfyui.portable_path);
    let workflow = local_workflows::find(&workflows, &filename).map_err(AppError::msg)?;
    if !crate::comfy::port_open(crate::comfy::COMFY_PORT) {
        return Ok(WorkflowPreflight {
            available: false,
            missing_models: Vec::new(),
            missing_nodes: Vec::new(),
            warnings: vec!["ComfyUI 未运行，已跳过预检".into()],
        });
    }
    let url = format!(
        "http://127.0.0.1:{}/object_info",
        crate::comfy::COMFY_PORT
    );
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|error| AppError::msg(format!("无法创建预检客户端：{error}")))?;
    let response = match client.get(&url).send().await {
        Ok(response) => response,
        Err(error) => {
            return Ok(WorkflowPreflight {
                available: false,
                missing_models: Vec::new(),
                missing_nodes: Vec::new(),
                warnings: vec![format!("无法连接 ComfyUI 预检：{error}")],
            });
        }
    };
    let info: Value = response
        .json()
        .await
        .map_err(|error| AppError::msg(format!("ComfyUI 预检返回无效：{error}")))?;
    let Some(objects) = info.as_object() else {
        return Ok(WorkflowPreflight {
            available: false,
            missing_models: Vec::new(),
            missing_nodes: Vec::new(),
            warnings: vec!["ComfyUI 预检返回格式异常".into()],
        });
    };
    let mut combo_values = Vec::new();
    collect_combo_strings(&info, &mut combo_values);
    let lower_values: Vec<String> = combo_values
        .iter()
        .map(|value| value.replace('\\', "/").to_lowercase())
        .collect();
    let missing_models: Vec<String> = workflow
        .models
        .iter()
        .filter(|model| {
            let needle = model.replace('\\', "/").to_lowercase();
            !lower_values.iter().any(|value| {
                value == &needle
                    || value.ends_with(&format!("/{needle}"))
                    || needle.ends_with(&format!("/{value}"))
            })
        })
        .cloned()
        .collect();
    let frontend_only = [
        "SetNode", "GetNode", "Reroute", "Note", "MarkdownNote", "PrimitiveNode",
    ];
    let missing_nodes: Vec<String> = workflow
        .node_classes
        .iter()
        .filter(|class| !frontend_only.contains(&class.as_str()) && !objects.contains_key(*class))
        .cloned()
        .collect();
    let mut warnings = Vec::new();
    if !missing_models.is_empty() {
        warnings.push("检测到缺少模型，运行时可能被 ComfyUI 拒绝".into());
    }
    if !missing_nodes.is_empty() {
        warnings.push("检测到缺少节点，请先在画布节点管理中安装".into());
    }
    Ok(WorkflowPreflight {
        available: true,
        missing_models,
        missing_nodes,
        warnings,
    })
}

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

/// 应用重启或等待中断后，继续从已提交的 ComfyUI 任务收取结果。
#[tauri::command]
pub fn resume_workflow_run(
    state: State<'_, AppState>,
    assistant_message_id: String,
    channel: Channel<ChatEvent>,
) -> AppResult<RunStart> {
    let app = state.inner().clone();
    let (prepared, prompt_id, queued_at) =
        prepare_resume_workflow(&app, &assistant_message_id)?;
    let channel = Arc::new(channel);
    let emit: EventEmitter = Arc::new(move |event| channel.send(event).is_ok());
    launch_workflow_resume(app, emit, prepared, prompt_id, queued_at)
}

fn comfy_prompt_info(metadata: &Value) -> Option<(String, i64)> {
    let value = metadata.get("comfyPrompt")?;
    let prompt_id = value
        .get("promptId")
        .and_then(Value::as_str)
        .or_else(|| value.as_str())
        .map(str::trim)
        .filter(|id| !id.is_empty())?
        .to_string();
    let queued_at = value
        .get("queuedAt")
        .and_then(Value::as_i64)
        .filter(|value| *value > 0)
        .unwrap_or_else(now_ms);
    Some((prompt_id, queued_at))
}

fn prepare_resume_workflow(
    state: &AppState,
    assistant_message_id: &str,
) -> AppResult<(PreparedWorkflowRun, String, i64)> {
    let assistant = state
        .inner
        .db
        .get_message(assistant_message_id)?
        .ok_or_else(|| AppError::msg("要恢复的消息不存在"))?;
    if assistant.role != "assistant" {
        return Err(AppError::msg("只能恢复 AI 工作流结果"));
    }
    let (prompt_id, queued_at) = comfy_prompt_info(&assistant.metadata)
        .ok_or_else(|| AppError::msg("这条消息没有保存 ComfyUI 任务 id，无法继续收取"))?;
    let messages = state.inner.db.list_messages(&assistant.conversation_id)?;
    let assistant_index = messages
        .iter()
        .position(|item| item.id == assistant.id)
        .ok_or_else(|| AppError::msg("消息不在当前对话里"))?;
    let user = messages[..assistant_index]
        .iter()
        .rev()
        .find(|item| {
            item.role == "user" && item.metadata.get("workflowRun").is_some()
        })
        .cloned()
        .ok_or_else(|| AppError::msg("找不到这次工作流任务的原始参数"))?;
    let run = user
        .metadata
        .get("workflowRun")
        .and_then(Value::as_object)
        .ok_or_else(|| AppError::msg("工作流参数已损坏"))?
        .clone();
    let input = workflow_run_input_from_metadata(&assistant.conversation_id, &run, true)?;
    let conversation = state.inner.db.get_conversation(&assistant.conversation_id)?;
    let portable_path = state
        .inner
        .settings
        .public()
        .comfyui
        .portable_path
        .trim()
        .to_string();
    if portable_path.is_empty() {
        return Err(AppError::msg("请先在设置里选择 ComfyUI 便携包路径"));
    }
    let workflows = local_workflows::scan(&portable_path);
    let workflow = local_workflows::find(&workflows, &input.filename)
        .ok()
        .cloned();
    let workflow_name = run
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| workflow.as_ref().map(|item| item.name.clone()))
        .unwrap_or_else(|| input.filename.clone());
    let project_id = input
        .source
        .as_ref()
        .and_then(|item| item.project_id.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            input
                .source
                .as_ref()
                .and_then(|item| item.asset_id.as_deref())
                .and_then(|asset_id| state.inner.db.asset_project_id(asset_id).ok().flatten())
        })
        .or_else(|| conversation.project_id.clone());
    let media_json = run
        .get("media")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let (run_id, cancel) = state.begin_run(&assistant.conversation_id, false)?;
    let start = RunStart {
        run_id: run_id.clone(),
        conversation_id: assistant.conversation_id.clone(),
        user_message: user,
        assistant_message: assistant.clone(),
    };
    Ok((
        PreparedWorkflowRun {
            start,
            run_id,
            conversation_id: assistant.conversation_id.clone(),
            assistant_message_id: assistant.id.clone(),
            cancel,
            filename: input.filename,
            workflow_name,
            prompt: input.prompt,
            negative: input.negative_prompt,
            media_json,
            attachments: Vec::new(),
            aspect_ratio: input.aspect_ratio,
            megapixels: input.megapixels,
            title_update: None,
            source: input.source,
            project_id,
            save_to_assets: input.save_to_assets.unwrap_or(true),
            seed: input.seed,
            steps: input.steps,
            cfg: input.cfg,
            batch: input.batch,
            prompt_id: Some(prompt_id.clone()),
        },
        prompt_id,
        queued_at,
    ))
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

fn workflow_retry_input(
    state: &AppState,
    assistant_message_id: &str,
) -> AppResult<WorkflowRunInput> {
    let message = state
        .inner
        .db
        .get_message(assistant_message_id)?
        .ok_or_else(|| AppError::msg("要重试的消息不存在"))?;
    if message.role != "assistant" {
        return Err(AppError::msg("只能重试 AI 生成的工作流结果"));
    }
    let run = message
        .metadata
        .get("workflowRun")
        .and_then(Value::as_object)
        .ok_or_else(|| AppError::msg("这条消息没有保存可重试的工作流参数"))?;
    workflow_run_input_from_metadata(&message.conversation_id, run, true)
}

fn workflow_run_input_from_metadata(
    conversation_id: &str,
    run: &serde_json::Map<String, Value>,
    retry: bool,
) -> AppResult<WorkflowRunInput> {
    let filename = run
        .get("filename")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::msg("工作流参数缺少 filename"))?
        .to_string();
    let media = run
        .get("media")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(retry_media_choice).collect())
        .unwrap_or_default();
    Ok(WorkflowRunInput {
        conversation_id: conversation_id.to_string(),
        filename,
        prompt: run
            .get("prompt")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        negative_prompt: run
            .get("negativePrompt")
            .and_then(Value::as_str)
            .map(str::to_string),
        media,
        attachment_ids: Vec::new(),
        aspect_ratio: run
            .get("aspectRatio")
            .and_then(Value::as_str)
            .map(str::to_string),
        megapixels: run.get("megapixels").and_then(Value::as_f64),
        retry,
        source: run
            .get("origin")
            .and_then(|value| serde_json::from_value(value.clone()).ok()),
        save_to_assets: run.get("saveToAssets").and_then(Value::as_bool),
        seed: run.get("seed").and_then(Value::as_i64),
        steps: run.get("steps").and_then(Value::as_u64).map(|value| value as u32),
        cfg: run.get("cfg").and_then(Value::as_f64),
        batch: run.get("batch").and_then(Value::as_u64).map(|value| value as u32),
    })
}

fn retry_media_choice(value: &Value) -> Option<WorkflowRunMedia> {
    let object = value.as_object()?;
    let text = |keys: &[&str]| {
        keys.iter().find_map(|key| {
            object
                .get(*key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
        })
    };
    let attachment_id = text(&["attachment_id", "attachmentId"]);
    let asset_id = text(&["asset_id", "assetId"]);
    if attachment_id.is_none() && asset_id.is_none() {
        return None;
    }
    Some(WorkflowRunMedia {
        attachment_id,
        asset_id,
        slot: text(&["slot"]),
    })
}

fn prepare_workflow_run(
    state: &AppState,
    input: WorkflowRunInput,
) -> AppResult<PreparedWorkflowRun> {
    let conversation = state.inner.db.get_conversation(&input.conversation_id)?;
    let source = input.source.clone();
    let project_id = source
        .as_ref()
        .and_then(|item| item.project_id.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            source
                .as_ref()
                .and_then(|item| item.asset_id.as_deref())
                .and_then(|asset_id| state.inner.db.asset_project_id(asset_id).ok().flatten())
        })
        .or_else(|| conversation.project_id.clone());
    let save_to_assets = input.save_to_assets.unwrap_or(true);
    let seed = input.seed;
    let steps = input.steps;
    let cfg = input.cfg;
    let batch = input.batch;
    let filename = input.filename.trim().to_string();
    if filename.is_empty() {
        return Err(AppError::msg("请选择工作流"));
    }
    let prompt: String = input.prompt.trim().chars().take(6000).collect();
    let negative = input
        .negative_prompt
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let media_json = workflow_media_json(&input.media)?;
    let media_inputs =
        local_workflows::parse_media_inputs(Some(&Value::Array(media_json.clone())))
            .map_err(AppError::msg)?;
    let aspect_ratio = input
        .aspect_ratio
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let megapixels = input.megapixels;
    let resolution_request = local_workflows::parse_resolution_request(&json!({
        "aspect_ratio": aspect_ratio,
        "megapixels": megapixels,
    }))
    .map_err(AppError::msg)?;

    let settings = state.inner.settings.public();
    let portable_path = settings.comfyui.portable_path.trim();
    if portable_path.is_empty() {
        return Err(AppError::msg("请先在设置里选择 ComfyUI 便携包路径"));
    }
    let workflows = local_workflows::scan(portable_path);
    let workflow = local_workflows::find(&workflows, &filename)
        .map_err(AppError::msg)?
        .clone();
    if let Some(reason) = workflow.run_block_reason() {
        return Err(AppError::msg(format!(
            "工作流「{}」不能直接运行：{reason}",
            workflow.filename
        )));
    }
    if resolution_request.is_some() && workflow.resolution_targets.is_empty() {
        return Err(AppError::msg(format!(
            "工作流「{}」不支持调整分辨率，请使用它保存的尺寸",
            workflow.name
        )));
    }

    let conversation_attachments = conversation_attachment_ids(state, &input.conversation_id)?;
    let mut allowed_attachments = conversation_attachments.clone();
    let mut requested_attachment_ids: Vec<String> = Vec::new();
    for id in &input.attachment_ids {
        let id = id.trim();
        if id.is_empty() {
            continue;
        }
        if !requested_attachment_ids.iter().any(|item| item == id) {
            requested_attachment_ids.push(id.to_string());
        }
    }
    if requested_attachment_ids.len() > 8 {
        return Err(AppError::msg("一次最多添加 8 个附件"));
    }
    let input_attachments = state
        .inner
        .db
        .get_attachments(&requested_attachment_ids)?;
    if input_attachments.len() != requested_attachment_ids.len() {
        return Err(AppError::msg("部分附件已失效，请重新选择"));
    }
    for item in &input_attachments {
        allowed_attachments.insert(item.id.clone());
    }

    let mut attachment_ids: Vec<String> = requested_attachment_ids.clone();
    for media in &media_inputs {
        if let Some(asset_id) = media.asset_id.as_deref() {
            let asset = state
                .inner
                .db
                .get_asset(asset_id)?
                .ok_or_else(|| AppError::msg(format!("资产 {asset_id} 不存在")))?;
            if !matches!(asset.kind.as_str(), "image" | "video" | "audio") {
                return Err(AppError::msg(format!(
                    "资产「{}」不是图片或视频，不能作为工作流素材",
                    asset.name
                )));
            }
        }
        if !media.attachment_id.is_empty() {
            if !allowed_attachments.contains(&media.attachment_id) {
                return Err(AppError::msg("所选附件不属于当前对话，请重新选择"));
            }
            if !attachment_ids
                .iter()
                .any(|item| item == &media.attachment_id)
            {
                attachment_ids.push(media.attachment_id.clone());
            }
        }
    }
    let attachments = state.inner.db.get_attachments(&attachment_ids)?;
    if attachments.len() != attachment_ids.len() {
        return Err(AppError::msg("部分附件已失效，请重新选择"));
    }

    let (run_id, cancel) = state.begin_run(&input.conversation_id, false)?;
    let result = (|| -> AppResult<PreparedWorkflowRun> {
        let user_metadata = json!({
            "workflowRun": {
                "filename": workflow.filename.clone(),
                "name": workflow.name.clone(),
                "prompt": prompt.clone(),
                "negativePrompt": negative.clone(),
                "aspectRatio": aspect_ratio.clone(),
                "megapixels": megapixels,
                "media": media_json.clone(),
                "ok": false,
                "source": "manual",
                "origin": source.clone(),
                "saveToAssets": save_to_assets,
                "seed": seed,
                "steps": steps,
                "cfg": cfg,
                "batch": batch,
            },
            "attachments": input_attachments,
        });
        let user_text = if input.retry {
            format!("重新运行工作流「{}」", workflow.name)
        } else {
            format!("用工作流「{}」生成", workflow.name)
        };
        let user = state.inner.db.add_message(
            &input.conversation_id,
            "user",
            &user_text,
            "",
            user_metadata,
            settings.chat.auto_title,
        )?;
        if !requested_attachment_ids.is_empty() {
            state.inner.db.attach_to_message(
                &requested_attachment_ids,
                &input.conversation_id,
                &user.id,
            )?;
        }
        let assistant = state.inner.db.add_assistant_placeholder(
            &input.conversation_id,
            &run_id,
            "aico-workflow",
            "Aico",
            &workflow.name,
        )?;
        let updated = state.inner.db.get_conversation(&input.conversation_id)?;
        let title_update =
            (updated.title != conversation.title).then_some(updated.title.clone());
        Ok(PreparedWorkflowRun {
            start: RunStart {
                run_id: run_id.clone(),
                conversation_id: input.conversation_id.clone(),
                user_message: user,
                assistant_message: assistant.clone(),
            },
            run_id: run_id.clone(),
            conversation_id: input.conversation_id.clone(),
            assistant_message_id: assistant.id,
            cancel: cancel.clone(),
            filename: workflow.filename.clone(),
            workflow_name: workflow.name.clone(),
            prompt,
            negative,
            media_json,
            attachments,
            aspect_ratio,
            megapixels,
            title_update,
            source,
            project_id,
            save_to_assets,
            seed,
            steps,
            cfg,
            batch,
            prompt_id: None,
        })
    })();
    match result {
        Ok(prepared) => Ok(prepared),
        Err(error) => {
            state.finish_run(&run_id);
            Err(error)
        }
    }
}

fn workflow_media_json(items: &[WorkflowRunMedia]) -> AppResult<Vec<Value>> {
    if items.len() > 8 {
        return Err(AppError::msg("一次最多填入 8 个素材"));
    }
    let mut output = Vec::new();
    for item in items {
        let attachment_id = item
            .attachment_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let asset_id = item
            .asset_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        if attachment_id.is_some() == asset_id.is_some() {
            return Err(AppError::msg(
                "每个素材需要且只能提供一个 attachment_id 或 asset_id",
            ));
        }
        let mut object = serde_json::Map::new();
        if let Some(id) = attachment_id {
            object.insert("attachment_id".into(), Value::String(id.to_string()));
        }
        if let Some(id) = asset_id {
            object.insert("asset_id".into(), Value::String(id.to_string()));
        }
        if let Some(slot) = item
            .slot
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            object.insert("slot".into(), Value::String(slot.to_string()));
        }
        output.push(Value::Object(object));
    }
    Ok(output)
}

fn conversation_attachment_ids(
    state: &AppState,
    conversation_id: &str,
) -> AppResult<HashSet<String>> {
    let messages = state.inner.db.list_messages(conversation_id)?;
    let mut ids = HashSet::new();
    for message in messages {
        if let Some(items) = message.metadata.get("attachments").and_then(Value::as_array) {
            for value in items {
                if let Some(id) = value.get("id").and_then(Value::as_str) {
                    if !id.is_empty() {
                        ids.insert(id.to_string());
                    }
                }
            }
        }
    }
    Ok(ids)
}

pub fn start_workflow_input(
    app: AppState,
    input: WorkflowRunInput,
    emitter_for: impl FnOnce(&str) -> EventEmitter,
) -> AppResult<RunStart> {
    let prepared = prepare_workflow_run(&app, input)?;
    let emit = emitter_for(&prepared.run_id);
    launch_workflow_run(app, emit, prepared)
}

fn launch_workflow_run(
    state: AppState,
    emit: EventEmitter,
    prepared: PreparedWorkflowRun,
) -> AppResult<RunStart> {
    if let Some(title) = &prepared.title_update {
        let _ = emit(ChatEvent::TitleUpdated { title: title.clone() });
    }
    let started = ChatEvent::Started {
        run_id: prepared.run_id.clone(),
        user_message: prepared.start.user_message.clone(),
        assistant_message: prepared.start.assistant_message.clone(),
    };
    if !emit(started) {
        state.finish_run(&prepared.run_id);
        return Err(AppError::msg("客户端连接已断开，工作流生成已取消"));
    }
    let start = prepared.start.clone();
    tauri::async_runtime::spawn(async move {
        let run_id = prepared.run_id.clone();
        if let Err(error) = execute_workflow_run(&state, &emit, prepared).await {
            eprintln!("workflow run {run_id} failed: {error}");
        }
        state.finish_run(&run_id);
    });
    Ok(start)
}

async fn ensure_workflow_mcp(
    state: &AppState,
    emit: &EventEmitter,
    cancel: &CancellationToken,
) -> AppResult<McpClient> {
    let settings = state.inner.settings.public();
    let portable_path = settings.comfyui.portable_path.trim().to_string();
    if portable_path.is_empty() {
        return Err(AppError::msg("请先在设置里选择 ComfyUI 便携包路径"));
    }
    let before = state.inner.comfy.status();
    if matches!(before.state.as_str(), "stopped" | "error") {
        let _ = emit(ChatEvent::Status {
            message: "正在启动本地 ComfyUI…".into(),
        });
        let _ = state
            .inner
            .comfy
            .ensure_started(&portable_path, &settings.comfyui.launch_args);
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let status = state.inner.comfy.status();
            if matches!(status.state.as_str(), "running" | "external") {
                break;
            }
            if status.state == "error" {
                return Err(AppError::msg(format!(
                    "ComfyUI 启动失败：{}",
                    status.detail
                )));
            }
            if Instant::now() >= deadline {
                break;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }
    if cancel.is_cancelled() {
        return Err(AppError::Cancelled);
    }
    let connector_id = settings.agent.connector_id.trim().to_string();
    if connector_id.is_empty() {
        return Err(AppError::msg(
            "还没有配置 ComfyUI MCP，请到「设置 → 连接器」连接",
        ));
    }
    let _ = emit(ChatEvent::Status {
        message: "正在连接 ComfyUI MCP…".into(),
    });
    let endpoint = state
        .inner
        .connectors
        .ensure_ready(&connector_id, Duration::from_secs(30))
        .await?;
    let mcp = McpClient::from_endpoint(&endpoint)?;
    mcp.initialize().await?;
    if cancel.is_cancelled() {
        return Err(AppError::Cancelled);
    }
    Ok(mcp)
}

fn launch_workflow_resume(
    state: AppState,
    emit: EventEmitter,
    prepared: PreparedWorkflowRun,
    prompt_id: String,
    queued_at: i64,
) -> AppResult<RunStart> {
    let started = ChatEvent::Started {
        run_id: prepared.run_id.clone(),
        user_message: prepared.start.user_message.clone(),
        assistant_message: prepared.start.assistant_message.clone(),
    };
    if !emit(started) {
        state.finish_run(&prepared.run_id);
        return Err(AppError::msg("客户端连接已断开，恢复任务已取消"));
    }
    let start = prepared.start.clone();
    tauri::async_runtime::spawn(async move {
        let run_id = prepared.run_id.clone();
        if let Err(error) =
            execute_workflow_resume(&state, &emit, prepared, prompt_id, queued_at).await
        {
            eprintln!("workflow resume {run_id} failed: {error}");
        }
        state.finish_run(&run_id);
    });
    Ok(start)
}

async fn execute_workflow_resume(
    state: &AppState,
    emit: &EventEmitter,
    prepared: PreparedWorkflowRun,
    prompt_id: String,
    queued_at: i64,
) -> AppResult<()> {
    let portable_path = state
        .inner
        .settings
        .public()
        .comfyui
        .portable_path
        .trim()
        .to_string();
    let _ = emit(ChatEvent::Status {
        message: format!("正在检查 ComfyUI 任务「{}」…", prepared.workflow_name),
    });
    let mcp = match ensure_workflow_mcp(state, emit, &prepared.cancel).await {
        Ok(mcp) => mcp,
        Err(error) => {
            let duration_ms = now_ms().saturating_sub(queued_at).max(0);
            if error.is_cancelled() {
                return finish_workflow_run(
                    state,
                    emit,
                    &prepared,
                    "cancelled",
                    "已停止收取工作流结果。",
                    None,
                    Vec::new(),
                    duration_ms,
                );
            }
            return finish_workflow_run(
                state,
                emit,
                &prepared,
                "error",
                "恢复工作流任务失败。",
                Some(&error.to_string()),
                Vec::new(),
                duration_ms,
            );
        }
    };
    resume_workflow_outputs(
        state,
        emit,
        prepared,
        prompt_id,
        queued_at,
        &mcp,
        &portable_path,
    )
    .await
}

async fn resume_workflow_outputs(
    state: &AppState,
    emit: &EventEmitter,
    prepared: PreparedWorkflowRun,
    prompt_id: String,
    queued_at: i64,
    mcp: &McpClient,
    portable_path: &str,
) -> AppResult<()> {
    let config = workflow_config(&prepared);
    let started_wall = UNIX_EPOCH + Duration::from_millis(queued_at.max(0) as u64);
    let workflows = local_workflows::scan(portable_path);
    let workflow = local_workflows::find(&workflows, &prepared.filename)
        .ok()
        .cloned();
    let vram_class = workflow
        .as_ref()
        .map(|item| {
            crate::vram::TaskClass::for_workflow(&item.kind, &item.outputs)
        })
        .unwrap_or(crate::vram::TaskClass::ComfyImage);
    let _vram_guard = match crate::vram::yield_for_task(vram_class) {
        Ok(guard) => guard,
        Err(error) => {
            let duration_ms = now_ms().saturating_sub(queued_at).max(0);
            return finish_workflow_run(
                state,
                emit,
                &prepared,
                "error",
                "收取工作流结果失败。",
                Some(&error),
                Vec::new(),
                duration_ms,
            );
        }
    };
    let outputs = workflow
        .as_ref()
        .map(|item| item.outputs.clone())
        .unwrap_or_default();
    let expect_video = workflow.as_ref().map(|item| item.kind == "video").unwrap_or(false);
    let media_client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| AppError::msg(format!("无法创建媒体下载客户端：{error}")))?;
    let mut artifacts = Vec::new();
    let mut seen_urls = HashSet::new();
    let outcome = match wait_for_generation(
        state,
        mcp,
        &media_client,
        &config,
        &prompt_id,
        None,
        started_wall,
        portable_path,
        &prepared.prompt,
        &prepared.filename,
        expect_video,
        &mut artifacts,
        &mut seen_urls,
        emit,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) => {
            let duration_ms = now_ms().saturating_sub(queued_at).max(0);
            if error.is_cancelled() {
                return finish_workflow_run(
                    state,
                    emit,
                    &prepared,
                    "cancelled",
                    "已停止收取工作流结果。",
                    None,
                    artifacts,
                    duration_ms,
                );
            }
            return finish_workflow_run(
                state,
                emit,
                &prepared,
                "error",
                "收取工作流结果失败。",
                Some(&error.to_string()),
                artifacts,
                duration_ms,
            );
        }
    };
    let duration_ms = now_ms().saturating_sub(queued_at).max(0);
    if outcome.phase == "error" {
        return finish_workflow_run(
            state,
            emit,
            &prepared,
            "error",
            "ComfyUI 任务已结束，但没有成功完成。",
            Some(&outcome.note),
            artifacts,
            duration_ms,
        );
    }
    if !outcome.done {
        let seconds = outcome.elapsed_ms / 1000;
        return finish_workflow_run(
            state,
            emit,
            &prepared,
            "interrupted",
            &format!(
                "ComfyUI 任务「{}」仍在运行（已等待 {seconds} 秒）。稍后可以再次收取结果。",
                prepared.workflow_name
            ),
            None,
            artifacts,
            duration_ms,
        );
    }
    if should_fail_empty_generation(&outputs, true, outcome.media_saved) {
        return finish_workflow_run(
            state,
            emit,
            &prepared,
            "error",
            "任务已完成，但 ComfyUI history 里没有可回传的产物。",
            Some("可能 ComfyUI 已重启或 history 已清空；可以用同参数重跑。"),
            artifacts,
            duration_ms,
        );
    }
    let content = format!(
        "已恢复工作流「{}」，取回 {} 个产物。",
        prepared.workflow_name,
        outcome.media_saved.max(artifacts.len())
    );
    finish_workflow_run(
        state,
        emit,
        &prepared,
        "done",
        &content,
        None,
        artifacts,
        duration_ms,
    )
}

async fn execute_workflow_run(
    state: &AppState,
    emit: &EventEmitter,
    prepared: PreparedWorkflowRun,
) -> AppResult<()> {
    let started = Instant::now();
    let config = workflow_config(&prepared);
    let portable_path = state
        .inner
        .settings
        .public()
        .comfyui
        .portable_path
        .trim()
        .to_string();
    let _ = emit(ChatEvent::Status {
        message: format!("准备运行工作流「{}」…", prepared.workflow_name),
    });

    let mcp = match ensure_workflow_mcp(state, emit, &config.cancel).await {
        Ok(mcp) => mcp,
        Err(error) => {
            let duration_ms = started.elapsed().as_millis() as i64;
            if error.is_cancelled() {
                return finish_workflow_run(
                    state,
                    emit,
                    &prepared,
                    "cancelled",
                    "已停止工作流生成。",
                    None,
                    Vec::new(),
                    duration_ms,
                );
            }
            return finish_workflow_run(
                state,
                emit,
                &prepared,
                "error",
                "工作流执行失败。",
                Some(&error.to_string()),
                Vec::new(),
                duration_ms,
            );
        }
    };

    let workflows = local_workflows::scan(&portable_path);
    let media_client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| AppError::msg(format!("无法创建媒体下载客户端：{error}")))?;
    let mut artifacts = Vec::new();
    let mut seen_urls = HashSet::new();
    let args = json!({
        "filename": prepared.filename.clone(),
        "prompt": prepared.prompt.clone(),
        "negative_prompt": prepared.negative.clone(),
        "media": prepared.media_json.clone(),
        "aspect_ratio": prepared.aspect_ratio.clone(),
        "megapixels": prepared.megapixels,
        "seed": prepared.seed,
        "steps": prepared.steps,
        "cfg": prepared.cfg,
        "batch": prepared.batch,
        "wait": true,
    });
    let result = execute_local_workflow(
        state,
        &mcp,
        &media_client,
        &config,
        args,
        &workflows,
        &portable_path,
        &prepared.prompt,
        &prepared.attachments,
        &mut artifacts,
        &mut seen_urls,
        emit,
    )
    .await;
    let duration_ms = started.elapsed().as_millis() as i64;
    match result {
        Ok(text) => {
            let status = if text.contains("仍在运行") {
                "interrupted"
            } else {
                "done"
            };
            finish_workflow_run(
                state,
                emit,
                &prepared,
                status,
                &text,
                None,
                artifacts,
                duration_ms,
            )
        }
        Err(error) if error.is_cancelled() => finish_workflow_run(
            state,
            emit,
            &prepared,
            "cancelled",
            "已停止工作流生成。",
            None,
            artifacts,
            duration_ms,
        ),
        Err(error) => finish_workflow_run(
            state,
            emit,
            &prepared,
            "error",
            "工作流执行失败。",
            Some(&error.to_string()),
            artifacts,
            duration_ms,
        ),
    }
}

fn workflow_config(prepared: &PreparedWorkflowRun) -> RunConfig {
    RunConfig {
        run_id: prepared.run_id.clone(),
        conversation_id: prepared.conversation_id.clone(),
        assistant_message_id: prepared.assistant_message_id.clone(),
        provider: ProviderConfig {
            id: "aico-workflow".into(),
            name: "Aico 工作流".into(),
            kind: "local".into(),
            base_url: String::new(),
            request_format: "aico".into(),
            model: prepared.workflow_name.clone(),
            api_key: String::new(),
            context_window: None,
            max_output_tokens: None,
            temperature: None,
            reasoning_effort: "auto".into(),
            supports_images: None,
            pricing: Default::default(),
            preset_id: None,
            created_at: 0,
            updated_at: 0,
        },
        role_id: "workflow".into(),
        role: Role {
            id: "workflow".into(),
            name: "工作流".into(),
            emoji: "▤".into(),
            system_prompt: String::new(),
            built_in: true,
            skill_ids: Vec::new(),
            tool_ids: None,
            created_at: 0,
            updated_at: 0,
        },
        model: prepared.workflow_name.clone(),
        request_effort: "auto".into(),
        stream_enabled: false,
        show_reasoning: false,
        agent_mode: false,
        skill_ids: None,
        cancel: prepared.cancel.clone(),
        approval_mode: "auto".into(),
        generation: Arc::new(Mutex::new(None)),
        denied_tools: Arc::new(Mutex::new(HashSet::new())),
        subagent_depth: 0,
    }
}

/// 工作流结果图自动进入资产库，带来源与项目标记，避免每次手点“存入资产”。
fn seed_from_workflow_text(text: &str) -> Option<i64> {
    let rest = text.split("seed=").nth(1)?;
    let digits: String = rest.chars().take_while(|ch| ch.is_ascii_digit()).collect();
    digits.parse().ok()
}

pub(crate) fn persist_workflow_assets(
    state: &AppState,
    attachments: &[Attachment],
    filename: &str,
    workflow_name: &str,
    prompt: &str,
    source: Option<&WorkflowRunSource>,
    project_id: Option<&str>,
) {
    let images: Vec<&Attachment> = attachments
        .iter()
        .filter(|item| item.kind == "image")
        .collect();
    let total = images.len();
    for (index, attachment) in images.into_iter().enumerate() {
        if state
            .inner
            .db
            .find_asset_by_path(&attachment.path)
            .ok()
            .flatten()
            .is_some()
        {
            continue;
        }
        let marker = format!("attachment:{}", attachment.id);
        let already_saved = state
            .inner
            .db
            .search_assets(&marker, Some("image"), 8)
            .map(|items| {
                items
                    .into_iter()
                    .any(|item| item.tags.iter().any(|tag| tag == &marker))
            })
            .unwrap_or(false);
        if already_saved {
            continue;
        }
        let Ok(mut asset) = crate::commands::assets::build_media_asset(
            &state.inner.attachments,
            &state.inner.data_dir,
            &attachment.path,
            "image",
            "other".to_string(),
        ) else {
            continue;
        };
        asset.source = "workflow".into();
        asset.content = if prompt.trim().is_empty() {
            workflow_name.to_string()
        } else {
            prompt.to_string()
        };
        if let Some(name) = source
            .map(|item| item.name.trim())
            .filter(|value| !value.is_empty())
        {
            let suffix = if total > 1 {
                format!(" {}/{}", index + 1, total)
            } else {
                String::new()
            };
            asset.name = format!("{name} · 继续创作{suffix}")
                .chars()
                .take(120)
                .collect();
        }
        let mut tags = vec![
            "workflow".to_string(),
            "aico".to_string(),
            marker,
            format!("workflow:{filename}"),
        ];
        if let Some(source) = source {
            if let Some(id) = source
                .asset_id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                tags.push(format!("lineage:{id}"));
            }
            if let Some(id) = source
                .attachment_id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                tags.push(format!("lineage-attachment:{id}"));
            }
        }
        asset.tags = tags;
        if state.inner.db.insert_asset(&asset).is_ok() {
            if let Some(project_id) = project_id {
                let _ = state.inner.db.set_asset_project(&asset.id, Some(project_id));
            }
        }
    }
}

fn finish_workflow_run(
    state: &AppState,
    emit: &EventEmitter,
    prepared: &PreparedWorkflowRun,
    status: &str,
    content: &str,
    error: Option<&str>,
    attachments: Vec<Attachment>,
    duration_ms: i64,
) -> AppResult<()> {
    let prompt_note = (!prepared.prompt.trim().is_empty()
        && (content.contains("提示词未写入")
            || content.contains("prompt 未写入")
            || content.contains("没有可写提示词")))
    .then(|| "提示词未写入，本次沿用工作流默认值".to_string());
    let prompt_id = prepared
        .prompt_id
        .clone()
        .or_else(|| prompt_id_from_text(content))
        .or_else(|| {
            state
                .inner
                .db
                .get_message(&prepared.assistant_message_id)
                .ok()
                .flatten()
                .and_then(|message| {
                    message
                        .metadata
                        .pointer("/comfyPrompt/promptId")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
        });
    let seed = seed_from_workflow_text(content).or(prepared.seed);
    let extra = json!({
        "attachments": &attachments,
        "workflowRun": {
            "filename": prepared.filename.clone(),
            "name": prepared.workflow_name.clone(),
            "prompt": prepared.prompt.clone(),
            "negativePrompt": prepared.negative.clone(),
            "aspectRatio": prepared.aspect_ratio.clone(),
            "megapixels": prepared.megapixels,
            "media": prepared.media_json.clone(),
            "ok": status == "done",
            "promptId": prompt_id,
            "source": "manual",
            "origin": prepared.source.clone(),
            "promptApplied": prompt_note.is_none(),
            "promptNote": prompt_note,
            "seed": seed,
            "saveToAssets": prepared.save_to_assets,
            "steps": prepared.steps,
            "cfg": prepared.cfg,
            "batch": prepared.batch,
        },
        "generatedAt": now_ms(),
    });
    let assistant = state.inner.db.finalize_assistant(
        &prepared.assistant_message_id,
        content,
        "",
        status,
        None,
        None,
        duration_ms,
        0,
        error,
        Some(extra),
    )?;
    if prepared.save_to_assets {
        persist_workflow_assets(
            state,
            &attachments,
            &prepared.filename,
            &prepared.workflow_name,
            &prepared.prompt,
            prepared.source.as_ref(),
            prepared.project_id.as_deref(),
        );
    }
    let ids: Vec<String> = attachments.iter().map(|item| item.id.clone()).collect();
    let _ = state
        .inner
        .db
        .attach_to_message(&ids, &prepared.conversation_id, &assistant.id);
    let conversation = state
        .inner
        .db
        .get_conversation(&prepared.conversation_id)?;
    match status {
        "cancelled" => {
            let _ = emit(ChatEvent::Cancelled {
                assistant_message: assistant,
                conversation,
            });
        }
        "error" => {
            let _ = emit(ChatEvent::Error {
                message: error.unwrap_or("工作流执行失败").to_string(),
                assistant_message: Some(assistant),
                conversation,
            });
        }
        _ => {
            let _ = emit(ChatEvent::Done {
                assistant_message: assistant,
                conversation,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::attachments::AttachmentManager;
    use crate::comfy::{ComfyLocalManager, ComfyMaintenance};
    use crate::connectors::ConnectorManager;
    use crate::db::Db;
    use crate::models::{Asset, CreateConversationInput};
    use crate::settings::SettingsStore;
    use crate::state::AppStateInner;

    #[tokio::test]
    #[ignore = "requires live ComfyUI on 8188 and comfyui-mcp on 9100"]
    async fn live_workflow_from_card_run() {
        let dir = std::env::temp_dir().join(format!(
            "aico-workflow-from-card-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let state = AppState {
            inner: Arc::new(AppStateInner {
                data_dir: dir.clone(),
                db: Db::new(dir.join("chat.db")).unwrap(),
                settings: SettingsStore::load(dir.join("config.json")).unwrap(),
                attachments: AttachmentManager::new(&dir).unwrap(),
                connectors: ConnectorManager::new(dir.clone()).unwrap(),
                comfy: ComfyLocalManager::new(),
                comfy_maintenance: ComfyMaintenance::new(),
                jobs: crate::jobs::JobManager::default(),
                runs: Mutex::new(HashMap::new()),
                conversation_runs: Mutex::new(HashMap::new()),
                approvals: Mutex::new(HashMap::new()),
                interjections: Mutex::new(HashMap::new()),
                todos: Mutex::new(HashMap::new()),
            }),
        };
        let mut settings = state.inner.settings.public();
        settings.comfyui.portable_path = "E:/ComfyUI".into();
        settings.agent.connector_id = "comfyui-mcp".into();
        state.inner.settings.replace_settings(settings).unwrap();

        let source = std::path::PathBuf::from(
            "E:/ComfyUI/ComfyUI/input/ad75c8f928870dea3ada9133fdc51b4c.jpg",
        );
        if !source.is_file() {
            eprintln!("skip: live image missing");
            return;
        }
        let asset = Asset {
            id: uuid::Uuid::new_v4().to_string(),
            kind: "image".into(),
            subtype: "other".into(),
            name: "live-reference.jpg".into(),
            content: String::new(),
            path: source.to_string_lossy().to_string(),
            thumb_path: None,
            mime: "image/jpeg".into(),
            size: std::fs::metadata(&source).unwrap().len() as i64,
            width: None,
            height: None,
            model: String::new(),
            tags: Vec::new(),
            source: "test".into(),
            created_at: now_ms(),
        };
        state.inner.db.insert_asset(&asset).unwrap();
        let conversation = state
            .inner
            .db
            .create_conversation(CreateConversationInput::default())
            .unwrap();
        let prepared = prepare_workflow_run(
            &state,
            WorkflowRunInput {
                conversation_id: conversation.id.clone(),
                filename: "图像编辑/Krea2 动漫转真人.json".into(),
                prompt: String::new(),
                negative_prompt: None,
                media: vec![WorkflowRunMedia {
                    attachment_id: None,
                    asset_id: Some(asset.id.clone()),
                    slot: None,
                }],
                attachment_ids: Vec::new(),
                aspect_ratio: None,
                megapixels: None,
                retry: false,
                source: None,
                save_to_assets: None,
                seed: None,
                steps: None,
                cfg: None,
                batch: None,
            },
        )
        .unwrap();
        let emit: EventEmitter = Arc::new(|_| true);
        execute_workflow_run(&state, &emit, prepared).await.unwrap();
        let messages = state.inner.db.list_messages(&conversation.id).unwrap();
        let assistant = messages
            .iter()
            .rev()
            .find(|message| message.role == "assistant")
            .unwrap();
        assert_eq!(
            assistant.metadata.get("status").and_then(Value::as_str),
            Some("done")
        );
        assert!(!assistant
            .metadata
            .get("attachments")
            .and_then(Value::as_array)
            .map(|items| items.is_empty())
            .unwrap_or(true));

        let _ = state.inner.comfy.stop();
        state.inner.connectors.stop_all();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_saved_retry_media() {
        let attachment = retry_media_choice(&serde_json::json!({
            "attachment_id": "att-1",
            "slot": "node-3"
        }))
        .unwrap();
        assert_eq!(attachment.attachment_id.as_deref(), Some("att-1"));
        assert_eq!(attachment.asset_id, None);
        assert_eq!(attachment.slot.as_deref(), Some("node-3"));

        let asset = retry_media_choice(&serde_json::json!({
            "assetId": "asset-1"
        }))
        .unwrap();
        assert_eq!(asset.asset_id.as_deref(), Some("asset-1"));
        assert!(retry_media_choice(&serde_json::json!({"slot": "x"})).is_none());
    }

    #[test]
    fn reads_persisted_comfy_prompt() {
        let metadata = serde_json::json!({
            "comfyPrompt": {"promptId": "abc-123", "queuedAt": 1700000000000i64}
        });
        assert_eq!(
            comfy_prompt_info(&metadata),
            Some(("abc-123".to_string(), 1700000000000))
        );
        let legacy = serde_json::json!({"comfyPrompt": "raw-id"});
        assert_eq!(comfy_prompt_info(&legacy).unwrap().0, "raw-id");
        assert!(comfy_prompt_info(&serde_json::json!({})).is_none());
    }

    #[test]
    fn rebuilds_workflow_input_from_user_metadata() {
        let run = serde_json::json!({
            "filename": "图片编辑/测试.json",
            "prompt": "把背景换成雪天",
            "negativePrompt": "模糊",
            "aspectRatio": "3:4",
            "megapixels": 1.5,
            "media": [{"attachment_id": "att-1", "slot": "7"}],
            "origin": {"assetId": "asset-9", "name": "原图"},
            "saveToAssets": false,
            "seed": 42,
            "steps": 12,
            "cfg": 4.5,
            "batch": 2
        })
        .as_object()
        .unwrap()
        .clone();
        let input = workflow_run_input_from_metadata("conv-1", &run, true).unwrap();
        assert_eq!(input.conversation_id, "conv-1");
        assert_eq!(input.filename, "图片编辑/测试.json");
        assert_eq!(input.prompt, "把背景换成雪天");
        assert_eq!(input.media.len(), 1);
        assert_eq!(input.media[0].attachment_id.as_deref(), Some("att-1"));
        assert_eq!(input.media[0].slot.as_deref(), Some("7"));
        assert_eq!(input.seed, Some(42));
        assert_eq!(input.steps, Some(12));
        assert_eq!(input.cfg, Some(4.5));
        assert_eq!(input.batch, Some(2));
        assert_eq!(input.save_to_assets, Some(false));
        assert!(input.retry);
    }

    #[tokio::test]
    #[ignore = "requires live ComfyUI on 8188 and comfyui-mcp on 9100"]
    async fn live_edit_workflow_applies_prompt_and_saves_asset() {
        use std::collections::HashSet;
        use std::sync::{Arc, Mutex};

        use tokio_util::sync::CancellationToken;

        use crate::attachments::AttachmentManager;
        use crate::comfy::{ComfyLocalManager, ComfyMaintenance};
        use crate::connectors::ConnectorManager;
        use crate::db::Db;
        use crate::llm::agent::execute_local_workflow;
        use crate::llm::run::RunConfig;
        use crate::mcp::McpClient;
        use crate::models::{ProviderConfig, Role};
        use crate::settings::SettingsStore;
        use crate::state::AppStateInner;

        let dir = std::env::temp_dir().join(format!(
            "aico-live-edit-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let state = AppState {
            inner: Arc::new(AppStateInner {
                data_dir: dir.clone(),
                db: Db::new(dir.join("chat.db")).unwrap(),
                settings: SettingsStore::load(dir.join("config.json")).unwrap(),
                attachments: AttachmentManager::new(&dir).unwrap(),
                connectors: ConnectorManager::new(dir.clone()).unwrap(),
                comfy: ComfyLocalManager::new(),
                comfy_maintenance: ComfyMaintenance::new(),
                jobs: crate::jobs::JobManager::default(),
                runs: Mutex::new(HashMap::new()),
                conversation_runs: Mutex::new(HashMap::new()),
                approvals: Mutex::new(HashMap::new()),
                interjections: Mutex::new(HashMap::new()),
                todos: Mutex::new(HashMap::new()),
            }),
        };
        let conversation = state
            .inner
            .db
            .create_conversation(CreateConversationInput::default())
            .unwrap();
        let source = dir.join("source.png");
        image::RgbaImage::from_pixel(256, 256, image::Rgba([80, 120, 160, 255]))
            .save(&source)
            .unwrap();
        let attachment = state
            .inner
            .attachments
            .save_from_path(&source, Some("source.png"))
            .unwrap();
        state
            .inner
            .db
            .insert_attachment(Some(&conversation.id), None, &attachment)
            .unwrap();

        let portable = "E:/ComfyUI/ComfyUI";
        let workflows = local_workflows::scan(portable);
        let workflow = local_workflows::find(&workflows, "图像编辑/Klein+K2洗图.json").unwrap();
        let mcp = McpClient::from_endpoint("http://127.0.0.1:9100/mcp").unwrap();
        mcp.initialize().await.unwrap();
        let config = RunConfig {
            run_id: "live-edit".into(),
            conversation_id: conversation.id.clone(),
            assistant_message_id: String::new(),
            provider: ProviderConfig {
                id: "workflow".into(),
                name: "工作流".into(),
                kind: "local".into(),
                base_url: String::new(),
                request_format: "aico".into(),
                model: workflow.name.clone(),
                api_key: String::new(),
                context_window: None,
                max_output_tokens: None,
                temperature: None,
                reasoning_effort: "auto".into(),
                supports_images: None,
                pricing: Default::default(),
                preset_id: None,
                created_at: 0,
                updated_at: 0,
            },
            role_id: "workflow".into(),
            role: Role {
                id: "workflow".into(),
                name: "工作流".into(),
                emoji: String::new(),
                system_prompt: String::new(),
                built_in: true,
                skill_ids: Vec::new(),
                tool_ids: None,
                created_at: 0,
                updated_at: 0,
            },
            model: workflow.name.clone(),
            request_effort: "auto".into(),
            stream_enabled: false,
            show_reasoning: false,
            agent_mode: false,
            skill_ids: None,
            cancel: CancellationToken::new(),
            approval_mode: "auto".into(),
            generation: Arc::new(Mutex::new(None)),
            denied_tools: Arc::new(Mutex::new(HashSet::new())),
            subagent_depth: 0,
        };
        let media = reqwest::Client::builder()
            .no_proxy()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap();
        let mut artifacts = Vec::new();
        let mut seen = HashSet::new();
        let emit: crate::llm::run::EventEmitter = Arc::new(|_| true);
        let args = serde_json::json!({
            "filename": workflow.filename,
            "prompt": "把背景换成雪天，保持人物和服装不变",
            "media": [{"attachment_id": attachment.id}],
            "seed": 123456,
            "wait": true
        });
        let result = execute_local_workflow(
            &state,
            &mcp,
            &media,
            &config,
            args,
            &workflows,
            portable,
            "live edit test",
            std::slice::from_ref(&attachment),
            &mut artifacts,
            &mut seen,
            &emit,
        )
        .await;
        eprintln!("live edit result: {result:?}");
        let text = result.expect("live edit workflow");
        assert!(!text.contains("提示词未写入"), "{text}");
        assert!(!artifacts.is_empty(), "no artifacts");
        let assets = state
            .inner
            .db
            .search_assets("workflow", Some("image"), 10)
            .unwrap();
        assert!(!assets.is_empty(), "result asset not saved");
        eprintln!("artifacts={} assets={}", artifacts.len(), assets.len());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    #[ignore = "requires live ComfyUI on 8188 and comfyui-mcp on 9100"]
    async fn live_resume_collects_finished_workflow() {
        use std::collections::HashSet;
        use std::sync::{Arc, Mutex};

        use tokio_util::sync::CancellationToken;

        use crate::attachments::AttachmentManager;
        use crate::comfy::{ComfyLocalManager, ComfyMaintenance};
        use crate::connectors::ConnectorManager;
        use crate::db::Db;
        use crate::llm::agent::execute_local_workflow;
        use crate::llm::run::RunConfig;
        use crate::mcp::McpClient;
        use crate::models::{ProviderConfig, Role};
        use crate::settings::SettingsStore;
        use crate::state::AppStateInner;

        let portable = "E:/ComfyUI/ComfyUI";
        let dir = std::env::temp_dir().join(format!(
            "aico-live-resume-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let state = AppState {
            inner: Arc::new(AppStateInner {
                data_dir: dir.clone(),
                db: Db::new(dir.join("chat.db")).unwrap(),
                settings: SettingsStore::load(dir.join("config.json")).unwrap(),
                attachments: AttachmentManager::new(&dir).unwrap(),
                connectors: ConnectorManager::new(dir.clone()).unwrap(),
                comfy: ComfyLocalManager::new(),
                comfy_maintenance: ComfyMaintenance::new(),
                jobs: crate::jobs::JobManager::default(),
                runs: Mutex::new(HashMap::new()),
                conversation_runs: Mutex::new(HashMap::new()),
                approvals: Mutex::new(HashMap::new()),
                interjections: Mutex::new(HashMap::new()),
                todos: Mutex::new(HashMap::new()),
            }),
        };
        let mut public = state.inner.settings.public();
        public.comfyui.portable_path = portable.into();
        state.inner.settings.replace_settings(public).unwrap();

        let conversation = state
            .inner
            .db
            .create_conversation(CreateConversationInput::default())
            .unwrap();
        let workflows = local_workflows::scan(portable);
        let workflow =
            local_workflows::find(&workflows, "Krea2 4K文生图.json").unwrap().clone();
        let user = state
            .inner
            .db
            .add_message(
                &conversation.id,
                "user",
                "用工作流生成",
                "",
                serde_json::json!({
                    "workflowRun": {
                        "filename": workflow.filename,
                        "name": workflow.name,
                        "prompt": "a red apple on a table",
                        "aspectRatio": "1:1",
                        "megapixels": 1.0,
                        "ok": false,
                        "source": "manual",
                        "saveToAssets": false,
                        "seed": 123456
                    }
                }),
                false,
            )
            .unwrap();
        assert_eq!(user.role, "user");
        let assistant = state
            .inner
            .db
            .add_assistant_placeholder(
                &conversation.id,
                "resume-test",
                "aico-workflow",
                "Aico",
                &workflow.name,
            )
            .unwrap();
        let config = RunConfig {
            run_id: "resume-test".into(),
            conversation_id: conversation.id.clone(),
            assistant_message_id: assistant.id.clone(),
            provider: ProviderConfig {
                id: "workflow".into(),
                name: "工作流".into(),
                kind: "local".into(),
                base_url: String::new(),
                request_format: "aico".into(),
                model: workflow.name.clone(),
                api_key: String::new(),
                context_window: None,
                max_output_tokens: None,
                temperature: None,
                reasoning_effort: "auto".into(),
                supports_images: None,
                pricing: Default::default(),
                preset_id: None,
                created_at: 0,
                updated_at: 0,
            },
            role_id: "workflow".into(),
            role: Role {
                id: "workflow".into(),
                name: "工作流".into(),
                emoji: String::new(),
                system_prompt: String::new(),
                built_in: true,
                skill_ids: Vec::new(),
                tool_ids: None,
                created_at: 0,
                updated_at: 0,
            },
            model: workflow.name.clone(),
            request_effort: "auto".into(),
            stream_enabled: false,
            show_reasoning: false,
            agent_mode: false,
            skill_ids: None,
            cancel: CancellationToken::new(),
            approval_mode: "auto".into(),
            generation: Arc::new(Mutex::new(None)),
            denied_tools: Arc::new(Mutex::new(HashSet::new())),
            subagent_depth: 0,
        };
        let mcp = McpClient::from_endpoint("http://127.0.0.1:9100/mcp").unwrap();
        mcp.initialize().await.unwrap();
        let media = reqwest::Client::builder()
            .no_proxy()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap();
        let emit: crate::llm::run::EventEmitter = Arc::new(|_| true);
        let mut artifacts = Vec::new();
        let mut seen = HashSet::new();
        let enqueued = execute_local_workflow(
            &state,
            &mcp,
            &media,
            &config,
            serde_json::json!({
                "filename": workflow.filename,
                "prompt": "a red apple on a table",
                "aspect_ratio": "1:1",
                "megapixels": 1.0,
                "seed": 123456,
                "wait": false
            }),
            &workflows,
            portable,
            "resume test",
            &[],
            &mut artifacts,
            &mut seen,
            &emit,
        )
        .await
        .expect("enqueue workflow");
        let prompt_id = prompt_id_from_text(&enqueued).expect("prompt id");
        let stored = state.inner.db.get_message(&assistant.id).unwrap().unwrap();
        assert_eq!(
            comfy_prompt_info(&stored.metadata).expect("comfy prompt meta").0,
            prompt_id
        );

        let (prepared, prepared_prompt_id, queued_at) =
            prepare_resume_workflow(&state, &assistant.id).expect("prepare resume");
        assert_eq!(prepared_prompt_id, prompt_id);
        resume_workflow_outputs(
            &state,
            &emit,
            prepared,
            prompt_id,
            queued_at,
            &mcp,
            portable,
        )
        .await
        .expect("resume workflow");
        let finished = state.inner.db.get_message(&assistant.id).unwrap().unwrap();
        let status = finished.metadata.get("status").and_then(Value::as_str);
        let attachment_count = finished
            .metadata
            .get("attachments")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        eprintln!(
            "resume status={:?} content={} attachments={attachment_count}",
            status, finished.content
        );
        assert_eq!(status, Some("done"));
        assert!(finished.content.contains("已恢复"), "{}", finished.content);
        assert_eq!(
            finished.metadata.pointer("/workflowRun/ok"),
            Some(&Value::Bool(true))
        );
        assert!(
            finished
                .metadata
                .get("attachments")
                .and_then(Value::as_array)
                .is_some_and(|items| !items.is_empty()),
            "no attachments recovered"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saves_workflow_result_assets_once_with_lineage_and_project() {
        use std::sync::{Arc, Mutex};

        use crate::attachments::AttachmentManager;
        use crate::comfy::{ComfyLocalManager, ComfyMaintenance};
        use crate::connectors::ConnectorManager;
        use crate::db::Db;
        use crate::settings::SettingsStore;
        use crate::state::AppStateInner;

        let dir = std::env::temp_dir().join(format!(
            "aico-workflow-assets-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let state = AppState {
            inner: Arc::new(AppStateInner {
                data_dir: dir.clone(),
                db: Db::new(dir.join("chat.db")).unwrap(),
                settings: SettingsStore::load(dir.join("config.json")).unwrap(),
                attachments: AttachmentManager::new(&dir).unwrap(),
                connectors: ConnectorManager::new(dir.clone()).unwrap(),
                comfy: ComfyLocalManager::new(),
                comfy_maintenance: ComfyMaintenance::new(),
                jobs: crate::jobs::JobManager::default(),
                runs: Mutex::new(HashMap::new()),
                conversation_runs: Mutex::new(HashMap::new()),
                approvals: Mutex::new(HashMap::new()),
                interjections: Mutex::new(HashMap::new()),
                todos: Mutex::new(HashMap::new()),
            }),
        };
        let source = dir.join("result.png");
        image::RgbaImage::from_pixel(8, 8, image::Rgba([30, 120, 220, 255]))
            .save(&source)
            .unwrap();
        let attachment = state
            .inner
            .attachments
            .save_from_path(&source, Some("result.png"))
            .unwrap();
        let project = state.inner.db.create_project("继续创作", "").unwrap();
        let origin = WorkflowRunSource {
            asset_id: Some("source-asset".into()),
            attachment_id: None,
            name: "原图".into(),
            project_id: Some(project.id.clone()),
        };
        persist_workflow_assets(
            &state,
            std::slice::from_ref(&attachment),
            "wf.json",
            "测试工作流",
            "a girl",
            Some(&origin),
            Some(&project.id),
        );
        let asset = state
            .inner
            .db
            .search_assets("workflow", Some("image"), 10)
            .unwrap()
            .into_iter()
            .next()
            .expect("result asset");
        assert!(asset.tags.iter().any(|tag| tag == "lineage:source-asset"));
        assert!(asset.tags.iter().any(|tag| tag == "workflow:wf.json"));
        assert_eq!(asset.content, "a girl");
        assert_eq!(
            state.inner.db.asset_project_id(&asset.id).unwrap().as_deref(),
            Some(project.id.as_str())
        );
        persist_workflow_assets(
            &state,
            std::slice::from_ref(&attachment),
            "wf.json",
            "测试工作流",
            "a girl",
            Some(&origin),
            Some(&project.id),
        );
        assert_eq!(
            state.inner.db.search_assets("workflow", Some("image"), 10).unwrap().len(),
            1
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
