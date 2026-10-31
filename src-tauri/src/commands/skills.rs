use std::path::Path;

use tauri::State;

use crate::error::{AppError, AppResult};
use crate::models::{SkillDraft, SkillFolderDraft};
use crate::skills::{self, SkillMeta};
use crate::state::AppState;

/// 选择器、`/` 命令、Agent 注入只看技能页已开启的技能。
#[tauri::command]
pub fn skills_list(state: State<'_, AppState>) -> Vec<SkillMeta> {
    let ids = state.inner.settings.public().agent.active_skill_ids;
    skills::list_active(&state.inner.data_dir, &ids)
}

/// 管理页：返回全部技能（内置、单文件、文件夹）。
#[tauri::command]
pub fn skills_admin_list(state: State<'_, AppState>) -> Vec<SkillMeta> {
    skills::list_all(&state.inner.data_dir)
}

#[tauri::command]
pub fn skill_rename(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> AppResult<SkillMeta> {
    skills::set_alias(&state.inner.data_dir, &id, name)
}

#[tauri::command]
pub fn skill_read(state: State<'_, AppState>, id: String) -> AppResult<String> {
    skills::read(&state.inner.data_dir, &id).ok_or_else(|| AppError::msg("技能不存在"))
}

#[tauri::command]
pub fn skill_read_file(
    state: State<'_, AppState>,
    id: String,
    path: String,
) -> AppResult<String> {
    skills::read_folder_file(&state.inner.data_dir, &id, &path)
}

#[tauri::command]
pub fn skill_save(state: State<'_, AppState>, draft: SkillDraft) -> AppResult<SkillMeta> {
    skills::save(&state.inner.data_dir, draft)
}

#[tauri::command]
pub fn skill_import(state: State<'_, AppState>, path: String) -> AppResult<SkillMeta> {
    skills::import(&state.inner.data_dir, Path::new(&path))
}

#[tauri::command]
pub fn skill_import_folder(state: State<'_, AppState>, path: String) -> AppResult<SkillMeta> {
    skills::import_folder(&state.inner.data_dir, Path::new(&path))
}

#[tauri::command]
pub fn skill_import_library(
    state: State<'_, AppState>,
    path: String,
) -> AppResult<skills::LibraryImportResult> {
    skills::import_library(&state.inner.data_dir, Path::new(&path))
}

#[tauri::command]
pub fn skill_update_folder_meta(
    state: State<'_, AppState>,
    id: String,
    draft: SkillFolderDraft,
) -> AppResult<SkillMeta> {
    skills::update_folder_meta(&state.inner.data_dir, &id, draft)
}

#[tauri::command]
pub fn skill_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    skills::delete(&state.inner.data_dir, &id)
}

#[tauri::command]
pub fn skill_reset(state: State<'_, AppState>, id: String) -> AppResult<SkillMeta> {
    skills::reset(&state.inner.data_dir, &id)
}
