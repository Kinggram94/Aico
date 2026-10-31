use std::path::{Path, PathBuf};

use tauri::State;
use uuid::Uuid;

use crate::attachments::AttachmentManager;
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::{
    now_ms, Asset, AssetLineage, AssetPage, PromptAssetDraft,
};
use crate::state::AppState;

const SUBTYPES: &[&str] = &["character", "scene", "wardrobe", "prop", "other"];

fn normalize_subtype(value: &str) -> String {
    if SUBTYPES.contains(&value) {
        value.to_string()
    } else {
        "other".to_string()
    }
}

#[tauri::command]
pub fn list_assets(
    state: State<'_, AppState>,
    kind: String,
    subtype: Option<String>,
    project_id: Option<String>,
    unassigned: Option<bool>,
) -> AppResult<Vec<Asset>> {
    state.inner.db.list_assets_scoped(
        &kind,
        subtype.as_deref(),
        project_id.as_deref(),
        unassigned.unwrap_or(false),
    )
}

#[tauri::command]
pub fn list_assets_page(
    state: State<'_, AppState>,
    kind: String,
    subtype: Option<String>,
    project_id: Option<String>,
    unassigned: Option<bool>,
    query: Option<String>,
    sort: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> AppResult<AssetPage> {
    let (items, total) = state.inner.db.list_assets_page_scoped(
        &kind,
        subtype.as_deref(),
        project_id.as_deref(),
        unassigned.unwrap_or(false),
        query.as_deref().unwrap_or(""),
        sort.as_deref().unwrap_or("newest"),
        limit.unwrap_or(80).clamp(1, 200),
        offset.unwrap_or(0),
    )?;
    Ok(AssetPage { items, total })
}

#[tauri::command]
pub fn get_asset_project(
    state: State<'_, AppState>,
    asset_id: String,
) -> AppResult<Option<String>> {
    state.inner.db.asset_project_id(&asset_id)
}

pub(crate) fn insert_text_asset(
    state: &AppState,
    kind: &str,
    draft: PromptAssetDraft,
    project_id: Option<&str>,
) -> AppResult<Asset> {
    if !matches!(kind, "prompt" | "script") {
        return Err(AppError::msg("文本资产类型无效"));
    }
    let title = draft.title.trim();
    let content = draft.content.trim();
    if title.is_empty() {
        return Err(AppError::msg("标题不能为空"));
    }
    if content.is_empty() {
        return Err(AppError::msg("正文不能为空"));
    }
    if let Some(project_id) = project_id {
        state.inner.db.get_project(project_id)?;
    }
    let mut tags: Vec<String> = draft
        .tags
        .into_iter()
        .map(|tag| tag.trim().to_string())
        .filter(|tag| !tag.is_empty())
        .take(8)
        .collect();
    if kind == "script" && !tags.iter().any(|tag| tag == "script") {
        tags.push("script".into());
    }
    let asset = Asset {
        id: Uuid::new_v4().to_string(),
        kind: kind.to_string(),
        subtype: "other".into(),
        name: title.chars().take(80).collect(),
        content: content.to_string(),
        path: String::new(),
        thumb_path: None,
        mime: "text/plain".into(),
        size: content.len() as i64,
        width: None,
        height: None,
        model: draft
            .model
            .unwrap_or_default()
            .trim()
            .chars()
            .take(80)
            .collect(),
        tags,
        source: "user".into(),
        created_at: now_ms(),
    };
    state.inner.db.insert_asset(&asset)?;
    if let Some(project_id) = project_id {
        state.inner.db.set_asset_project(&asset.id, Some(project_id))?;
    }
    Ok(asset)
}

#[tauri::command]
pub fn create_prompt_asset(
    state: State<'_, AppState>,
    draft: PromptAssetDraft,
) -> AppResult<Asset> {
    insert_text_asset(&state, "prompt", draft, None)
}

#[tauri::command]
pub fn create_text_asset(
    state: State<'_, AppState>,
    kind: String,
    draft: PromptAssetDraft,
    project_id: Option<String>,
) -> AppResult<Asset> {
    insert_text_asset(&state, &kind, draft, project_id.as_deref())
}

fn save_attachment_asset_sync(
    manager: &AttachmentManager,
    db: &Db,
    data_dir: &Path,
    attachment_id: &str,
    project_id: Option<&str>,
    name: Option<&str>,
    subtype: Option<&str>,
) -> AppResult<Asset> {
    let attachment = db
        .get_attachment(attachment_id)?
        .ok_or_else(|| AppError::msg("附件不存在"))?;
    if !matches!(attachment.kind.as_str(), "image" | "video") {
        return Err(AppError::msg("只有图片或视频可以加入资产库"));
    }
    if let Some(project_id) = project_id {
        db.get_project(project_id)?;
    }
    let marker = format!("attachment:{}", attachment.id);
    let existing = if let Some(asset) = db.find_asset_by_path(&attachment.path)? {
        Some(asset)
    } else {
        db.search_assets(&marker, Some(&attachment.kind), 5)?
            .into_iter()
            .find(|asset| asset.tags.iter().any(|tag| tag == &marker))
    };
    let asset = if let Some(asset) = existing {
        asset
    } else {
        let mut asset = build_media_asset(
            manager,
            data_dir,
            &attachment.path,
            &attachment.kind,
            normalize_subtype(subtype.unwrap_or("other")),
        )?;
        if let Some(name) = name.map(str::trim).filter(|value| !value.is_empty()) {
            asset.name = name.chars().take(120).collect();
        }
        asset.source = "user".into();
        asset.tags = vec!["conversation".into(), marker];
        db.insert_asset(&asset)?;
        asset
    };
    if let Some(project_id) = project_id {
        db.set_asset_project(&asset.id, Some(project_id))?;
    }
    Ok(asset)
}

fn lineage_source_for_asset(db: &Db, asset: &Asset) -> AppResult<Option<AssetLineage>> {
    for tag in &asset.tags {
        if let Some(id) = tag.strip_prefix("lineage:") {
            let id = id.trim();
            if !id.is_empty() {
                if let Some(source) = db.get_asset(id)? {
                    return Ok(Some(AssetLineage {
                        name: source.name,
                        path: source.path,
                        thumb_path: source.thumb_path,
                    }));
                }
            }
        }
        if let Some(id) = tag.strip_prefix("lineage-attachment:") {
            let id = id.trim();
            if !id.is_empty() {
                if let Some(source) = db.get_attachment(id)? {
                    return Ok(Some(AssetLineage {
                        name: source.name,
                        path: source.path,
                        thumb_path: source.thumb_path,
                    }));
                }
            }
        }
    }
    Ok(None)
}

#[tauri::command]
pub fn asset_lineage(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<Option<AssetLineage>> {
    let asset = state
        .inner
        .db
        .get_asset(&id)?
        .ok_or_else(|| AppError::msg("资产不存在"))?;
    lineage_source_for_asset(&state.inner.db, &asset)
}

#[tauri::command]
pub async fn save_attachment_asset(
    state: State<'_, AppState>,
    attachment_id: String,
    project_id: Option<String>,
    name: Option<String>,
    subtype: Option<String>,
) -> AppResult<Asset> {
    let manager = state.inner.attachments.clone();
    let db = state.inner.db.clone();
    let data_dir = state.inner.data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        save_attachment_asset_sync(
            &manager,
            &db,
            &data_dir,
            &attachment_id,
            project_id.as_deref(),
            name.as_deref(),
            subtype.as_deref(),
        )
    })
    .await
    .map_err(|error| AppError::msg(format!("保存资产失败：{error}")))?
}

