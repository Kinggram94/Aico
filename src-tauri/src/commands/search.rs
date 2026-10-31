use tauri::State;

use crate::error::AppResult;
use crate::models::{SearchSettingsDraft, SearchSettingsPublic};
use crate::state::AppState;

#[tauri::command]
pub fn search_settings(state: State<'_, AppState>) -> SearchSettingsPublic {
    state.inner.settings.search_settings_public()
}

#[tauri::command]
pub fn save_search_settings(
    state: State<'_, AppState>,
    draft: SearchSettingsDraft,
) -> AppResult<SearchSettingsPublic> {
    state.inner.settings.update_search_settings(draft)
}

/// 用已保存的搜索配置试搜一次，方便用户在设置页确认 key 和端点可用。
#[tauri::command]
pub async fn test_search(
    state: State<'_, AppState>,
    query: Option<String>,
) -> AppResult<String> {
    let settings = state.inner.settings.search_settings();
    let network = state.inner.settings.public().network;
    let query = query
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Aico AI".into());
    let raw = crate::search::search(&settings, &network, &query, Some(3)).await?;
    let value: serde_json::Value = serde_json::from_str(&raw)?;
    let count = value
        .get("results")
        .and_then(serde_json::Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    if count == 0 {
        return Ok("搜索可用，但没有返回结果".into());
    }
    let first = value["results"][0]["title"].as_str().unwrap_or("无标题");
    Ok(format!("搜索成功：{count} 条结果；首条：{first}"))
}
