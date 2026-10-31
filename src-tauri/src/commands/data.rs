use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use tauri::State;

use crate::backup::{BackupInfo, RestoreResult};
use crate::error::{AppError, AppResult};
use crate::models::{now_ms, MediaCleanupReport, Message, StorageStats};
use crate::state::AppState;

#[tauri::command]
pub async fn export_conversation(
    state: State<'_, AppState>,
    id: String,
    format: String,
    path: String,
) -> AppResult<()> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let detail = app.inner.db.get_conversation_detail(&id)?;
        let content = match format.as_str() {
            "json" => {
                let payload = serde_json::json!({
                    "exportedAt": crate::models::now_ms(),
                    "app": "Aico",
                    "version": crate::models::APP_VERSION,
                    "conversation": detail.conversation,
                    "messages": detail.messages,
                });
                serde_json::to_string_pretty(&payload)?
            }
            "markdown" => render_markdown(&detail.conversation.title, &detail.messages),
            _ => return Err(AppError::msg("不支持的导出格式")),
        };
        let target = PathBuf::from(path);
        if let Some(parent) = target.parent() {
            if !parent.exists() {
                return Err(AppError::msg("导出目录不存在"));
            }
        }
        fs::write(target, content)?;
        Ok(())
    })
    .await
    .map_err(|error| AppError::msg(format!("导出失败：{error}")))?
}

fn media_path_key(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").to_lowercase()
}

pub(crate) fn cleanup_unused_media_files(
    db: &crate::db::Db,
    data_dir: &Path,
    cutoff_ms: i64,
) -> AppResult<MediaCleanupReport> {
    let mut referenced = HashSet::new();
    for path in db.attachment_paths()? {
        referenced.insert(media_path_key(Path::new(&path)));
    }
    for (path, thumb) in db.asset_media_paths()? {
        referenced.insert(media_path_key(Path::new(&path)));
        if let Some(thumb) = thumb {
            referenced.insert(media_path_key(Path::new(&thumb)));
        }
    }
    let mut report = MediaCleanupReport {
        files: 0,
        thumbnails: 0,
        bytes: 0,
    };
    let mut clean_dir = |dir: &Path, thumbnails: bool, cutoff: i64| {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if !metadata.is_file() {
                continue;
            }
            let modified = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_millis() as i64)
                .unwrap_or(i64::MAX);
            if modified >= cutoff || referenced.contains(&media_path_key(&path)) {
                continue;
            }
            if fs::remove_file(&path).is_ok() {
                report.bytes = report.bytes.saturating_add(metadata.len());
                if thumbnails {
                    report.thumbnails += 1;
                } else {
                    report.files += 1;
                }
            }
        }
    };
    clean_dir(&data_dir.join("attachments"), false, cutoff_ms);
    clean_dir(&data_dir.join("thumbnails"), true, cutoff_ms);
    // 图库缩略图是可再生成的缓存，保留更久一些后再清理。
    let gallery_cutoff = cutoff_ms.saturating_sub(29 * 24 * 60 * 60 * 1000);
    clean_dir(&data_dir.join("gallery_thumbs"), true, gallery_cutoff);
    Ok(report)
}

#[tauri::command]
pub async fn cleanup_unused_media(state: State<'_, AppState>) -> AppResult<MediaCleanupReport> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let cutoff = now_ms() - 24 * 60 * 60 * 1000;
        cleanup_unused_media_files(&app.inner.db, &app.inner.data_dir, cutoff)
    })
    .await
    .map_err(|error| AppError::msg(format!("清理未引用附件失败：{error}")))?
}

#[tauri::command]
pub async fn get_storage_stats(state: State<'_, AppState>) -> AppResult<StorageStats> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db_bytes = fs::metadata(app.inner.db.path())
            .map(|value| value.len())
            .unwrap_or(0);
        let attachment_bytes = dir_size(&app.inner.data_dir.join("attachments"))
            + dir_size(&app.inner.data_dir.join("thumbnails"));
        let asset_bytes = dir_size(&app.inner.data_dir.join("assets"));
        let audio_bytes = dir_size(&app.inner.data_dir.join("audio"));
        let cache_bytes = dir_size(&app.inner.data_dir.join("gallery_thumbs"));
        let backup_dir = crate::backup::backup_dir(&app.inner.data_dir);
        let _ = fs::create_dir_all(&backup_dir);
        let backup_bytes = dir_size(&backup_dir);
        let backups = crate::backup::list(&app.inner.data_dir);
        Ok(StorageStats {
            data_dir: app.inner.data_dir.to_string_lossy().to_string(),
            backup_dir: backup_dir.to_string_lossy().to_string(),
            db_bytes,
            attachment_bytes,
            asset_bytes,
            audio_bytes,
            cache_bytes,
            backup_bytes,
            conversation_count: app.inner.db.conversation_count()?,
            message_count: app.inner.db.message_count()?,
            backup_count: backups.len(),
            last_backup_at: backups.first().map(|item| item.created_at),
        })
    })
    .await
    .map_err(|error| AppError::msg(format!("读取存储信息失败：{error}")))?
}

