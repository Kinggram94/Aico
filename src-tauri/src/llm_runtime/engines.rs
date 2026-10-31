//! 引擎探测：识别 llama.cpp / Ninfer / KVMem 架构并在目录树中定位 server 可执行文件。

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// 智能识别引擎架构类型：llamacpp | ninfer | ninfer_kvmem
pub fn detect_engine_type(path: &str) -> &'static str {
    let lower = path.to_lowercase();
    let name = Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_else(|| lower.clone());
    if name.contains("ninfer") && (name.contains("kvmem") || lower.contains("kvmem")) {
        "ninfer_kvmem"
    } else if name.starts_with("ninfer") || name.contains("ninfer") {
        "ninfer"
    } else {
        "llamacpp"
    }
}

/// 在目录树中查找可执行文件：当前目录优先，其次按子目录就近递归，深度上限 6。
pub fn find_executable(dir: &Path, exe_name: &str, depth: usize) -> Option<PathBuf> {
    let entries: Vec<_> = fs::read_dir(dir).ok()?.flatten().collect();
    let current = entries
        .iter()
        .find(|entry| {
            let file_name = entry.file_name();
            let name = file_name.to_string_lossy();
            if cfg!(windows) {
                name.eq_ignore_ascii_case(exe_name)
            } else {
                name == exe_name
            }
        })
        .map(|entry| entry.path());
    if let Some(found) = current {
        return Some(found);
    }
    if depth >= 6 {
        return None;
    }
    for entry in entries {
        let path = entry.path();
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            if let Some(found) = find_executable(&path, exe_name, depth + 1) {
                return Some(found);
            }
        }
    }
    None
}

/// 智能探测目录树中的 server 可执行文件（如 llama-server.exe、ninfer-serve.exe 等）
pub fn find_server_executable(dir: &Path, depth: usize) -> Option<PathBuf> {
    let default_name = if cfg!(windows) {
        "llama-server.exe"
    } else {
        "llama-server"
    };
    if let Some(standard) = find_executable(dir, default_name, depth) {
        return Some(standard);
    }
    find_server_fuzzy(dir, depth)
}

fn find_server_fuzzy(dir: &Path, depth: usize) -> Option<PathBuf> {
    let entries: Vec<_> = fs::read_dir(dir).ok()?.flatten().collect();
    let mut candidate_llama_server = None;
    let mut candidate_any_server = None;

    for entry in &entries {
        let path = entry.path();
        if path.is_file() {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            let is_exe = if cfg!(windows) {
                name.ends_with(".exe")
            } else {
                !name.contains('.') || name.ends_with(".bin")
            };
            if is_exe {
                if name.contains("rpc")
                    || name.contains("test")
                    || name.contains("bench")
                    || name.contains("quantize")
                    || name.contains("cli")
                {
                    continue;
                }
                if (name.starts_with("llama") && name.contains("server")) || name.starts_with("ninfer") {
                    candidate_llama_server = Some(path);
                    break;
                } else if (name.contains("server") || name.contains("serve")) && candidate_any_server.is_none() {
                    candidate_any_server = Some(path);
                }
            }
        }
    }
    if let Some(found) = candidate_llama_server.or(candidate_any_server) {
        return Some(found);
    }

    if depth >= 6 {
        return None;
    }
    for entry in entries {
        let path = entry.path();
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            if let Some(found) = find_server_fuzzy(&path, depth + 1) {
                return Some(found);
            }
        }
    }
    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerCandidate {
    pub name: String,
    pub path: String,
    pub rel_path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickServerResult {
    /// "selected" | "multiple" | "none" | "cancelled"
    pub status: String,
    pub candidates: Vec<ServerCandidate>,
    pub selected_path: Option<String>,
}

pub fn collect_server_candidates(root: &Path, dir: &Path, depth: usize, out: &mut Vec<ServerCandidate>) {
    if depth > 4 || out.len() >= 32 {
        return;
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                let name = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase();
                let is_exe = if cfg!(windows) {
                    name.ends_with(".exe")
                } else {
                    !name.contains('.') || name.ends_with(".bin")
                };
                if is_exe
                    && ((name.contains("server") || name.contains("serve"))
                        && !name.contains("rpc")
                        && !name.contains("test")
                        && !name.contains("bench"))
                {
                    let full = path.to_string_lossy().to_string();
                    let rel = path
                        .strip_prefix(root)
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_else(|_| full.clone());
                    let size = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
                    out.push(ServerCandidate {
                        name: path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string(),
                        path: full,
                        rel_path: rel,
                        size_bytes: size,
                    });
                    if out.len() >= 32 {
                        return;
                    }
                }
            } else if path.is_dir() {
                collect_server_candidates(root, &path, depth + 1, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_match_skips_tools() {
        let dir = std::env::temp_dir().join(format!("aico-engines-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("llama-quantize.exe"), b"").unwrap();
        std::fs::write(dir.join("llama-cli.exe"), b"").unwrap();
        std::fs::write(dir.join("llama-server.exe"), b"").unwrap();
        let found = find_server_executable(&dir, 2).unwrap();
        assert!(found.file_name().unwrap().to_string_lossy().eq_ignore_ascii_case("llama-server.exe"));
        fs::remove_dir_all(&dir).ok();
    }
}
