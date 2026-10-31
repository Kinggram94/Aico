use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::attachments::AttachmentManager;
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::gallery::{self, GalleryScan};
use crate::models::Asset;
use crate::state::AppState;

const MAX_BATCH: usize = 500;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GalleryPathFailure {
    pub path: String,
    pub error: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GalleryImportItem {
    pub path: String,
    pub asset: Asset,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GalleryImportReport {
    pub imported: Vec<GalleryImportItem>,
    pub failed: Vec<GalleryPathFailure>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GalleryDeleteReport {
    pub deleted: Vec<String>,
    pub failed: Vec<GalleryPathFailure>,
}

fn import_gallery_media_sync(
    manager: &AttachmentManager,
    db: &Db,
    data_dir: &Path,
    path: &str,
    project_id: Option<&str>,
) -> AppResult<Asset> {
    if let Some(project_id) = project_id {
        db.get_project(project_id)?;
    }
    if let Some(asset_id) = db.get_gallery_import(path)? {
        if let Some(asset) = db.get_asset(&asset_id)? {
            if let Some(project_id) = project_id {
                db.set_asset_project(&asset.id, Some(project_id))?;
            }
            return Ok(asset);
        }
    }
    let extension = Path::new(path)
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let is_video = gallery::VIDEO_EXTENSIONS.contains(&extension.as_str());
    if !is_video && !gallery::IMAGE_EXTENSIONS.contains(&extension.as_str()) {
        return Err(AppError::msg("只支持图库里的图片或视频"));
    }
    let mut asset = if is_video {
        crate::commands::assets::build_media_asset(
            manager,
            data_dir,
            path,
            "video",
            "other".to_string(),
        )?
    } else {
        let mut asset =
            crate::commands::assets::build_image_asset(manager, path, "other".to_string(), "image")?;
        let (model, _workflow, prompt) = gallery::read_metadata(Path::new(path));
        asset.model = model;
        asset.content = prompt;
        asset
    };
    asset.tags = vec!["gallery".into()];
    db.insert_asset(&asset)?;
    db.record_gallery_import(path, &asset.id)?;
    if let Some(project_id) = project_id {
        db.set_asset_project(&asset.id, Some(project_id))?;
    }
    Ok(asset)
}

fn delete_gallery_file_sync(
    db: &Db,
    root: &Path,
    thumb_dir: &Path,
    raw: &str,
) -> AppResult<()> {
    let path = Path::new(raw);
    let canonical = path
        .canonicalize()
        .map_err(|_| AppError::msg("图片不存在或已被移动"))?;
    if !canonical.starts_with(root) {
        return Err(AppError::msg("只能删除图库目录内的图片"));
    }
    if !canonical.is_file() {
        return Err(AppError::msg("只能删除文件"));
    }
    let extension = canonical
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !gallery::IMAGE_EXTENSIONS.contains(&extension.as_str())
        && !gallery::VIDEO_EXTENSIONS.contains(&extension.as_str())
    {
        return Err(AppError::msg("只能删除图库里的图片或视频"));
    }
    let thumb = gallery::thumbnail_target(path, thumb_dir);
    fs::remove_file(&canonical)?;
    if let Some(thumb) = thumb {
        let _ = fs::remove_file(thumb);
    }
    db.forget_gallery_import(raw)?;
    Ok(())
}

#[tauri::command]
pub async fn gallery_scan(
    app: AppHandle,
    state: State<'_, AppState>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> AppResult<GalleryScan> {
    let settings = state.inner.settings.public();
    let (dir, auto_detected) = gallery::resolve_dir(&settings.gallery.output_dir);
    if dir.is_empty() {
        return Err(AppError::msg(
            "还没有设置 ComfyUI 输出目录，请选择一个 output 文件夹",
        ));
    }
    // 图库原图在 ComfyUI output 目录，不在默认 asset scope 内；扫描时动态放行。
    if let Err(error) = app
        .asset_protocol_scope()
        .allow_directory(Path::new(&dir), true)
    {
        eprintln!("放行图库目录失败：{error}");
    }
    let thumb_dir = state.inner.data_dir.join("gallery_thumbs");
    let imported = state.inner.db.gallery_imported_paths()?;
    let limit = limit.unwrap_or(200).clamp(1, 1000);
    let offset = offset.unwrap_or(0);
    tauri::async_runtime::spawn_blocking(move || {
        gallery::scan(
            Path::new(&dir),
            &thumb_dir,
            limit,
            offset,
            &imported,
            auto_detected,
        )
    })
    .await
    .map_err(|error| AppError::msg(format!("扫描图库失败：{error}")))?
}

#[tauri::command]
pub async fn gallery_import(
    state: State<'_, AppState>,
    path: String,
    project_id: Option<String>,
) -> AppResult<Asset> {
    let manager = state.inner.attachments.clone();
    let db = state.inner.db.clone();
    let data_dir = state.inner.data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        import_gallery_media_sync(
            &manager,
            &db,
            &data_dir,
            &path,
            project_id.as_deref(),
        )
    })
    .await
    .map_err(|error| AppError::msg(format!("导入图库文件失败：{error}")))?
}

#[tauri::command]
pub async fn gallery_import_many(
    state: State<'_, AppState>,
    paths: Vec<String>,
    project_id: Option<String>,
) -> AppResult<GalleryImportReport> {
    if paths.len() > MAX_BATCH {
        return Err(AppError::msg(format!(
            "一次最多存入 {MAX_BATCH} 个文件"
        )));
    }
    if let Some(project_id) = project_id.as_deref() {
        state.inner.db.get_project(project_id)?;
    }
    let manager = state.inner.attachments.clone();
    let db = state.inner.db.clone();
    let data_dir = state.inner.data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut seen = HashSet::new();
        let mut imported = Vec::new();
        let mut failed = Vec::new();
        for path in paths {
            let path = path.trim().to_string();
            if path.is_empty() || !seen.insert(path.clone()) {
                continue;
            }
            match import_gallery_media_sync(
                &manager,
                &db,
                &data_dir,
                &path,
                project_id.as_deref(),
            ) {
                Ok(asset) => imported.push(GalleryImportItem { path, asset }),
                Err(error) => failed.push(GalleryPathFailure {
                    path,
                    error: error.to_string(),
                }),
            }
        }
        Ok::<GalleryImportReport, AppError>(GalleryImportReport { imported, failed })
    })
    .await
    .map_err(|error| AppError::msg(format!("批量存入资产失败：{error}")))?
}

