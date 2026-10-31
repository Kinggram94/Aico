//! GGUF / .ninfer 模型文件头解析与模型文件收集（移植自 CookLLM）。

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedFile {
    pub path: String,
    pub size_bytes: u64,
}

/// 文件头里能稳定读到的模型信息。读失败时字段留空，由前端继续用文件名兜底。
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GgufMeta {
    pub architecture: String,
    pub parameters: String,
    pub quantization: String,
}

fn gguf_string(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .trim_matches('\0')
        .trim()
        .to_string()
}

fn format_parameter_count(count: f64) -> String {
    if !count.is_finite() || count <= 0.0 {
        return String::new();
    }
    if count >= 1_000_000_000.0 {
        format!("{:.1}B", count / 1_000_000_000.0)
    } else if count >= 1_000_000.0 {
        format!("{:.0}M", count / 1_000_000.0)
    } else if count >= 1_000.0 {
        format!("{:.0}K", count / 1_000.0)
    } else {
        format!("{:.0}", count)
    }
}

fn gguf_type_name(value: u32) -> Option<&'static str> {
    Some(match value {
        0 => "F32",
        1 => "F16",
        2 => "Q4_0",
        3 => "Q4_1",
        6 => "Q5_0",
        7 => "Q5_1",
        8 => "Q8_0",
        9 => "Q8_1",
        10 => "Q2_K",
        11 => "Q3_K",
        12 => "Q4_K",
        13 => "Q5_K",
        14 => "Q6_K",
        15 => "Q8_K",
        16 => "IQ2_XXS",
        17 => "IQ2_XS",
        18 => "IQ3_XXS",
        19 => "IQ1_S",
        20 => "IQ4_NL",
        21 => "IQ3_S",
        22 => "IQ2_S",
        23 => "IQ4_XS",
        24 => "I8",
        25 => "I16",
        26 => "I32",
        27 => "I64",
        28 => "F64",
        29 => "IQ1_M",
        30 => "BF16",
        _ => return None,
    })
}

/// 读取 GGUF 头部元数据：general.architecture、*.parameter_count 与首个张量量化。
/// 只顺序扫描键值，不把整个模型读进内存；遇到不认识的版本或损坏头即返回空结果。
pub fn read_gguf_meta(path: &str) -> GgufMeta {
    let empty = GgufMeta::default();
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(_) => return empty,
    };
    use std::io::Read;
    let mut header = [0u8; 24];
    if file.read_exact(&mut header).is_err() {
        return empty;
    }
    if &header[0..4] != b"GGUF" {
        return empty;
    }
    let version = u32::from_le_bytes(header[4..8].try_into().unwrap_or([0; 4]));
    if version < 2 {
        return empty;
    }
    let tensor_count = u64::from_le_bytes(header[8..16].try_into().unwrap_or([0; 8]));
    let kv_count = u64::from_le_bytes(header[16..24].try_into().unwrap_or([0; 8]));
    if tensor_count > 1_000_000 || kv_count > 100_000 {
        return empty;
    }

    let mut architecture = String::new();
    let mut explicit_params: f64 = 0.0;
    let mut ok = true;

    fn read_exact(file: &mut fs::File, len: usize) -> Option<Vec<u8>> {
        if len > 64 * 1024 * 1024 {
            return None;
        }
        let mut buf = vec![0u8; len];
        file.read_exact(&mut buf).ok()?;
        Some(buf)
    }
    fn read_u32(file: &mut fs::File) -> Option<u32> {
        read_exact(file, 4).map(|buf| u32::from_le_bytes(buf.try_into().unwrap_or([0; 4])))
    }
    fn read_u64(file: &mut fs::File) -> Option<u64> {
        read_exact(file, 8).map(|buf| u64::from_le_bytes(buf.try_into().unwrap_or([0; 8])))
    }
    fn read_string(file: &mut fs::File) -> Option<String> {
        let len = read_u64(file)? as usize;
        read_exact(file, len).map(|buf| gguf_string(&buf))
    }

    for _ in 0..kv_count {
        let Some(key) = read_string(&mut file) else {
            ok = false;
            break;
        };
        let Some(value_type) = read_u32(&mut file) else {
            ok = false;
            break;
        };
        let key_tail = key.rsplit('.').next().unwrap_or("");
        match value_type {
            8 => {
                let Some(text) = read_string(&mut file) else {
                    ok = false;
                    break;
                };
                if key == "general.architecture" && !text.is_empty() {
                    architecture = text;
                }
            }
            4 | 5 => {
                let Some(raw) = read_u32(&mut file) else {
                    ok = false;
                    break;
                };
                if key_tail == "parameter_count" {
                    explicit_params = raw as f64;
                }
            }
            6 | 7 | 10 | 11 | 12 => {
                let Some(raw) = read_u64(&mut file) else {
                    ok = false;
                    break;
                };
                if key_tail == "parameter_count" {
                    explicit_params = raw as f64;
                }
            }
            0 | 1 | 24 | 25 | 26 | 27 | 28 | 30 => {
                let len = match value_type {
                    24 | 26 => 4,
                    1 | 25 | 30 => 2,
                    _ => 8,
                };
                if read_exact(&mut file, len).is_none() {
                    ok = false;
                    break;
                }
            }
            9 => {
                let Some(len) = read_u64(&mut file) else {
                    ok = false;
                    break;
                };
                let mut index = 0u64;
                while index < len {
                    let Some(nested) = read_u32(&mut file) else {
                        ok = false;
                        break;
                    };
                    let size = match nested {
                        8 => read_u64(&mut file).unwrap_or(0) as usize,
                        4 | 5 | 24 | 26 => 4,
                        6 | 7 | 10 | 11 | 12 | 0 | 28 => 8,
                        1 | 25 | 30 => 2,
                        _ => 0,
                    };
                    if size == 0 || read_exact(&mut file, size).is_none() {
                        ok = false;
                        break;
                    }
                    index += 1;
                }
                if !ok {
                    break;
                }
            }
            _ => {
                ok = false;
                break;
            }
        }
    }

    let mut quantization = String::new();
    if ok && tensor_count > 0 {
        if read_string(&mut file).is_some() {
            let dims = read_u32(&mut file).unwrap_or(0);
            let mut skipped = true;
            for _ in 0..dims.min(8) {
                if read_u64(&mut file).is_none() {
                    skipped = false;
                    break;
                }
            }
            if skipped {
                if let Some(kind) = read_u32(&mut file).and_then(gguf_type_name) {
                    quantization = kind.to_string();
                }
            }
        }
    }

    let parameters = if explicit_params > 0.0 {
        format_parameter_count(explicit_params)
    } else {
        String::new()
    };

    if !ok && architecture.is_empty() && parameters.is_empty() && quantization.is_empty() {
        return empty;
    }
    GgufMeta {
        architecture,
        parameters,
        quantization,
    }
}

