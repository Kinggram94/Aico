use serde::Serialize;

use crate::db::{UsageConversationRow, UsageDailyRow};
use crate::error::AppResult;
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageStats {
    pub daily: Vec<UsageDailyRow>,
    pub conversations: Vec<UsageConversationRow>,
}

/// token 用量台账（计费口径 = Σ 全部模型请求；与上下文圆环的
/// "最后一次请求"口径 deliberately 分家）。
#[tauri::command]
pub fn usage_stats(state: tauri::State<AppState>, days: Option<u32>) -> AppResult<UsageStats> {
    let days = days.unwrap_or(30).clamp(1, 365);
    Ok(UsageStats {
        daily: state.inner.db.usage_daily(days)?,
        conversations: state.inner.db.usage_conversations(days, 10)?,
    })
}
