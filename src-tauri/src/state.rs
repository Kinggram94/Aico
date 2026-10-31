use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Manager};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::attachments::AttachmentManager;
use crate::comfy::{ComfyLocalManager, ComfyMaintenance};
use crate::connectors::ConnectorManager;
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::jobs::JobManager;
use crate::models::now_ms;
use crate::settings::SettingsStore;

pub struct ActiveRun {
    pub token: CancellationToken,
    pub conversation_id: String,
    /// 仅 Agent 模式支持运行中插话（普通流式回复无法在流中吸收新输入）。
    pub agent_mode: bool,
}

pub struct AppStateInner {
    pub data_dir: PathBuf,
    pub db: Db,
    pub settings: SettingsStore,
    pub attachments: AttachmentManager,
    pub connectors: ConnectorManager,
    pub comfy: ComfyLocalManager,
    pub comfy_maintenance: ComfyMaintenance,
    pub jobs: JobManager,
    pub runs: Mutex<HashMap<String, ActiveRun>>,
    pub conversation_runs: Mutex<HashMap<String, String>>,
    pub approvals: Mutex<HashMap<String, oneshot::Sender<bool>>>,
    /// 运行中插话：conversation_id → 待注入的用户补充，Agent 步间取走。
    pub interjections: Mutex<HashMap<String, Vec<String>>>,
    /// Agent 任务清单：conversation_id → 当前 todos（前端实时渲染用）。
    pub todos: Mutex<HashMap<String, Vec<crate::models::TodoItem>>>,
}

#[derive(Clone)]
pub struct AppState {
    pub inner: Arc<AppStateInner>,
}

