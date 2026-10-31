use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::error::{AppError, AppResult};

const RETENTION: usize = 7;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub name: String,
    pub path: String,
    pub created_at: i64,
}

pub fn backup_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("backups")
}

pub fn list(data_dir: &Path) -> Vec<BackupInfo> {
    let dir = backup_dir(data_dir);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut items: Vec<BackupInfo> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("backup-") {
                return None;
            }
            let created_at = entry
                .metadata()
                .ok()
                .and_then(|meta| meta.modified().ok())
                .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map(|duration| duration.as_millis() as i64)
                .unwrap_or(0);
            Some(BackupInfo {
                name,
                path: entry.path().to_string_lossy().to_string(),
                created_at,
            })
        })
        .collect();
    items.sort_by(|left, right| right.name.cmp(&left.name));
    items
}

pub fn run_daily(data_dir: &Path, db: &Db) {
    let prefix = format!("backup-{}", chrono::Local::now().format("%Y%m%d"));
    if list(data_dir)
        .iter()
        .any(|item| item.name.starts_with(&prefix))
    {
        return;
    }
    if let Err(error) = create(data_dir, db) {
        eprintln!("自动备份失败：{error}");
    }
}

pub fn create(data_dir: &Path, db: &Db) -> AppResult<BackupInfo> {
    let root = backup_dir(data_dir);
    fs::create_dir_all(&root)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S-%3f");
    let name = format!("backup-{stamp}");
    let dest = root.join(&name);
    if dest.exists() {
        return Err(AppError::msg("同一时刻的备份已存在，请稍后重试"));
    }
    fs::create_dir_all(&dest)?;

    let result = (|| -> AppResult<()> {
        db.snapshot_to(&dest.join("chat.db"))?;
        copy_optional(&data_dir.join("config.json"), &dest.join("config.json"))?;
        copy_optional(
            &data_dir.join("connectors.json"),
            &dest.join("connectors.json"),
        )?;
        copy_optional(
            &data_dir.join("skill-overrides.json"),
            &dest.join("skill-overrides.json"),
        )?;
        copy_optional(
            &data_dir.join("free-api.json"),
            &dest.join("free-api.json"),
        )?;
        copy_dir(&data_dir.join("skills"), &dest.join("skills"))?;
        let readme = format!(
            "Aico 本地备份\n\n创建时间：{}\n\n包含：\n- config.json（模型、Agent、提示词等设置，API Key 为加密存储）\n- chat.db（会话与消息的一致性快照）\n- connectors.json\n- skills/ 与 skill-overrides.json\n- free-api.json\n\n不包含：attachments/、thumbnails/ 与图库输出目录。\n恢复前请先退出 Aico，避免数据库被占用。\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
        );
        fs::write(dest.join("README.txt"), readme)?;
        Ok(())
    })();

    if let Err(error) = result {
        let _ = fs::remove_dir_all(&dest);
        return Err(error);
    }

    prune(data_dir, RETENTION);
    let created_at = dest
        .metadata()
        .ok()
        .and_then(|meta| meta.modified().ok())
        .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or_else(crate::models::now_ms);
    Ok(BackupInfo {
        name,
        path: dest.to_string_lossy().to_string(),
        created_at,
    })
}

