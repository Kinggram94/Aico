mod attachments;
mod assets;
mod branch;
mod messages;
mod projects;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::{params, Connection, OptionalExtension, Row};
use uuid::Uuid;

use crate::error::{AppError, AppResult, OptionExt};
use crate::models::{
    now_ms, Conversation, ConversationDetail, ConversationFilter, CreateConversationInput,
    UpdateConversationInput,
};

#[derive(Clone)]
pub struct Db {
    pub(crate) conn: Arc<Mutex<Connection>>,
    path: PathBuf,
}

impl Db {
    pub fn new(path: PathBuf) -> AppResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(&path)?;
        conn.busy_timeout(std::time::Duration::from_secs(8))?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=NORMAL;
             PRAGMA foreign_keys=ON;",
        )?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
            path,
        };
        db.initialize()?;
        Ok(db)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 使用 SQLite 的 VACUUM INTO 生成一致快照，避免直接复制 WAL 造成损坏。
    pub fn snapshot_to(&self, dest: &Path) -> AppResult<()> {
        if dest.exists() {
            return Err(AppError::msg("备份目标已存在"));
        }
        let conn = self.lock()?;
        conn.execute("VACUUM INTO ?1", params![dest.to_string_lossy().to_string()])?;
        Ok(())
    }

    pub(crate) fn lock(&self) -> AppResult<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| AppError::msg("数据库锁异常，请重启应用"))
    }

    /// 一次性迁移：清空会话里写死的 provider/model 绑定，让旧会话跟随全局默认。
    pub fn clear_conversation_model_pins(&self) -> AppResult<usize> {        let conn = self.lock()?;
        let affected = conn.execute(
            "UPDATE conversations SET provider_id = NULL, model = '' \
             WHERE provider_id IS NOT NULL OR model != ''",
            [],
        )?;
        Ok(affected)
    }

    fn initialize(&self) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS conversations (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                title_customized INTEGER NOT NULL DEFAULT 0,
                role_id TEXT,
                system_prompt TEXT NOT NULL DEFAULT '',
                provider_id TEXT,
                model TEXT NOT NULL DEFAULT '',
                reasoning_effort TEXT NOT NULL DEFAULT 'auto',
                favorite INTEGER NOT NULL DEFAULT 0,
                archived INTEGER NOT NULL DEFAULT 0,
                sort_order INTEGER NOT NULL DEFAULT 0,
                branched_from_id TEXT NOT NULL DEFAULT '',
                branch_message_id TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS messages (
                id TEXT PRIMARY KEY,
                conversation_id TEXT NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL DEFAULT '',
                reasoning TEXT NOT NULL DEFAULT '',
                metadata TEXT NOT NULL DEFAULT '{}',
                created_at INTEGER NOT NULL,
                FOREIGN KEY(conversation_id) REFERENCES conversations(id) ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS idx_messages_conversation
                ON messages(conversation_id, created_at);
            CREATE TABLE IF NOT EXISTS attachments (
                id TEXT PRIMARY KEY,
                conversation_id TEXT,
                message_id TEXT,
                name TEXT NOT NULL,
                mime TEXT NOT NULL,
                kind TEXT NOT NULL,
                size INTEGER NOT NULL,
                width INTEGER,
                height INTEGER,
                path TEXT NOT NULL,
                thumb_path TEXT,
                created_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_attachments_conversation
                ON attachments(conversation_id);
            CREATE TABLE IF NOT EXISTS assets (
                id TEXT PRIMARY KEY,
                kind TEXT NOT NULL,
                subtype TEXT NOT NULL DEFAULT 'other',
                name TEXT NOT NULL,
                content TEXT NOT NULL DEFAULT '',
                path TEXT NOT NULL DEFAULT '',
                thumb_path TEXT,
                mime TEXT NOT NULL DEFAULT '',
                size INTEGER NOT NULL DEFAULT 0,
                width INTEGER,
                height INTEGER,
                model TEXT NOT NULL DEFAULT '',
                tags TEXT NOT NULL DEFAULT '[]',
                source TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_assets_kind
                ON assets(kind, subtype, created_at DESC);
            UPDATE messages SET metadata = REPLACE(metadata, '"auteur-comfy"', '"aico-comfy"')
                WHERE metadata LIKE '%"auteur-comfy"%';
            UPDATE messages SET metadata = REPLACE(metadata, '"auteur-workflow"', '"aico-workflow"')
                WHERE metadata LIKE '%"auteur-workflow"%';
            UPDATE messages SET metadata = REPLACE(metadata, '"provider":"Auteur"', '"provider":"Aico"')
                WHERE metadata LIKE '%"provider":"Auteur"%';
            UPDATE assets SET tags = REPLACE(tags, '"auteur"', '"aico"')
                WHERE tags LIKE '%"auteur"%';
            "#,
        )?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 2 {
            conn.execute_batch("PRAGMA user_version = 2;")?;
        }
        if version < 3 {
            conn.execute_batch(
                r#"
                BEGIN;
                CREATE TABLE IF NOT EXISTS projects (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    description TEXT NOT NULL DEFAULT '',
                    created_at INTEGER NOT NULL,
                    updated_at INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS project_conversations (
                    project_id TEXT NOT NULL,
                    conversation_id TEXT NOT NULL,
                    added_at INTEGER NOT NULL,
                    PRIMARY KEY (project_id, conversation_id),
                    FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE,
                    FOREIGN KEY(conversation_id) REFERENCES conversations(id) ON DELETE CASCADE
                );
                CREATE TABLE IF NOT EXISTS project_assets (
                    project_id TEXT NOT NULL,
                    asset_id TEXT NOT NULL,
                    added_at INTEGER NOT NULL,
                    PRIMARY KEY (project_id, asset_id),
                    FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE,
                    FOREIGN KEY(asset_id) REFERENCES assets(id) ON DELETE CASCADE
                );
                CREATE TABLE IF NOT EXISTS gallery_imports (
                    path TEXT PRIMARY KEY,
                    asset_id TEXT NOT NULL,
                    imported_at INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_project_conversations_conversation
                    ON project_conversations(conversation_id);
                CREATE INDEX IF NOT EXISTS idx_project_assets_asset
                    ON project_assets(asset_id);
                PRAGMA user_version = 3;
                COMMIT;
                "#,
            )?;
        }
        if version < 4 {
            conn.execute_batch(
                r#"
                BEGIN;
                UPDATE conversations SET archived = 0 WHERE archived != 0;
                PRAGMA user_version = 4;
                COMMIT;
                "#,
            )?;
        }
        conn.execute(
            "UPDATE messages SET metadata = json_set(metadata, '$.status', 'interrupted') \
             WHERE json_extract(metadata, '$.status') = 'streaming'",
            [],
        )?;
        conn.execute(
            "UPDATE conversations SET role_id = 'creator' \
             WHERE role_id IN ('master', 'coder', 'writer', 'translator')",
            [],
        )?;
        conn.execute(
            "UPDATE conversations SET role_id = 'prompt' WHERE role_id = 'prompter'",
            [],
        )?;
        Ok(())
    }

    pub fn list_conversations(&self, filter: &ConversationFilter) -> AppResult<Vec<Conversation>> {
        let conn = self.lock()?;
        let mut clauses = vec!["1 = 1".to_string()];
        let mut values: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        match filter.archived.as_deref().unwrap_or("hide") {
            "only" => clauses.push("c.archived = 1".into()),
            "all" => {}
            _ => clauses.push("c.archived = 0".into()),
        }
        if filter.favorite_only.unwrap_or(false) {
            clauses.push("c.favorite = 1".into());
        }
        if let Some(query) = filter.query.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
            clauses.push("instr(lower(c.title), lower(?)) > 0".into());
            values.push(Box::new(query.to_string()));
        }
        let order = match filter.sort.as_deref().unwrap_or("updated") {
            "created" => "c.favorite DESC, c.created_at DESC",
            "name" => "c.favorite DESC, c.title COLLATE NOCASE ASC",
            _ => "c.favorite DESC, c.updated_at DESC",
        };
        let sql = format!(
            "SELECT c.*, \
                (SELECT project_id FROM project_conversations pc WHERE pc.conversation_id = c.id LIMIT 1) AS conversation_project_id, \
                (SELECT COUNT(*) FROM messages m WHERE m.conversation_id = c.id) AS message_count, \
                COALESCE((SELECT substr(content, 1, 180) FROM messages m \
                    WHERE m.conversation_id = c.id AND trim(m.content) <> '' ORDER BY created_at DESC, rowid DESC LIMIT 1), '') AS last_message, \
                (SELECT created_at FROM messages m \
                    WHERE m.conversation_id = c.id AND trim(m.content) <> '' ORDER BY created_at DESC, rowid DESC LIMIT 1) AS last_message_at \
             FROM conversations c WHERE {} ORDER BY {}",
            clauses.join(" AND "),
            order
        );
        let mut stmt = conn.prepare(&sql)?;
        let refs: Vec<&dyn rusqlite::ToSql> = values.iter().map(|v| v.as_ref()).collect();
        let rows = stmt.query_map(refs.as_slice(), conversation_from_row)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn get_conversation(&self, id: &str) -> AppResult<Conversation> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT c.*, \
                (SELECT project_id FROM project_conversations pc WHERE pc.conversation_id = c.id LIMIT 1) AS conversation_project_id, \
                (SELECT COUNT(*) FROM messages m WHERE m.conversation_id = c.id) AS message_count, \
                COALESCE((SELECT substr(content, 1, 180) FROM messages m \
                    WHERE m.conversation_id = c.id AND trim(m.content) <> '' ORDER BY created_at DESC, rowid DESC LIMIT 1), '') AS last_message, \
                (SELECT created_at FROM messages m \
                    WHERE m.conversation_id = c.id AND trim(m.content) <> '' ORDER BY created_at DESC, rowid DESC LIMIT 1) AS last_message_at \
             FROM conversations c WHERE c.id = ?",
        )?;
        stmt.query_row([id], conversation_from_row)
            .optional()?
            .or_not_found("对话不存在")
    }

    pub fn get_conversation_detail(&self, id: &str) -> AppResult<ConversationDetail> {
        let conversation = self.get_conversation(id)?;
        let messages = self.list_messages(id)?;
        Ok(ConversationDetail {
            conversation,
            messages,
        })
    }

    pub fn create_conversation(
        &self,
        input: CreateConversationInput,
    ) -> AppResult<Conversation> {
        let now = now_ms();
        let id = Uuid::new_v4().to_string();
        let raw_title = input
            .title
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("新对话");
        let title: String = raw_title.chars().take(120).collect();
        let customized = input
            .title
            .as_deref()
            .map(str::trim)
            .is_some_and(|value| !value.is_empty() && value != "新对话");
        let role_id = input.role_id.filter(|value| !value.trim().is_empty());
        let provider_id = input.provider_id.filter(|value| !value.trim().is_empty());
        let model = input.model.unwrap_or_default().trim().to_string();
        let system_prompt = input.system_prompt.unwrap_or_default();
        let mut reasoning_effort = input.reasoning_effort.unwrap_or_else(|| "auto".into());
        if !crate::models::validate_effort(&reasoning_effort) {
            reasoning_effort = "auto".into();
        }
        {
            let conn = self.lock()?;
            conn.execute(
                "INSERT INTO conversations(id, title, title_customized, role_id, system_prompt, \
                 provider_id, model, reasoning_effort, created_at, updated_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    id,
                    title,
                    i64::from(customized),
                    role_id,
                    system_prompt,
                    provider_id,
                    model,
                    reasoning_effort,
                    now,
                    now
                ],
            )?;
        }
        self.get_conversation(&id)
    }

    pub fn update_conversation(
        &self,
        id: &str,
        input: UpdateConversationInput,
    ) -> AppResult<Conversation> {
        let mut current = self.get_conversation(id)?;
        if let Some(title) = input.title {
            let title = title.trim();
            if title.is_empty() {
                return Err(AppError::msg("对话名称不能为空"));
            }
            current.title = title.chars().take(120).collect();
            current.title_customized = true;
        }
        if let Some(value) = input.role_id {
            current.role_id = if value.trim().is_empty() { None } else { Some(value) };
        }
        if let Some(value) = input.system_prompt {
            current.system_prompt = value;
        }
        if let Some(value) = input.provider_id {
            current.provider_id = if value.trim().is_empty() { None } else { Some(value) };
        }
        if let Some(value) = input.model {
            current.model = value.trim().chars().take(256).collect();
        }
        if let Some(value) = input.reasoning_effort {
            if !crate::models::validate_effort(&value) {
                return Err(AppError::msg("思维强度无效"));
            }
            current.reasoning_effort = value;
        }
        if let Some(value) = input.favorite {
            current.favorite = value;
        }
        if let Some(value) = input.archived {
            current.archived = value;
        }
        current.updated_at = now_ms();
        {
            let conn = self.lock()?;
            conn.execute(
                "UPDATE conversations SET title = ?, title_customized = ?, role_id = ?, \
                 system_prompt = ?, provider_id = ?, model = ?, reasoning_effort = ?, \
                 favorite = ?, archived = ?, updated_at = ? WHERE id = ?",
                params![
                    current.title,
                    i64::from(current.title_customized),
                    current.role_id,
                    current.system_prompt,
                    current.provider_id,
                    current.model,
                    current.reasoning_effort,
                    i64::from(current.favorite),
                    i64::from(current.archived),
                    current.updated_at,
                    id
                ],
            )?;
        }
        self.get_conversation(id)
    }

    pub fn delete_conversation(&self, id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        let changed = conn.execute("DELETE FROM conversations WHERE id = ?", [id])?;
        if changed == 0 {
            return Err(AppError::msg("对话不存在"));
        }
        conn.execute("DELETE FROM attachments WHERE conversation_id = ?", [id])?;
        Ok(())
    }

    pub fn update_binding(
        &self,
        id: &str,
        provider_id: &str,
        model: &str,
        role_id: Option<&str>,
        reasoning_effort: &str,
    ) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE conversations SET provider_id = ?, model = ?, role_id = COALESCE(?, role_id), \
             reasoning_effort = ?, updated_at = ? WHERE id = ?",
            params![
                provider_id,
                model,
                role_id,
                reasoning_effort,
                now_ms(),
                id
            ],
        )?;
        Ok(())
    }

    pub fn clear_all_conversations(&self) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM messages", [])?;
        conn.execute("DELETE FROM attachments", [])?;
        conn.execute("DELETE FROM conversations", [])?;
        Ok(())
    }

    pub fn conversation_count(&self) -> AppResult<i64> {
        let conn = self.lock()?;
        Ok(conn.query_row("SELECT COUNT(*) FROM conversations", [], |row| row.get(0))?)
    }

    pub fn message_count(&self) -> AppResult<i64> {
        let conn = self.lock()?;
        Ok(conn.query_row("SELECT COUNT(*) FROM messages", [], |row| row.get(0))?)
    }
}