impl AppState {
    pub fn initialize(app: &AppHandle) -> AppResult<Self> {
        let data_dir = app
            .path()
            .app_local_data_dir()
            .map_err(|error| AppError::msg(format!("无法定位用户数据目录：{error}")))?;
        migrate_legacy_data_dir(&data_dir);
        std::fs::create_dir_all(&data_dir)?;
        if let Some(result) = crate::backup::apply_pending_restore(&data_dir) {
            eprintln!("[restore] {}", result.message);
        }
        let settings = SettingsStore::load(data_dir.join("config.json"))?;
        // 技能是用户内容：卸载器删除应用数据前会备份到 BUNDLEID 目录外，重装后在这里恢复。
        if let Some(restored) = crate::skills::restore_preserved(&data_dir) {
            if !restored.active_ids.is_empty() {
                let _ = settings.enable_skills(&restored.active_ids);
            }
            if restored.skills > 0 {
                eprintln!("[skills] 已从卸载备份恢复 {} 个技能", restored.skills);
            }
        }
        let removed_builtins = crate::skills::purge_legacy_builtins(&data_dir);
        if !removed_builtins.is_empty() {
            let _ = settings.forget_skills(&removed_builtins);
            eprintln!("[skills] 已移除旧版内置技能 {}", removed_builtins.join(", "));
        }
        // 安装包内置技能库：首次启动整库导入并默认启用，装完即用。
        #[cfg(debug_assertions)]
        let bundled_skills = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/builtin-skills");
        #[cfg(not(debug_assertions))]
        let bundled_skills = app
            .path()
            .resource_dir()
            .ok()
            .map(|root| root.join("builtin-skills"))
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/builtin-skills")
            });
        match crate::skills::seed_builtin_library(&data_dir, &bundled_skills) {
            Ok(outcome) => {
                if !outcome.removed.is_empty() {
                    let _ = settings.forget_skills(&outcome.removed);
                }
                if outcome.imported > 0 {
                    eprintln!(
                        "[skills] 已导入 {} 个内置技能（默认关闭，由用户手动开启）",
                        outcome.imported
                    );
                }
            }
            Err(error) => eprintln!("[skills] 初始化内置技能库失败：{error}"),
        }
        crate::skills::migrate_brand_text(&data_dir);
        // 1.0.0：旧版共享运行预设迁移为每模型独立副本（幂等，模型页打开前完成）。
        let _ = crate::llm_runtime::read_config(&data_dir);
        let db = Db::new(data_dir.join("chat.db"))?;
        let attachments = AttachmentManager::new(&data_dir)?;
        let connectors = ConnectorManager::new(data_dir.clone())?;
        let comfy = ComfyLocalManager::new();
        let comfy_maintenance = ComfyMaintenance::new();

        let cutoff = now_ms() - 24 * 60 * 60 * 1000;
        if let Ok(orphans) = db.cleanup_orphan_attachments(cutoff) {
            for item in orphans {
                attachments.remove_files(&item);
            }
        }

        // 一次性迁移：旧版本在创建会话时写死 provider/model，导致用户在
        // 设置里换默认模型后旧会话不跟随；清空绑定让它们回到跟随全局。
        if !settings.conversation_pins_cleared() {
            let _ = db.clear_conversation_model_pins();
            let _ = settings.mark_conversation_pins_cleared();
        }

        let state = Self {
            inner: Arc::new(AppStateInner {
                data_dir,
                db,
                settings,
                attachments,
                connectors,
                comfy,
                comfy_maintenance,
                jobs: JobManager::default(),
                runs: Mutex::new(HashMap::new()),
                conversation_runs: Mutex::new(HashMap::new()),
                approvals: Mutex::new(HashMap::new()),
                interjections: Mutex::new(HashMap::new()),
                todos: Mutex::new(HashMap::new()),
            }),
        };
        crate::free_models::restore(&state);
        let backup_state = state.clone();
        std::thread::spawn(move || {
            crate::backup::run_daily(
                &backup_state.inner.data_dir,
                &backup_state.inner.db,
            );
        });
        Ok(state)
    }

    /// 单元测试专用：跳过 Tauri AppHandle，用临时目录组装最小可用状态。
    #[cfg(test)]
    pub fn for_tests() -> Self {
        let data_dir = std::env::temp_dir().join(format!(
            "aico-state-test-{}",
            &Uuid::new_v4().simple().to_string()[..8]
        ));
        std::fs::create_dir_all(&data_dir).unwrap();
        Self {
            inner: Arc::new(AppStateInner {
                data_dir: data_dir.clone(),
                db: Db::new(data_dir.join("chat.db")).unwrap(),
                settings: SettingsStore::load(data_dir.join("config.json")).unwrap(),
                attachments: AttachmentManager::new(&data_dir).unwrap(),
                connectors: ConnectorManager::new(data_dir.clone()).unwrap(),
                comfy: ComfyLocalManager::new(),
                comfy_maintenance: ComfyMaintenance::new(),
                jobs: JobManager::default(),
                runs: Mutex::new(HashMap::new()),
                conversation_runs: Mutex::new(HashMap::new()),
                approvals: Mutex::new(HashMap::new()),
                interjections: Mutex::new(HashMap::new()),
                todos: Mutex::new(HashMap::new()),
            }),
        }
    }

    pub fn begin_run(
        &self,
        conversation_id: &str,
        agent_mode: bool,
    ) -> AppResult<(String, CancellationToken)> {
        let mut conversation_runs = self
            .inner
            .conversation_runs
            .lock()
            .map_err(|_| AppError::msg("运行状态锁异常"))?;
        if let Some(active) = conversation_runs.get(conversation_id) {
            return Err(AppError::msg(format!(
                "当前对话正在生成（运行 {active}），请先停止后再试"
            )));
        }
        let run_id = Uuid::new_v4().to_string();
        let token = CancellationToken::new();
        self.inner
            .runs
            .lock()
            .map_err(|_| AppError::msg("运行状态锁异常"))?
            .insert(
                run_id.clone(),
                ActiveRun {
                    token: token.clone(),
                    conversation_id: conversation_id.to_string(),
                    agent_mode,
                },
            );
        conversation_runs.insert(conversation_id.to_string(), run_id.clone());
        Ok((run_id, token))
    }

    /// 会话当前运行是否为 Agent 模式（可插话）；没有运行返回 None。
    pub fn active_run_agent_mode(&self, conversation_id: &str) -> Option<bool> {
        let run_id = self
            .inner
            .conversation_runs
            .lock()
            .ok()?
            .get(conversation_id)
            .cloned()?;
        self.inner
            .runs
            .lock()
            .ok()?
            .get(&run_id)
            .map(|run| run.agent_mode)
    }

    pub fn push_interjection(&self, conversation_id: &str, text: String) {
        if text.trim().is_empty() {
            return;
        }
        if let Ok(mut map) = self.inner.interjections.lock() {
            map.entry(conversation_id.to_string())
                .or_default()
                .push(text);
        }
    }

    pub fn take_interjections(&self, conversation_id: &str) -> Vec<String> {
        self.inner
            .interjections
            .lock()
            .ok()
            .and_then(|mut map| map.remove(conversation_id))
            .unwrap_or_default()
    }

    pub fn set_todos(&self, conversation_id: &str, todos: Vec<crate::models::TodoItem>) {
        if let Ok(mut map) = self.inner.todos.lock() {
            map.insert(conversation_id.to_string(), todos);
        }
    }

    pub fn take_todos(&self, conversation_id: &str) -> Vec<crate::models::TodoItem> {
        self.inner
            .todos
            .lock()
            .ok()
            .and_then(|mut map| map.remove(conversation_id))
            .unwrap_or_default()
    }

    pub fn has_active_runs(&self) -> bool {
        self.inner
            .runs
            .lock()
            .map(|runs| !runs.is_empty())
            .unwrap_or(true)
    }

    pub fn finish_run(&self, run_id: &str) {        if let Ok(mut runs) = self.inner.runs.lock() {
            if let Some(active) = runs.remove(run_id) {
                if let Ok(mut map) = self.inner.conversation_runs.lock() {
                    if map.get(&active.conversation_id).is_some_and(|id| id == run_id) {
                        map.remove(&active.conversation_id);
                    }
                }
            }
        }
    }

    pub fn cancel_run(&self, run_id: &str) -> AppResult<()> {
        let runs = self
            .inner
            .runs
            .lock()
            .map_err(|_| AppError::msg("运行状态锁异常"))?;
        if let Some(active) = runs.get(run_id) {
            active.token.cancel();
        }
        Ok(())
    }

    pub fn register_approval(&self, id: &str, sender: oneshot::Sender<bool>) -> AppResult<()> {
        self.inner
            .approvals
            .lock()
            .map_err(|_| AppError::msg("确认状态锁异常"))?
            .insert(id.to_string(), sender);
        Ok(())
    }

    pub fn resolve_approval(&self, id: &str, approved: bool) -> AppResult<()> {
        let sender = self
            .inner
            .approvals
            .lock()
            .map_err(|_| AppError::msg("确认状态锁异常"))?
            .remove(id)
            .ok_or_else(|| AppError::msg("该确认请求已失效"))?;
        let _ = sender.send(approved);
        Ok(())
    }

    pub fn remove_approval(&self, id: &str) {
        if let Ok(mut approvals) = self.inner.approvals.lock() {
            approvals.remove(id);
        }
    }

}

