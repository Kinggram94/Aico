use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageFormat};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::{now_ms, Attachment};

const MAX_IMAGE_BYTES: u64 = 20 * 1024 * 1024;
const MAX_TEXT_BYTES: u64 = 2 * 1024 * 1024;
const MAX_VIDEO_BYTES: u64 = 500 * 1024 * 1024;
const THUMB_MAX: u32 = 640;
const API_MAX_PIXELS: u64 = 2_000_000;
const API_MAX_SIDE: u32 = 2048;

pub struct ImagePayload {
    pub mime: String,
    pub base64: String,
}

#[derive(Clone)]
pub struct AttachmentManager {
    dir: PathBuf,
    thumb_dir: PathBuf,
}

impl AttachmentManager {
    pub fn new(data_dir: &Path) -> AppResult<Self> {
        let dir = data_dir.join("attachments");
        let thumb_dir = data_dir.join("thumbnails");
        fs::create_dir_all(&dir)?;
        fs::create_dir_all(&thumb_dir)?;
        Ok(Self { dir, thumb_dir })
    }

    pub fn save_from_path(&self, path: &Path, original_name: Option<&str>) -> AppResult<Attachment> {
        let metadata = fs::metadata(path).map_err(|_| AppError::msg("文件不存在或无法读取"))?;
        if !metadata.is_file() {
            return Err(AppError::msg("只能添加文件，不能添加文件夹"));
        }
        let name = original_name
            .map(str::to_string)
            .or_else(|| path.file_name().map(|value| value.to_string_lossy().to_string()))
            .unwrap_or_else(|| "attachment".into());
        let extension = path
            .extension()
            .map(|value| value.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if is_video_extension(&extension) {
            if metadata.len() > MAX_VIDEO_BYTES {
                return Err(AppError::msg("视频文件不能超过 500MB"));
            }
            return self.save_video_from_path(path, &name, &extension);
        }
        let bytes = fs::read(path)?;
        self.save_bytes(&name, &bytes)
    }

    fn save_video_from_path(
        &self,
        path: &Path,
        name: &str,
        extension: &str,
    ) -> AppResult<Attachment> {
        let id = Uuid::new_v4().to_string();
        let file_name = format!("{id}.{extension}");
        let destination = self.dir.join(&file_name);
        fs::copy(path, &destination)?;
        let size = fs::metadata(&destination)?.len() as i64;
        let mime = mime_guess::from_ext(extension)
            .first_raw()
            .unwrap_or("video/mp4")
            .to_string();
        Ok(Attachment {
            id,
            name: sanitize_name(name, extension),
            mime,
            kind: "video".into(),
            size,
            width: None,
            height: None,
            path: destination.to_string_lossy().to_string(),
            thumb_path: None,
            created_at: now_ms(),
            missing: false,
        })
    }

    pub fn save_pasted_image(&self, name: &str, mime: &str, data_base64: &str) -> AppResult<Attachment> {
        let bytes = STANDARD
            .decode(data_base64)
            .map_err(|_| AppError::msg("图片数据格式无效"))?;
        if bytes.len() as u64 > MAX_IMAGE_BYTES {
            return Err(AppError::msg("单张图片不能超过 20MB"));
        }
        if !mime.starts_with("image/") {
            return Err(AppError::msg("粘贴的内容不是图片"));
        }
        self.save_bytes(name, &bytes)
    }

    pub fn save_bytes(&self, name: &str, bytes: &[u8]) -> AppResult<Attachment> {
        let id = Uuid::new_v4().to_string();
        let now = now_ms();
        if let Ok(format) = image::guess_format(bytes) {
            if !matches!(
                format,
                ImageFormat::Png
                    | ImageFormat::Jpeg
                    | ImageFormat::WebP
                    | ImageFormat::Gif
                    | ImageFormat::Bmp
            ) {
                return Err(AppError::msg("暂不支持这种图片格式"));
            }
            if bytes.len() as u64 > MAX_IMAGE_BYTES {
                return Err(AppError::msg("单张图片不能超过 20MB"));
            }
            let image = image::load_from_memory(bytes)
                .map_err(|_| AppError::msg("图片无法解码，可能已损坏"))?;
            let (width, height) = image.dimensions();
            if width == 0 || height == 0 {
                return Err(AppError::msg("图片尺寸无效"));
            }
            let ext = format
                .extensions_str()
                .first()
                .copied()
                .unwrap_or("png");
            let file_name = format!("{id}.{ext}");
            let path = self.dir.join(&file_name);
            fs::write(&path, bytes)?;
            let thumb = image.thumbnail(THUMB_MAX, THUMB_MAX);
            let thumb_name = format!("{id}.jpg");
            let thumb_path = self.thumb_dir.join(&thumb_name);
            write_jpeg(&thumb, &thumb_path, 82)?;
            return Ok(Attachment {
                id,
                name: sanitize_name(name, ext),
                mime: format!("image/{}", if ext == "jpg" { "jpeg" } else { ext }),
                kind: "image".into(),
                size: bytes.len() as i64,
                width: Some(width),
                height: Some(height),
                path: path.to_string_lossy().to_string(),
                thumb_path: Some(thumb_path.to_string_lossy().to_string()),
                created_at: now,
                missing: false,
            });
        }

        if bytes.len() as u64 > MAX_TEXT_BYTES {
            return Err(AppError::msg("文本文件不能超过 2MB"));
        }
        let text = std::str::from_utf8(bytes)
            .map_err(|_| AppError::msg("暂不支持二进制文件，仅支持图片与文本/代码文件"))?;
        if text.contains('\0') {
            return Err(AppError::msg("暂不支持二进制文件，仅支持图片与文本/代码文件"));
        }
        let ext = Path::new(name)
            .extension()
            .map(|value| value.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if !is_text_extension(&ext) {
            return Err(AppError::msg("暂不支持这种文件类型，可添加图片或文本/代码文件"));
        }
        let file_name = format!("{id}.{ext}");
        let path = self.dir.join(&file_name);
        fs::write(&path, text.as_bytes())?;
        let mime = mime_guess::from_ext(&ext)
            .first_raw()
            .unwrap_or("text/plain")
            .to_string();
        Ok(Attachment {
            id,
            name: sanitize_name(name, &ext),
            mime,
            kind: "text".into(),
            size: bytes.len() as i64,
            width: None,
            height: None,
            path: path.to_string_lossy().to_string(),
            thumb_path: None,
            created_at: now,
            missing: false,
        })
    }

    pub fn save_video_bytes(&self, name: &str, bytes: &[u8]) -> AppResult<Attachment> {
        if bytes.len() as u64 > MAX_VIDEO_BYTES {
            return Err(AppError::msg("视频文件不能超过 500MB"));
        }
        let ext = Path::new(name)
            .extension()
            .map(|value| value.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let ext = if ["mp4", "webm", "mov", "m4v"].contains(&ext.as_str()) {
            ext
        } else {
            "mp4".to_string()
        };
        let id = Uuid::new_v4().to_string();
        let file_name = format!("{id}.{ext}");
        let path = self.dir.join(&file_name);
        fs::write(&path, bytes)?;
        let mime = mime_guess::from_ext(&ext)
            .first_raw()
            .unwrap_or("video/mp4")
            .to_string();
        Ok(Attachment {
            id,
            name: sanitize_name(name, &ext),
            mime,
            kind: "video".into(),
            size: bytes.len() as i64,
            width: None,
            height: None,
            path: path.to_string_lossy().to_string(),
            thumb_path: None,
            created_at: now_ms(),
            missing: false,
        })
    }

    pub fn remove_files(&self, item: &Attachment) {
        if !item.path.is_empty() {
            let _ = fs::remove_file(&item.path);
        }
        if let Some(thumb) = &item.thumb_path {
            let _ = fs::remove_file(thumb);
        }
    }

    pub fn image_payload(&self, item: &Attachment) -> AppResult<ImagePayload> {
        if item.kind != "image" {
            return Err(AppError::msg("附件不是图片"));
        }
        let bytes = fs::read(&item.path).map_err(|_| AppError::msg("图片文件已丢失"))?;
        let image = image::load_from_memory(&bytes)
            .map_err(|_| AppError::msg("图片无法解码，可能已损坏"))?;
        let (width, height) = image.dimensions();
        let pixels = u64::from(width) * u64::from(height);
        let needs_resize = pixels > API_MAX_PIXELS || width.max(height) > API_MAX_SIDE;
        if !needs_resize && bytes.len() <= 4 * 1024 * 1024 {
            return Ok(ImagePayload {
                mime: if item.mime.starts_with("image/") {
                    item.mime.clone()
                } else {
                    "image/png".into()
                },
                base64: STANDARD.encode(bytes),
            });
        }
        let resized = image.resize(API_MAX_SIDE, API_MAX_SIDE, FilterType::Lanczos3);
        let has_alpha = resized.color().has_alpha();
        if has_alpha {
            let mut buffer = Cursor::new(Vec::new());
            resized
                .write_to(&mut buffer, ImageFormat::Png)
                .map_err(|error| AppError::msg(format!("图片处理失败：{error}")))?;
            Ok(ImagePayload {
                mime: "image/png".into(),
                base64: STANDARD.encode(buffer.into_inner()),
            })
        } else {
            let rgb = resized.to_rgb8();
            let mut buffer = Vec::new();
            let mut encoder = JpegEncoder::new_with_quality(&mut buffer, 86);
            encoder
                .encode_image(&DynamicImage::ImageRgb8(rgb))
                .map_err(|error| AppError::msg(format!("图片处理失败：{error}")))?;
            Ok(ImagePayload {
                mime: "image/jpeg".into(),
                base64: STANDARD.encode(buffer),
            })
        }
    }

    pub fn text_payload(&self, item: &Attachment) -> AppResult<String> {
        if item.kind != "text" {
            return Err(AppError::msg("附件不是文本"));
        }
        let bytes = fs::read(&item.path).map_err(|_| AppError::msg("附件文件已丢失"))?;
        let text = String::from_utf8_lossy(&bytes);
        let mut output: String = text.chars().take(120_000).collect();
        if text.chars().count() > 120_000 {
            output.push_str("\n\n[文件内容过长，已截断]");
        }
        Ok(output)
    }
}

fn write_jpeg(image: &DynamicImage, path: &Path, quality: u8) -> AppResult<()> {
    let rgb = image.to_rgb8();
    let mut buffer = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut buffer, quality);
    encoder
        .encode_image(&DynamicImage::ImageRgb8(rgb))
        .map_err(|error| AppError::msg(format!("缩略图生成失败：{error}")))?;
    fs::write(path, buffer)?;
    Ok(())
}

fn sanitize_name(name: &str, fallback_ext: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("attachment.{fallback_ext}"));
    let trimmed: String = base.chars().take(120).collect();
    if trimmed.trim().is_empty() {
        format!("attachment.{fallback_ext}")
    } else {
        trimmed
    }
}

fn is_video_extension(ext: &str) -> bool {
    matches!(ext, "mp4" | "webm" | "mov" | "m4v")
}

fn is_text_extension(ext: &str) -> bool {
    matches!(
        ext,
        "txt"
            | "md"
            | "markdown"
            | "json"
            | "jsonl"
            | "csv"
            | "tsv"
            | "yaml"
            | "yml"
            | "toml"
            | "xml"
            | "html"
            | "htm"
            | "css"
            | "scss"
            | "less"
            | "js"
            | "mjs"
            | "cjs"
            | "ts"
            | "tsx"
            | "jsx"
            | "py"
            | "rs"
            | "go"
            | "java"
            | "kt"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "cs"
            | "rb"
            | "php"
            | "swift"
            | "sh"
            | "bash"
            | "zsh"
            | "ps1"
            | "bat"
            | "sql"
            | "log"
            | "ini"
            | "cfg"
            | "conf"
            | "env"
            | "gitignore"
            | "dockerfile"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_video_from_path_as_video_attachment() {
        let root =
            std::env::temp_dir().join(format!("aico-video-attach-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let source = root.join("clip.mp4");
        fs::write(&source, b"fake-video").unwrap();
        let manager = AttachmentManager::new(&root.join("data")).unwrap();
        let item = manager.save_from_path(&source, None).unwrap();
        assert_eq!(item.kind, "video");
        assert!(item.name.ends_with(".mp4"));
        assert!(Path::new(&item.path).is_file());
        assert_eq!(fs::read(&item.path).unwrap(), b"fake-video");
        fs::remove_dir_all(&root).unwrap();
    }
}
