use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::error::{AppError, AppResult};
use crate::llm::types::{
    estimate_text_tokens, estimate_usage, ChatMessage, ChatRequest, ImagePart, StreamChunk,
};
use crate::models::{
    Attachment, ChatEvent, Conversation, ProviderConfig, RegenerateInput,
    ResendInput, Role, RunStart, SendMessageInput, Usage,
};
use crate::state::AppState;

const MAX_ATTACHMENTS: usize = 8;
const MAX_IMAGES: usize = 6;
const MAX_TOTAL_IMAGE_BYTES: i64 = 60 * 1024 * 1024;
const MAX_IMAGES_PER_REQUEST: usize = 12;

struct HistoryItem {
    role: String,
    content: String,
    attachments: Vec<Attachment>,
    images: Vec<ImagePart>,
    reasoning: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ActiveGeneration {
    pub prompt_id: String,
    pub started_at: Instant,
    pub queue_position: Option<u32>,
}

#[derive(Clone)]
pub struct RunConfig {
    pub run_id: String,
    pub conversation_id: String,
    pub assistant_message_id: String,
    pub provider: ProviderConfig,
    pub role_id: String,
    pub role: Role,
    pub model: String,
    pub request_effort: String,
    pub stream_enabled: bool,
    pub show_reasoning: bool,
    pub agent_mode: bool,
    pub skill_ids: Option<Vec<String>>,
    pub cancel: CancellationToken,
    pub approval_mode: String,
    pub generation: Arc<Mutex<Option<ActiveGeneration>>>,
    pub denied_tools: Arc<Mutex<HashSet<String>>>,
    /// 子代理嵌套深度；主循环为 0，最深 2 层。
    pub subagent_depth: u8,
}

impl RunConfig {
    pub fn track_generation(&self, prompt_id: &str) -> ActiveGeneration {
        let mut guard = self.generation.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(active) = guard.as_ref() {
            if active.prompt_id == prompt_id {
                return active.clone();
            }
        }
        let active = ActiveGeneration {
            prompt_id: prompt_id.to_string(),
            started_at: Instant::now(),
            queue_position: None,
        };
        *guard = Some(active.clone());
        active
    }

    pub fn set_queue_position(&self, position: Option<u32>) {
        if let Ok(mut guard) = self.generation.lock() {
            if let Some(active) = guard.as_mut() {
                active.queue_position = position;
            }
        }
    }

    pub fn clear_generation(&self) -> Option<ActiveGeneration> {
        self.generation
            .lock()
            .ok()
            .and_then(|mut guard| guard.take())
    }

    pub fn mark_denied(&self, key: &str) {
        if let Ok(mut guard) = self.denied_tools.lock() {
            guard.insert(key.to_string());
        }
    }

