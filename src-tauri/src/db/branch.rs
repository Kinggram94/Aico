use rusqlite::params;
use uuid::Uuid;

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::{now_ms, Conversation};

impl Db {
    pub fn branch_conversation(
        &self,
        source_id: &str,
        target_message_id: &str,
    ) -> AppResult<(Conversation, String)> {
        self.branch_conversation_from(source_id, target_message_id, false)
    }

    /// Same as [branch_conversation], optionally copying the target message
    /// itself. Remote mobile branching from an assistant reply keeps that reply
    /// so the new conversation continues from what the user just read.
    pub fn branch_conversation_from(
        &self,
        source_id: &str,
        target_message_id: &str,
        include_target: bool,
    ) -> AppResult<(Conversation, String)> {
        let source = self.get_conversation(source_id)?;
        let messages = self.list_messages(source_id)?;
        let index = messages
            .iter()
            .position(|item| item.id == target_message_id)
            .ok_or_else(|| AppError::msg("分支消息不存在"))?;
        let prefill = if messages[index].role == "user" {
            messages[index].content.clone()
        } else {
            String::new()
        };
        let new_id = Uuid::new_v4().to_string();
        let now = now_ms();
        let title: String = format!("{} (分支)", source.title)
            .chars()
            .take(120)
            .collect();
        {
            let mut conn = self.lock()?;
            let tx = conn.transaction()?;
            tx.execute(
                "INSERT INTO conversations(id, title, title_customized, role_id, system_prompt, \
                 provider_id, model, reasoning_effort, branched_from_id, branch_message_id, \
                 created_at, updated_at) VALUES (?, ?, 1, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    new_id,
                    title,
                    source.role_id,
                    source.system_prompt,
                    source.provider_id,
                    source.model,
                    source.reasoning_effort,
                    source.id,
                    target_message_id,
                    now,
                    now
                ],
            )?;
            {
                let mut insert = tx.prepare(
                    "INSERT INTO messages(id, conversation_id, role, content, reasoning, metadata, created_at) \
                     VALUES (?, ?, ?, ?, ?, ?, ?)",
                )?;
                let take = if include_target { index + 1 } else { index };
                for message in messages.iter().take(take) {
                    insert.execute(params![
                        Uuid::new_v4().to_string(),
                        new_id,
                        message.role,
                        message.content,
                        message.reasoning,
                        serde_json::to_string(&message.metadata)?,
                        message.created_at
                    ])?;
                }
            }
            tx.commit()?;
        }
        Ok((self.get_conversation(&new_id)?, prefill))
    }
}
