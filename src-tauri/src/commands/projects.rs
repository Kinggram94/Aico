use tauri::State;

use crate::error::AppResult;
use crate::models::{Project, ProjectDetail, ProjectDraft};
use crate::state::AppState;

#[tauri::command]
pub fn list_projects(state: State<'_, AppState>) -> AppResult<Vec<Project>> {
    state.inner.db.list_projects()
}

#[tauri::command]
pub fn create_project(state: State<'_, AppState>, draft: ProjectDraft) -> AppResult<Project> {
    state.inner.db.create_project(&draft.name, &draft.description)
}

#[tauri::command]
pub fn update_project(
    state: State<'_, AppState>,
    id: String,
    draft: ProjectDraft,
) -> AppResult<Project> {
    state.inner.db.update_project(&id, &draft.name, &draft.description)
}

#[tauri::command]
pub fn delete_project(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.inner.db.delete_project(&id)
}

#[tauri::command]
pub fn get_project_detail(state: State<'_, AppState>, id: String) -> AppResult<ProjectDetail> {
    state.inner.db.project_detail(&id)
}

#[tauri::command]
pub fn set_conversation_project(
    state: State<'_, AppState>,
    conversation_id: String,
    project_id: Option<String>,
) -> AppResult<()> {
    state
        .inner
        .db
        .set_conversation_project(&conversation_id, project_id.as_deref())
}

#[tauri::command]
pub fn set_asset_project(
    state: State<'_, AppState>,
    asset_id: String,
    project_id: Option<String>,
) -> AppResult<()> {
    state
        .inner
        .db
        .set_asset_project(&asset_id, project_id.as_deref())
}