    pub fn is_denied(&self, key: &str) -> bool {
        self.denied_tools
            .lock()
            .map(|guard| guard.contains(key))
            .unwrap_or(false)
    }
}

pub type EventEmitter = Arc<dyn Fn(ChatEvent) -> bool + Send + Sync>;

pub struct PreparedRun {
    pub start: RunStart,
    pub config: RunConfig,
    pub title_update: Option<String>,
}

struct Resolved {
    provider: ProviderConfig,
    role: Role,
    model: String,
    selected_effort: String,
    request_effort: String,
}

pub fn prepare_send(state: &AppState, input: SendMessageInput) -> AppResult<PreparedRun> {
    let conversation = state.inner.db.get_conversation(&input.conversation_id)?;
    if input.content.trim().is_empty() && input.attachment_ids.is_empty() {
        return Err(AppError::msg("请输入消息或添加附件"));
    }
    let attachments = load_attachments(state, &input.attachment_ids)?;
    let resolved = resolve_context(
        state,
        &conversation,
        input.provider_id.as_deref(),
        input.model.as_deref(),
        input.role_id.as_deref(),
        input.reasoning_effort.as_deref(),
    )?;
    let agent_mode = input
        .agent_mode
        .unwrap_or_else(|| state.inner.settings.public().agent.enabled)
        || resolved.role.id == "prompt"
        || resolved.role.id == "skill";
    if agent_mode && !crate::llm::supports_tools(&resolved.provider.request_format) {
        return Err(AppError::msg(
            "当前 API 协议暂不支持工具调用，请改用 OpenAI 兼容、Claude、Gemini 或 Ollama",
        ));
    }
    let (run_id, cancel) = state.begin_run(&conversation.id, agent_mode)?;
    let result = (|| -> AppResult<PreparedRun> {
        let attachment_ids: Vec<String> = attachments.iter().map(|item| item.id.clone()).collect();
        let metadata = json!({ "attachments": attachments });
        let user = state.inner.db.add_message(
            &conversation.id,
            "user",
            &input.content,
            "",
            metadata,
            state.inner.settings.public().chat.auto_title,
        )?;
        state
            .inner
            .db
            .attach_to_message(&attachment_ids, &conversation.id, &user.id)?;
        state.inner.db.update_binding(
            &conversation.id,
            &resolved.provider.id,
            &resolved.model,
            Some(&resolved.role.id),
            &resolved.selected_effort,
        )?;
        let assistant = state.inner.db.add_assistant_placeholder(
            &conversation.id,
            &run_id,
            &resolved.provider.id,
            &resolved.provider.name,
            &resolved.model,
        )?;
        let updated = state.inner.db.get_conversation(&conversation.id)?;
        let title_update = if updated.title != conversation.title {
            Some(updated.title.clone())
        } else {
            None
        };
        let stream_enabled = input
            .stream
            .unwrap_or_else(|| state.inner.settings.public().chat.stream);
        Ok(PreparedRun {
            start: RunStart {
                run_id: run_id.clone(),
                conversation_id: conversation.id.clone(),
                user_message: user,
                assistant_message: assistant,
            },
            config: RunConfig {
                run_id: run_id.clone(),
                conversation_id: conversation.id.clone(),
                assistant_message_id: String::new(),
                provider: resolved.provider,
                role_id: resolved.role.id.clone(),
                role: resolved.role,
                model: resolved.model,
                request_effort: resolved.request_effort,
                stream_enabled,
                show_reasoning: state.inner.settings.public().chat.show_reasoning,
                agent_mode,
                skill_ids: input.skill_ids.clone(),
                cancel,
                approval_mode: state.inner.settings.public().agent.approval_mode.clone(),
                generation: Arc::new(Mutex::new(None)),
                denied_tools: Arc::new(Mutex::new(HashSet::new())),
                subagent_depth: 0,
            },
            title_update,
        })
    })();
    match result {
        Ok(mut prepared) => {
            prepared.config.assistant_message_id = prepared.start.assistant_message.id.clone();
            Ok(prepared)
        }
        Err(error) => {
            state.finish_run(&run_id);
            Err(error)
        }
    }
}

pub fn prepare_regenerate(state: &AppState, input: RegenerateInput) -> AppResult<PreparedRun> {
    let conversation = state
        .inner
        .db
        .get_conversation(&input.base.conversation_id)?;
    let target = state
        .inner
        .db
        .get_message(&input.assistant_message_id)?
        .ok_or_else(|| AppError::msg("要重新生成的消息不存在"))?;
    if target.conversation_id != conversation.id || target.role != "assistant" {
        return Err(AppError::msg("只能重新生成当前对话中的 AI 回复"));
    }
    let messages = state.inner.db.list_messages(&conversation.id)?;
    let index = messages
        .iter()
        .position(|item| item.id == target.id)
        .ok_or_else(|| AppError::msg("消息顺序异常，请重新打开对话"))?;
    let user = messages[..index]
        .iter()
        .rev()
        .find(|item| item.role == "user")
        .cloned()
        .ok_or_else(|| AppError::msg("找不到对应的用户提问"))?;
    let resolved = resolve_context(
        state,
        &conversation,
        input.base.provider_id.as_deref(),
        input.base.model.as_deref(),
        input.base.role_id.as_deref(),
        input.base.reasoning_effort.as_deref(),
    )?;
    let agent_mode = input
        .base
        .agent_mode
        .unwrap_or_else(|| state.inner.settings.public().agent.enabled)
        || resolved.role.id == "prompt"
        || resolved.role.id == "skill";
    if agent_mode && !crate::llm::supports_tools(&resolved.provider.request_format) {
        return Err(AppError::msg(
            "当前 API 协议暂不支持工具调用，请改用 OpenAI 兼容、Claude、Gemini 或 Ollama",
        ));
    }
    let (run_id, cancel) = state.begin_run(&conversation.id, agent_mode)?;
    let result = (|| -> AppResult<PreparedRun> {
        state
            .inner
            .db
            .delete_messages_after(&conversation.id, &target.id, true)?;
        state.inner.db.update_binding(
            &conversation.id,
            &resolved.provider.id,
            &resolved.model,
            Some(&resolved.role.id),
            &resolved.selected_effort,
        )?;
        let assistant = state.inner.db.add_assistant_placeholder(
            &conversation.id,
            &run_id,
            &resolved.provider.id,
            &resolved.provider.name,
            &resolved.model,
        )?;
        let stream_enabled = input
            .base
            .stream
            .unwrap_or_else(|| state.inner.settings.public().chat.stream);
        Ok(PreparedRun {
            start: RunStart {
                run_id: run_id.clone(),
                conversation_id: conversation.id.clone(),
                user_message: user,
                assistant_message: assistant,
            },
            config: RunConfig {
                run_id: run_id.clone(),
                conversation_id: conversation.id.clone(),
                assistant_message_id: String::new(),
                provider: resolved.provider,
                role_id: resolved.role.id.clone(),
                role: resolved.role,
                model: resolved.model,
                request_effort: resolved.request_effort,
                stream_enabled,
                show_reasoning: state.inner.settings.public().chat.show_reasoning,
                agent_mode,
                skill_ids: input.base.skill_ids.clone(),
                cancel,
                approval_mode: state.inner.settings.public().agent.approval_mode.clone(),
                generation: Arc::new(Mutex::new(None)),
                denied_tools: Arc::new(Mutex::new(HashSet::new())),
                subagent_depth: 0,
            },
            title_update: None,
        })
    })();
    match result {
        Ok(mut prepared) => {
            prepared.config.assistant_message_id = prepared.start.assistant_message.id.clone();
            Ok(prepared)
        }
        Err(error) => {
            state.finish_run(&run_id);
            Err(error)
        }
    }
}

pub fn prepare_resend(state: &AppState, input: ResendInput) -> AppResult<PreparedRun> {
    let conversation = state
        .inner
        .db
        .get_conversation(&input.base.conversation_id)?;
    let target = state
        .inner
        .db
        .get_message(&input.message_id)?
        .ok_or_else(|| AppError::msg("要编辑的消息不存在"))?;
    if target.conversation_id != conversation.id || target.role != "user" {
        return Err(AppError::msg("只能编辑用户消息"));
    }
    if input.base.content.trim().is_empty() && input.base.attachment_ids.is_empty() {
        return Err(AppError::msg("消息内容不能为空"));
    }
    let attachments = load_attachments(state, &input.base.attachment_ids)?;
    let resolved = resolve_context(
        state,
        &conversation,
        input.base.provider_id.as_deref(),
        input.base.model.as_deref(),
        input.base.role_id.as_deref(),
        input.base.reasoning_effort.as_deref(),
    )?;
    let agent_mode = input
        .base
        .agent_mode
        .unwrap_or_else(|| state.inner.settings.public().agent.enabled)
        || resolved.role.id == "prompt"
        || resolved.role.id == "skill";
    if agent_mode && !crate::llm::supports_tools(&resolved.provider.request_format) {
        return Err(AppError::msg(
            "当前 API 协议暂不支持工具调用，请改用 OpenAI 兼容、Claude、Gemini 或 Ollama",
        ));
    }
    let (run_id, cancel) = state.begin_run(&conversation.id, agent_mode)?;
    let result = (|| -> AppResult<PreparedRun> {
        let attachment_ids: Vec<String> = attachments.iter().map(|item| item.id.clone()).collect();
        let metadata = json!({ "attachments": attachments });
        let user = state.inner.db.update_user_message(
            &target.id,
            &input.base.content,
            metadata,
        )?;
        state
            .inner
            .db
            .attach_to_message(&attachment_ids, &conversation.id, &user.id)?;
        state
            .inner
            .db
            .delete_messages_after(&conversation.id, &user.id, false)?;
        state.inner.db.update_binding(
            &conversation.id,
            &resolved.provider.id,
            &resolved.model,
            Some(&resolved.role.id),
            &resolved.selected_effort,
        )?;
        let assistant = state.inner.db.add_assistant_placeholder(
            &conversation.id,
            &run_id,
            &resolved.provider.id,
            &resolved.provider.name,
            &resolved.model,
        )?;
        let stream_enabled = input
            .base
            .stream
            .unwrap_or_else(|| state.inner.settings.public().chat.stream);
        Ok(PreparedRun {
            start: RunStart {
                run_id: run_id.clone(),
                conversation_id: conversation.id.clone(),
                user_message: user,
                assistant_message: assistant,
            },
            config: RunConfig {
                run_id: run_id.clone(),
                conversation_id: conversation.id.clone(),
                assistant_message_id: String::new(),
                provider: resolved.provider,
                role_id: resolved.role.id.clone(),
                role: resolved.role,
                model: resolved.model,
                request_effort: resolved.request_effort,
                stream_enabled,
                show_reasoning: state.inner.settings.public().chat.show_reasoning,
                agent_mode,
                skill_ids: input.base.skill_ids.clone(),
                cancel,
                approval_mode: state.inner.settings.public().agent.approval_mode.clone(),
                generation: Arc::new(Mutex::new(None)),
                denied_tools: Arc::new(Mutex::new(HashSet::new())),
                subagent_depth: 0,
            },
            title_update: None,
        })
    })();
    match result {
        Ok(mut prepared) => {
            prepared.config.assistant_message_id = prepared.start.assistant_message.id.clone();
            Ok(prepared)
        }
        Err(error) => {
            state.finish_run(&run_id);
            Err(error)
        }
    }
}

pub fn launch(
    state: AppState,
    emit: EventEmitter,
    prepared: PreparedRun,
) -> AppResult<RunStart> {
    if let Some(title) = &prepared.title_update {
        let _ = emit(ChatEvent::TitleUpdated { title: title.clone() });
    }
    let started = ChatEvent::Started {
        run_id: prepared.start.run_id.clone(),
        user_message: prepared.start.user_message.clone(),
        assistant_message: prepared.start.assistant_message.clone(),
    };
    if !emit(started) {
        state.finish_run(&prepared.config.run_id);
        return Err(AppError::msg("客户端连接已断开，生成已取消"));
    }
    let start = prepared.start.clone();
    let config = prepared.config;
    tauri::async_runtime::spawn(async move {
        if let Err(error) = execute(&state, &emit, &config).await {
            eprintln!("run {} failed: {error}", config.run_id);
        }
        state.finish_run(&config.run_id);
    });
    Ok(start)
}

async fn execute(
    state: &AppState,
    emit: &EventEmitter,
    config: &RunConfig,
) -> AppResult<()> {
    let started = Instant::now();
    if config.agent_mode {
        return crate::llm::agent::execute(state, emit, config, started).await;
    }
    let _ = emit(ChatEvent::Status {
        message: "正在准备上下文…".into(),
    });
    let (request, dropped) = match build_request(state, config) {
        Ok(value) => value,
        Err(error) => {
            return fail_run(state, emit, config, &error.to_string(), started);
        }
    };
    if dropped > 0 {
        let _ = emit(ChatEvent::Status {
            message: format!("上下文较长，已省略 {dropped} 条较早消息"),
        });
    }
    let client = match crate::llm::http::build_client(&state.inner.settings.public().network) {
        Ok(client) => client,
        Err(error) => {
            return fail_run(state, emit, config, &error.to_string(), started);
        }
    };

    let mut content = String::new();
    let mut reasoning = String::new();
    let mut usage: Option<Usage> = None;
    let mut finish_reason: Option<String> = None;
    let mut first_content_at: Option<Instant> = None;
    let mut had_reasoning = false;
    let mut last_persist = Instant::now();
    let cancel = config.cancel.clone();
    let emit_for_sink = emit.clone();
    let cancel_for_sink = config.cancel.clone();
    let db = state.inner.db.clone();
    let assistant_id = config.assistant_message_id.clone();

    let content_len = AtomicUsize::new(0);
    let reasoning_len = AtomicUsize::new(0);
    let mut sink = |chunk: StreamChunk| {
        match chunk {
            StreamChunk::Content(text) => {
                if first_content_at.is_none() {
                    first_content_at = Some(Instant::now());
                    let _ = emit_for_sink(ChatEvent::Status {
                        message: "正在生成…".into(),
                    });
                }
                content.push_str(&text);
                content_len.store(content.len(), Ordering::Relaxed);
                if config.stream_enabled {
                    if !emit_for_sink(ChatEvent::Delta { content: text }) {
                        cancel_for_sink.cancel();
                    }
                }
            }
            StreamChunk::Reasoning(text) => {
                if !had_reasoning {
                    had_reasoning = true;
                    let _ = emit_for_sink(ChatEvent::Status {
                        message: "正在思考…".into(),
                    });
                }
                reasoning.push_str(&text);
                reasoning_len.store(reasoning.len(), Ordering::Relaxed);
                if config.stream_enabled && config.show_reasoning {
                    if !emit_for_sink(ChatEvent::ReasoningDelta { content: text }) {
                        cancel_for_sink.cancel();
                    }
                }
            }
            StreamChunk::Usage(value) => {
                usage = Some(value.clone());
                let _ = emit_for_sink(ChatEvent::Usage { usage: value });
            }
            StreamChunk::Finish(reason) => {
                finish_reason = Some(reason);
            }
            StreamChunk::ToolCalls(_) => {}
        }
        if last_persist.elapsed() >= Duration::from_millis(700) {
            let _ = db.update_assistant_progress(&assistant_id, &content, &reasoning);
            last_persist = Instant::now();
        }
    };

    let mut attempts = 0u32;
    let mut cancelled = false;
    let mut failure: Option<AppError> = None;
    // 复位/冷启动后模型加载中的长等待（本地模型重载 30-90s）
    let mut loading_since: Option<std::time::Instant> = None;
    loop {
        if cancel.is_cancelled() {
            cancelled = true;
            break;
        }
        let outcome = crate::llm::stream_chat(
            &client,
            &config.provider,
            &request,
            &cancel,
            &mut sink,
        )
        .await;
        match outcome {
            Ok(()) => break,
            Err(error) if error.is_cancelled() => {
                cancelled = true;
                break;
            }
            Err(error) => {
                if crate::llm::is_runtime_recovering(&error, &config.provider) {
                    let since = *loading_since.get_or_insert(std::time::Instant::now());
                    let waited = since.elapsed().as_secs();
                    if waited < 240 {
                        let _ = emit(ChatEvent::Status {
                            message: format!(
                                "本地模型启动/复位中，已等待 {waited}s（最长等待 240s）…"
                            ),
                        });
                        tokio::select! {
                            _ = cancel.cancelled() => { cancelled = true; break; }
                            _ = tokio::time::sleep(Duration::from_secs(2)) => {}
                        }
                        continue;
                    }
                } else {
                    loading_since = None;
                }
                if attempts < 2 && content_len.load(Ordering::Relaxed) == 0 && reasoning_len.load(Ordering::Relaxed) == 0 && error.is_retryable() {
                    attempts += 1;
                    let _ = emit(ChatEvent::Status {
                        message: format!("连接失败，正在重试（{attempts}/2）…"),
                    });
                    let delay = Duration::from_millis(700 * u64::from(attempts));
                    tokio::select! {
                        _ = cancel.cancelled() => { cancelled = true; break; }
                        _ = tokio::time::sleep(delay) => {}
                    }
                    continue;
                }
                failure = Some(error);
                break;
            }
        }
    }

    let _ = state
        .inner
        .db
        .update_assistant_progress(&config.assistant_message_id, &content, &reasoning);
    let mut status = if cancelled {
        "cancelled"
    } else if failure.is_some() {
        "error"
    } else if content.trim().is_empty() && reasoning.trim().is_empty() {
        failure = Some(AppError::msg("模型没有返回内容"));
        "error"
    } else {
        "done"
    };
    let error_message = failure.as_ref().map(|error| error.to_string());
    if error_message.is_some() {
        status = "error";
    }
    let mut final_usage = usage.unwrap_or_else(|| estimate_usage(&request, &content));
    // 普通聊天是单步请求：当前上下文就是这次请求的 prompt。
    if final_usage.context_tokens == 0 {
        final_usage.context_tokens = final_usage.prompt_tokens;
    }
    let duration_ms = started.elapsed().as_millis() as i64;
    let reasoning_ms = if had_reasoning {
        first_content_at
            .map(|time| time.saturating_duration_since(started).as_millis() as i64)
            .unwrap_or(duration_ms)
    } else {
        0
    };
    let assistant = match state.inner.db.finalize_assistant(
        &config.assistant_message_id,
        &content,
        &reasoning,
        status,
        Some(&final_usage),
        finish_reason.as_deref(),
        duration_ms,
        reasoning_ms,
        error_message.as_deref(),
        None,
    ) {
        Ok(message) => message,
        Err(error) => {
            eprintln!("保存回复失败：{error}");
            return Err(error);
        }
    };
    let conversation = state.inner.db.get_conversation(&config.conversation_id)?;
    match status {
        "done" => {
            let _ = emit(ChatEvent::Done {
                assistant_message: assistant,
                conversation,
            });
        }
        "cancelled" => {
            let _ = emit(ChatEvent::Cancelled {
                assistant_message: assistant,
                conversation,
            });
        }
        _ => {
            let _ = emit(ChatEvent::Error {
                message: error_message.unwrap_or_else(|| "生成失败".into()),
                assistant_message: Some(assistant),
                conversation,
            });
        }
    }
    Ok(())
}

fn fail_run(
    state: &AppState,
    emit: &EventEmitter,
    config: &RunConfig,
    message: &str,
    started: Instant,
) -> AppResult<()> {
    let duration_ms = started.elapsed().as_millis() as i64;
    let assistant = state
        .inner
        .db
        .finalize_assistant(
            &config.assistant_message_id,
            "",
            "",
            "error",
            None,
            None,
            duration_ms,
            0,
            Some(message),
            None,
        )
        .ok();
    let conversation = state
        .inner
        .db
        .get_conversation(&config.conversation_id)
        .ok();
    if let Some(conversation) = conversation {
        let _ = emit(ChatEvent::Error {
            message: message.to_string(),
            assistant_message: assistant,
            conversation,
        });
    }
    Ok(())
}

fn resolve_context(
    state: &AppState,
    conversation: &Conversation,
    provider_id: Option<&str>,
    model: Option<&str>,
    role_id: Option<&str>,
    effort: Option<&str>,
) -> AppResult<Resolved> {
    let provider = state
        .inner
        .settings
        .resolve_provider(provider_id.or(conversation.provider_id.as_deref()))
        .ok_or_else(|| AppError::msg("还没有可用的模型，请先在设置中添加 API 供应商"))?;
    // 本地托管模型停止后会保留 Provider：发送前按上次模型/预设自动拉起。
    let provider = crate::llm_runtime::idle::ensure_provider_ready(provider)?;
    let role = state
        .inner
        .settings
        .resolve_role(role_id.or(conversation.role_id.as_deref()))
        .ok_or_else(|| AppError::msg("找不到可用的角色"))?;
    let model = model
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            let value = conversation.model.trim();
            if value.is_empty() {
                None
            } else {
                Some(value.to_string())
            }
        })
        .unwrap_or_else(|| provider.model.trim().to_string());
    if model.is_empty() {
        return Err(AppError::msg("请先填写或选择模型名称"));
    }
    let selected_effort = effort
        .map(str::to_string)
        .unwrap_or_else(|| conversation.reasoning_effort.clone());
    let mut selected_effort = if crate::models::validate_effort(&selected_effort) {
        selected_effort
    } else {
        "auto".into()
    };
    if selected_effort == "auto" {
        selected_effort = "auto".into();
    }
    let request_effort = if selected_effort == "auto" && provider.reasoning_effort != "auto" {
        provider.reasoning_effort.clone()
    } else {
        selected_effort.clone()
    };
    Ok(Resolved {
        provider,
        role,
        model,
        selected_effort,
        request_effort,
    })
}