#[tauri::command]
pub fn list_backups(state: State<'_, AppState>) -> AppResult<Vec<BackupInfo>> {
    Ok(crate::backup::list(&state.inner.data_dir))
}

#[tauri::command]
pub fn prepare_restore(state: State<'_, AppState>, path: String) -> AppResult<()> {
    crate::backup::prepare_restore(&state.inner.data_dir, &path)
}

#[tauri::command]
pub fn take_restore_result(state: State<'_, AppState>) -> Option<RestoreResult> {
    crate::backup::take_restore_result(&state.inner.data_dir)
}

#[tauri::command]
pub async fn create_backup(state: State<'_, AppState>) -> AppResult<BackupInfo> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::backup::create(&app.inner.data_dir, &app.inner.db)
    })
    .await
    .map_err(|error| AppError::msg(format!("备份失败：{error}")))?
}

#[tauri::command]
pub async fn clear_all_data(state: State<'_, AppState>) -> AppResult<()> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let paths = app.inner.db.attachment_paths()?;
        app.inner.db.clear_all_conversations()?;
        app.inner.db.clear_all_projects()?;
        app.inner.db.clear_gallery_imports()?;
        for path in paths {
            let _ = fs::remove_file(path);
        }
        Ok(())
    })
    .await
    .map_err(|error| AppError::msg(format!("清空数据失败：{error}")))?
}

fn render_markdown(title: &str, messages: &[Message]) -> String {
    let mut out = String::new();
    out.push_str(&format!("# {title}\n\n"));
    out.push_str(&format!(
        "> 导出时间：{} · 共 {} 条消息 · 由 Aico 导出\n\n---\n\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M"),
        messages.len()
    ));
    for message in messages {
        let role = match message.role.as_str() {
            "user" => "我",
            "assistant" => "Aico",
            "error" => "错误",
            other => other,
        };
        let time = chrono::DateTime::from_timestamp_millis(message.created_at)
            .map(|value| value.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_default();
        out.push_str(&format!("## {role}"));
        if !time.is_empty() {
            out.push_str(&format!(" · {time}"));
        }
        out.push_str("\n\n");
        if !message.reasoning.trim().is_empty() {
            out.push_str("<details>\n<summary>思考过程</summary>\n\n");
            out.push_str(&message.reasoning);
            out.push_str("\n\n</details>\n\n");
        }
        if !message.content.trim().is_empty() {
            out.push_str(&message.content);
            out.push_str("\n\n");
        }
        if let Some(attachments) = message
            .metadata
            .get("attachments")
            .and_then(serde_json::Value::as_array)
        {
            if !attachments.is_empty() {
                out.push_str("**附件**\n\n");
                for item in attachments {
                    let name = item
                        .get("name")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("附件");
                    out.push_str(&format!("- {name}\n"));
                }
                out.push('\n');
            }
        }
        out.push_str("---\n\n");
    }
    out
}

fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if metadata.is_file() {
            total += metadata.len();
        } else if metadata.is_dir() {
            total += dir_size(&entry.path());
        }
    }
    total
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Attachment;

    #[test]
    fn cleanup_removes_only_unreferenced_old_files() {
        let state = crate::state::AppState::for_tests();
        let dir = state.inner.data_dir.clone();
        fs::create_dir_all(dir.join("attachments")).unwrap();
        fs::create_dir_all(dir.join("thumbnails")).unwrap();
        let keep = dir.join("attachments").join("keep.png");
        let orphan = dir.join("attachments").join("orphan.png");
        let keep_thumb = dir.join("thumbnails").join("keep.jpg");
        let orphan_thumb = dir.join("thumbnails").join("orphan.jpg");
        fs::write(&keep, b"keep").unwrap();
        fs::write(&orphan, b"orphan").unwrap();
        fs::write(&keep_thumb, b"thumb").unwrap();
        fs::write(&orphan_thumb, b"th").unwrap();
        let item = Attachment {
            id: "keep".into(),
            name: "keep.png".into(),
            mime: "image/png".into(),
            kind: "image".into(),
            size: 4,
            width: None,
            height: None,
            path: keep.to_string_lossy().to_string(),
            thumb_path: Some(keep_thumb.to_string_lossy().to_string()),
            created_at: 0,
            missing: false,
        };
        state.inner.db.insert_attachment(None, None, &item).unwrap();
        let report = cleanup_unused_media_files(
            &state.inner.db,
            &dir,
            now_ms() + 60_000,
        )
        .unwrap();
        assert!(keep.exists());
        assert!(keep_thumb.exists());
        assert!(!orphan.exists());
        assert!(!orphan_thumb.exists());
        assert_eq!(report.files, 1);
        assert_eq!(report.thumbnails, 1);
        assert_eq!(report.bytes, 8);
        let _ = fs::remove_dir_all(&dir);
    }
}
