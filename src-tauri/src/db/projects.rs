use std::collections::HashSet;

use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

use crate::error::{AppError, AppResult, OptionExt};
use crate::models::{now_ms, Project, ProjectDetail};

use super::assets::{asset_from_row, COLUMNS as ASSET_COLUMNS};
use super::conversation_from_row;
use super::Db;

const PROJECT_SELECT: &str = "SELECT p.*, \
    (SELECT COUNT(*) FROM project_conversations pc WHERE pc.project_id = p.id) AS conversation_count, \
    (SELECT COUNT(*) FROM project_assets pa WHERE pa.project_id = p.id) AS asset_count, \
    (SELECT a.thumb_path FROM project_assets pa JOIN assets a ON a.id = pa.asset_id \
        WHERE pa.project_id = p.id AND a.thumb_path IS NOT NULL AND a.thumb_path <> '' \
        ORDER BY pa.added_at DESC LIMIT 1) AS cover_thumb \
    FROM projects p";

const CONVERSATION_SELECT: &str = "SELECT c.*, \
    (SELECT project_id FROM project_conversations pc WHERE pc.conversation_id = c.id LIMIT 1) AS conversation_project_id, \
    (SELECT COUNT(*) FROM messages m WHERE m.conversation_id = c.id) AS message_count, \
    COALESCE((SELECT substr(content, 1, 180) FROM messages m \
        WHERE m.conversation_id = c.id AND trim(m.content) <> '' ORDER BY created_at DESC, rowid DESC LIMIT 1), '') AS last_message, \
    (SELECT created_at FROM messages m \
        WHERE m.conversation_id = c.id AND trim(m.content) <> '' ORDER BY created_at DESC, rowid DESC LIMIT 1) AS last_message_at";

