use tauri::State;

use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub fn respond_approval(
    state: State<'_, AppState>,
    id: String,
    approved: bool,
) -> AppResult<()> {
    state.inner().resolve_approval(&id, approved)
}
