use tauri::State;

use crate::error::AppResult;
use crate::models::{
    BranchResult, Conversation, ConversationDetail, ConversationFilter, CreateConversationInput,
    SearchHit, UpdateConversationInput,
};
use crate::state::AppState;

#[tauri::command]
pub fn list_conversations(
    state: State<'_, AppState>,
    filter: ConversationFilter,
) -> AppResult<Vec<Conversation>> {
    state.inner.db.list_conversations(&filter)
}

#[tauri::command]
pub fn get_conversation(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<ConversationDetail> {
    state.inner.db.get_conversation_detail(&id)
}

#[tauri::command]
pub fn create_conversation(
    state: State<'_, AppState>,
    input: CreateConversationInput,
) -> AppResult<Conversation> {
    state.inner.db.create_conversation(input)
}

#[tauri::command]
pub fn update_conversation(
    state: State<'_, AppState>,
    id: String,
    input: UpdateConversationInput,
) -> AppResult<Conversation> {
    state.inner.db.update_conversation(&id, input)
}

#[tauri::command]
pub fn delete_conversation(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let attachments = state.inner.db.attachments_for_conversation(&id)?;
    state.inner.db.delete_conversation(&id)?;
    for item in attachments {
        state.inner.attachments.remove_files(&item);
    }
    Ok(())
}

#[tauri::command]
pub fn branch_conversation(
    state: State<'_, AppState>,
    id: String,
    message_id: String,
) -> AppResult<BranchResult> {
    let (conversation, prefill) = state.inner.db.branch_conversation(&id, &message_id)?;
    Ok(BranchResult {
        conversation,
        prefill,
    })
}

#[tauri::command]
pub fn search_messages(state: State<'_, AppState>, query: String) -> AppResult<Vec<SearchHit>> {
    state.inner.db.search_messages(&query, 60)
}
