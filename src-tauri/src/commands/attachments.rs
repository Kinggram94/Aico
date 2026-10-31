use std::path::PathBuf;

use tauri::State;

use crate::error::AppResult;
use crate::models::Attachment;
use crate::state::AppState;

#[tauri::command]
pub async fn save_attachment(
    state: State<'_, AppState>,
    path: String,
) -> AppResult<Attachment> {
    let manager = state.inner.attachments.clone();
    let db = state.inner.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let item = manager.save_from_path(&PathBuf::from(&path), None)?;
        db.insert_attachment(None, None, &item)?;
        Ok(item)
    })
    .await
    .map_err(|error| crate::error::AppError::msg(format!("附件处理失败：{error}")))?
}

#[tauri::command]
pub async fn save_pasted_image(
    state: State<'_, AppState>,
    name: String,
    mime: String,
    data_base64: String,
) -> AppResult<Attachment> {
    let manager = state.inner.attachments.clone();
    let db = state.inner.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let item = manager.save_pasted_image(&name, &mime, &data_base64)?;
        db.insert_attachment(None, None, &item)?;
        Ok(item)
    })
    .await
    .map_err(|error| crate::error::AppError::msg(format!("图片处理失败：{error}")))?
}

#[tauri::command]
pub async fn delete_attachment(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let manager = state.inner.attachments.clone();
    let db = state.inner.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if db.attachment_is_attached(&id)? {
            return Err(crate::error::AppError::msg("已发送的附件不能直接删除"));
        }
        if let Some(item) = db.delete_attachment_row(&id)? {
            manager.remove_files(&item);
        }
        Ok(())
    })
    .await
    .map_err(|error| crate::error::AppError::msg(format!("删除附件失败：{error}")))?
}