#[tauri::command]
pub async fn gallery_delete_files(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> AppResult<GalleryDeleteReport> {
    if paths.len() > MAX_BATCH {
        return Err(AppError::msg(format!(
            "一次最多删除 {MAX_BATCH} 个文件"
        )));
    }
    let settings = state.inner.settings.public();
    let (dir, _) = gallery::resolve_dir(&settings.gallery.output_dir);
    if dir.is_empty() {
        return Err(AppError::msg("还没有设置 ComfyUI 输出目录"));
    }
    let thumb_dir = state.inner.data_dir.join("gallery_thumbs");
    let db = state.inner.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let root = PathBuf::from(&dir)
            .canonicalize()
            .map_err(|_| AppError::msg("图库目录不存在或无法访问"))?;
        let mut seen = HashSet::new();
        let mut deleted = Vec::new();
        let mut failed = Vec::new();
        for path in paths {
            let path = path.trim().to_string();
            if path.is_empty() || !seen.insert(path.clone()) {
                continue;
            }
            match delete_gallery_file_sync(&db, &root, &thumb_dir, &path) {
                Ok(()) => deleted.push(path),
                Err(error) => failed.push(GalleryPathFailure {
                    path,
                    error: error.to_string(),
                }),
            }
        }
        Ok::<GalleryDeleteReport, AppError>(GalleryDeleteReport { deleted, failed })
    })
    .await
    .map_err(|error| AppError::msg(format!("批量删除图库图片失败：{error}")))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("aico-gallery-{tag}-{}", crate::models::now_ms()))
    }

    fn make_image(path: &Path) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        image::RgbaImage::from_pixel(8, 8, image::Rgba([40, 90, 160, 255]))
            .save(path)
            .unwrap();
    }

    #[test]
    fn imports_gallery_images_into_project_once() {
        let dir = temp_dir("import");
        let root = dir.join("output");
        let image_path = root.join("sample.png");
        make_image(&image_path);
        let manager = AttachmentManager::new(&dir.join("attachments")).unwrap();
        let db = Db::new(dir.join("chat.db")).unwrap();
        let project = db.create_project("项目甲", "").unwrap();
        let path = image_path.to_string_lossy().to_string();

        let asset = import_gallery_media_sync(
            &manager,
            &db,
            &dir,
            &path,
            Some(&project.id),
        )
        .unwrap();
        assert_eq!(asset.kind, "image");
        assert!(asset.tags.iter().any(|tag| tag == "gallery"));
        assert_eq!(
            db.list_assets_scoped("image", None, Some(&project.id), false)
                .unwrap()
                .len(),
            1
        );

        let again = import_gallery_media_sync(
            &manager,
            &db,
            &dir,
            &path,
            Some(&project.id),
        )
        .unwrap();
        assert_eq!(again.id, asset.id);
        assert_eq!(
            db.list_assets_scoped("image", None, Some(&project.id), false)
                .unwrap()
                .len(),
            1
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn imports_gallery_video_into_project() {
        let dir = temp_dir("video");
        let root = dir.join("output");
        fs::create_dir_all(&root).unwrap();
        let video_path = root.join("clip.mp4");
        fs::write(&video_path, b"not-a-real-video").unwrap();
        let manager = AttachmentManager::new(&dir.join("attachments")).unwrap();
        let db = Db::new(dir.join("chat.db")).unwrap();
        let project = db.create_project("视频项目", "").unwrap();
        let path = video_path.to_string_lossy().to_string();

        let asset = import_gallery_media_sync(
            &manager,
            &db,
            &dir,
            &path,
            Some(&project.id),
        )
        .unwrap();
        assert_eq!(asset.kind, "video");
        assert!(asset.tags.iter().any(|tag| tag == "gallery"));
        assert_eq!(
            db.list_assets_scoped("video", None, Some(&project.id), false)
                .unwrap()
                .len(),
            1
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn deletes_only_images_inside_gallery_root() {
        let dir = temp_dir("delete");
        let root = dir.join("output");
        let image_path = root.join("nested").join("inside.png");
        make_image(&image_path);
        let outside_path = dir.join("outside.png");
        make_image(&outside_path);
        let thumb_dir = dir.join("thumbs");
        let db = Db::new(dir.join("chat.db")).unwrap();
        let inside = image_path.to_string_lossy().to_string();
        let outside = outside_path.to_string_lossy().to_string();
        db.record_gallery_import(&inside, "asset-1").unwrap();
        let canonical_root = root.canonicalize().unwrap();

        assert!(
            delete_gallery_file_sync(&db, &canonical_root, &thumb_dir, &outside).is_err()
        );
        assert!(outside_path.exists());

        delete_gallery_file_sync(&db, &canonical_root, &thumb_dir, &inside).unwrap();
        assert!(!image_path.exists());
        assert!(db.get_gallery_import(&inside).unwrap().is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
