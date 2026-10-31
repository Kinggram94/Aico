//! Breeze-TTS 部署目录探测：一个目录里需要 breeze-server、libbreeze.dll 与 .gguf。
//! 允许用户直接选上层文件夹（例如 E:\llamacpp），自动下探一层版本目录。

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioEngineProbe {
    pub valid: bool,
    pub engine_dir: String,
    pub server_path: String,
    pub model_path: String,
    pub model_name: String,
    pub model_size_bytes: u64,
    pub has_dll: bool,
    pub error: Option<String>,
}

pub fn probe(raw: &str) -> AudioEngineProbe {
    let raw = raw.trim().trim_matches('"');
    if raw.is_empty() {
        return invalid(String::new(), None, "尚未选择引擎目录");
    }
    let root = PathBuf::from(raw);
    if !root.is_dir() {
        return invalid(raw.to_string(), None, "目录不存在");
    }
    let dir = resolve_engine_dir(&root);
    let server = find_named(&dir, "breeze-server.exe")
        .or_else(|| find_named(&dir, "breeze-server"));
    let dll = find_named(&dir, "libbreeze.dll");
    let model = find_model(&dir);

    let server_path = server
        .as_ref()
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_default();
    let model_path = model
        .as_ref()
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_default();
    let model_name = model
        .as_ref()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let model_size_bytes = model
        .as_ref()
        .and_then(|path| fs::metadata(path).ok())
        .map(|meta| meta.len())
        .unwrap_or(0);
    let has_dll = dll.is_some();

    let mut problems = Vec::new();
    if server.is_none() {
        problems.push("未找到 breeze-server.exe");
    }
    if model.is_none() {
        problems.push("未找到 .gguf 模型");
    }
    if cfg!(windows) && !has_dll {
        problems.push("缺少 libbreeze.dll");
    }
    let valid = problems.is_empty();
    AudioEngineProbe {
        valid,
        engine_dir: dir.to_string_lossy().to_string(),
        server_path,
        model_path,
        model_name,
        model_size_bytes,
        has_dll,
        error: if valid {
            None
        } else {
            Some(problems.join("；"))
        },
    }
}

fn invalid(engine_dir: String, model_path: Option<String>, error: &str) -> AudioEngineProbe {
    AudioEngineProbe {
        valid: false,
        engine_dir,
        server_path: String::new(),
        model_path: model_path.unwrap_or_default(),
        model_name: String::new(),
        model_size_bytes: 0,
        has_dll: false,
        error: Some(error.to_string()),
    }
}

fn resolve_engine_dir(root: &Path) -> PathBuf {
    if has_server(root) {
        return root.to_path_buf();
    }
    let mut candidates: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten().take(64) {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.starts_with('.') || name == "node_modules" || name == "target" {
                continue;
            }
            if has_server(&path) {
                let modified = fs::metadata(&path)
                    .and_then(|meta| meta.modified())
                    .unwrap_or(std::time::UNIX_EPOCH);
                candidates.push((modified, path));
            }
        }
    }
    candidates.sort_by(|a, b| {
        b.0.cmp(&a.0).then_with(|| {
            let left = a.1.file_name().map(|name| name.to_os_string());
            let right = b.1.file_name().map(|name| name.to_os_string());
            right.cmp(&left)
        })
    });
    candidates
        .into_iter()
        .next()
        .map(|(_, path)| path)
        .unwrap_or_else(|| root.to_path_buf())
}

fn has_server(dir: &Path) -> bool {
    find_named(dir, "breeze-server.exe").is_some() || find_named(dir, "breeze-server").is_some()
}

fn find_named(dir: &Path, name: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        if file_name.to_string_lossy().eq_ignore_ascii_case(name) {
            return Some(entry.path());
        }
    }
    None
}

fn find_model(dir: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    for folder in [dir.to_path_buf(), dir.join("models")] {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let is_gguf = path
                .extension()
                .map(|ext| ext.to_string_lossy().eq_ignore_ascii_case("gguf"))
                .unwrap_or(false);
            if is_gguf {
                candidates.push(path);
            }
        }
    }
    if candidates.is_empty() {
        return None;
    }
    let breeze: Vec<PathBuf> = candidates
        .iter()
        .filter(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_lowercase().contains("breeze"))
                .unwrap_or(false)
        })
        .cloned()
        .collect();
    let pool = if breeze.is_empty() { candidates } else { breeze };
    pool.into_iter().max_by_key(|path| {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let q8 = if name.contains("q8_0") { 1 } else { 0 };
        let size = fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
        (q8, size)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "aico-audio-{label}-{}",
            uuid::Uuid::new_v4()
        ))
    }

    fn touch(path: &Path, bytes: usize) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, vec![0u8; bytes]).unwrap();
    }

    fn full_engine(dir: &Path) {
        touch(&dir.join("breeze-server.exe"), 16);
        touch(&dir.join("libbreeze.dll"), 16);
        touch(&dir.join("breeze-tts-2-q8_0.gguf"), 64);
    }

    #[test]
    fn detects_flat_engine_dir() {
        let root = temp_root("flat");
        full_engine(&root);
        let result = probe(root.to_string_lossy().as_ref());
        assert!(result.valid, "{:?}", result.error);
        assert_eq!(result.model_name, "breeze-tts-2-q8_0.gguf");
        assert!(result.has_dll);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn finds_newest_version_subdir() {
        let root = temp_root("nested");
        let old = root.join("breeze-tts-2-v0.1.2");
        let new = root.join("breeze-tts-2-v0.1.3");
        full_engine(&old);
        touch(&new.join("breeze-server.exe"), 16);
        touch(&new.join("libbreeze.dll"), 16);
        touch(&new.join("breeze-tts-2-q8_0.gguf"), 32);
        let result = probe(root.to_string_lossy().as_ref());
        assert!(result.valid, "{:?}", result.error);
        assert!(result.engine_dir.ends_with("breeze-tts-2-v0.1.3"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn reports_missing_model() {
        let root = temp_root("missing");
        touch(&root.join("breeze-server.exe"), 16);
        touch(&root.join("libbreeze.dll"), 16);
        let result = probe(root.to_string_lossy().as_ref());
        assert!(!result.valid);
        assert!(result.error.unwrap_or_default().contains(".gguf"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn prefers_q8_model() {
        let root = temp_root("q8");
        touch(&root.join("breeze-server.exe"), 16);
        touch(&root.join("libbreeze.dll"), 16);
        touch(&root.join("breeze-tts-2-q4_k.gguf"), 1024);
        touch(&root.join("breeze-tts-2-q8_0.gguf"), 32);
        let result = probe(root.to_string_lossy().as_ref());
        assert_eq!(result.model_name, "breeze-tts-2-q8_0.gguf");
        let _ = fs::remove_dir_all(&root);
    }
}
