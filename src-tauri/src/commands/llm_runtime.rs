use std::path::Path;

use tauri::State;
use tauri_plugin_dialog::DialogExt;

use crate::error::AppResult;
use crate::llm_runtime::engines::{self, PickServerResult};
use crate::llm_runtime::gguf::{self, GgufMeta, PickedFile};
use crate::llm_runtime::{self, LlmConfig};
use crate::state::AppState;

#[tauri::command]
pub fn llm_config_load(state: State<'_, AppState>) -> AppResult<LlmConfig> {
    llm_runtime::read_config(&state.inner.data_dir)
}

#[tauri::command]
pub fn llm_config_save(state: State<'_, AppState>, config: LlmConfig) -> AppResult<LlmConfig> {
    let mut config = config;
    llm_runtime::migrate_model_profiles(&mut config);
    // 基本校验：预设名非空、id 唯一、端口合法；保证至少保留一个预设。
    let mut seen_ids = std::collections::HashSet::new();
    let mut profiles = Vec::new();
    for mut profile in config.profiles {
        // 允许空名：由前端以「未命名预设」兜底显示，绝不回写改名（否则无法清空重命名）。
        profile.name = profile.name.trim().to_string();
        if profile.id.trim().is_empty() || !seen_ids.insert(profile.id.clone()) {
            profile.id = uuid::Uuid::new_v4().to_string();
            seen_ids.insert(profile.id.clone());
        }
        profile.host = profile.host.trim().to_string();
        if profile.host.is_empty() {
            profile.host = "0.0.0.0".into();
        }
        profiles.push(profile);
    }
    if profiles.is_empty() {
        profiles.push(llm_runtime::default_profile("balanced", "默认模板", "默认配置"));
    }
    config.profiles = profiles;
    for engine in &mut config.engines {
        engine.name = engine.name.trim().to_string();
        if engine.name.is_empty() {
            if let Some(name) = Path::new(&engine.path).file_name() {
                engine.name = name.to_string_lossy().to_string();
            }
        }
        engine.engine_type = Some(engines::detect_engine_type(&engine.path).to_string());
    }
    llm_runtime::save_config(&state.inner.data_dir, &config)?;
    Ok(config)
}

#[tauri::command]
pub fn llm_pick_files(app: tauri::AppHandle, filters: Vec<String>) -> Vec<PickedFile> {
    let mut builder = app.dialog().file();
    if !filters.is_empty() {
        let refs = filters.iter().map(String::as_str).collect::<Vec<_>>();
        builder = builder.add_filter("支持的文件", &refs);
    }
    let mut out = Vec::new();
    for file_path in builder.blocking_pick_files().unwrap_or_default() {
        if let Some(value) = file_path.as_path() {
            out.push(PickedFile {
                path: value.to_string_lossy().to_string(),
                size_bytes: std::fs::metadata(value).map(|meta| meta.len()).unwrap_or(0),
            });
        }
    }
    out
}

#[tauri::command]
pub fn llm_expand_paths(paths: Vec<String>) -> Vec<PickedFile> {
    gguf::expand_paths(paths)
}

#[tauri::command]
pub fn llm_inspect_model(path: String) -> GgufMeta {
    gguf::inspect_model(&path)
}

/// 选择引擎目录并智能探测其中的 server 可执行文件；多个候选时返回列表交由用户挑选。
#[tauri::command]
pub fn llm_pick_server_dir(app: tauri::AppHandle) -> Result<PickServerResult, String> {
    let Some(folder) = app.dialog().file().blocking_pick_folder() else {
        return Ok(PickServerResult {
            status: "cancelled".into(),
            candidates: Vec::new(),
            selected_path: None,
        });
    };
    let Some(folder) = folder.as_path() else {
        return Err("无法读取所选路径".into());
    };
    if let Some(found) = engines::find_server_executable(folder, 6) {
        return Ok(PickServerResult {
            status: "selected".into(),
            candidates: Vec::new(),
            selected_path: Some(found.to_string_lossy().to_string()),
        });
    }
    let mut candidates = Vec::new();
    engines::collect_server_candidates(folder, folder, 0, &mut candidates);
    if candidates.is_empty() {
        return Ok(PickServerResult {
            status: "none".into(),
            candidates: Vec::new(),
            selected_path: None,
        });
    }
    if candidates.len() == 1 {
        return Ok(PickServerResult {
            status: "selected".into(),
            candidates: Vec::new(),
            selected_path: Some(candidates.remove(0).path),
        });
    }
    Ok(PickServerResult {
        status: "multiple".into(),
        candidates,
        selected_path: None,
    })
}

#[tauri::command]
pub fn llm_pick_server_file(app: tauri::AppHandle) -> Result<String, String> {
    let picked = app
        .dialog()
        .file()
        .add_filter("可执行文件", &["exe"])
        .blocking_pick_file();
    let Some(picked) = picked else {
        return Ok(String::new());
    };
    picked
        .as_path()
        .map(|path| path.to_string_lossy().to_string())
        .ok_or_else(|| "无法读取所选路径".into())
}