pub(crate) fn build_image_asset(
    manager: &AttachmentManager,
    path: &str,
    subtype: String,
    kind: &str,
) -> AppResult<Asset> {
    let item = manager.save_from_path(Path::new(path), None)?;
    Ok(Asset {
        id: Uuid::new_v4().to_string(),
        kind: kind.into(),
        subtype,
        name: item.name.clone(),
        content: String::new(),
        path: item.path.clone(),
        thumb_path: item.thumb_path.clone(),
        mime: item.mime.clone(),
        size: item.size,
        width: item.width,
        height: item.height,
        model: String::new(),
        tags: Vec::new(),
        source: "import".into(),
        created_at: now_ms(),
    })
}

pub(crate) fn build_media_asset(
    manager: &AttachmentManager,
    data_dir: &std::path::Path,
    path: &str,
    kind: &str,
    subtype: String,
) -> AppResult<Asset> {
    match kind {
        "image" | "storyboard" => build_image_asset(manager, path, subtype, kind),
        "video" => import_video(data_dir, path, subtype),
        "audio" => import_audio(data_dir, path, subtype),
        _ => Err(AppError::msg("当前只支持图片、视频或音频资产")),
    }
}

#[tauri::command]
pub async fn import_asset(
    state: State<'_, AppState>,
    path: String,
    kind: String,
    subtype: String,
    project_id: Option<String>,
    name: Option<String>,
) -> AppResult<Asset> {
    if let Some(project_id) = project_id.as_deref() {
        state.inner.db.get_project(project_id)?;
    }
    let manager = state.inner.attachments.clone();
    let db = state.inner.db.clone();
    let data_dir = state.inner.data_dir.clone();
    let subtype = normalize_subtype(&subtype);
    tauri::async_runtime::spawn_blocking(move || {
        let mut asset = build_media_asset(&manager, &data_dir, &path, &kind, subtype)?;
        if let Some(name) = name.map(|value| value.trim().to_string()).filter(|value| !value.is_empty()) {
            asset.name = name.chars().take(120).collect();
        }
        db.insert_asset(&asset)?;
        if let Some(project_id) = project_id.as_deref() {
            db.set_asset_project(&asset.id, Some(project_id))?;
        }
        Ok(asset)
    })
    .await
    .map_err(|error| AppError::msg(format!("导入资产失败：{error}")))?
}

