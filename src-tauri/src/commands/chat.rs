use std::sync::Arc;

use tauri::ipc::Channel;
use tauri::State;

use crate::error::AppResult;
use crate::llm::run;
use crate::models::{
    ChatEvent, RegenerateInput, ResendInput, RunStart, SendMessageInput,
};
use crate::state::AppState;

#[tauri::command]
pub fn send_message(
    state: State<'_, AppState>,
    input: SendMessageInput,
    channel: Channel<ChatEvent>,
) -> AppResult<RunStart> {
    let app = state.inner().clone();
    let prepared = run::prepare_send(&app, input)?;
    launch(app, channel, prepared)
}

#[tauri::command]
pub fn regenerate_message(
    state: State<'_, AppState>,
    input: RegenerateInput,
    channel: Channel<ChatEvent>,
) -> AppResult<RunStart> {
    let app = state.inner().clone();
    let prepared = run::prepare_regenerate(&app, input)?;
    launch(app, channel, prepared)
}

#[tauri::command]
pub fn resend_user_message(
    state: State<'_, AppState>,
    input: ResendInput,
    channel: Channel<ChatEvent>,
) -> AppResult<RunStart> {
    let app = state.inner().clone();
    let prepared = run::prepare_resend(&app, input)?;
    launch(app, channel, prepared)
}

#[tauri::command]
pub fn cancel_run(state: State<'_, AppState>, run_id: String) -> AppResult<()> {
    state.inner().cancel_run(&run_id)
}

/// 运行中插话：把用户补充写进会话历史并排队，Agent 在下一个工具步边界吸收。
/// 仅 Agent 模式运行支持；普通流式回复请等完成或停止后再发。
#[tauri::command]
pub fn chat_interject(
    state: State<'_, AppState>,
    conversation_id: String,
    content: String,
) -> AppResult<crate::models::Message> {
    let content = content.trim().to_string();
    if content.is_empty() {
        return Err(crate::error::AppError::msg("插话内容不能为空"));
    }
    match state.active_run_agent_mode(&conversation_id) {
        Some(true) => {}
        Some(false) => {
            return Err(crate::error::AppError::msg(
                "当前是普通流式回复，请等它完成或停止后再发送",
            ));
        }
        None => {
            return Err(crate::error::AppError::msg("当前没有运行中的任务"));
        }
    }
    let message = state.inner.db.add_message(
        &conversation_id,
        "user",
        &content,
        "",
        serde_json::json!({ "interjection": true }),
        false,
    )?;
    state.push_interjection(&conversation_id, content);
    Ok(message)
}

fn launch(
    app: AppState,
    channel: Channel<ChatEvent>,
    prepared: run::PreparedRun,
) -> AppResult<RunStart> {
    let emitter: run::EventEmitter = Arc::new(move |event| channel.send(event).is_ok());
    run::launch(app, emitter, prepared)
}
