use rusqlite::{params, OptionalExtension, Row};

use crate::db::Db;
use crate::error::AppResult;
use crate::models::Attachment;

impl Db {
    pub fn insert_attachment(
        &self,
        conversation_id: Option<&str>,
        message_id: Option<&str>,
        item: &Attachment,
    ) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO attachments(id, conversation_id, message_id, name, mime, kind, size, \
             width, height, path, thumb_path, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                item.id,
                conversation_id,
                message_id,
                item.name,
                item.mime,
                item.kind,
                item.size,
                item.width,
                item.height,
                item.path,
                item.thumb_path,
                item.created_at
            ],
        )?;
        Ok(())
    }

    pub fn get_attachment(&self, id: &str) -> AppResult<Option<Attachment>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, mime, kind, size, width, height, path, thumb_path, created_at \
             FROM attachments WHERE id = ?",
        )?;
        stmt.query_row([id], attachment_from_row)
            .optional()
            .map_err(Into::into)
    }

    pub fn get_attachments(&self, ids: &[String]) -> AppResult<Vec<Attachment>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, mime, kind, size, width, height, path, thumb_path, created_at \
             FROM attachments WHERE id = ?",
        )?;
        let mut result = Vec::new();
        for id in ids {
            if let Some(item) = stmt
                .query_row([id], attachment_from_row)
                .optional()?
            {
                result.push(item);
            }
        }
        Ok(result)
    }

    pub fn attach_to_message(
        &self,
        ids: &[String],
        conversation_id: &str,
        message_id: &str,
    ) -> AppResult<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "UPDATE attachments SET conversation_id = ?, message_id = ? WHERE id = ?",
        )?;
        for id in ids {
            stmt.execute(params![conversation_id, message_id, id])?;
        }
        Ok(())
    }

    pub fn delete_attachment_row(&self, id: &str) -> AppResult<Option<Attachment>> {
        let item = self.get_attachment(id)?;
        if item.is_some() {
            let conn = self.lock()?;
            conn.execute("DELETE FROM attachments WHERE id = ?", [id])?;
        }
        Ok(item)
    }

    pub fn attachment_is_attached(&self, id: &str) -> AppResult<bool> {
        let conn = self.lock()?;
        let message_id: Option<Option<String>> = conn
            .query_row(
                "SELECT message_id FROM attachments WHERE id = ?",
                [id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(message_id.flatten().is_some_and(|value| !value.is_empty()))
    }

    pub fn cleanup_orphan_attachments(&self, cutoff_ms: i64) -> AppResult<Vec<Attachment>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, mime, kind, size, width, height, path, thumb_path, created_at \
             FROM attachments WHERE message_id IS NULL AND created_at < ?",
        )?;
        let rows = stmt.query_map([cutoff_ms], attachment_from_row)?;
        let items = rows.collect::<Result<Vec<_>, _>>()?;
        let mut delete = conn.prepare("DELETE FROM attachments WHERE id = ?")?;
        for item in &items {
            delete.execute([&item.id])?;
        }
        Ok(items)
    }

    pub fn attachments_for_conversation(&self, conversation_id: &str) -> AppResult<Vec<Attachment>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, mime, kind, size, width, height, path, thumb_path, created_at              FROM attachments WHERE conversation_id = ?",
        )?;
        let rows = stmt.query_map([conversation_id], attachment_from_row)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn attachment_paths(&self) -> AppResult<Vec<String>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare("SELECT path, thumb_path FROM attachments")?;
        let rows = stmt.query_map([], |row| {
            let path: String = row.get(0)?;
            let thumb: Option<String> = row.get(1)?;
            Ok((path, thumb))
        })?;
        let mut result = Vec::new();
        for row in rows {
            let (path, thumb) = row?;
            result.push(path);
            if let Some(thumb) = thumb {
                result.push(thumb);
            }
        }
        Ok(result)
    }
}

fn attachment_from_row(row: &Row<'_>) -> rusqlite::Result<Attachment> {
    Ok(Attachment {
        id: row.get("id")?,
        name: row.get("name")?,
        mime: row.get("mime")?,
        kind: row.get("kind")?,
        size: row.get("size")?,
        width: row.get("width")?,
        height: row.get("height")?,
        path: row.get("path")?,
        thumb_path: row.get("thumb_path")?,
        created_at: row.get("created_at")?,
        missing: false,
    })
}