fn import_video(data_dir: &std::path::Path, path: &str, subtype: String) -> AppResult<Asset> {
    const MAX_VIDEO_BYTES: u64 = 500 * 1024 * 1024;
    const EXTENSIONS: &[&str] = &["mp4", "webm", "mov", "m4v"];
    let source = PathBuf::from(path);
    let metadata = std::fs::metadata(&source).map_err(|_| AppError::msg("文件不存在或无法读取"))?;
    if !metadata.is_file() {
        return Err(AppError::msg("只能导入文件，不能导入文件夹"));
    }
    if metadata.len() > MAX_VIDEO_BYTES {
        return Err(AppError::msg("单个视频不能超过 500MB"));
    }
    let extension = source
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !EXTENSIONS.contains(&extension.as_str()) {
        return Err(AppError::msg("暂不支持这种视频格式"));
    }
    let mime = match extension.as_str() {
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "m4v" => "video/x-m4v",
        _ => "video/mp4",
    };
    let dir = data_dir.join("assets").join("video");
    std::fs::create_dir_all(&dir)?;
    let name = source
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("video.{extension}"));
    let id = Uuid::new_v4().to_string();
    let target = dir.join(format!("{id}.{extension}"));
    std::fs::copy(&source, &target)?;
    Ok(Asset {
        id,
        kind: "video".into(),
        subtype,
        name: name.chars().take(120).collect(),
        content: String::new(),
        path: target.to_string_lossy().to_string(),
        thumb_path: None,
        mime: mime.into(),
        size: metadata.len() as i64,
        width: None,
        height: None,
        model: String::new(),
        tags: Vec::new(),
        source: "import".into(),
        created_at: now_ms(),
    })
}

fn import_audio(data_dir: &std::path::Path, path: &str, subtype: String) -> AppResult<Asset> {
    const MAX_AUDIO_BYTES: u64 = 200 * 1024 * 1024;
    const EXTENSIONS: &[&str] = &["mp3", "wav", "ogg", "m4a", "flac", "aac"];
    let source = PathBuf::from(path);
    let metadata = std::fs::metadata(&source).map_err(|_| AppError::msg("文件不存在或无法读取"))?;
    if !metadata.is_file() {
        return Err(AppError::msg("只能导入文件，不能导入文件夹"));
    }
    if metadata.len() > MAX_AUDIO_BYTES {
        return Err(AppError::msg("单个音频不能超过 200MB"));
    }
    let extension = source
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !EXTENSIONS.contains(&extension.as_str()) {
        return Err(AppError::msg("暂不支持这种音频格式"));
    }
    let mime = match extension.as_str() {
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "m4a" => "audio/mp4",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        _ => "application/octet-stream",
    };
    let dir = data_dir.join("assets").join("audio");
    std::fs::create_dir_all(&dir)?;
    let name = source
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("audio.{extension}"));
    let id = Uuid::new_v4().to_string();
    let target = dir.join(format!("{id}.{extension}"));
    std::fs::copy(&source, &target)?;
    Ok(Asset {
        id,
        kind: "audio".into(),
        subtype,
        name: name.chars().take(120).collect(),
        content: String::new(),
        path: target.to_string_lossy().to_string(),
        thumb_path: None,
        mime: mime.into(),
        size: metadata.len() as i64,
        width: None,
        height: None,
        model: String::new(),
        tags: Vec::new(),
        source: "import".into(),
        created_at: now_ms(),
    })
}

#[tauri::command]
pub fn update_asset_subtype(
    state: State<'_, AppState>,
    id: String,
    subtype: String,
) -> AppResult<Asset> {
    if !SUBTYPES.contains(&subtype.as_str()) {
        return Err(AppError::msg("资产分类无效"));
    }
    state.inner.db.update_asset_subtype(&id, &subtype)
}

