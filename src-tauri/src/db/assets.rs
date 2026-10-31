use rusqlite::{params, OptionalExtension, Row};

use crate::db::Db;
use crate::error::AppResult;
use crate::models::Asset;

pub(crate) const COLUMNS: &str = "id, kind, subtype, name, content, path, thumb_path, mime, size, \
                       width, height, model, tags, source, created_at";

const SCOPED_COLUMNS: &str = "a.id, a.kind, a.subtype, a.name, a.content, a.path, a.thumb_path, \
                       a.mime, a.size, a.width, a.height, a.model, a.tags, a.source, a.created_at";

impl Db {
    pub fn insert_asset(&self, asset: &Asset) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO assets(id, kind, subtype, name, content, path, thumb_path, mime, size, \
             width, height, model, tags, source, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                asset.id,
                asset.kind,
                asset.subtype,
                asset.name,
                asset.content,
                asset.path,
                asset.thumb_path,
                asset.mime,
                asset.size,
                asset.width,
                asset.height,
                asset.model,
                serde_json::to_string(&asset.tags)?,
                asset.source,
                asset.created_at
            ],
        )?;
        Ok(())
    }

    pub fn find_asset_by_path(&self, path: &str) -> AppResult<Option<Asset>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(&format!(
            "SELECT {COLUMNS} FROM assets WHERE path = ? LIMIT 1"
        ))?;
        stmt.query_row([path], asset_from_row)
            .optional()
            .map_err(Into::into)
    }

    pub fn search_assets(
        &self,
        query: &str,
        kind: Option<&str>,
        limit: u32,
    ) -> AppResult<Vec<Asset>> {
        self.search_assets_scoped(query, kind, None, limit)
    }

    pub fn search_assets_scoped(
        &self,
        query: &str,
        kind: Option<&str>,
        project_id: Option<&str>,
        limit: u32,
    ) -> AppResult<Vec<Asset>> {
        let conn = self.lock()?;
        let keyword = format!("%{}%", query.trim());
        let kind = kind.unwrap_or("").trim();
        let limit = limit.clamp(1, 50);
        let (join, project_clause) = if project_id.is_some() {
            (
                " JOIN project_assets pa ON pa.asset_id = a.id",
                " AND pa.project_id = ?4",
            )
        } else {
            ("", "")
        };
        let sql = format!(
            "SELECT {SCOPED_COLUMNS} FROM assets a{join} WHERE (?1 = '' OR a.kind = ?1) \
             AND (?2 = '' OR a.name LIKE ?2 OR a.content LIKE ?2 OR a.model LIKE ?2 OR a.tags LIKE ?2) \
             {project_clause} ORDER BY a.created_at DESC LIMIT ?3"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = if let Some(project_id) = project_id {
            stmt.query_map(
                params![kind, keyword, limit, project_id],
                asset_from_row,
            )?
            .collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map(params![kind, keyword, limit], asset_from_row)?
                .collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    pub fn list_assets_scoped(
        &self,
        kind: &str,
        subtype: Option<&str>,
        project_id: Option<&str>,
        unassigned: bool,
    ) -> AppResult<Vec<Asset>> {
        let conn = self.lock()?;
        let mut clauses = vec!["a.kind = ?".to_string()];
        let mut values = vec![kind.to_string()];
        if let Some(subtype) = subtype.filter(|value| !value.is_empty() && *value != "all") {
            clauses.push("a.subtype = ?".into());
            values.push(subtype.to_string());
        }
        let join = if project_id.is_some() {
            clauses.push("pa.project_id = ?".into());
            values.push(project_id.unwrap_or_default().to_string());
            " JOIN project_assets pa ON pa.asset_id = a.id"
        } else {
            ""
        };
        if unassigned && project_id.is_none() {
            clauses.push(
                "NOT EXISTS (SELECT 1 FROM project_assets scoped WHERE scoped.asset_id = a.id)"
                    .into(),
            );
        }
        let sql = format!(
            "SELECT {SCOPED_COLUMNS} FROM assets a{join} WHERE {} ORDER BY a.created_at DESC",
            clauses.join(" AND ")
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(values.iter()), asset_from_row)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_assets_page_scoped(
        &self,
        kind: &str,
        subtype: Option<&str>,
        project_id: Option<&str>,
        unassigned: bool,
        query: &str,
        sort: &str,
        limit: u32,
        offset: u32,
    ) -> AppResult<(Vec<Asset>, i64)> {
        let conn = self.lock()?;
        let keyword = format!("%{}%", query.trim());
        let mut clauses = vec!["a.kind = ?".to_string()];
        let mut values: Vec<String> = vec![kind.to_string()];
        if let Some(subtype) = subtype.filter(|value| !value.is_empty() && *value != "all") {
            clauses.push("a.subtype = ?".into());
            values.push(subtype.to_string());
        }
        let join = if let Some(project_id) = project_id {
            clauses.push("pa.project_id = ?".into());
            values.push(project_id.to_string());
            " JOIN project_assets pa ON pa.asset_id = a.id"
        } else {
            ""
        };
        if unassigned && project_id.is_none() {
            clauses.push(
                "NOT EXISTS (SELECT 1 FROM project_assets scoped WHERE scoped.asset_id = a.id)"
                    .into(),
            );
        }
        if !query.trim().is_empty() {
            clauses.push(
                "(a.name LIKE ? OR a.content LIKE ? OR a.model LIKE ? OR a.tags LIKE ?)"
                    .into(),
            );
            for _ in 0..4 {
                values.push(keyword.clone());
            }
        }
        let where_sql = clauses.join(" AND ");
        let count_sql = format!(
            "SELECT COUNT(*) FROM assets a{join} WHERE {where_sql}"
        );
        let total: i64 = conn.query_row(
            &count_sql,
            rusqlite::params_from_iter(values.iter()),
            |row| row.get(0),
        )?;
        let order = match sort {
            "name" => "a.name COLLATE NOCASE ASC",
            "oldest" => "a.created_at ASC",
            _ => "a.created_at DESC",
        };
        let sql = format!(
            "SELECT {SCOPED_COLUMNS} FROM assets a{join} WHERE {where_sql} ORDER BY {order} LIMIT ? OFFSET ?"
        );
        let mut page_values = values;
        page_values.push(limit.to_string());
        page_values.push(offset.to_string());
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(
            rusqlite::params_from_iter(page_values.iter()),
            asset_from_row,
        )?;
        let items = rows.collect::<Result<Vec<_>, _>>()?;
        Ok((items, total))
    }

    pub fn asset_media_paths(&self) -> AppResult<Vec<(String, Option<String>)>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare("SELECT path, thumb_path FROM assets")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn get_asset(&self, id: &str) -> AppResult<Option<Asset>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(&format!("SELECT {COLUMNS} FROM assets WHERE id = ?"))?;
        stmt.query_row([id], asset_from_row).optional().map_err(Into::into)
    }

    pub fn delete_asset_row(&self, id: &str) -> AppResult<Option<Asset>> {
        let asset = self.get_asset(id)?;
        if asset.is_some() {
            let conn = self.lock()?;
            conn.execute("DELETE FROM assets WHERE id = ?", [id])?;
            conn.execute("DELETE FROM gallery_imports WHERE asset_id = ?", [id])?;
        }
        Ok(asset)
    }

    pub fn update_asset_subtype(&self, id: &str, subtype: &str) -> AppResult<Asset> {
        {
            let conn = self.lock()?;
            conn.execute(
                "UPDATE assets SET subtype = ? WHERE id = ?",
                params![subtype, id],
            )?;
        }
        self.get_asset(id)?
            .ok_or_else(|| crate::error::AppError::msg("资产不存在"))
    }

    pub fn update_asset(&self, id: &str, input: &crate::models::UpdateAssetInput) -> AppResult<Asset> {
        let current = self
            .get_asset(id)?
            .ok_or_else(|| crate::error::AppError::msg("资产不存在"))?;
        let name: String = input
            .name
            .as_deref()
            .unwrap_or(&current.name)
            .trim()
            .chars()
            .take(120)
            .collect();
        if name.is_empty() {
            return Err(crate::error::AppError::msg("资产名称不能为空"));
        }
        let content = input
            .content
            .as_deref()
            .map(str::trim_end)
            .unwrap_or(&current.content)
            .to_string();
        if current.kind == "prompt" && content.trim().is_empty() {
            return Err(crate::error::AppError::msg("提示词内容不能为空"));
        }
        if current.kind == "storyboard" {
            let value: serde_json::Value = serde_json::from_str(content.trim())
                .map_err(|_| crate::error::AppError::msg("分镜数据格式无效"))?;
            if !value.get("shots").is_some_and(|shots| shots.is_array()) {
                return Err(crate::error::AppError::msg("分镜数据缺少 shots"));
            }
        }
        let model: String = input
            .model
            .as_deref()
            .unwrap_or(&current.model)
            .trim()
            .chars()
            .take(80)
            .collect();
        let tags: Vec<String> = input
            .tags
            .clone()
            .unwrap_or(current.tags.clone())
            .into_iter()
            .map(|tag| tag.trim().to_string())
            .filter(|tag| !tag.is_empty())
            .take(8)
            .collect();
        let subtype = input.subtype.as_deref().unwrap_or(&current.subtype).to_string();
        let size = if matches!(current.kind.as_str(), "prompt" | "script" | "storyboard") {
            content.len() as i64
        } else {
            current.size
        };
        {
            let conn = self.lock()?;
            conn.execute(
                "UPDATE assets SET name = ?, content = ?, model = ?, tags = ?, subtype = ?, size = ? \
                 WHERE id = ?",
                params![
                    name,
                    content,
                    model,
                    serde_json::to_string(&tags)?,
                    subtype,
                    size,
                    id
                ],
            )?;
        }
        self.get_asset(id)?
            .ok_or_else(|| crate::error::AppError::msg("资产不存在"))
    }
}

pub(crate) fn asset_from_row(row: &Row<'_>) -> rusqlite::Result<Asset> {
    let tags: String = row.get("tags")?;
    Ok(Asset {
        id: row.get("id")?,
        kind: row.get("kind")?,
        subtype: row.get("subtype")?,
        name: row.get("name")?,
        content: row.get("content")?,
        path: row.get("path")?,
        thumb_path: row.get("thumb_path")?,
        mime: row.get("mime")?,
        size: row.get("size")?,
        width: row.get("width")?,
        height: row.get("height")?,
        model: row.get("model")?,
        tags: serde_json::from_str(&tags).unwrap_or_default(),
        source: row.get("source")?,
        created_at: row.get("created_at")?,
    })
}
