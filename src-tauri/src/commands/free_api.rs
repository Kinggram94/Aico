use tauri::State;

use crate::error::AppResult;
use crate::free_models;
use crate::models::ProviderTestResult;
use crate::state::AppState;

#[tauri::command]
pub fn free_models_pins(state: State<'_, AppState>) -> Vec<free_models::FreePin> {
    free_models::pins(&state)
}

#[tauri::command]
pub async fn free_models_catalog(
    state: State<'_, AppState>,
    refresh: bool,
) -> AppResult<free_models::FreeCatalog> {
    let app = state.inner().clone();
    free_models::catalog(&app, refresh).await
}

#[tauri::command]
pub async fn free_models_set_pin(
    state: State<'_, AppState>,
    source: String,
    model: String,
    pinned: bool,
) -> AppResult<Vec<free_models::FreePin>> {
    let app = state.inner().clone();
    free_models::set_pin(&app, &source, &model, pinned).await
}

#[tauri::command]
pub async fn free_models_test(
    state: State<'_, AppState>,
    source: String,
    model: String,
) -> AppResult<ProviderTestResult> {
    let app = state.inner().clone();
    free_models::test_model(&app, &source, &model).await
}
