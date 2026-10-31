use serde::Serialize;
use tauri::State;

use crate::error::AppResult;
use crate::llm::agent;
use crate::state::AppState;

/// 统一工具目录：原生工具 + 已加入 Agent 的连接器工具（多连接器时带前缀广告名）。
/// 对标 cat-chat /api/tool_catalog，供角色工具配置与后续工具目录页共用。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCatalogEntry {
    pub name: String,
    pub bare_name: String,
    pub label: String,
    pub description: String,
    pub group: String,
    pub dangerous: bool,
    pub source: String,
    pub connector_id: Option<String>,
    pub connector_name: Option<String>,
}

#[tauri::command]
pub fn tool_catalog(state: State<'_, AppState>) -> AppResult<Vec<ToolCatalogEntry>> {
    let mut entries: Vec<ToolCatalogEntry> = agent::native_tool_infos()
        .into_iter()
        .map(|info| ToolCatalogEntry {
            name: info.name.clone(),
            bare_name: info.name,
            label: info.label,
            description: info.description,
            group: info.group.into(),
            dangerous: false,
            source: "native".into(),
            connector_id: None,
            connector_name: None,
        })
        .collect();

    let settings = state.inner.settings.public();
    let connector_id = settings.agent.connector_id.trim().to_string();
    let views = state.inner.connectors.list().unwrap_or_default();
    let mut participants: Vec<crate::connectors::ConnectorView> = views
        .iter()
        .filter(|view| view.config.agent_enabled)
        .cloned()
        .collect();
    if let Some(primary) = views.iter().find(|view| view.config.id == connector_id) {
        if !participants
            .iter()
            .any(|view| view.config.id == primary.config.id)
        {
            participants.insert(0, primary.clone());
        }
    }
    let multi = participants.len() > 1;
    for view in &participants {
        for tool in &view.runtime.tools {
            entries.push(ToolCatalogEntry {
                name: agent::advertise_tool_name(&view.config.id, &tool.name, multi),
                bare_name: tool.name.clone(),
                label: tool.name.clone(),
                description: tool.description.clone(),
                group: view.config.name.clone(),
                dangerous: tool.dangerous,
                source: "connector".into(),
                connector_id: Some(view.config.id.clone()),
                connector_name: Some(view.config.name.clone()),
            });
        }
    }
    Ok(entries)
}