impl Db {
    pub fn list_projects(&self) -> AppResult<Vec<Project>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(&format!("{PROJECT_SELECT} ORDER BY p.updated_at DESC"))?;
        let rows = stmt.query_map([], project_from_row)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn get_project(&self, id: &str) -> AppResult<Project> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(&format!("{PROJECT_SELECT} WHERE p.id = ?"))?;
        stmt.query_row([id], project_from_row)
            .optional()?
            .or_not_found("项目不存在")
    }

    pub fn create_project(&self, name: &str, description: &str) -> AppResult<Project> {
        let name: String = name.trim().chars().take(80).collect();
        if name.is_empty() {
            return Err(AppError::msg("项目名称不能为空"));
        }
        let now = now_ms();
        let id = Uuid::new_v4().to_string();
        {
            let conn = self.lock()?;
            conn.execute(
                "INSERT INTO projects(id, name, description, created_at, updated_at) \
                 VALUES (?, ?, ?, ?, ?)",
                params![id, name, description.trim(), now, now],
            )?;
        }
        self.get_project(&id)
    }

    pub fn update_project(
        &self,
        id: &str,
        name: &str,
        description: &str,
    ) -> AppResult<Project> {
        let name: String = name.trim().chars().take(80).collect();
        if name.is_empty() {
            return Err(AppError::msg("项目名称不能为空"));
        }
        {
            let conn = self.lock()?;
            let changed = conn.execute(
                "UPDATE projects SET name = ?, description = ?, updated_at = ? WHERE id = ?",
                params![name, description.trim(), now_ms(), id],
            )?;
            if changed == 0 {
                return Err(AppError::msg("项目不存在"));
            }
        }
        self.get_project(id)
    }

    pub fn delete_project(&self, id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM projects WHERE id = ?", [id])?;
        Ok(())
    }

    pub fn set_conversation_project(
        &self,
        conversation_id: &str,
        project_id: Option<&str>,
    ) -> AppResult<()> {
        self.get_conversation(conversation_id)?;
        if let Some(project) = project_id {
            self.get_project(project)?;
        }
        let now = now_ms();
        let conn = self.lock()?;
        let previous: Option<String> = conn
            .query_row(
                "SELECT project_id FROM project_conversations WHERE conversation_id = ? LIMIT 1",
                [conversation_id],
                |row| row.get(0),
            )
            .optional()?;
        conn.execute(
            "DELETE FROM project_conversations WHERE conversation_id = ?",
            [conversation_id],
        )?;
        if let Some(project) = project_id {
            conn.execute(
                "INSERT INTO project_conversations(project_id, conversation_id, added_at) \
                 VALUES (?, ?, ?)",
                params![project, conversation_id, now],
            )?;
            conn.execute(
                "UPDATE projects SET updated_at = ? WHERE id = ?",
                params![now, project],
            )?;
        }
        if let Some(previous) = previous.filter(|value| Some(value.as_str()) != project_id) {
            conn.execute(
                "UPDATE projects SET updated_at = ? WHERE id = ?",
                params![now, previous],
            )?;
        }
        Ok(())
    }

    pub fn set_asset_project(&self, asset_id: &str, project_id: Option<&str>) -> AppResult<()> {
        self.get_asset(asset_id)?
            .or_not_found("资产不存在")?;
        if let Some(project) = project_id {
            self.get_project(project)?;
        }
        let now = now_ms();
        let conn = self.lock()?;
        let previous: Option<String> = conn
            .query_row(
                "SELECT project_id FROM project_assets WHERE asset_id = ? LIMIT 1",
                [asset_id],
                |row| row.get(0),
            )
            .optional()?;
        conn.execute("DELETE FROM project_assets WHERE asset_id = ?", [asset_id])?;
        if let Some(project) = project_id {
            conn.execute(
                "INSERT INTO project_assets(project_id, asset_id, added_at) VALUES (?, ?, ?)",
                params![project, asset_id, now],
            )?;
            conn.execute(
                "UPDATE projects SET updated_at = ? WHERE id = ?",
                params![now, project],
            )?;
        }
        if let Some(previous) = previous.filter(|value| Some(value.as_str()) != project_id) {
            conn.execute(
                "UPDATE projects SET updated_at = ? WHERE id = ?",
                params![now, previous],
            )?;
        }
        Ok(())
    }

    pub fn project_detail(&self, id: &str) -> AppResult<ProjectDetail> {
        let project = self.get_project(id)?;
        let conversations = {
            let conn = self.lock()?;
            let mut stmt = conn.prepare(&format!(
                "{CONVERSATION_SELECT} \
                 FROM conversations c JOIN project_conversations pc ON pc.conversation_id = c.id \
                 WHERE pc.project_id = ? ORDER BY pc.added_at DESC"
            ))?;
            let rows = stmt.query_map([id], conversation_from_row)?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let assets = {
            let conn = self.lock()?;
            let mut stmt = conn.prepare(&format!(
                "SELECT {ASSET_COLUMNS} \
                 FROM assets a JOIN project_assets pa ON pa.asset_id = a.id \
                 WHERE pa.project_id = ? ORDER BY pa.added_at DESC"
            ))?;
            let rows = stmt.query_map([id], asset_from_row)?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        Ok(ProjectDetail {
            project,
            conversations,
            assets,
        })
    }

    pub fn asset_project_id(&self, asset_id: &str) -> AppResult<Option<String>> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT project_id FROM project_assets WHERE asset_id = ? LIMIT 1",
            [asset_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn get_gallery_import(&self, path: &str) -> AppResult<Option<String>> {        let conn = self.lock()?;
        conn.query_row(
            "SELECT asset_id FROM gallery_imports WHERE path = ?",
            [path],
            |row| row.get(0),
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn record_gallery_import(&self, path: &str, asset_id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO gallery_imports(path, asset_id, imported_at) VALUES (?, ?, ?) \
             ON CONFLICT(path) DO UPDATE SET asset_id = excluded.asset_id, \
             imported_at = excluded.imported_at",
            params![path, asset_id, now_ms()],
        )?;
        Ok(())
    }

    pub fn gallery_imported_paths(&self) -> AppResult<HashSet<String>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT gi.path FROM gallery_imports gi \
             JOIN assets a ON a.id = gi.asset_id",
        )?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        Ok(rows.collect::<Result<HashSet<_>, _>>()?)
    }

    pub fn forget_gallery_import(&self, path: &str) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM gallery_imports WHERE path = ?", [path])?;
        Ok(())
    }

    pub fn clear_gallery_imports(&self) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM gallery_imports", [])?;
        Ok(())
    }

    pub fn clear_all_projects(&self) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM projects", [])?;
        Ok(())
    }
}

fn project_from_row(row: &Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: row.get("id")?,
        name: row.get("name")?,
        description: row.get("description")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        conversation_count: row.get("conversation_count")?,
        asset_count: row.get("asset_count")?,
        cover_thumb: row.get("cover_thumb")?,
    })
}