fn copy_optional(source: &Path, dest: &Path) -> AppResult<()> {
    if !source.is_file() {
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(source, dest)?;
    Ok(())
}

fn copy_dir(source: &Path, dest: &Path) -> AppResult<()> {
    if !source.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(source)?.flatten() {
        let file_type = entry.file_type()?;
        let target = dest.join(entry.file_name());
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn prune(data_dir: &Path, keep: usize) {
    let mut items = list(data_dir);
    if items.len() <= keep {
        return;
    }
    items.sort_by(|left, right| left.name.cmp(&right.name));
    let remove_count = items.len() - keep;
    for item in items.into_iter().take(remove_count) {
        let _ = fs::remove_dir_all(&item.path);
    }
}

#[cfg(test)]
mod tests {
    use super::{create, list};
    use crate::db::Db;

    fn temp_root(label: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "aico-backup-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn keeps_latest_seven_backups_with_db_snapshot() {
        let root = temp_root("prune");
        let db = Db::new(root.join("chat.db")).unwrap();
        for _ in 0..8 {
            create(&root, &db).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let items = list(&root);
        assert_eq!(items.len(), 7);
        let latest = std::path::Path::new(&items[0].path);
        assert!(latest.join("chat.db").is_file());
        assert!(latest.join("README.txt").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }
}

// ---- Restore ----

const PENDING_RESTORE_FILE: &str = "restore-pending.json";
const RESTORE_RESULT_FILE: &str = "restore-result.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PendingRestore {
    pub source: String,
    pub requested_at: i64,
}

impl Default for PendingRestore {
    fn default() -> Self {
        Self {
            source: String::new(),
            requested_at: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub ok: bool,
    pub message: String,
    pub applied_at: i64,
    pub safety_backup: Option<String>,
}

fn validate_backup(data_dir: &Path, raw_path: &str) -> AppResult<PathBuf> {
    let root = fs::canonicalize(backup_dir(data_dir)).map_err(|_| AppError::msg("备份目录不存在"))?;
    let path = fs::canonicalize(raw_path.trim()).map_err(|_| AppError::msg("备份不存在"))?;
    if path.parent() != Some(root.as_path())
        || !path
            .file_name()
            .map(|name| name.to_string_lossy().starts_with("backup-"))
            .unwrap_or(false)
    {
        return Err(AppError::msg("只能恢复 Aico 自己创建的备份"));
    }
    if !path.join("chat.db").is_file() {
        return Err(AppError::msg("备份缺少 chat.db，无法恢复"));
    }
    Ok(path)
}

pub fn prepare_restore(data_dir: &Path, raw_path: &str) -> AppResult<()> {
    let source = validate_backup(data_dir, raw_path)?;
    let pending = PendingRestore {
        source: source.to_string_lossy().to_string(),
        requested_at: crate::models::now_ms(),
    };
    let data = serde_json::to_vec(&pending)?;
    fs::write(data_dir.join(PENDING_RESTORE_FILE), data)?;
    Ok(())
}

fn copy_current_snapshot(data_dir: &Path) -> AppResult<PathBuf> {
    let root = backup_dir(data_dir);
    fs::create_dir_all(&root)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S-%3f");
    let dest = root.join(format!("backup-pre-restore-{stamp}"));
    fs::create_dir_all(&dest)?;
    for name in [
        "chat.db",
        "chat.db-wal",
        "chat.db-shm",
        "config.json",
        "connectors.json",
        "skill-overrides.json",
        "free-api.json",
        "window-state.json",
    ] {
        copy_optional(&data_dir.join(name), &dest.join(name))?;
    }
    copy_dir(&data_dir.join("skills"), &dest.join("skills"))?;
    fs::write(
        dest.join("README.txt"),
        "Aico 恢复前安全备份。此目录由恢复流程自动创建，可手动删除。\n",
    )?;
    Ok(dest)
}

fn replace_file(source: &Path, target: &Path) -> AppResult<()> {
    if source.is_file() {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source, target)?;
    } else if target.exists() {
        fs::remove_file(target)?;
    }
    Ok(())
}

pub fn apply_pending_restore(data_dir: &Path) -> Option<RestoreResult> {
    let marker = data_dir.join(PENDING_RESTORE_FILE);
    if !marker.is_file() {
        return None;
    }
    let result = (|| -> AppResult<RestoreResult> {
        let pending: PendingRestore = serde_json::from_slice(&fs::read(&marker)?)
            .map_err(|_| AppError::msg("恢复标记损坏"))?;
        let source = validate_backup(data_dir, &pending.source)?;
        let safety = copy_current_snapshot(data_dir)?;
        let _ = fs::remove_file(data_dir.join("chat.db-wal"));
        let _ = fs::remove_file(data_dir.join("chat.db-shm"));
        fs::copy(source.join("chat.db"), data_dir.join("chat.db"))?;
        for name in [
            "config.json",
            "connectors.json",
            "skill-overrides.json",
            "free-api.json",
            "window-state.json",
        ] {
            replace_file(&source.join(name), &data_dir.join(name))?;
        }
        let skills = data_dir.join("skills");
        if skills.is_dir() {
            fs::remove_dir_all(&skills)?;
        }
        copy_dir(&source.join("skills"), &skills)?;
        Ok(RestoreResult {
            ok: true,
            message: format!(
                "已恢复 {}",
                source
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default()
            ),
            applied_at: crate::models::now_ms(),
            safety_backup: Some(safety.to_string_lossy().to_string()),
        })
    })();
    let result = result.unwrap_or_else(|error| RestoreResult {
        ok: false,
        message: format!("恢复失败：{error}"),
        applied_at: crate::models::now_ms(),
        safety_backup: None,
    });
    if let Ok(raw) = serde_json::to_vec(&result) {
        let _ = fs::write(data_dir.join(RESTORE_RESULT_FILE), raw);
    }
    let _ = fs::remove_file(&marker);
    Some(result)
}

pub fn take_restore_result(data_dir: &Path) -> Option<RestoreResult> {
    let path = data_dir.join(RESTORE_RESULT_FILE);
    let raw = fs::read(&path).ok()?;
    let _ = fs::remove_file(path);
    serde_json::from_slice(&raw).ok()
}
