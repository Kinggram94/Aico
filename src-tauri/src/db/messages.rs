use rusqlite::{params, OptionalExtension, Row};
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::db::Db;
use crate::error::{AppError, AppResult, OptionExt};
use crate::models::{now_ms, Message, SearchHit, Usage};

impl Db {
    pub fn list_messages(&self, conversation_id: &str) -> AppResult<Vec<Message>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, conversation_id, role, content, reasoning, metadata, created_at \
             FROM messages WHERE conversation_id = ? ORDER BY created_at ASC, rowid ASC",
        )?;
        let rows = stmt.query_map([conversation_id], message_from_row)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn get_message(&self, message_id: &str) -> AppResult<Option<Message>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, conversation_id, role, content, reasoning, metadata, created_at \
             FROM messages WHERE id = ?",
        )?;
        stmt.query_row([message_id], message_from_row)
            .optional()
            .map_err(Into::into)
    }

    pub fn add_message(
        &self,
        conversation_id: &str,
        role: &str,
        content: &str,
        reasoning: &str,
        metadata: Value,
        auto_title: bool,
    ) -> AppResult<Message> {
        let id = Uuid::new_v4().to_string();
        let now = now_ms();
        let metadata_text = serde_json::to_string(&metadata)?;
        {
            let conn = self.lock()?;
            let exists: Option<i64> = conn
                .query_row(
                    "SELECT 1 FROM conversations WHERE id = ?",
                    [conversation_id],
                    |row| row.get(0),
                )
                .optional()?;
            exists.or_not_found("对话不存在")?;
            conn.execute(
                "INSERT INTO messages(id, conversation_id, role, content, reasoning, metadata, created_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
                params![id, conversation_id, role, content, reasoning, metadata_text, now],
            )?;
            conn.execute(
                "UPDATE conversations SET updated_at = ? WHERE id = ?",
                params![now, conversation_id],
            )?;
            if auto_title && role == "user" {
                let row: (i64, i64) = conn.query_row(
                    "SELECT COUNT(*), title_customized FROM messages m \
                     JOIN conversations c ON c.id = m.conversation_id \
                     WHERE c.id = ?",
                    [conversation_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )?;
                if row.0 <= 2 && row.1 == 0 {
                    let title = title_from(content, &metadata);
                    conn.execute(
                        "UPDATE conversations SET title = ? WHERE id = ?",
                        params![title, conversation_id],
                    )?;
                }
            }
        }
        Ok(Message {
            id,
            conversation_id: conversation_id.to_string(),
            role: role.to_string(),
            content: content.to_string(),
            reasoning: reasoning.to_string(),
            metadata,
            created_at: now,
        })
    }

    pub fn add_assistant_placeholder(
        &self,
        conversation_id: &str,
        run_id: &str,
        provider_id: &str,
        provider: &str,
        model: &str,
    ) -> AppResult<Message> {
        let metadata = json!({
            "status": "streaming",
            "runId": run_id,
            "providerId": provider_id,
            "provider": provider,
            "model": model,
        });
        self.add_message(conversation_id, "assistant", "", "", metadata, false)
    }

    pub fn update_assistant_progress(
        &self,
        message_id: &str,
        content: &str,
        reasoning: &str,
    ) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE messages SET content = ?, reasoning = ? WHERE id = ?",
            params![content, reasoning, message_id],
        )?;
        Ok(())
    }

    pub fn set_assistant_comfy_prompt(
        &self,
        message_id: &str,
        prompt_id: &str,
        queued_at: i64,
    ) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE messages SET metadata = json_set(metadata, \
             '$.comfyPrompt.promptId', ?, '$.comfyPrompt.queuedAt', ?) WHERE id = ?",
            params![prompt_id, queued_at, message_id],
        )?;
        Ok(())
    }

    pub fn finalize_assistant(
        &self,
        message_id: &str,
        content: &str,
        reasoning: &str,
        status: &str,
        usage: Option<&Usage>,
        finish_reason: Option<&str>,
        duration_ms: i64,
        reasoning_ms: i64,
        error: Option<&str>,
        extra: Option<Value>,
    ) -> AppResult<Message> {
        let now = now_ms();
        let current = self.get_message(message_id)?.or_not_found("消息不存在")?;
        let mut metadata: Map<String, Value> = match current.metadata {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        metadata.insert("status".into(), Value::String(status.into()));
        metadata.insert("durationMs".into(), json!(duration_ms));
        metadata.insert("reasoningMs".into(), json!(reasoning_ms));
        if let Some(usage) = usage {
            metadata.insert("usage".into(), serde_json::to_value(usage)?);
        }
        if let Some(reason) = finish_reason {
            metadata.insert("finishReason".into(), Value::String(reason.into()));
        }
        if let Some(error) = error {
            metadata.insert("error".into(), Value::String(error.into()));
        } else {
            metadata.remove("error");
        }
        if let Some(Value::Object(extra)) = extra {
            for (key, value) in extra {
                metadata.insert(key, value);
            }
        }
        {
            let conn = self.lock()?;
            conn.execute(
                "UPDATE messages SET content = ?, reasoning = ?, metadata = ? WHERE id = ?",
                params![
                    content,
                    reasoning,
                    serde_json::to_string(&Value::Object(metadata.clone()))?,
                    message_id
                ],
            )?;
            conn.execute(
                "UPDATE conversations SET updated_at = ? WHERE id = ?",
                params![now, current.conversation_id],
            )?;
        }
        self.get_message(message_id)?.or_not_found("消息不存在")
    }

    pub fn update_user_message(
        &self,
        message_id: &str,
        content: &str,
        metadata: Value,
    ) -> AppResult<Message> {
        let current = self.get_message(message_id)?.or_not_found("消息不存在")?;
        if current.role != "user" {
            return Err(AppError::msg("只能编辑用户消息"));
        }
        {
            let conn = self.lock()?;
            conn.execute(
                "UPDATE messages SET content = ?, metadata = ? WHERE id = ?",
                params![content, serde_json::to_string(&metadata)?, message_id],
            )?;
            conn.execute(
                "UPDATE conversations SET updated_at = ? WHERE id = ?",
                params![now_ms(), current.conversation_id],
            )?;
        }
        self.get_message(message_id)?.or_not_found("消息不存在")
    }

    pub fn delete_messages_after(
        &self,
        conversation_id: &str,
        message_id: &str,
        include_target: bool,
    ) -> AppResult<Vec<Message>> {
        let messages = self.list_messages(conversation_id)?;
        let index = messages
            .iter()
            .position(|item| item.id == message_id)
            .ok_or_else(|| AppError::msg("消息不存在"))?;
        let removed: Vec<Message> = messages
            .into_iter()
            .skip(if include_target { index } else { index + 1 })
            .collect();
        if removed.is_empty() {
            return Ok(removed);
        }
        {
            let conn = self.lock()?;
            let mut stmt = conn.prepare("DELETE FROM messages WHERE id = ?")?;
            for item in &removed {
                stmt.execute([&item.id])?;
            }
            conn.execute(
                "UPDATE conversations SET updated_at = ? WHERE id = ?",
                params![now_ms(), conversation_id],
            )?;
        }
        Ok(removed)
    }

    pub fn delete_message_with_adjacent(
        &self,
        conversation_id: &str,
        message_id: &str,
        with_adjacent: bool,
    ) -> AppResult<Vec<Message>> {
        let messages = self.list_messages(conversation_id)?;
        let index = messages
            .iter()
            .position(|item| item.id == message_id)
            .ok_or_else(|| AppError::msg("消息不存在"))?;
        let mut indexes = vec![index];
        if with_adjacent {
            let role = messages[index].role.as_str();
            if role == "user" && index + 1 < messages.len() {
                indexes.push(index + 1);
            } else if role != "user" && index > 0 {
                indexes.push(index - 1);
            }
        }
        let removed: Vec<Message> = indexes
            .into_iter()
            .map(|i| messages[i].clone())
            .collect();
        {
            let conn = self.lock()?;
            let mut stmt = conn.prepare("DELETE FROM messages WHERE id = ?")?;
            for item in &removed {
                stmt.execute([&item.id])?;
            }
            conn.execute(
                "UPDATE conversations SET updated_at = ? WHERE id = ?",
                params![now_ms(), conversation_id],
            )?;
        }
        Ok(removed)
    }

    pub fn restore_messages(
        &self,
        conversation_id: &str,
        messages: &[Message],
    ) -> AppResult<Vec<Message>> {
        {
            let conn = self.lock()?;
            let mut stmt = conn.prepare(
                "INSERT OR IGNORE INTO messages(id, conversation_id, role, content, reasoning, metadata, created_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )?;
            for item in messages {
                stmt.execute(params![
                    item.id,
                    conversation_id,
                    item.role,
                    item.content,
                    item.reasoning,
                    serde_json::to_string(&item.metadata)?,
                    item.created_at
                ])?;
            }
            conn.execute(
                "UPDATE conversations SET updated_at = ? WHERE id = ?",
                params![now_ms(), conversation_id],
            )?;
        }
        let restored_ids: std::collections::HashSet<&str> =
            messages.iter().map(|item| item.id.as_str()).collect();
        Ok(self
            .list_messages(conversation_id)?
            .into_iter()
            .filter(|item| restored_ids.contains(item.id.as_str()))
            .collect())
    }

    pub fn search_messages(&self, query: &str, limit: u32) -> AppResult<Vec<SearchHit>> {
        let needle = query.trim();
        if needle.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT m.id, m.conversation_id, c.title, m.role, m.content, m.created_at \
             FROM messages m JOIN conversations c ON c.id = m.conversation_id \
             WHERE c.archived = 0 AND m.role IN ('user', 'assistant', 'error') \
               AND instr(lower(m.content), lower(?)) > 0 \
             ORDER BY m.created_at DESC LIMIT ?",
        )?;
        let rows = stmt.query_map(params![needle, limit], |row| {
            let content: String = row.get(4)?;
            Ok(SearchHit {
                message_id: row.get(0)?,
                conversation_id: row.get(1)?,
                conversation_title: row.get(2)?,
                role: row.get(3)?,
                snippet: make_snippet(&content, needle),
                created_at: row.get(5)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

}

fn message_from_row(row: &Row<'_>) -> rusqlite::Result<Message> {
    let metadata: String = row.get("metadata")?;
    Ok(Message {
        id: row.get("id")?,
        conversation_id: row.get("conversation_id")?,
        role: row.get("role")?,
        content: row.get("content")?,
        reasoning: row.get("reasoning")?,
        metadata: serde_json::from_str(&metadata).unwrap_or_else(|_| json!({})),
        created_at: row.get("created_at")?,
    })
}

fn title_from(content: &str, metadata: &Value) -> String {
    let normalized = content.split_whitespace().collect::<Vec<_>>().join(" ");
    if !normalized.is_empty() {
        return normalized.chars().take(36).collect();
    }
    if let Some(name) = metadata
        .get("attachments")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(|item| item.get("name"))
        .and_then(Value::as_str)
    {
        return name.chars().take(36).collect();
    }
    "图片对话".into()
}

fn make_snippet(content: &str, query: &str) -> String {
    let lower = content.to_lowercase();
    let needle = query.to_lowercase();
    let Some(byte_index) = lower.find(&needle) else {
        return content.chars().take(160).collect();
    };
    let index = floor_char_boundary(content, byte_index.min(content.len()));
    let start = content[..index]
        .char_indices()
        .rev()
        .nth(36)
        .map(|(i, _)| i)
        .unwrap_or(0);
    let end = content[index..]
        .char_indices()
        .nth(140)
        .map(|(i, _)| index + i)
        .unwrap_or(content.len());
    let mut snippet = String::new();
    if start > 0 {
        snippet.push('…');
    }
    snippet.push_str(&content[start..end]);
    if end < content.len() {
        snippet.push('…');
    }
    snippet.replace('\n', " ")
}

fn floor_char_boundary(value: &str, index: usize) -> usize {
    if index >= value.len() {
        return value.len();
    }
    let mut index = index;
    while index > 0 && !value.is_char_boundary(index) {
        index -= 1;
    }
    index
}