pub(crate) fn conversation_from_row(row: &Row<'_>) -> rusqlite::Result<Conversation> {
    Ok(Conversation {
        id: row.get("id")?,
        title: row.get("title")?,
        title_customized: row.get::<_, i64>("title_customized")? != 0,
        project_id: row.get("conversation_project_id")?,
        role_id: row.get("role_id")?,
        system_prompt: row.get("system_prompt")?,
        provider_id: row.get("provider_id")?,
        model: row.get("model")?,
        reasoning_effort: row.get("reasoning_effort")?,
        favorite: row.get::<_, i64>("favorite")? != 0,
        archived: row.get::<_, i64>("archived")? != 0,
        sort_order: row.get("sort_order")?,
        branched_from_id: row.get("branched_from_id")?,
        branch_message_id: row.get("branch_message_id")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        message_count: row.get("message_count")?,
        last_message: row.get("last_message")?,
        last_message_at: row.get("last_message_at")?,
    })
}

// ── token 用量台账：从 assistant 消息的 metadata.usage 聚合（计费口径=Σ全部请求）──

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageDailyRow {
    /// 本地日期，YYYY-MM-DD
    pub day: String,
    /// 供应商 id；旧数据为空串，前端回退按 model 匹配定价。
    pub provider_id: String,
    pub model: String,
    pub input_tokens: u64,
    pub cached_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    pub requests: u64,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageConversationRow {
    pub conversation_id: String,
    pub title: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    pub requests: u64,
}

impl Db {
    /// 按天×模型聚合 token 消耗；只统计带 usage 的 assistant 消息。
    pub fn usage_daily(&self, days: u32) -> AppResult<Vec<UsageDailyRow>> {
        let days = days.clamp(1, 365) as i64;
        let cutoff = now_ms() - days * 86_400_000;
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT date(created_at / 1000, 'unixepoch', 'localtime') AS day, \
             COALESCE(json_extract(metadata, '$.providerId'), '') AS provider_id, \
             COALESCE(json_extract(metadata, '$.model'), '') AS model, \
             SUM(CAST(json_extract(metadata, '$.usage.promptTokens') AS INTEGER)) AS input_tokens, \
             SUM(CAST(COALESCE(json_extract(metadata, '$.usage.cachedTokens'), 0) AS INTEGER)) AS cached_tokens, \
             SUM(CAST(json_extract(metadata, '$.usage.completionTokens') AS INTEGER)) AS output_tokens, \
             SUM(CAST(json_extract(metadata, '$.usage.totalTokens') AS INTEGER)) AS total_tokens, \
             COUNT(*) AS requests \
             FROM messages \
             WHERE role = 'assistant' AND created_at >= ?1 \
             AND json_extract(metadata, '$.usage.totalTokens') > 0 \
             GROUP BY day, provider_id, model ORDER BY day DESC, total_tokens DESC",
        )?;
        let rows = stmt
            .query_map(params![cutoff], |row| {
                Ok(UsageDailyRow {
                    day: row.get::<_, String>("day")?,
                    provider_id: row.get::<_, String>("provider_id")?,
                    model: row.get::<_, String>("model")?,
                    input_tokens: row.get::<_, Option<i64>>("input_tokens")?.unwrap_or(0) as u64,
                    cached_tokens: row.get::<_, Option<i64>>("cached_tokens")?.unwrap_or(0) as u64,
                    output_tokens: row.get::<_, Option<i64>>("output_tokens")?.unwrap_or(0) as u64,
                    total_tokens: row.get::<_, Option<i64>>("total_tokens")?.unwrap_or(0) as u64,
                    requests: row.get::<_, Option<i64>>("requests")?.unwrap_or(0) as u64,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// 时间窗内消耗最高的会话。
    pub fn usage_conversations(&self, days: u32, limit: u32) -> AppResult<Vec<UsageConversationRow>> {
        let days = days.clamp(1, 365) as i64;
        let cutoff = now_ms() - days * 86_400_000;
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT m.conversation_id AS conversation_id, COALESCE(c.title, '') AS title, \
             SUM(CAST(json_extract(m.metadata, '$.usage.promptTokens') AS INTEGER)) AS input_tokens, \
             SUM(CAST(json_extract(m.metadata, '$.usage.completionTokens') AS INTEGER)) AS output_tokens, \
             SUM(CAST(json_extract(m.metadata, '$.usage.totalTokens') AS INTEGER)) AS total_tokens, \
             COUNT(*) AS requests \
             FROM messages m LEFT JOIN conversations c ON c.id = m.conversation_id \
             WHERE m.role = 'assistant' AND m.created_at >= ?1 \
             AND json_extract(m.metadata, '$.usage.totalTokens') > 0 \
             GROUP BY m.conversation_id ORDER BY total_tokens DESC LIMIT ?2",
        )?;
        let rows = stmt
            .query_map(params![cutoff, limit], |row| {
                Ok(UsageConversationRow {
                    conversation_id: row.get("conversation_id")?,
                    title: row.get("title")?,
                    input_tokens: row.get::<_, Option<i64>>("input_tokens")?.unwrap_or(0) as u64,
                    output_tokens: row.get::<_, Option<i64>>("output_tokens")?.unwrap_or(0) as u64,
                    total_tokens: row.get::<_, Option<i64>>("total_tokens")?.unwrap_or(0) as u64,
                    requests: row.get::<_, Option<i64>>("requests")?.unwrap_or(0) as u64,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_daily_aggregates_by_day_and_model() {
        let dir = std::env::temp_dir().join(format!("aico-usage-{}", now_ms()));
        let db = Db::new(dir.join("chat.db")).unwrap();
        let conversation = db
            .create_conversation(CreateConversationInput::default())
            .unwrap();
        for (model, provider, total) in [
            ("model-a", "provider-1", 100),
            ("model-a", "provider-1", 50),
            ("model-b", "provider-2", 30),
        ] {
            db.add_message(
                &conversation.id,
                "assistant",
                "ok",
                "",
                serde_json::json!({
                    "providerId": provider,
                    "model": model,
                    "usage": {
                        "promptTokens": total,
                        "completionTokens": 10,
                        "totalTokens": total + 10,
                        "cachedTokens": 5,
                    }
                }),
                false,
            )
            .unwrap();
        }
        // 没有 usage 的消息不计入
        db.add_message(
            &conversation.id,
            "assistant",
            "no usage",
            "",
            serde_json::json!({}),
            false,
        )
        .unwrap();

        let daily = db.usage_daily(7).unwrap();
        let a = daily
            .iter()
            .find(|row| row.model == "model-a")
            .expect("model-a row");
        assert_eq!(a.provider_id, "provider-1");
        assert_eq!(a.input_tokens, 150);
        assert_eq!(a.output_tokens, 20);
        assert_eq!(a.total_tokens, 170);
        assert_eq!(a.requests, 2);
        let b = daily
            .iter()
            .find(|row| row.model == "model-b")
            .expect("model-b row");
        assert_eq!(b.provider_id, "provider-2");
        assert_eq!(b.total_tokens, 40);

        let conversations = db.usage_conversations(7, 10).unwrap();
        assert_eq!(conversations.len(), 1);
        assert_eq!(conversations[0].total_tokens, 210);
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn usage_daily_keeps_same_model_under_different_providers_apart() {
        let dir = std::env::temp_dir().join(format!("aico-usage-provider-{}", now_ms()));
        let db = Db::new(dir.join("chat.db")).unwrap();
        let conversation = db
            .create_conversation(CreateConversationInput::default())
            .unwrap();
        for provider in ["provider-1", "provider-2"] {
            db.add_message(
                &conversation.id,
                "assistant",
                "ok",
                "",
                serde_json::json!({
                    "providerId": provider,
                    "model": "shared-model",
                    "usage": {
                        "promptTokens": 10,
                        "completionTokens": 5,
                        "totalTokens": 15,
                    }
                }),
                false,
            )
            .unwrap();
        }
        let daily = db.usage_daily(7).unwrap();
        assert_eq!(daily.len(), 2);
        assert_eq!(daily[0].model, "shared-model");
        assert!(daily
            .iter()
            .any(|row| row.provider_id == "provider-1"));
        assert!(daily
            .iter()
            .any(|row| row.provider_id == "provider-2"));
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn finds_and_searches_assets() {
        let dir = std::env::temp_dir().join(format!("aico-asset-search-{}", now_ms()));
        let db = Db::new(dir.join("chat.db")).unwrap();
        let asset = crate::models::Asset {
            id: "asset-1".into(),
            kind: "image".into(),
            subtype: "character".into(),
            name: "角色 小林".into(),
            content: "主角设定".into(),
            path: "C:/tmp/character.png".into(),
            thumb_path: None,
            mime: "image/png".into(),
            size: 128,
            width: Some(64),
            height: Some(64),
            model: "Krea2".into(),
            tags: vec!["角色".into()],
            source: "agent".into(),
            created_at: now_ms(),
        };
        db.insert_asset(&asset).unwrap();
        assert_eq!(
            db.find_asset_by_path("C:/tmp/character.png")
                .unwrap()
                .unwrap()
                .id,
            asset.id
        );
        assert_eq!(
            db.search_assets("小林", Some("image"), 10).unwrap().len(),
            1
        );
        assert!(db
            .search_assets("不存在的关键词", None, 10)
            .unwrap()
            .is_empty());
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pages_and_searches_assets() {
        let dir = std::env::temp_dir().join(format!("aico-asset-page-{}", now_ms()));
        let db = Db::new(dir.join("chat.db")).unwrap();
        let asset = |id: &str, name: &str, created_at: i64| crate::models::Asset {
            id: id.into(),
            kind: "image".into(),
            subtype: "other".into(),
            name: name.into(),
            content: format!("{name} 内容"),
            path: format!("C:/tmp/{id}.png"),
            thumb_path: None,
            mime: "image/png".into(),
            size: 1,
            width: None,
            height: None,
            model: "Krea2".into(),
            tags: vec!["测试".into()],
            source: "user".into(),
            created_at,
        };
        db.insert_asset(&asset("a", "Alpha", 100)).unwrap();
        db.insert_asset(&asset("b", "Beta", 200)).unwrap();
        db.insert_asset(&asset("c", "Gamma", 300)).unwrap();
        let (first, total) = db
            .list_assets_page_scoped("image", None, None, false, "", "newest", 2, 0)
            .unwrap();
        assert_eq!(total, 3);
        assert_eq!(first.len(), 2);
        assert_eq!(first[0].id, "c");
        let (second, total) = db
            .list_assets_page_scoped("image", None, None, false, "", "newest", 2, 2)
            .unwrap();
        assert_eq!(total, 3);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].id, "a");
        let (hits, total) = db
            .list_assets_page_scoped("image", None, None, false, "Beta", "name", 10, 0)
            .unwrap();
        assert_eq!(total, 1);
        assert_eq!(hits[0].id, "b");
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scopes_assets_by_project_and_unassigned() {
        let dir = std::env::temp_dir().join(format!("aico-asset-scope-{}", now_ms()));
        let db = Db::new(dir.join("chat.db")).unwrap();
        let project = db.create_project("项目甲", "").unwrap();
        let asset = |id: &str, name: &str| crate::models::Asset {
            id: id.into(),
            kind: "image".into(),
            subtype: "other".into(),
            name: name.into(),
            content: String::new(),
            path: format!("C:/tmp/{id}.png"),
            thumb_path: None,
            mime: "image/png".into(),
            size: 1,
            width: None,
            height: None,
            model: String::new(),
            tags: Vec::new(),
            source: "user".into(),
            created_at: now_ms(),
        };
        db.insert_asset(&asset("asset-a", "项目图")).unwrap();
        db.insert_asset(&asset("asset-b", "未分组图")).unwrap();
        db.set_asset_project("asset-a", Some(&project.id)).unwrap();

        let scoped = db
            .list_assets_scoped("image", None, Some(&project.id), false)
            .unwrap();
        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].id, "asset-a");

        let unassigned = db
            .list_assets_scoped("image", None, None, true)
            .unwrap();
        assert_eq!(unassigned.len(), 1);
        assert_eq!(unassigned[0].id, "asset-b");

        assert_eq!(
            db.list_assets_scoped("image", None, None, false)
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            db.search_assets_scoped("图", Some("image"), Some(&project.id), 10)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            db.search_assets_scoped("图", Some("image"), None, 10)
                .unwrap()
                .len(),
            2
        );
        assert!(
            db.search_assets_scoped("图", Some("script"), Some(&project.id), 10)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            db.asset_project_id("asset-a").unwrap().as_deref(),
            Some(project.id.as_str())
        );
        assert!(db.asset_project_id("asset-b").unwrap().is_none());
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn conversation_reports_project_assignment() {
        let dir = std::env::temp_dir().join(format!(
            "aico-project-conversation-{}",
            now_ms()
        ));
        let db = Db::new(dir.join("chat.db")).unwrap();
        // 真实旧库中 conversations 表已经有一个空的 project_id 列，查询别名不能与它重名。
        db.lock()
            .unwrap()
            .execute("ALTER TABLE conversations ADD COLUMN project_id TEXT DEFAULT ''", [])
            .unwrap();
        let conversation = db
            .create_conversation(CreateConversationInput::default())
            .unwrap();
        assert!(conversation.project_id.is_none());

        let project = db.create_project("测试项目", "").unwrap();
        db.set_conversation_project(&conversation.id, Some(&project.id))
            .unwrap();

        let listed = db.list_conversations(&ConversationFilter::default()).unwrap();
        assert_eq!(
            listed[0].project_id.as_deref(),
            Some(project.id.as_str())
        );
        let loaded = db.get_conversation(&conversation.id).unwrap();
        assert_eq!(loaded.project_id.as_deref(), Some(project.id.as_str()));
        let detail = db.project_detail(&project.id).unwrap();
        assert_eq!(detail.conversations.len(), 1);
        assert_eq!(
            detail.conversations[0].project_id.as_deref(),
            Some(project.id.as_str())
        );

        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }
}
