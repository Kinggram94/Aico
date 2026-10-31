use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::ipc::Channel;
use tauri::State;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::llm::agent::execute_mcp_tool;
use crate::llm::run::{EventEmitter, RunConfig};
use crate::llm::types::ToolCall;
use crate::mcp::McpClient;
use crate::models::{Attachment, ChatEvent, ProviderConfig, Role, RunStart};
use crate::state::AppState;

struct PreparedRetry {
    start: RunStart,
    run_id: String,
    conversation_id: String,
    assistant_message_id: String,
    cancel: CancellationToken,
    retry: Value,
    prompt: String,
    title_update: Option<String>,
}

/// 按失败消息里保存的 generate_image 参数精确重提，不重新调用 LLM。
#[tauri::command]
pub fn retry_generation(
    state: State<'_, AppState>,
    assistant_message_id: String,
    channel: Channel<ChatEvent>,
) -> AppResult<RunStart> {
    let app = state.inner().clone();
    let prepared = prepare_retry(&app, &assistant_message_id)?;
    let emitter: EventEmitter = Arc::new(move |event| channel.send(event).is_ok());
    launch_retry(app, emitter, prepared)
}

fn prepare_retry(state: &AppState, assistant_message_id: &str) -> AppResult<PreparedRetry> {
    let message = state
        .inner
        .db
        .get_message(assistant_message_id)?
        .ok_or_else(|| AppError::msg("要重试的消息不存在"))?;
    if message.role != "assistant" {
        return Err(AppError::msg("只能重试 AI 生成的图片或视频"));
    }
    let retry = message
        .metadata
        .get("generationRetry")
        .filter(|value| value.is_object())
        .cloned()
        .ok_or_else(|| AppError::msg("这条消息没有保存可重试的生成参数"))?;
    let conversation = state.inner.db.get_conversation(&message.conversation_id)?;
    let prompt = retry_prompt(&retry);
    let user_text = if prompt.is_empty() {
        "重试上次生成".to_string()
    } else {
        format!("重试生成：{}", crate::llm::http::truncate(&prompt, 120))
    };
    let (run_id, cancel) = state.begin_run(&message.conversation_id, false)?;
    let result = (|| -> AppResult<PreparedRetry> {
        let settings = state.inner.settings.public();
        let user = state.inner.db.add_message(
            &message.conversation_id,
            "user",
            &user_text,
            "",
            json!({ "generationRetry": retry.clone() }),
            settings.chat.auto_title,
        )?;
        let assistant = state.inner.db.add_assistant_placeholder(
            &message.conversation_id,
            &run_id,
            "aico-comfy",
            "Aico",
            "ComfyUI",
        )?;
        let updated = state.inner.db.get_conversation(&message.conversation_id)?;
        let title_update =
            (updated.title != conversation.title).then_some(updated.title.clone());
        Ok(PreparedRetry {
            start: RunStart {
                run_id: run_id.clone(),
                conversation_id: message.conversation_id.clone(),
                user_message: user,
                assistant_message: assistant.clone(),
            },
            run_id: run_id.clone(),
            conversation_id: message.conversation_id.clone(),
            assistant_message_id: assistant.id,
            cancel,
            retry,
            prompt,
            title_update,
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

fn launch_retry(
    state: AppState,
    emit: EventEmitter,
    prepared: PreparedRetry,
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
        return Err(AppError::msg("客户端连接已断开，重试已取消"));
    }
    let start = prepared.start.clone();
    tauri::async_runtime::spawn(async move {
        let run_id = prepared.run_id.clone();
        if let Err(error) = execute_retry(&state, &emit, prepared).await {
            eprintln!("retry generation {run_id} failed: {error}");
        }
        state.finish_run(&run_id);
    });
    Ok(start)
}

async fn execute_retry(
    state: &AppState,
    emit: &EventEmitter,
    prepared: PreparedRetry,
) -> AppResult<()> {
    let started = Instant::now();
    let settings = state.inner.settings.public();
    let portable_path = settings.comfyui.portable_path.trim().to_string();
    let config = retry_config(&prepared);
    let connector_id = prepared
        .retry
        .get("connectorId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| settings.agent.connector_id.trim())
        .to_string();

    if !portable_path.is_empty() {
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
                    return finish_retry(
                        state,
                        emit,
                        &prepared,
                        started,
                        "error",
                        "生成失败。",
                        Some(format!("ComfyUI 启动失败：{}", status.detail)),
                        Vec::new(),
                    );
                }
                if Instant::now() >= deadline {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
        }
    }
    if config.cancel.is_cancelled() {
        return finish_retry(
            state,
            emit,
            &prepared,
            started,
            "cancelled",
            "已停止生成。",
            None,
            Vec::new(),
        );
    }
    if connector_id.is_empty() {
        return finish_retry(
            state,
            emit,
            &prepared,
            started,
            "error",
            "生成失败。",
            Some("没有可用的 MCP 连接器，无法重试生成".into()),
            Vec::new(),
        );
    }
    let setup = async {
        let endpoint = state
            .inner
            .connectors
            .ensure_ready(&connector_id, Duration::from_secs(30))
            .await?;
        let mcp = McpClient::from_endpoint(&endpoint)?;
        mcp.initialize().await?;
        Ok::<McpClient, AppError>(mcp)
    }
    .await;
    let mcp = match setup {
        Ok(mcp) => mcp,
        Err(error) => {
            return finish_retry(
                state,
                emit,
                &prepared,
                started,
                "error",
                "生成失败。",
                Some(error.to_string()),
                Vec::new(),
            );
        }
    };
    let media_client = match reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(30))
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            return finish_retry(
                state,
                emit,
                &prepared,
                started,
                "error",
                "生成失败。",
                Some(format!("无法创建媒体下载客户端：{error}")),
                Vec::new(),
            );
        }
    };
    let (call, allowed) = match build_retry_call(&prepared.retry) {
        Ok(value) => value,
        Err(error) => {
            return finish_retry(
                state,
                emit,
                &prepared,
                started,
                "error",
                "生成失败。",
                Some(error.to_string()),
                Vec::new(),
            );
        }
    };
    let bare = call
        .name
        .split_once("__")
        .map(|(_, tool)| tool)
        .unwrap_or(&call.name)
        .to_string();
    let args = serde_json::from_str::<Value>(call.arguments.trim()).unwrap_or_else(|_| json!({}));
    let mut artifacts = Vec::new();
    let mut seen_urls = HashSet::new();
    let result = execute_mcp_tool(
        state,
        &mcp,
        &connector_id,
        &bare,
        &media_client,
        &config,
        &call,
        args,
        &allowed,
        &prepared.prompt,
        &mut artifacts,
        &mut seen_urls,
        &portable_path,
        emit,
    )
    .await;
    match result {
        Ok(text) => finish_retry(
            state,
            emit,
            &prepared,
            started,
            "done",
            &text,
            None,
            artifacts,
        ),
        Err(error) if error.is_cancelled() => finish_retry(
            state,
            emit,
            &prepared,
            started,
            "cancelled",
            "已停止生成。",
            None,
            artifacts,
        ),
        Err(error) => finish_retry(
            state,
            emit,
            &prepared,
            started,
            "error",
            "生成失败。",
            Some(error.to_string()),
            artifacts,
        ),
    }
}

fn finish_retry(
    state: &AppState,
    emit: &EventEmitter,
    prepared: &PreparedRetry,
    started: Instant,
    status: &str,
    content: &str,
    error: Option<String>,
    artifacts: Vec<Attachment>,
) -> AppResult<()> {
    let duration_ms = started.elapsed().as_millis() as i64;
    let mut retry = prepared.retry.clone();
    if let Some(object) = retry.as_object_mut() {
        object.insert("ok".into(), json!(status == "done"));
    }
    let tool_runs = vec![json!({
        "id": Uuid::new_v4().to_string(),
        "name": "generate_image",
        "label": "生成媒体",
        "detail": if status == "done" { "重试生成完成" } else { "重试生成失败" },
        "status": if status == "done" { "done" } else { "error" },
        "result": crate::llm::http::truncate(content, 400),
        "durationMs": duration_ms,
        "retryCall": retry,
    })];
    let extra = json!({
        "attachments": &artifacts,
        "toolRuns": tool_runs,
        "promptCards": [],
        "todos": [],
        "generationRetry": retry,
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
        error.as_deref(),
        Some(extra),
    )?;
    let ids: Vec<String> = artifacts.iter().map(|item| item.id.clone()).collect();
    let _ = state
        .inner
        .db
        .attach_to_message(&ids, &prepared.conversation_id, &assistant.id);
    let conversation = state.inner.db.get_conversation(&prepared.conversation_id)?;
    match status {
        "cancelled" => {
            let _ = emit(ChatEvent::Cancelled {
                assistant_message: assistant,
                conversation,
            });
        }
        "error" => {
            let _ = emit(ChatEvent::Error {
                message: error.unwrap_or_else(|| "生成失败".into()),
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

fn retry_config(prepared: &PreparedRetry) -> RunConfig {
    RunConfig {
        run_id: prepared.run_id.clone(),
        conversation_id: prepared.conversation_id.clone(),
        assistant_message_id: prepared.assistant_message_id.clone(),
        provider: ProviderConfig {
            id: "aico-comfy".into(),
            name: "Aico ComfyUI".into(),
            kind: "local".into(),
            base_url: String::new(),
            request_format: "aico".into(),
            model: "ComfyUI".into(),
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
        role_id: "comfy-retry".into(),
        role: Role {
            id: "comfy-retry".into(),
            name: "ComfyUI 重试".into(),
            emoji: "▤".into(),
            system_prompt: String::new(),
            built_in: true,
            skill_ids: Vec::new(),
            tool_ids: None,
            created_at: 0,
            updated_at: 0,
        },
        model: "ComfyUI".into(),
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

fn retry_prompt(retry: &Value) -> String {
    let args = retry.get("args").unwrap_or(&Value::Null);
    let inner = args.get("args").unwrap_or(args);
    inner
        .get("prompt")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

fn build_retry_call(retry: &Value) -> AppResult<(ToolCall, Vec<String>)> {
    let name = retry
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::msg("重试参数缺少工具名"))?;
    let args = retry.get("args").cloned().unwrap_or_else(|| json!({}));
    let call = ToolCall {
        id: Uuid::new_v4().to_string(),
        name: name.to_string(),
        arguments: serde_json::to_string(&args)?,
    };
    let mut allowed: Vec<String> = retry
        .get("allowed")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let bare = name.split_once("__").map(|(_, tool)| tool).unwrap_or(name);
    for extra in [name, bare, "queue"] {
        if !allowed.iter().any(|item| item == extra) {
            allowed.push(extra.to_string());
        }
    }
    if bare == "call_tool" {
        if let Some(inner) = args
            .get("name")
            .or_else(|| args.get("tool_name"))
            .and_then(Value::as_str)
        {
            if !allowed.iter().any(|item| item == inner) {
                allowed.push(inner.to_string());
            }
        }
    }
    Ok((call, allowed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::CreateConversationInput;

    #[test]
    fn builds_direct_and_router_retry_calls() {
        let direct = json!({
            "name": "generate_image",
            "args": {"action": "image", "prompt": "a cat"},
            "allowed": ["generate_image"]
        });
        let (call, allowed) = build_retry_call(&direct).unwrap();
        assert_eq!(call.name, "generate_image");
        assert!(allowed.iter().any(|item| item == "queue"));
        assert_eq!(retry_prompt(&direct), "a cat");

        let router = json!({
            "name": "call_tool",
            "args": {"name": "generate_image", "args": {"prompt": "dog"}},
            "allowed": ["call_tool"]
        });
        let (call, allowed) = build_retry_call(&router).unwrap();
        assert_eq!(call.name, "call_tool");
        assert!(allowed.iter().any(|item| item == "generate_image"));
        assert_eq!(retry_prompt(&router), "dog");
    }

    #[test]
    fn prepares_and_finalizes_generation_retry() {
        let state = AppState::for_tests();
        let conversation = state
            .inner
            .db
            .create_conversation(CreateConversationInput::default())
            .unwrap();
        let retry = json!({
            "connectorId": "comfy",
            "name": "generate_image",
            "args": {"action": "image", "prompt": "cat"},
            "allowed": ["generate_image", "queue"],
            "ok": false
        });
        let message = state
            .inner
            .db
            .add_message(
                &conversation.id,
                "assistant",
                "",
                "",
                json!({"status": "error", "generationRetry": retry}),
                false,
            )
            .unwrap();
        let prepared = prepare_retry(&state, &message.id).unwrap();
        assert_eq!(prepared.prompt, "cat");
        assert!(prepared.start.user_message.content.contains("重试生成"));

        let emit: EventEmitter = Arc::new(|_| true);
        finish_retry(
            &state,
            &emit,
            &prepared,
            Instant::now(),
            "error",
            "生成失败。",
            Some("boom".into()),
            Vec::new(),
        )
        .unwrap();
        let messages = state.inner.db.list_messages(&conversation.id).unwrap();
        let assistant = messages
            .iter()
            .rev()
            .find(|item| item.role == "assistant")
            .unwrap();
        assert_eq!(assistant.metadata["status"], "error");
        assert_eq!(assistant.metadata["error"], "boom");
        assert_eq!(assistant.metadata["generationRetry"]["ok"], false);
        state.finish_run(&prepared.run_id);
        let _ = std::fs::remove_dir_all(&state.inner.data_dir);
    }
}
