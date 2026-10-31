use std::collections::{HashSet, VecDeque};
use std::fs::{self, File};
use std::hash::{Hash, Hasher};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::UNIX_EPOCH;

use image::codecs::jpeg::JpegEncoder;
use serde::Serialize;
use serde_json::Value;

use crate::error::{AppError, AppResult};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const MAX_FILES: usize = 20_000;
const MAX_DEPTH: usize = 6;
const THUMB_MAX: u32 = 480;
pub(crate) const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp"];
pub(crate) const VIDEO_EXTENSIONS: &[&str] = &["mp4", "webm", "mov", "m4v"];
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GalleryItem {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub size: i64,
    pub width: u32,
    pub height: u32,
    pub modified_at: i64,
    pub thumb_path: Option<String>,
    pub model: String,
    pub workflow: String,
    pub prompt: String,
    pub imported: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GalleryScan {
    pub dir: String,
    pub items: Vec<GalleryItem>,
    pub total: usize,
    pub offset: usize,
    pub next_offset: usize,
    pub truncated: bool,
    pub auto_detected: bool,
}

pub fn resolve_dir(configured: &str) -> (String, bool) {
    let configured = configured.trim();
    if !configured.is_empty() {
        return (configured.to_string(), false);
    }
    for candidate in [
        "E:/ComfyUI/ComfyUI/output",
        "E:/ComfyUI_windows_portable/ComfyUI/output",
        "C:/ComfyUI/output",
        "D:/ComfyUI/output",
    ] {
        if Path::new(candidate).is_dir() {
            return (candidate.to_string(), true);
        }
    }
    (String::new(), true)
}

pub fn scan(
    dir: &Path,
    thumb_dir: &Path,
    limit: usize,
    offset: usize,
    imported: &HashSet<String>,
    auto_detected: bool,
) -> AppResult<GalleryScan> {
    if !dir.is_dir() {
        return Err(AppError::msg(
            "图库目录不存在，请选择一个 ComfyUI output 文件夹",
        ));
    }
    fs::create_dir_all(thumb_dir)?;
    let mut files = collect_files(dir);
    let total = files.len();
    files.sort_by(|a, b| b.1.cmp(&a.1));
    let offset = offset.min(files.len());
    let next_offset = (offset + limit).min(files.len());
    let mut items = Vec::new();
    for (path, modified_at) in files[offset..next_offset].iter() {
        if let Some(item) = build_item(path, *modified_at, thumb_dir, imported, dir) {
            items.push(item);
        }
    }
    Ok(GalleryScan {
        dir: dir.to_string_lossy().to_string(),
        items,
        total,
        offset,
        next_offset,
        truncated: next_offset < total,
        auto_detected,
    })
}

fn collect_files(dir: &Path) -> Vec<(PathBuf, i64)> {
    let mut out = Vec::new();
    let mut queue = VecDeque::from([(dir.to_path_buf(), 0usize)]);
    while let Some((current, depth)) = queue.pop_front() {
        if out.len() >= MAX_FILES || depth > MAX_DEPTH {
            continue;
        }
        if depth > 0 {
            let name = current
                .file_name()
                .map(|value| value.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if name.starts_with('.') || matches!(name.as_str(), "thumbs" | "temp" | "clipspace") {
                continue;
            }
        }
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() {
                if depth < MAX_DEPTH {
                    queue.push_back((path, depth + 1));
                }
                continue;
            }
            let extension = path
                .extension()
                .map(|value| value.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if !IMAGE_EXTENSIONS.contains(&extension.as_str())
                && !VIDEO_EXTENSIONS.contains(&extension.as_str())
            {
                continue;
            }
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            let modified_at = metadata
                .modified()
                .ok()
                .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
                .map(|value| value.as_millis() as i64)
                .unwrap_or(0);
            out.push((path, modified_at));
            if out.len() >= MAX_FILES {
                break;
            }
        }
    }
    out
}

fn build_item(
    path: &Path,
    modified_at: i64,
    thumb_dir: &Path,
    imported: &HashSet<String>,
    gallery_root: &Path,
) -> Option<GalleryItem> {
    let metadata = fs::metadata(path).ok()?;
    let name = path.file_name()?.to_string_lossy().to_string();
    let extension = path
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let is_video = VIDEO_EXTENSIONS.contains(&extension.as_str());
    let (width, height) = if is_video {
        (0, 0)
    } else {
        image_dimensions(path).unwrap_or((0, 0))
    };
    let thumb_path = if is_video {
        video_thumbnail(path, thumb_dir, gallery_root)
    } else {
        thumbnail(path, thumb_dir).ok()
    };
    let (model, workflow, prompt) = if is_video {
        (
            model_from_filename(path).unwrap_or_default(),
            filename_prefix(path),
            String::new(),
        )
    } else {
        read_metadata(path)
    };
    let path_string = path.to_string_lossy().to_string();
    Some(GalleryItem {
        imported: imported.contains(&path_string),
        path: path_string,
        name,
        kind: if is_video { "video" } else { "image" }.into(),
        size: metadata.len() as i64,
        width,
        height,
        modified_at,
        thumb_path: thumb_path.map(|value| value.to_string_lossy().to_string()),
        model,
        workflow,
        prompt,
    })
}

fn image_dimensions(path: &Path) -> Option<(u32, u32)> {
    let reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    reader.into_dimensions().ok()
}

pub fn thumbnail_target(path: &Path, thumb_dir: &Path) -> Option<PathBuf> {
    let metadata = fs::metadata(path).ok()?;
    let modified_at = metadata
        .modified()
        .ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
        .map(|value| value.as_millis() as i64)
        .unwrap_or(0);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    path.to_string_lossy().hash(&mut hasher);
    metadata.len().hash(&mut hasher);
    modified_at.hash(&mut hasher);
    Some(thumb_dir.join(format!("{:016x}.jpg", hasher.finish())))
}

fn thumbnail(path: &Path, thumb_dir: &Path) -> AppResult<PathBuf> {
    let target = thumbnail_target(path, thumb_dir)
        .ok_or_else(|| AppError::msg("无法读取图片信息"))?;
    if target.exists() {
        return Ok(target);
    }
    let image = image::open(path)
        .map_err(|error| AppError::msg(format!("图片无法解码：{error}")))?;
    let thumb = image.thumbnail(THUMB_MAX, THUMB_MAX);
    let mut buffer = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut buffer, 78);
    encoder
        .encode_image(&image::DynamicImage::ImageRgb8(thumb.to_rgb8()))
        .map_err(|error| AppError::msg(format!("缩略图生成失败：{error}")))?;
    fs::write(&target, buffer)?;
    Ok(target)
}

fn ffmpeg_command(program: &Path) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    command
}