/// 读取 .ninfer 单容器头部元数据：
/// 偏移 0..7 为魔数 NINFER\0\x03，偏移 8..15 为 64 位 JSON 长度，偏移 32 起为 UTF-8 JSON 架构定义。
pub fn read_ninfer_meta(path: &str) -> GgufMeta {
    let empty = GgufMeta::default();
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(_) => return empty,
    };
    use std::io::{Read, Seek, SeekFrom};
    let mut header = [0u8; 16];
    if file.read_exact(&mut header).is_err() {
        return empty;
    }
    if &header[0..6] != b"NINFER" {
        return empty;
    }
    let json_len = u64::from_le_bytes(header[8..16].try_into().unwrap_or([0; 8]));
    if json_len == 0 || json_len > 16 * 1024 * 1024 {
        return empty;
    }
    if file.seek(SeekFrom::Start(32)).is_err() {
        return empty;
    }
    let mut json_buf = vec![0u8; json_len as usize];
    if file.read_exact(&mut json_buf).is_err() {
        return empty;
    }
    let Ok(json_str) = std::str::from_utf8(&json_buf) else {
        return empty;
    };
    let Ok(value): Result<serde_json::Value, _> = serde_json::from_str(json_str) else {
        return empty;
    };

    let raw_arch = value
        .pointer("/components/text/config/architectures/0")
        .and_then(|v| v.as_str())
        .or_else(|| {
            value
                .pointer("/components/text/config/model_type")
                .and_then(|v| v.as_str())
        })
        .unwrap_or("NInfer");

    let architecture = if raw_arch.contains("Qwen3_5") || raw_arch.contains("qwen3_5") {
        "Qwen3.5".to_string()
    } else if raw_arch.contains("Qwen2") || raw_arch.contains("qwen2") {
        "Qwen2".to_string()
    } else {
        raw_arch
            .replace("ForCausalLM", "")
            .replace("_text", "")
    };

    let model_name = value
        .pointer("/metadata/name")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    let path_obj = Path::new(path);
    let fallback_name = path_obj
        .file_stem()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    let name_for_parse = if !model_name.is_empty() {
        model_name
    } else {
        &fallback_name
    };

    let parameters = extract_parameters_from_name(name_for_parse);
    let quantization = extract_quant_from_name(name_for_parse);

    GgufMeta {
        architecture,
        parameters,
        quantization,
    }
}