fn load_attachments(state: &AppState, ids: &[String]) -> AppResult<Vec<Attachment>> {
    let mut unique = Vec::new();
    for id in ids {
        if !unique.contains(id) {
            unique.push(id.clone());
        }
    }
    if unique.len() > MAX_ATTACHMENTS {
        return Err(AppError::msg(format!("一次最多添加 {MAX_ATTACHMENTS} 个附件")));
    }
    let items = state.inner.db.get_attachments(&unique)?;
    if items.len() != unique.len() {
        return Err(AppError::msg("部分附件已失效，请重新添加"));
    }
    let images: Vec<&Attachment> = items.iter().filter(|item| item.kind == "image").collect();
    if images.len() > MAX_IMAGES {
        return Err(AppError::msg(format!("一次最多添加 {MAX_IMAGES} 张图片")));
    }
    let image_bytes: i64 = images.iter().map(|item| item.size).sum();
    if image_bytes > MAX_TOTAL_IMAGE_BYTES {
        return Err(AppError::msg("图片总大小不能超过 60MB"));
    }
    Ok(items)
}

pub(super) fn build_request(state: &AppState, config: &RunConfig) -> AppResult<(ChatRequest, usize)> {
    let conversation = state.inner.db.get_conversation(&config.conversation_id)?;
    let messages = state.inner.db.list_messages(&config.conversation_id)?;
    let system = build_system_prompt(state, config, &conversation);
    let mut items: Vec<HistoryItem> = Vec::new();
    for message in messages {
        if message.id == config.assistant_message_id {
            continue;
        }
        if message
            .metadata
            .get("sessionStart")
            .is_some_and(|value| !value.is_null())
        {
            items.clear();
            continue;
        }
        if message.role != "user" && message.role != "assistant" {
            continue;
        }
        if let Some(status) = message.metadata.get("status").and_then(Value::as_str) {
            if status == "streaming" {
                continue;
            }
        }
        let mut content = message.content.clone();
        let mut image_refs: Vec<Attachment> = Vec::new();
        if let Some(attachments) = message
            .metadata
            .get("attachments")
            .and_then(Value::as_array)
        {
            for value in attachments {
                let kind = value.get("kind").and_then(Value::as_str).unwrap_or("");
                let name = value
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("附件");
                let path = value.get("path").and_then(Value::as_str).unwrap_or("");
                if path.is_empty() {
                    content.push_str(&format!("\n\n[附件 {name} 已丢失]"));
                    continue;
                }
                let item = Attachment {
                    id: value
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    name: name.to_string(),
                    mime: value
                        .get("mime")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    kind: kind.to_string(),
                    size: value.get("size").and_then(Value::as_i64).unwrap_or(0),
                    width: value
                        .get("width")
                        .and_then(Value::as_u64)
                        .map(|value| value as u32),
                    height: value
                        .get("height")
                        .and_then(Value::as_u64)
                        .map(|value| value as u32),
                    path: path.to_string(),
                    thumb_path: value
                        .get("thumbPath")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    created_at: 0,
                    missing: false,
                };
                if item.kind == "text" {
                    match state.inner.attachments.text_payload(&item) {
                        Ok(text) => {
                            content.push_str(&format!("\n\n[附件：{}\n{}]", item.name, text));
                        }
                        Err(error) => {
                            content.push_str(&format!("\n\n[附件 {} 无法读取：{}]", item.name, error));
                        }
                    }
                } else if item.kind == "image" {
                    content.push_str(&format!(
                        "\n\n[图片附件 attachment_id={} name={}]",
                        item.id, item.name
                    ));
                    image_refs.push(item);
                } else if item.kind == "video" {
                    content.push_str(&format!(
                        "\n\n[视频附件 attachment_id={} name={}]",
                        item.id, item.name
                    ));
                }
            }
        }
        append_metadata_context(&mut content, &message.metadata, &message.role);
        if content.trim().is_empty() && image_refs.is_empty() && message.role == "assistant" {
            continue;
        }
        items.push(HistoryItem {
            role: message.role,
            content,
            attachments: image_refs,
            images: Vec::new(),
            reasoning: if message.reasoning.trim().is_empty() {
                None
            } else {
                Some(message.reasoning)
            },
        });
    }

    let context_window = config
        .provider
        .context_window
        .unwrap_or(8192)
        .max(1024) as u32;
    let mut max_tokens = config
        .provider
        .max_output_tokens
        .unwrap_or(4096)
        .min(context_window.saturating_sub(256))
        .max(256);
    if max_tokens >= context_window {
        max_tokens = (context_window / 2).max(256);
    }
    let budget = context_window
        .saturating_sub(max_tokens)
        .saturating_sub(300)
        .max(1024);
    let system_tokens = estimate_text_tokens(&system);
    let mut used = system_tokens;
    let mut keep_from = items.len();
    for index in (0..items.len()).rev() {
        let item = &items[index];
        let cost = estimate_text_tokens(&item.content)
            + (item.attachments.len() as u32) * 800
            + 4;
        if keep_from < items.len() && used.saturating_add(cost) > budget {
            break;
        }
        used = used.saturating_add(cost);
        keep_from = index;
    }
    let dropped = keep_from;
    let mut kept: Vec<HistoryItem> = items.into_iter().skip(keep_from).collect();
    while kept.first().is_some_and(|item| item.role != "user") {
        kept.remove(0);
    }
    if kept.is_empty() {
        return Err(AppError::msg("没有可发送的对话内容"));
    }
    let mut merged: Vec<HistoryItem> = Vec::new();
    for item in kept {
        if let Some(last) = merged.last_mut() {
            if last.role == item.role {
                if !last.content.is_empty() && !item.content.is_empty() {
                    last.content.push_str("\n\n");
                }
                last.content.push_str(&item.content);
                last.attachments.extend(item.attachments);
                if let (Some(left), Some(right)) = (&mut last.reasoning, &item.reasoning) {
                    if !left.is_empty() {
                        left.push_str("\n\n");
                    }
                    left.push_str(right);
                }
                continue;
            }
        }
        merged.push(item);
    }

    let mut image_count = 0usize;
    for item in merged.iter_mut().rev() {
        if item.attachments.is_empty() {
            continue;
        }
        let mut parts = Vec::new();
        let mut notes = Vec::new();
        for image in std::mem::take(&mut item.attachments) {
            if image_count >= MAX_IMAGES_PER_REQUEST {
                notes.push(format!("[图片 {} 因数量上限未发送]", image.name));
                continue;
            }
            match state.inner.attachments.image_payload(&image) {
                Ok(payload) => {
                    image_count += 1;
                    parts.push(ImagePart {
                        mime: payload.mime,
                        base64: payload.base64,
                    });
                }
                Err(error) => notes.push(format!("[图片 {} 无法读取：{}]", image.name, error)),
            }
        }
        item.images = parts;
        if !notes.is_empty() {
            if !item.content.is_empty() {
                item.content.push_str("\n\n");
            }
            item.content.push_str(&notes.join("\n"));
        }
        if item.content.trim().is_empty() && item.images.is_empty() {
            item.content = " ".into();
        }
    }

    let messages: Vec<ChatMessage> = merged
        .into_iter()
        .map(|item| ChatMessage {
            role: item.role,
            content: item.content,
            images: item.images,
            reasoning: item.reasoning,
            tool_calls: Vec::new(),
            tool_call_id: None,
            name: None,
        })
        .collect();

    Ok((
        ChatRequest {
            model: config.model.clone(),
            system,
            messages,
            temperature: config.provider.temperature,
            max_tokens,
            reasoning_effort: config.request_effort.clone(),
            tools: Vec::new(),
        },
        dropped,
    ))
}

