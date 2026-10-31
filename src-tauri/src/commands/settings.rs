use tauri::State;

use crate::error::AppResult;
use crate::llm::providers;
use crate::models::{
    PromptPreset, PromptPresetDraft, ProviderDraft, ProviderPublic, ProviderTestResult,
    PublicSettings, Role, RoleDraft,
};
use crate::state::AppState;

#[tauri::command]
pub fn upsert_provider(
    state: State<'_, AppState>,
    draft: ProviderDraft,
) -> AppResult<ProviderPublic> {
    state.inner.settings.upsert_provider(draft)
}

#[tauri::command]
pub fn delete_provider(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.inner.settings.delete_provider(&id)
}

#[tauri::command]
pub fn set_default_provider(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<PublicSettings> {
    state.inner.settings.set_default_provider(&id)
}

#[tauri::command]
pub async fn test_provider(
    state: State<'_, AppState>,
    draft: ProviderDraft,
) -> AppResult<ProviderTestResult> {
    let provider = providers::resolve_draft(&state.inner.settings, &draft)?;
    providers::test_provider(provider, state.inner.settings.public().network).await
}

#[tauri::command]
pub async fn fetch_provider_models(
    state: State<'_, AppState>,
    draft: ProviderDraft,
) -> AppResult<Vec<String>> {
    let provider = providers::resolve_draft(&state.inner.settings, &draft)?;
    providers::list_models(provider, state.inner.settings.public().network).await
}

#[tauri::command]
pub fn upsert_role(state: State<'_, AppState>, role: RoleDraft) -> AppResult<Role> {
    state.inner.settings.upsert_role(role)
}

#[tauri::command]
pub fn delete_role(state: State<'_, AppState>, id: String) -> AppResult<Vec<Role>> {
    state.inner.settings.delete_role(&id)
}

#[tauri::command]
pub fn set_default_role(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<PublicSettings> {
    state.inner.settings.set_default_role(&id)
}

#[tauri::command]
pub fn upsert_prompt_preset(
    state: State<'_, AppState>,
    preset: PromptPresetDraft,
) -> AppResult<PromptPreset> {
    state.inner.settings.upsert_preset(preset)
}

#[tauri::command]
pub fn delete_prompt_preset(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.inner.settings.delete_preset(&id)
}