#[tauri::command]
pub fn update_asset(
    state: State<'_, AppState>,
    id: String,
    input: crate::models::UpdateAssetInput,
) -> AppResult<Asset> {
    if let Some(subtype) = input.subtype.as_deref() {
        if !SUBTYPES.contains(&subtype) {
            return Err(AppError::msg("资产分类无效"));
        }
    }
    state.inner.db.update_asset(&id, &input)
}

#[tauri::command]
pub fn delete_asset(state: State<'_, AppState>, id: String) -> AppResult<()> {
    if let Some(asset) = state.inner.db.delete_asset_row(&id)? {
        if asset.source == "import" {
            if !asset.path.is_empty() {
                let _ = std::fs::remove_file(&asset.path);
            }
            if let Some(thumb) = asset.thumb_path {
                let _ = std::fs::remove_file(thumb);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_attachment_to_project_assets_once() {
        let dir = std::env::temp_dir().join(format!(
            "aico-attachment-asset-{}",
            now_ms()
        ));
        let manager = AttachmentManager::new(&dir).unwrap();
        let db = Db::new(dir.join("chat.db")).unwrap();
        let source = dir.join("source.png");
        image::RgbaImage::from_pixel(8, 8, image::Rgba([30, 120, 200, 255]))
            .save(&source)
            .unwrap();
        let attachment = manager.save_from_path(&source, Some("source.png")).unwrap();
        db.insert_attachment(None, None, &attachment).unwrap();
        let project = db.create_project("项目甲", "").unwrap();
        let asset = save_attachment_asset_sync(
            &manager,
            &db,
            &dir,
            &attachment.id,
            Some(&project.id),
            None,
            None,
        )
        .unwrap();
        assert_eq!(asset.kind, "image");
        let scoped = db
            .list_assets_scoped("image", None, Some(&project.id), false)
            .unwrap();
        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].id, asset.id);

        let again = save_attachment_asset_sync(
            &manager,
            &db,
            &dir,
            &attachment.id,
            Some(&project.id),
            None,
            None,
        )
        .unwrap();
        assert_eq!(again.id, asset.id);
        assert_eq!(
            db.list_assets_scoped("image", None, Some(&project.id), false)
                .unwrap()
                .len(),
            1
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn test_asset(id: &str, name: &str, path: &Path, tags: Vec<String>) -> Asset {
        Asset {
            id: id.into(),
            kind: "image".into(),
            subtype: "other".into(),
            name: name.into(),
            content: String::new(),
            path: path.to_string_lossy().to_string(),
            thumb_path: None,
            mime: "image/png".into(),
            size: 1,
            width: Some(8),
            height: Some(8),
            model: String::new(),
            tags,
            source: "workflow".into(),
            created_at: now_ms(),
        }
    }

    #[test]
    fn finds_lineage_source_for_asset_and_attachment() {
        let dir = std::env::temp_dir().join(format!(
            "aico-asset-lineage-{}",
            now_ms()
        ));
        let manager = AttachmentManager::new(&dir).unwrap();
        let db = Db::new(dir.join("chat.db")).unwrap();
        let source_path = dir.join("source.png");
        image::RgbaImage::from_pixel(8, 8, image::Rgba([20, 40, 60, 255]))
            .save(&source_path)
            .unwrap();
        let attachment = manager.save_from_path(&source_path, Some("source.png")).unwrap();
        db.insert_attachment(None, None, &attachment).unwrap();

        let source_asset = test_asset(
            "source-asset",
            "原图.png",
            &source_path,
            Vec::new(),
        );
        db.insert_asset(&source_asset).unwrap();
        let derived = test_asset(
            "derived-asset",
            "结果.png",
            &source_path,
            vec!["lineage:source-asset".into()],
        );
        db.insert_asset(&derived).unwrap();
        let lineage = lineage_source_for_asset(&db, &derived)
            .unwrap()
            .expect("asset lineage");
        assert_eq!(lineage.name, "原图.png");
        assert_eq!(lineage.path, source_path.to_string_lossy());

        let attachment_derived = test_asset(
            "attachment-derived",
            "结果2.png",
            &source_path,
            vec![format!("lineage-attachment:{}", attachment.id)],
        );
        db.insert_asset(&attachment_derived).unwrap();
        let lineage = lineage_source_for_asset(&db, &attachment_derived)
            .unwrap()
            .expect("attachment lineage");
        assert_eq!(lineage.name, "source.png");
        assert_eq!(lineage.path, attachment.path);
        let _ = std::fs::remove_dir_all(&dir);
    }

}
