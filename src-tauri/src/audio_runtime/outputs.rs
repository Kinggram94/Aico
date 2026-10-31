//! 音坊作品目录：扫描 WAV、读取旁车元数据、按白名单删除与改名。

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioOutputMeta {
    pub title: String,
    pub text: String,
    pub mode: String,
    pub voice_id: Option<String>,
    pub instruction: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioOutputFile {
    pub path: String,
    pub file_name: String,
    pub mode: String,
    pub duration_sec: f64,
    pub created_at: i64,
    pub size_bytes: u64,
    pub title: String,
    pub text: String,
    pub voice_id: Option<String>,
    pub instruction: Option<String>,
}

pub fn title_from_text(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("");
    let title: String = line.chars().take(32).collect();
    if title.chars().count() < line.chars().count() {
        format!("{title}…")
    } else {
        title
    }
}

fn sidecar_path(path: &Path) -> PathBuf {
    path.with_extension("json")
}

pub fn read_meta(path: &Path) -> Option<AudioOutputMeta> {
    let raw = fs::read_to_string(sidecar_path(path)).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn write_meta(path: &Path, meta: &AudioOutputMeta) -> Result<(), String> {
    let data = serde_json::to_vec(meta).map_err(|error| format!("序列化作品信息失败：{error}"))?;
    fs::write(sidecar_path(path), data).map_err(|error| format!("保存作品信息失败：{error}"))
}

fn file_created_at(path: &Path, meta: Option<&AudioOutputMeta>) -> i64 {
    if let Some(created_at) = meta.map(|item| item.created_at).filter(|value| *value > 0) {
        return created_at;
    }
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

pub fn list_outputs(data_dir: &Path) -> Result<Vec<AudioOutputFile>, String> {
    let dir = data_dir.join("audio").join("outputs");
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let entries = fs::read_dir(&dir).map_err(|error| format!("读取作品目录失败：{error}"))?;
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_wav = path
            .extension()
            .map(|ext| ext.to_string_lossy().eq_ignore_ascii_case("wav"))
            .unwrap_or(false);
        if !is_wav {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        let sidecar = read_meta(&path);
        let mode = sidecar
            .as_ref()
            .map(|item| item.mode.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| {
                file_name
                    .split_once('-')
                    .map(|(prefix, _)| prefix.to_string())
                    .unwrap_or_else(|| "output".into())
            });
        items.push(AudioOutputFile {
            path: path.to_string_lossy().to_string(),
            file_name,
            mode,
            duration_sec: wav_duration(&path).unwrap_or(0.0),
            created_at: file_created_at(&path, sidecar.as_ref()),
            size_bytes: meta.len(),
            title: sidecar
                .as_ref()
                .map(|item| item.title.clone())
                .unwrap_or_default(),
            text: sidecar
                .as_ref()
                .map(|item| item.text.clone())
                .unwrap_or_default(),
            voice_id: sidecar.as_ref().and_then(|item| item.voice_id.clone()),
            instruction: sidecar
                .as_ref()
                .and_then(|item| item.instruction.clone()),
        });
    }
    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    items.truncate(200);
    Ok(items)
}

fn resolve_output(data_dir: &Path, raw_path: &str) -> Result<PathBuf, String> {
    let dir = data_dir.join("audio").join("outputs");
    let dir = fs::canonicalize(&dir).map_err(|_| "作品目录不存在".to_string())?;
    let raw_path = raw_path.trim().trim_matches('"');
    if raw_path.is_empty() {
        return Err("作品路径为空".into());
    }
    let path = PathBuf::from(raw_path);
    if !path.is_file() {
        return Err("作品不存在".into());
    }
    let path = fs::canonicalize(&path).map_err(|error| format!("读取作品失败：{error}"))?;
    if path.parent() != Some(dir.as_path()) {
        return Err("只能操作音坊作品目录里的文件".into());
    }
    let is_wav = path
        .extension()
        .map(|ext| ext.to_string_lossy().eq_ignore_ascii_case("wav"))
        .unwrap_or(false);
    if !is_wav {
        return Err("只能操作 WAV 作品".into());
    }
    Ok(path)
}

pub fn delete_output(data_dir: &Path, raw_path: &str) -> Result<(), String> {
    let path = resolve_output(data_dir, raw_path)?;
    fs::remove_file(&path).map_err(|error| format!("删除作品失败：{error}"))?;
    let _ = fs::remove_file(sidecar_path(&path));
    Ok(())
}

pub fn rename_output(data_dir: &Path, raw_path: &str, title: &str) -> Result<(), String> {
    let path = resolve_output(data_dir, raw_path)?;
    let title = title.trim();
    if title.is_empty() {
        return Err("作品标题不能为空".into());
    }
    let mut meta = read_meta(&path).unwrap_or_default();
    if meta.mode.trim().is_empty() {
        meta.mode = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .and_then(|name| name.split_once('-').map(|(prefix, _)| prefix.to_string()))
            .unwrap_or_else(|| "output".into());
    }
    if meta.created_at <= 0 {
        meta.created_at = file_created_at(&path, None);
    }
    meta.title = title.chars().take(120).collect();
    write_meta(&path, &meta)
}

fn wav_duration(path: &Path) -> Option<f64> {
    let mut file = File::open(path).ok()?;
    let total = file.metadata().ok()?.len();
    let mut header = [0u8; 12];
    file.read_exact(&mut header).ok()?;
    if &header[0..4] != b"RIFF" || &header[8..12] != b"WAVE" {
        return None;
    }
    let mut offset = 12u64;
    let mut sample_rate = 0u32;
    let mut channels = 0u16;
    let mut bits = 0u16;
    while offset.saturating_add(8) <= total {
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut chunk = [0u8; 8];
        file.read_exact(&mut chunk).ok()?;
        let size = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as u64;
        let body = offset + 8;
        if &chunk[0..4] == b"fmt " {
            let mut format = [0u8; 16];
            file.read_exact(&mut format).ok()?;
            channels = u16::from_le_bytes([format[2], format[3]]);
            sample_rate = u32::from_le_bytes([format[4], format[5], format[6], format[7]]);
            bits = u16::from_le_bytes([format[14], format[15]]);
        } else if &chunk[0..4] == b"data" {
            if sample_rate == 0 || channels == 0 || bits == 0 {
                return None;
            }
            let data_bytes = size.min(total.saturating_sub(body)) as f64;
            let frame = sample_rate as f64 * channels as f64 * (bits as f64 / 8.0).max(1.0);
            return if frame > 0.0 {
                Some(data_bytes / frame)
            } else {
                None
            };
        }
        let advance = size.saturating_add(size & 1);
        if advance == 0 {
            break;
        }
        offset = body.saturating_add(advance);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_runtime::engine_http::wav_header;

    #[test]
    fn lists_deletes_and_renames_outputs() {
        let root = std::env::temp_dir().join(format!(
            "aico-audio-outputs-{}",
            uuid::Uuid::new_v4()
        ));
        let outputs = root.join("audio").join("outputs");
        fs::create_dir_all(&outputs).unwrap();
        let mut bytes = wav_header(4800, 24_000).to_vec();
        bytes.extend(std::iter::repeat(0u8).take(4800));
        let wav = outputs.join("design-20261029-120000-abcdef.wav");
        fs::write(&wav, &bytes).unwrap();
        fs::write(outputs.join("notes.txt"), b"ignore").unwrap();

        let meta = AudioOutputMeta {
            title: "夜色旁白".into(),
            text: "今晚的风很安静。".into(),
            mode: "design".into(),
            voice_id: None,
            instruction: Some("沉静".into()),
            created_at: 123,
        };
        write_meta(&wav, &meta).unwrap();

        let items = list_outputs(&root).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].mode, "design");
        assert_eq!(items[0].title, "夜色旁白");
        assert_eq!(items[0].text, "今晚的风很安静。");
        assert_eq!(items[0].created_at, 123);
        assert!((items[0].duration_sec - 0.1).abs() < 0.001);

        rename_output(&root, &items[0].path, "新的标题").unwrap();
        let items = list_outputs(&root).unwrap();
        assert_eq!(items[0].title, "新的标题");
        assert_eq!(items[0].text, "今晚的风很安静。");

        delete_output(&root, &items[0].path).unwrap();
        assert!(list_outputs(&root).unwrap().is_empty());
        assert!(!sidecar_path(&wav).exists());

        let outside = root.join("outside.wav");
        fs::write(&outside, &bytes).unwrap();
        assert!(delete_output(&root, outside.to_string_lossy().as_ref()).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_output_dir_is_empty() {
        let root = std::env::temp_dir().join(format!(
            "aico-audio-empty-{}",
            uuid::Uuid::new_v4()
        ));
        assert!(list_outputs(&root).unwrap().is_empty());
        assert!(delete_output(&root, "x").is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn titles_come_from_the_first_non_empty_line() {
        assert_eq!(title_from_text("\n  第一行\n第二行"), "第一行");
        assert_eq!(title_from_text("   "), "");
    }
}