/// 按文件类型读取模型头元数据；失败时回退文件名解析（来源标记 filename）。
pub fn inspect_model(path: &str) -> GgufMeta {
    let lower = path.to_lowercase();
    if lower.ends_with(".ninfer") {
        let meta = read_ninfer_meta(path);
        if !meta.architecture.is_empty() || !meta.parameters.is_empty() || !meta.quantization.is_empty() {
            return meta;
        }
    }
    let meta = read_gguf_meta(path);
    if meta.architecture.is_empty() && meta.quantization.is_empty() && meta.parameters.is_empty() {
        let mut fallback = read_ninfer_meta(path);
        if fallback.architecture.is_empty() && fallback.quantization.is_empty() && fallback.parameters.is_empty() {
            let name = Path::new(path)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            fallback = GgufMeta {
                architecture: String::new(),
                parameters: extract_parameters_from_name(&name),
                quantization: extract_quant_from_name(&name),
            };
        }
        fallback
    } else {
        meta
    }
}

pub fn extract_parameters_from_name(name: &str) -> String {
    let bytes = name.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            if i < len && (bytes[i] == b'b' || bytes[i] == b'B') {
                let end = i + 1;
                if end == len || !bytes[end].is_ascii_alphabetic() {
                    return format!("{}B", &name[start..i]);
                }
            }
        } else {
            i += 1;
        }
    }
    String::new()
}

pub fn extract_quant_from_name(name: &str) -> String {
    let lower = name.to_lowercase();
    const QUANTS: &[&str] = &[
        "iq1_s", "iq1_m", "iq2_xxs", "iq2_xs", "iq2_s", "iq2_m", "iq3_xxs", "iq3_xs", "iq3_s",
        "iq3_m", "iq4_nl", "iq4_xs", "q2_k", "q3_k_s", "q3_k_m", "q3_k_l", "q3_k", "q4_k_s",
        "q4_k_m", "q4_k", "q4_0", "q4_1", "q5_k_s", "q5_k_m", "q5_k", "q5_0", "q5_1", "q6_k",
        "q8_0", "q8_k", "fp16", "f16", "bf16", "fp32", "f32", "rk8v4", "rk4v4-e8", "rk4v4_e8",
        "rk4v4", "rk2v4-e8", "rk2v4_e8", "k8v4", "nvfp4", "fp8", "int8", "int4", "gsq",
    ];
    for &q in QUANTS {
        if let Some(pos) = lower.find(q) {
            let slice = &name[pos..pos + q.len()];
            return slice.to_uppercase();
        }
    }
    String::new()
}

pub fn is_model_file(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".gguf") || lower.ends_with(".ninfer")
}

/// 递归收集目录下的 .gguf 与 .ninfer 模型文件（含子目录）。
pub fn collect_model_files(dir: &Path, out: &mut Vec<PickedFile>) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let file_type = match entry.file_type() {
            Ok(t) => t,
            Err(_) => continue,
        };
        if file_type.is_dir() {
            collect_model_files(&path, out);
        } else if file_type.is_file() {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if is_model_file(&name) {
                let size_bytes = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
                out.push(PickedFile {
                    path: path.to_string_lossy().to_string(),
                    size_bytes,
                });
            }
        }
    }
}

/// 把拖入/选中的路径展开为模型文件列表：目录递归收集，文件按后缀过滤，按路径去重。
pub fn expand_paths(paths: Vec<String>) -> Vec<PickedFile> {
    let mut raw = Vec::new();
    for path in paths {
        let p = PathBuf::from(&path);
        if p.is_dir() {
            collect_model_files(&p, &mut raw);
        } else if p.is_file() {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if is_model_file(&name) {
                let size_bytes = fs::metadata(&p).map(|meta| meta.len()).unwrap_or(0);
                raw.push(PickedFile { path, size_bytes });
            }
        }
    }
    dedup_files(raw)
}

fn path_dedupe_key(path: &str) -> String {
    // Windows 文件系统大小写不敏感，按小写去重避免同一文件被识别为两条
    #[cfg(windows)]
    {
        path.to_lowercase()
    }
    #[cfg(not(windows))]
    {
        path.to_string()
    }
}