fn find_ffmpeg(gallery_root: &Path) -> Option<PathBuf> {
    let bundled = gallery_root
        .parent()?
        .join("tools")
        .join("ffmpeg")
        .join("ffmpeg.exe");
    if bundled.is_file() {
        return Some(bundled);
    }
    let status = ffmpeg_command(Path::new("ffmpeg"))
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()?;
    status.success().then(|| PathBuf::from("ffmpeg"))
}

fn video_thumbnail(path: &Path, thumb_dir: &Path, gallery_root: &Path) -> Option<PathBuf> {
    let target = thumbnail_target(path, thumb_dir)?;
    if target.exists() {
        return Some(target);
    }
    let ffmpeg = find_ffmpeg(gallery_root)?;
    let status = ffmpeg_command(&ffmpeg)
        .arg("-y")
        .arg("-i")
        .arg(path)
        .arg("-frames:v")
        .arg("1")
        .arg("-vf")
        .arg("scale=480:-2")
        .arg("-q:v")
        .arg("5")
        .arg(&target)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()?;
    (status.success() && target.exists()).then_some(target)
}

pub(crate) fn read_metadata(path: &Path) -> (String, String, String) {
    if path
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        != Some("png".into())
    {
        return (String::new(), filename_prefix(path), String::new());
    }
    let Some(chunks) = png_text_chunks(path) else {
        return (String::new(), filename_prefix(path), String::new());
    };
    let prompt_json = chunks
        .iter()
        .find(|(key, _)| key == "prompt")
        .and_then(|(_, value)| serde_json::from_str::<Value>(value).ok());
    let workflow_json = chunks
        .iter()
        .find(|(key, _)| key == "workflow")
        .and_then(|(_, value)| serde_json::from_str::<Value>(value).ok());
    let model = model_from_filename(path)
        .or_else(|| {
            prompt_json
                .as_ref()
                .and_then(pick_model)
                .or_else(|| workflow_json.as_ref().and_then(pick_model))
        })
        .unwrap_or_default();
    let workflow = if model.is_empty() {
        filename_prefix(path)
    } else {
        model.clone()
    };
    let prompt = prompt_json
        .as_ref()
        .map(extract_prompt)
        .unwrap_or_default();
    (model, workflow, prompt)
}

fn model_from_filename(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_string_lossy().to_lowercase();
    const KNOWN: &[(&str, &str)] = &[
        ("animatediff", "AnimateDiff"),
        ("krea", "Krea2"),
        ("moss", "Moss"),
        ("qwen", "Qwen Image"),
        ("flux", "Flux"),
        ("h3", "H3"),
        ("sdxl", "SDXL"),
        ("wan", "Wan"),
        ("z-image", "Z-Image"),
        ("zimage", "Z-Image"),
    ];
    KNOWN
        .iter()
        .find(|(needle, _)| stem.contains(needle))
        .map(|(_, label)| (*label).to_string())
}