fn build_system_prompt(state: &AppState, config: &RunConfig, conversation: &Conversation) -> String {
    let mut parts = Vec::new();
    let base = config.role.system_prompt.trim();
    if !base.is_empty() {
        parts.push(base.to_string());
    }
    let conversation_prompt = conversation.system_prompt.trim();
    if !conversation_prompt.is_empty() {
        parts.push(format!("## 会话附加要求\n{conversation_prompt}"));
    }
    let global = state
        .inner
        .settings
        .public()
        .chat
        .default_system_prompt
        .trim()
        .to_string();
    if !global.is_empty() {
        parts.push(format!("## 全局偏好\n{global}"));
    }
    parts.join("\n\n")
}

fn append_metadata_context(content: &mut String, metadata: &Value, role: &str) {
    if role != "assistant" {
        return;
    }
    let push = |content: &mut String, text: String| {
        if !content.is_empty() {
            content.push_str("\n\n");
        }
        content.push_str(&text);
    };
    if let Some(cards) = metadata.get("promptCards").and_then(Value::as_array) {
        for card in cards.iter().rev().take(2).rev() {
            let title = card
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("未命名");
            let model = card.get("model").and_then(Value::as_str).unwrap_or("");
            let prompt = card.get("prompt").and_then(Value::as_str).unwrap_or("");
            if prompt.trim().is_empty() {
                continue;
            }
            let mut text = format!("[上一轮提示词卡] 标题：{title}");
            if !model.trim().is_empty() {
                text.push_str(&format!("；模型：{model}"));
            }
            text.push_str(&format!(
                "\n提示词：{}",
                crate::llm::http::truncate(prompt, 600)
            ));
            if let Some(negative) = card
                .get("negative")
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty())
            {
                text.push_str(&format!(
                    "\n负面提示词：{}",
                    crate::llm::http::truncate(negative, 300)
                ));
            }
            push(content, text);
        }
    }
    if let Some(run) = metadata.get("workflowRun") {
        let filename = run.get("filename").and_then(Value::as_str).unwrap_or("");
        if !filename.trim().is_empty() {
            let prompt = run.get("prompt").and_then(Value::as_str).unwrap_or("");
            let prompt_id = run.get("promptId").and_then(Value::as_str).unwrap_or("");
            let mut text = format!("[上一轮工作流] {filename}");
            if let Some(ok) = run.get("ok").and_then(Value::as_bool) {
                text.push_str(if ok { " · 成功" } else { " · 失败" });
            }
            if !prompt_id.trim().is_empty() {
                text.push_str(&format!(" · promptId={prompt_id}"));
            }
            if !prompt.trim().is_empty() {
                text.push_str(&format!(
                    "\n提示词：{}",
                    crate::llm::http::truncate(prompt, 600)
                ));
            }
            push(content, text);
        }
    }
    if let Some(retry) = metadata.get("generationRetry") {
        let name = retry
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("generate_image");
        let prompt = retry
            .get("args")
            .and_then(|args| args.get("prompt"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let mut text = format!("[上一轮生成] {name}");
        if let Some(ok) = retry.get("ok").and_then(Value::as_bool) {
            text.push_str(if ok { " · 成功" } else { " · 失败" });
        }
        if !prompt.trim().is_empty() {
            text.push_str(&format!(
                "\n提示词：{}",
                crate::llm::http::truncate(prompt, 600)
            ));
        }
        push(content, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn appends_prompt_card_and_workflow_context() {
        let metadata = json!({
            "promptCards": [{
                "title": "雨夜人像",
                "model": "Krea2",
                "prompt": "a rainy street portrait",
                "negative": "blurry",
                "aspect_ratio": "3:4"
            }],
            "workflowRun": {
                "filename": "文生图/Krea2.json",
                "prompt": "a rainy street portrait",
                "promptId": "p-1",
                "ok": true
            }
        });
        let mut content = "已完成".to_string();
        append_metadata_context(&mut content, &metadata, "assistant");
        assert!(content.contains("雨夜人像"));
        assert!(content.contains("a rainy street portrait"));
        assert!(content.contains("文生图/Krea2.json"));
        assert!(content.contains("p-1"));
    }

    #[test]
    fn appends_generation_retry_context() {
        let metadata = json!({
            "generationRetry": {
                "name": "generate_image",
                "args": {"prompt": "a cat"},
                "ok": false
            }
        });
        let mut content = String::new();
        append_metadata_context(&mut content, &metadata, "assistant");
        assert!(content.contains("generate_image"));
        assert!(content.contains("a cat"));
        assert!(content.contains("失败"));
    }

    #[test]
    fn ignores_user_role_metadata() {
        let metadata = json!({"workflowRun": {"filename": "x.json", "prompt": "p"}});
        let mut content = String::new();
        append_metadata_context(&mut content, &metadata, "user");
        assert!(content.is_empty());
    }
}