fn dedup_files(items: Vec<PickedFile>) -> Vec<PickedFile> {
    let mut seen: Vec<String> = Vec::new();
    items
        .into_iter()
        .filter(|item| {
            let key = path_dedupe_key(&item.path);
            let fresh = !seen.contains(&key);
            if fresh {
                seen.push(key);
            }
            fresh
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_engine_type_identifies_engines() {
        use crate::llm_runtime::engines::detect_engine_type;
        assert_eq!(detect_engine_type("ninfer-kvmem-server.exe"), "ninfer_kvmem");
        assert_eq!(
            detect_engine_type("D:\\AI\\workers\\ninfer\\ninfer-kvmem-server.exe"),
            "ninfer_kvmem"
        );
        assert_eq!(detect_engine_type("ninfer-serve.exe"), "ninfer");
        assert_eq!(detect_engine_type("D:\\AI\\ninfer-serve.exe"), "ninfer");
        assert_eq!(detect_engine_type("llama-server.exe"), "llamacpp");
        assert_eq!(detect_engine_type("llama-kvmem-server.exe"), "llamacpp");
    }

    #[test]
    fn read_ninfer_meta_parses_json_header() {
        let path = std::env::temp_dir().join(format!("aico-test-{}.ninfer", uuid::Uuid::new_v4().simple()));
        let mut buf = Vec::new();
        buf.extend_from_slice(b"NINFER\0\x03");
        let json = r#"{"metadata":{"name":"Swift-1.5-Qwen3.8-27B-GSQ-RCO-IQ3_S-mtp"},"components":{"text":{"config":{"architectures":["Qwen3_5ForCausalLM"]}}}}"#;
        let json_bytes = json.as_bytes();
        buf.extend_from_slice(&(json_bytes.len() as u64).to_le_bytes());
        buf.extend_from_slice(&[0u8; 16]);
        buf.extend_from_slice(json_bytes);
        std::fs::write(&path, buf).unwrap();

        let meta = read_ninfer_meta(&path.to_string_lossy());
        assert_eq!(meta.architecture, "Qwen3.5");
        assert_eq!(meta.parameters, "27B");
        assert_eq!(meta.quantization, "IQ3_S");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn read_gguf_meta_rejects_truncated_header() {
        let path = std::env::temp_dir().join(format!("aico-truncated-{}.gguf", uuid::Uuid::new_v4().simple()));
        std::fs::write(&path, b"GGUF").unwrap();
        let meta = read_gguf_meta(&path.to_string_lossy());
        assert!(meta.architecture.is_empty());
        assert!(meta.parameters.is_empty());
        assert!(meta.quantization.is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn read_gguf_meta_reads_architecture_and_quant() {
        fn push_u32(buf: &mut Vec<u8>, value: u32) {
            buf.extend_from_slice(&value.to_le_bytes());
        }
        fn push_u64(buf: &mut Vec<u8>, value: u64) {
            buf.extend_from_slice(&value.to_le_bytes());
        }
        fn push_str(buf: &mut Vec<u8>, value: &str) {
            push_u64(buf, value.len() as u64);
            buf.extend_from_slice(value.as_bytes());
        }
        let mut buf = Vec::new();
        buf.extend_from_slice(b"GGUF");
        push_u32(&mut buf, 3);
        push_u64(&mut buf, 1);
        push_u64(&mut buf, 2);
        push_str(&mut buf, "general.architecture");
        push_u32(&mut buf, 8);
        push_str(&mut buf, "qwen2");
        push_str(&mut buf, "general.parameter_count");
        push_u32(&mut buf, 10);
        push_u64(&mut buf, 8_000_000_000);
        push_str(&mut buf, "token_embd.weight");
        push_u32(&mut buf, 2);
        push_u64(&mut buf, 4096);
        push_u64(&mut buf, 151936);
        push_u32(&mut buf, 8);
        push_u64(&mut buf, 0);
        let path = std::env::temp_dir().join(format!("aico-valid-{}.gguf", uuid::Uuid::new_v4().simple()));
        std::fs::write(&path, buf).unwrap();
        let meta = read_gguf_meta(&path.to_string_lossy());
        assert_eq!(meta.architecture, "qwen2");
        assert_eq!(meta.parameters, "8.0B");
        assert_eq!(meta.quantization, "Q8_0");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn filename_fallback_parses_params_and_quant() {
        assert_eq!(extract_parameters_from_name("Qwen3-8B-IQ4_XS"), "8B");
        assert_eq!(extract_quant_from_name("Qwen3-8B-IQ4_XS"), "IQ4_XS");
        assert_eq!(extract_parameters_from_name("模型-32.5B"), "32.5B");
        assert_eq!(extract_quant_from_name("无量化标记"), "");
    }
}