fn filename_prefix(path: &Path) -> String {
    let prefix = path
        .file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_default()
        .split('_')
        .next()
        .unwrap_or_default()
        .to_string();
    if prefix.len() >= 16
        && prefix
            .chars()
            .all(|ch| ch.is_ascii_hexdigit() || ch == '-')
    {
        return String::new();
    }
    prefix.chars().take(80).collect()
}

fn png_text_chunks(path: &Path) -> Option<Vec<(String, String)>> {
    let file = File::open(path).ok()?;
    let decoder = png::Decoder::new(BufReader::new(file));
    let reader = decoder.read_info().ok()?;
    let info = reader.info();
    let mut out = Vec::new();
    for chunk in &info.uncompressed_latin1_text {
        out.push((chunk.keyword.clone(), chunk.text.clone()));
    }
    for chunk in &info.utf8_text {
        if let Ok(text) = chunk.get_text() {
            out.push((chunk.keyword.clone(), text));
        }
    }
    Some(out)
}

fn pick_model(value: &Value) -> Option<String> {
    const KNOWN: &[&str] = &[
        "krea", "moss", "qwen", "flux", "sdxl", "wan", "h3", "animatediff", "z-image",
        "zimage", "hidream", "kolors",
    ];
    let mut strings = Vec::new();
    collect_strings(value, &mut strings, 0);
    for value in &strings {
        let lower = value.to_lowercase();
        if let Some(name) = KNOWN.iter().find(|name| lower.contains(*name)) {
            return Some(name.to_string());
        }
    }
    strings
        .iter()
        .find(|value| {
            let lower = value.to_lowercase();
            lower.ends_with(".safetensors") || lower.ends_with(".ckpt") || lower.ends_with(".gguf")
        })
        .map(|value| {
            Path::new(value)
                .file_stem()
                .map(|stem| stem.to_string_lossy().chars().take(80).collect())
                .unwrap_or_else(|| value.chars().take(80).collect())
        })
}

fn collect_strings(value: &Value, out: &mut Vec<String>, depth: usize) {
    if depth > 8 || out.len() > 4000 {
        return;
    }
    match value {
        Value::String(text) => {
            if !text.is_empty() && text.len() < 500 {
                out.push(text.clone());
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_strings(item, out, depth + 1);
            }
        }
        Value::Object(map) => {
            for item in map.values() {
                collect_strings(item, out, depth + 1);
            }
        }
        _ => {}
    }
}

fn extract_prompt(value: &Value) -> String {
    let mut best = String::new();
    if let Value::Object(nodes) = value {
        for node in nodes.values() {
            let class = node
                .get("class_type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_lowercase();
            if !class.contains("textencode") && !class.contains("text_encode") {
                continue;
            }
            for key in ["text", "prompt", "positive", "positive_prompt"] {
                if let Some(text) = node
                    .pointer(&format!("/inputs/{key}"))
                    .and_then(Value::as_str)
                    .filter(|text| text.len() > best.len())
                {
                    best = text.to_string();
                }
            }
        }
    }
    best.chars().take(800).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_images_and_videos() {
        let dir = std::env::temp_dir().join(format!(
            "aico-gallery-scan-{}",
            crate::models::now_ms()
        ));
        let root = dir.join("output");
        fs::create_dir_all(&root).unwrap();
        image::RgbaImage::from_pixel(8, 8, image::Rgba([20, 80, 140, 255]))
            .save(root.join("still.png"))
            .unwrap();
        fs::write(root.join("clip.mp4"), b"not-a-real-video").unwrap();

        let page = scan(&root, &dir.join("thumbs"), 10, 0, &HashSet::new(), false).unwrap();
        assert_eq!(page.items.len(), 2);
        assert_eq!(page.next_offset, 2);
        assert!(!page.truncated);
        let image = page.items.iter().find(|item| item.name == "still.png").unwrap();
        assert_eq!(image.kind, "image");
        assert!(image.thumb_path.is_some());
        let video = page.items.iter().find(|item| item.name == "clip.mp4").unwrap();
        assert_eq!(video.kind, "video");
        assert!(video.thumb_path.is_none());

        let second = scan(&root, &dir.join("thumbs"), 1, 1, &HashSet::new(), false).unwrap();
        assert_eq!(second.offset, 1);
        assert_eq!(second.items.len(), 1);
        assert_eq!(second.next_offset, 2);
        assert!(!second.truncated);

        let _ = fs::remove_dir_all(&dir);
    }
}
