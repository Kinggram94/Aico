use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder};
use url::Url;

use crate::connectors::{ConnectorDraft, ConnectorView};
use crate::error::{AppError, AppResult};
use crate::state::AppState;

const CANVAS_LABEL: &str = "comfy-canvas";

fn normalize_canvas_url(raw: &str) -> AppResult<Url> {
    let raw = raw.trim();
    let raw = if raw.is_empty() {
        "http://127.0.0.1:8188"
    } else {
        raw
    };
    let raw = raw.trim_end_matches('/');
    let raw = raw
        .strip_suffix("/comfytv/mcp")
        .or_else(|| raw.strip_suffix("/comfytv"))
        .or_else(|| raw.strip_suffix("/mcp"))
        .unwrap_or(raw);
    if raw.contains("://") && !(raw.starts_with("http://") || raw.starts_with("https://")) {
        return Err(AppError::msg("ComfyUI 画布仅支持 http/https 地址"));
    }
    let raw = if raw.starts_with("http://") || raw.starts_with("https://") {
        raw.to_string()
    } else {
        format!("http://{raw}")
    };
    let url = Url::parse(&raw)
        .map_err(|error| AppError::msg(format!("ComfyUI 地址无效：{error}")))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(AppError::msg("ComfyUI 画布仅支持 http/https 地址"));
    }
    Ok(url)
}

fn canvas_url(state: &AppState, connector_id: Option<&str>) -> AppResult<Url> {
    let id = connector_id.unwrap_or("comfyui-mcp");
    let raw = state
        .inner
        .connectors
        .list()?
        .into_iter()
        .find(|view| view.config.id == id)
        .and_then(|view| view.config.env.get("COMFYUI_URL").cloned())
        .unwrap_or_default();
    normalize_canvas_url(&raw)
}

#[tauri::command]
pub async fn open_comfy_canvas(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    connector_id: Option<String>,
) -> AppResult<()> {
    if let Some(window) = app.get_webview_window(CANVAS_LABEL) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }
    let url = canvas_url(&state, connector_id.as_deref())?;
    WebviewWindowBuilder::new(&app, CANVAS_LABEL, WebviewUrl::External(url))
        .title("ComfyUI 画布")
        .inner_size(1280.0, 880.0)
        .min_inner_size(720.0, 480.0)
        .resizable(true)
        .minimizable(true)
        .maximizable(true)
        .closable(true)
        .decorations(true)
        .center()
        .build()
        .map_err(|error| AppError::msg(format!("打开画布窗口失败：{error}")))?;
    Ok(())
}

#[tauri::command]
pub fn connectors_list(state: State<'_, AppState>) -> AppResult<Vec<ConnectorView>> {
    state.inner.connectors.list()
}

#[tauri::command]
pub fn connector_save(
    state: State<'_, AppState>,
    draft: ConnectorDraft,
) -> AppResult<ConnectorView> {
    state.inner.connectors.save(draft)
}

#[tauri::command]
pub fn connector_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.inner.connectors.delete(&id)
}

#[tauri::command]
pub fn connector_set_default(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<Vec<ConnectorView>> {
    state.inner.connectors.set_default(&id)
}

#[tauri::command]
pub fn connector_start(state: State<'_, AppState>, id: String) -> AppResult<ConnectorView> {
    if id == "comfyui-mcp" {
        let comfyui = state.inner.settings.public().comfyui;
        if !comfyui.portable_path.trim().is_empty() {
            let _ = state
                .inner
                .comfy
                .ensure_started(&comfyui.portable_path, &comfyui.launch_args);
        }
    }
    state.inner.connectors.start(&id)
}

#[tauri::command]
pub fn connector_stop(state: State<'_, AppState>, id: String) -> AppResult<ConnectorView> {
    state.inner.connectors.stop(&id)
}

#[tauri::command]
pub async fn connector_probe(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<ConnectorView> {
    let connectors = state.inner.connectors.clone();
    connectors.probe(&id).await
}

#[tauri::command]
pub fn connector_logs(
    state: State<'_, AppState>,
    id: String,
    limit: Option<usize>,
) -> AppResult<Vec<String>> {
    Ok(state.inner.connectors.logs(&id, limit.unwrap_or(200)))
}

#[cfg(test)]
mod tests {
    use super::normalize_canvas_url;

    #[test]
    fn resolves_comfyui_canvas_urls() {
        assert_eq!(
            normalize_canvas_url("").unwrap().as_str(),
            "http://127.0.0.1:8188/"
        );
        assert_eq!(
            normalize_canvas_url("http://192.168.1.5:8188/").unwrap().as_str(),
            "http://192.168.1.5:8188/"
        );
        assert_eq!(
            normalize_canvas_url("127.0.0.1:8188").unwrap().as_str(),
            "http://127.0.0.1:8188/"
        );
        assert_eq!(
            normalize_canvas_url("http://127.0.0.1:8188/comfytv/mcp")
                .unwrap()
                .as_str(),
            "http://127.0.0.1:8188/"
        );
        assert!(normalize_canvas_url("ftp://127.0.0.1:8188").is_err());
    }
}
