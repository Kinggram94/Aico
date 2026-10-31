use tauri::State;

use crate::error::AppResult;
use crate::models::{BootstrapPayload, PublicSettings, APP_VERSION};
use crate::state::AppState;

#[tauri::command]
pub fn bootstrap(state: State<'_, AppState>) -> BootstrapPayload {
    let inner = &state.inner;
    BootstrapPayload {
        settings: inner.settings.public(),
        providers: inner.settings.providers(),
        roles: inner.settings.roles(),
        prompt_presets: inner.settings.prompt_presets(),
        data_dir: inner.data_dir.to_string_lossy().to_string(),
        db_path: inner.db.path().to_string_lossy().to_string(),
        version: APP_VERSION.to_string(),
    }
}

#[tauri::command]
pub fn restart_app(app: tauri::AppHandle) {
    app.restart();
}

#[tauri::command]
pub fn save_settings(
    state: State<'_, AppState>,
    settings: PublicSettings,
) -> AppResult<PublicSettings> {
    state.inner.settings.replace_settings(settings)
}