const LEGACY_DATA_DIR: &str = "com.koder.desktop";

fn migrate_legacy_data_dir(data_dir: &Path) {
    let Some(parent) = data_dir.parent() else {
        return;
    };
    let legacy = parent.join(LEGACY_DATA_DIR);
    if !legacy.is_dir() || legacy == data_dir {
        return;
    }
    if !data_dir.exists() && std::fs::rename(&legacy, data_dir).is_ok() {
        return;
    }
    if let Err(error) = copy_missing_data(&legacy, data_dir) {
        eprintln!("迁移旧 Auteur 数据目录失败：{error}");
    }
}

fn copy_missing_data(source: &Path, dest: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dest)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name == "EBWebView"
            || name == "backups"
            || name == "config.json.bak"
            || name.starts_with("config.broken-")
        {
            continue;
        }
        let target = dest.join(&name);
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            copy_missing_data(&entry.path(), &target)?;
        } else if file_type.is_file() && !target.exists() {
            let _ = std::fs::copy(entry.path(), &target);
        }
    }
    Ok(())
}

#[cfg(test)]
mod migration_tests {
    use super::migrate_legacy_data_dir;

    fn temp_parent(label: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "aico-migrate-{label}-{}-{}",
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
    fn moves_legacy_directory_when_new_is_absent() {
        let parent = temp_parent("rename");
        let legacy = parent.join("com.koder.desktop");
        let target = parent.join("com.aico.desktop");
        std::fs::create_dir_all(legacy.join("skills")).unwrap();
        std::fs::write(legacy.join("config.json"), "{}").unwrap();
        std::fs::write(legacy.join("skills").join("demo.md"), "x").unwrap();

        migrate_legacy_data_dir(&target);

        assert!(target.join("config.json").is_file());
        assert!(target.join("skills").join("demo.md").is_file());
        assert!(!legacy.exists());
        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn copies_missing_files_without_overwriting_new_data() {
        let parent = temp_parent("copy");
        let legacy = parent.join("com.koder.desktop");
        let target = parent.join("com.aico.desktop");
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(legacy.join("config.json"), "legacy").unwrap();
        std::fs::write(legacy.join("config.json.bak"), "secret").unwrap();
        std::fs::write(legacy.join("skills.json"), "skills").unwrap();
        std::fs::write(target.join("config.json"), "current").unwrap();

        migrate_legacy_data_dir(&target);

        assert_eq!(
            std::fs::read_to_string(target.join("config.json")).unwrap(),
            "current"
        );
        assert!(target.join("skills.json").is_file());
        assert!(!target.join("config.json.bak").exists());
        let _ = std::fs::remove_dir_all(&parent);
    }
}
