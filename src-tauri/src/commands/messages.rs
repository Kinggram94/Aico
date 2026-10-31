use tauri::State;

use crate::error::AppResult;
use crate::models::Message;
use crate::state::AppState;

#[tauri::command]
pub fn delete_message(
    state: State<'_, AppState>,
    conversation_id: String,
    message_id: String,
    with_adjacent: bool,
) -> AppResult<Vec<Message>> {
    state
        .inner
        .db
        .delete_message_with_adjacent(&conversation_id, &message_id, with_adjacent)
}

#[tauri::command]
pub fn restore_messages(
    state: State<'_, AppState>,
    conversation_id: String,
    messages: Vec<Message>,
) -> AppResult<Vec<Message>> {
    state
        .inner
        .db
        .restore_messages(&conversation_id, &messages)
}
