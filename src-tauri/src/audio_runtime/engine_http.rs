//! Breeze-TTS HTTP 调用：手动拼 multipart（避免新增 Rust 依赖）、流式 PCM 边收边写 WAV，
//! 以及参考音频导入与音色保存。所有请求只发往 127.0.0.1 上由 Aico 托管的引擎。

use std::fs::{self, File};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};

const DEFAULT_SAMPLE_RATE: u32 = 24_000;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioGenerateParams {
    pub mode: String,
    pub text: String,
    pub instruction: Option<String>,
    pub ref_audio: Option<String>,
    pub ref_text: Option<String>,
    pub voice_id: Option<String>,
    pub cfg_scale: Option<f32>,
    pub seed: Option<i64>,
    pub temperature: Option<f32>,
    pub top_k: Option<i32>,
    pub top_p: Option<f32>,
    pub repetition_penalty: Option<f32>,
    pub split_chars: Option<i32>,
    pub request_id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioConvertParams {
    pub source: String,
    pub ref_audio: Option<String>,
    pub ref_text: Option<String>,
    pub voice_id: Option<String>,
    pub text: Option<String>,
    pub cfg_scale: Option<f32>,
    pub seed: Option<i64>,
    pub temperature: Option<f32>,
    pub top_k: Option<i32>,
    pub keep_acoustic: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioGenerationResult {
    pub cancelled: bool,
    pub output_path: Option<String>,
    pub duration_sec: f64,
    pub sample_rate: u32,
    pub mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AudioVoice {
    pub id: String,
    #[serde(default)]
    pub frames: Option<u32>,
    #[serde(default)]
    pub seconds: Option<f64>,
    #[serde(default, alias = "encode_ms")]
    pub encode_ms: Option<u64>,
    #[serde(default)]
    pub saved: Option<bool>,
    #[serde(default, alias = "ref_text")]
    pub ref_text: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
    #[serde(default)]
    pub reference_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioImportedReference {
    pub path: String,
    pub name: String,
    pub duration_sec: f64,
    pub sample_rate: u32,
    pub channels: u32,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WavInfo {
    pub(crate) sample_rate: u32,
    pub(crate) channels: u32,
    pub(crate) bits: u16,
    pub(crate) data_bytes: u64,
}

fn base(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

fn normalize_mode(mode: &str) -> &'static str {
    match mode.trim() {
        "clone" => "clone",
        "direction" => "direction",
        _ => "design",
    }
}

pub(crate) fn valid_voice_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    name.len() <= 64
        && (first.is_ascii_alphanumeric() || first == '_' || first == '-')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
}

pub fn import_reference(
    data_dir: &Path,
    source: &str,
) -> Result<AudioImportedReference, String> {
    let source = source.trim().trim_matches('"');
    if source.is_empty() {
        return Err("请选择参考音频".into());
    }
    let path = Path::new(source);
    if !path.is_file() {
        return Err("参考音频文件不存在".into());
    }
    let extension = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let is_wav = extension == "wav";
    let imports = data_dir.join("audio").join("imports");
    fs::create_dir_all(&imports).map_err(|error| format!("创建参考音频目录失败：{error}"))?;
    let dest = imports.join(format!("{}.wav", uuid::Uuid::new_v4()));
    let bytes = if is_wav {
        let bytes = fs::read(path).map_err(|error| format!("读取参考音频失败：{error}"))?;
        fs::write(&dest, &bytes).map_err(|error| format!("保存参考音频失败：{error}"))?;
        bytes
    } else {
        transcode_to_wav(data_dir, path, &dest)?;
        fs::read(&dest).map_err(|error| format!("读取转换后的音频失败：{error}"))?
    };
    let info = wav_info(&bytes).map_err(|error| {
        let _ = fs::remove_file(&dest);
        error
    })?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "参考音频.wav".into());
    let frame_bytes = info.sample_rate as f64
        * info.channels as f64
        * (info.bits as f64 / 8.0).max(1.0);
    Ok(AudioImportedReference {
        path: dest.to_string_lossy().to_string(),
        name,
        duration_sec: if frame_bytes > 0.0 {
            info.data_bytes as f64 / frame_bytes
        } else {
            0.0
        },
        sample_rate: info.sample_rate,
        channels: info.channels,
        size_bytes: bytes.len() as u64,
    })
}

/// Cuts a segment out of a video (or any ffmpeg-readable file) and imports it as
/// a 24 kHz mono WAV reference. The video track is dropped.
pub fn extract_reference(
    data_dir: &Path,
    source: &str,
    start_sec: f64,
    end_sec: f64,
    display_name: Option<&str>,
) -> Result<AudioImportedReference, String> {
    let source = source.trim().trim_matches('"');
    if source.is_empty() {
        return Err("请选择媒体文件".into());
    }
    let path = Path::new(source);
    if !path.is_file() {
        return Err("媒体文件不存在".into());
    }
    let start = start_sec.max(0.0);
    if !start.is_finite() || !end_sec.is_finite() || end_sec - start < 0.2 {
        return Err("截取区间无效".into());
    }
    let ffmpeg = find_ffmpeg(data_dir).ok_or_else(|| {
        "没有找到 ffmpeg，无法截取音频。请安装 ffmpeg，或改用 WAV 音频。".to_string()
    })?;
    let imports = data_dir.join("audio").join("imports");
    fs::create_dir_all(&imports).map_err(|error| format!("创建参考音频目录失败：{error}"))?;
    let dest = imports.join(format!("{}.wav", uuid::Uuid::new_v4()));
    let mut command = Command::new(&ffmpeg);
    command
        .arg("-y")
        .arg("-v")
        .arg("error")
        .arg("-ss")
        .arg(format!("{start:.3}"))
        .arg("-i")
        .arg(path)
        .arg("-t")
        .arg(format!("{:.3}", end_sec - start))
        .arg("-vn")
        .arg("-ac")
        .arg("1")
        .arg("-ar")
        .arg("24000")
        .arg("-c:a")
        .arg("pcm_s16le")
        .arg(&dest)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let output = command
        .output()
        .map_err(|error| format!("启动 ffmpeg 失败：{error}"))?;
    if !output.status.success() {
        let _ = fs::remove_file(&dest);
        let detail = String::from_utf8_lossy(&output.stderr);
        let detail = detail.trim();
        return Err(if detail.is_empty() {
            "音频截取失败，请换一个文件或先转成 WAV".to_string()
        } else {
            format!(
                "音频截取失败：{}",
                detail.chars().take(240).collect::<String>()
            )
        });
    }
    let bytes = fs::read(&dest).map_err(|error| format!("读取截取音频失败：{error}"))?;
    let info = wav_info(&bytes).map_err(|error| {
        let _ = fs::remove_file(&dest);
        error
    })?;
    let frame_bytes = info.sample_rate as f64
        * info.channels as f64
        * (info.bits as f64 / 8.0).max(1.0);
    let stem = path
        .file_stem()
        .map(|value| value.to_string_lossy().trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "音频片段".into());
    let name = display_name
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{} · 片段", stem.chars().take(80).collect::<String>()));
    Ok(AudioImportedReference {
        path: dest.to_string_lossy().to_string(),
        name,
        duration_sec: if frame_bytes > 0.0 {
            info.data_bytes as f64 / frame_bytes
        } else {
            0.0
        },
        sample_rate: info.sample_rate,
        channels: info.channels,
        size_bytes: bytes.len() as u64,
    })
}

/// Common input formats are decoded to 24 kHz mono PCM WAV before reaching the
/// engine, so the upload UI can accept music files without changing the API.
fn transcode_to_wav(data_dir: &Path, source: &Path, dest: &Path) -> Result<(), String> {
    let ffmpeg = find_ffmpeg(data_dir).ok_or_else(|| {
        "没有找到 ffmpeg，无法解码 MP3/FLAC 等格式。请安装 ffmpeg，或改用 WAV 音频。".to_string()
    })?;
    let mut command = Command::new(&ffmpeg);
    command
        .arg("-y")
        .arg("-v")
        .arg("error")
        .arg("-i")
        .arg(source)
        .arg("-vn")
        .arg("-ac")
        .arg("1")
        .arg("-ar")
        .arg("24000")
        .arg("-c:a")
        .arg("pcm_s16le")
        .arg(dest)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let output = command
        .output()
        .map_err(|error| format!("启动 ffmpeg 失败：{error}"))?;
    if !output.status.success() {
        let _ = fs::remove_file(dest);
        let detail = String::from_utf8_lossy(&output.stderr);
        let detail = detail.trim();
        return Err(if detail.is_empty() {
            "音频解码失败，请换一个文件或先转成 WAV".to_string()
        } else {
            format!("音频解码失败：{}", detail.chars().take(240).collect::<String>())
        });
    }
    Ok(())
}

fn find_ffmpeg(data_dir: &Path) -> Option<PathBuf> {
    let mut candidates = vec![
        data_dir.join("tools").join("ffmpeg").join(if cfg!(windows) {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        }),
        data_dir.join("ffmpeg").join(if cfg!(windows) {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        }),
    ];
    if cfg!(windows) {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let base = PathBuf::from(local);
            candidates.push(base.join("Aico Clip").join("ffmpeg.exe"));
            candidates.push(base.join("Programs").join("Aico Clip").join("ffmpeg.exe"));
        }
    }
    for path in candidates {
        if path.is_file() {
            return Some(path);
        }
    }
    let mut probe = Command::new("ffmpeg");
    probe
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    probe.creation_flags(0x0800_0000);
    let status = probe.status().ok()?;
    status.success().then(|| PathBuf::from("ffmpeg"))
}

pub async fn list_voices(port: u16) -> Result<Vec<AudioVoice>, String> {
    let response = client()
        .get(format!("{}/v1/voices", base(port)))
        .send()
        .await
        .map_err(|error| format!("连接声音引擎失败：{error}"))?;
    if !response.status().is_success() {
        return Err(http_error(response).await);
    }
    response
        .json::<Vec<AudioVoice>>()
        .await
        .map_err(|error| format!("解析音色列表失败：{error}"))
}

pub async fn save_voice(
    port: u16,
    name: &str,
    ref_audio: &str,
    ref_text: &str,
    description: Option<&str>,
) -> Result<AudioVoice, String> {
    let name = name.trim();
    if !valid_voice_name(name) {
        return Err("音色名称只允许字母、数字、- 和 _，最多 64 个字符".into());
    }
    let ref_text = ref_text.trim();
    if ref_text.is_empty() {
        return Err("参考台词不能为空".into());
    }
    let bytes = fs::read(ref_audio).map_err(|error| format!("读取参考音频失败：{error}"))?;
    wav_info(&bytes)?;
    let mut form = MultipartForm::new();
    form.text("name", name);
    form.text("ref_text", ref_text);
    if let Some(description) = description.map(str::trim).filter(|value| !value.is_empty()) {
        form.text("description", description);
    }
    form.file("ref_audio", "reference.wav", "audio/wav", &bytes);
    let response = client()
        .post(format!("{}/v1/voices", base(port)))
        .header(reqwest::header::CONTENT_TYPE, form.content_type())
        .body(form.finish())
        .send()
        .await
        .map_err(|error| format!("连接声音引擎失败：{error}"))?;
    if !response.status().is_success() {
        return Err(http_error(response).await);
    }
    response
        .json::<AudioVoice>()
        .await
        .map_err(|error| format!("解析音色信息失败：{error}"))
}

pub async fn update_voice(
    port: u16,
    id: &str,
    description: Option<&str>,
    metadata: Option<serde_json::Value>,
) -> Result<AudioVoice, String> {
    if !valid_voice_name(id) {
        return Err("音色名称无效".into());
    }
    let value = match description.map(str::trim).filter(|text| !text.is_empty()) {
        Some(text) => serde_json::Value::String(text.to_string()),
        None => serde_json::Value::Null,
    };
    let mut body = serde_json::Map::new();
    body.insert("description".into(), value);
    if let Some(metadata) = metadata {
        body.insert("metadata".into(), metadata);
    }
    let response = client()
        .patch(format!("{}/v1/voices/{}", base(port), id))
        .json(&serde_json::Value::Object(body))
        .send()
        .await
        .map_err(|error| format!("连接声音引擎失败：{error}"))?;
    if !response.status().is_success() {
        return Err(http_error(response).await);
    }
    response
        .json::<AudioVoice>()
        .await
        .map_err(|error| format!("解析音色信息失败：{error}"))
}

pub async fn delete_voice(port: u16, id: &str) -> Result<(), String> {
    if !valid_voice_name(id) {
        return Err("音色名称无效".into());
    }
    let response = client()
        .delete(format!("{}/v1/voices/{}", base(port), id))
        .send()
        .await
        .map_err(|error| format!("连接声音引擎失败：{error}"))?;
    if !response.status().is_success() {
        return Err(http_error(response).await);
    }
    Ok(())
}

pub async fn generate<F>(
    params: &AudioGenerateParams,
    port: u16,
    output_dir: &Path,
    cancel: &AtomicBool,
    mut on_chunk: F,
) -> Result<AudioGenerationResult, String>
where
    F: FnMut(&[u8], u32, f64),
{
    let mode = normalize_mode(&params.mode);
    let text = params.text.trim();
    if text.is_empty() {
        return Err("请输入朗读文本".into());
    }
    let reference = params
        .ref_audio
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let voice_id = params
        .voice_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if mode != "design" && reference.is_none() && voice_id.is_none() {
        return Err("请上传参考音频或选择已保存音色".into());
    }
    let ref_text = params.ref_text.as_deref().unwrap_or("").trim().to_string();
    let ref_bytes = if mode != "design" && voice_id.is_none() {
        let Some(path) = reference else {
            return Err("请上传参考音频".into());
        };
        if ref_text.is_empty() {
            return Err("请填写参考台词".into());
        }
        let bytes = fs::read(path).map_err(|error| format!("读取参考音频失败：{error}"))?;
        wav_info(&bytes)?;
        Some(bytes)
    } else {
        None
    };

    let mut form = MultipartForm::new();
    form.text("text", text);
    if let Some(instruction) = params
        .instruction
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        form.text("instruction", instruction);
    }
    if mode != "design" {
        if let Some(id) = voice_id {
            form.text("voice_id", id);
        } else if let Some(bytes) = ref_bytes.as_ref() {
            form.text("ref_text", &ref_text);
            form.file("ref_audio", "reference.wav", "audio/wav", bytes);
        }
    }    if let Some(value) = params.cfg_scale {
        if value > 0.0 {
            form.text("cfg_scale", &value.to_string());
        }
    }
    if let Some(value) = params.seed {
        form.text("seed", &value.to_string());
    }
    if let Some(value) = params.temperature {
        if value > 0.0 {
            form.text("temperature", &value.to_string());
        }
    }
    if let Some(value) = params.top_k {
        if value > 0 {
            form.text("top_k", &value.to_string());
        }
    }
    if let Some(value) = params.top_p {
        if value > 0.0 {
            form.text("top_p", &value.to_string());
        }
    }
    if let Some(value) = params.repetition_penalty {
        if value > 0.0 {
            form.text("repetition_penalty", &value.to_string());
        }
    }
    if let Some(value) = params.split_chars {
        form.text("split_chars", &value.to_string());
    }

    fs::create_dir_all(output_dir)
        .map_err(|error| format!("创建作品目录失败：{error}"))?;
    let path = next_output_path(output_dir, mode);
    let mut file = File::create(&path).map_err(|error| format!("创建作品文件失败：{error}"))?;
    file.write_all(&[0u8; 44])
        .map_err(|error| format!("写入作品失败：{error}"))?;

    let response = match client()
        .post(format!("{}/v1/audio/speech", base(port)))
        .header(reqwest::header::CONTENT_TYPE, form.content_type())
        .body(form.finish())
        .send()
        .await
    {
        Ok(response) => response,
        Err(error) => {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(format!("连接声音引擎失败：{error}"));
        }
    };
    if !response.status().is_success() {
        let message = http_error(response).await;
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(message);
    }
    let sample_rate = response
        .headers()
        .get("X-Sample-Rate")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(DEFAULT_SAMPLE_RATE)
        .max(1);

    let mut stream = response.bytes_stream();
    let mut leftover: Vec<u8> = Vec::new();
    let mut data_len: u64 = 0;
    let mut cancelled = false;
    let mut stream_error: Option<String> = None;
    loop {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        let next = tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(200)) => continue,
            item = stream.next() => item,
        };
        let Some(item) = next else {
            break;
        };
        match item {
            Ok(chunk) => {
                leftover.extend_from_slice(&chunk);
                let usable = leftover.len() & !1;
                if usable == 0 {
                    continue;
                }
                let pcm: Vec<u8> = leftover.drain(..usable).collect();
                if let Err(error) = file.write_all(&pcm) {
                    stream_error = Some(format!("写入作品失败：{error}"));
                    break;
                }
                data_len += pcm.len() as u64;
                let seconds = data_len as f64 / 2.0 / sample_rate as f64;
                on_chunk(&pcm, sample_rate, seconds);
            }
            Err(error) => {
                stream_error = Some(format!("读取音频流失败：{error}"));
                break;
            }
        }
    }

    if let Some(message) = stream_error {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(message);
    }
    let duration = data_len as f64 / 2.0 / sample_rate as f64;
    if cancelled {
        drop(file);
        let _ = fs::remove_file(&path);
        return Ok(AudioGenerationResult {
            cancelled: true,
            output_path: None,
            duration_sec: duration,
            sample_rate,
            mode: mode.into(),
        });
    }
    if data_len == 0 {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err("声音引擎没有返回音频".into());
    }
    let data_len = data_len.min(u32::MAX as u64) as u32;
    if let Err(error) = file
        .seek(SeekFrom::Start(0))
        .and_then(|_| file.write_all(&wav_header(data_len, sample_rate)))
        .and_then(|_| file.flush())
    {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(format!("保存作品失败：{error}"));
    }
    drop(file);
    Ok(AudioGenerationResult {
        cancelled: false,
        output_path: Some(path.to_string_lossy().to_string()),
        duration_sec: duration,
        sample_rate,
        mode: mode.into(),
    })
}

pub async fn convert(
    params: &AudioConvertParams,
    port: u16,
    output_dir: &Path,
    cancel: &AtomicBool,
) -> Result<AudioGenerationResult, String> {
    let source = params.source.trim();
    if source.is_empty() {
        return Err("请选择原音频".into());
    }
    let source_bytes =
        fs::read(source).map_err(|error| format!("读取原音频失败：{error}"))?;
    wav_info(&source_bytes)?;

    let voice_id = params
        .voice_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let mut ref_bytes: Option<Vec<u8>> = None;
    let mut ref_text = String::new();
    if voice_id.is_none() {
        let reference = params
            .ref_audio
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or("请选择目标音色或上传参考音频")?;
        ref_text = params.ref_text.as_deref().unwrap_or("").trim().to_string();
        if ref_text.is_empty() {
            return Err("请填写参考台词".into());
        }
        let bytes =
            fs::read(reference).map_err(|error| format!("读取参考音频失败：{error}"))?;
        wav_info(&bytes)?;
        ref_bytes = Some(bytes);
    }

    let mut form = MultipartForm::new();
    form.file("source", "source.wav", "audio/wav", &source_bytes);
    if let Some(id) = voice_id {
        form.text("voice_id", id);
    } else if let Some(bytes) = ref_bytes.as_ref() {
        form.text("ref_text", &ref_text);
        form.file("ref_audio", "reference.wav", "audio/wav", bytes);
    }
    if let Some(text) = params
        .text
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        form.text("text", text);
    }
    if let Some(value) = params.cfg_scale {
        if value > 0.0 {
            form.text("cfg_scale", &value.to_string());
        }
    }
    if let Some(value) = params.seed {
        form.text("seed", &value.to_string());
    }
    if let Some(value) = params.temperature {
        if value > 0.0 {
            form.text("temperature", &value.to_string());
        }
    }
    if let Some(value) = params.top_k {
        if value > 0 {
            form.text("top_k", &value.to_string());
        }
    }
    if let Some(value) = params.keep_acoustic {
        form.text("keep_acoustic", &value.to_string());
    }

    let request = client()
        .post(format!("{}/v1/audio/convert", base(port)))
        .header(reqwest::header::CONTENT_TYPE, form.content_type())
        .body(form.finish());
    let response = tokio::select! {
        _ = wait_cancel(cancel) => {
            return Ok(cancelled_result("convert", 0.0, DEFAULT_SAMPLE_RATE));
        }
        result = request.send() => match result {
            Ok(response) => response,
            Err(error) => return Err(format!("连接声音引擎失败：{error}")),
        },
    };
    if !response.status().is_success() {
        return Err(http_error(response).await);
    }
    let sample_rate = response
        .headers()
        .get("X-Sample-Rate")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(DEFAULT_SAMPLE_RATE)
        .max(1);
    let bytes = tokio::select! {
        _ = wait_cancel(cancel) => {
            return Ok(cancelled_result("convert", 0.0, sample_rate));
        }
        result = response.bytes() => match result {
            Ok(bytes) => bytes,
            Err(error) => return Err(format!("读取音频失败：{error}")),
        },
    };
    let data_len = bytes.len() - (bytes.len() % 2);
    if data_len == 0 {
        return Err("声音引擎没有返回音频".into());
    }
    fs::create_dir_all(output_dir).map_err(|error| format!("创建作品目录失败：{error}"))?;
    let path = next_output_path(output_dir, "convert");
    write_pcm_wav(&path, &bytes[..data_len], sample_rate)?;
    let duration = data_len as f64 / 2.0 / sample_rate as f64;
    Ok(AudioGenerationResult {
        cancelled: false,
        output_path: Some(path.to_string_lossy().to_string()),
        duration_sec: duration,
        sample_rate,
        mode: "convert".into(),
    })
}

async fn wait_cancel(cancel: &AtomicBool) {
    while !cancel.load(Ordering::Relaxed) {
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

fn cancelled_result(mode: &str, duration_sec: f64, sample_rate: u32) -> AudioGenerationResult {
    AudioGenerationResult {
        cancelled: true,
        output_path: None,
        duration_sec,
        sample_rate,
        mode: mode.into(),
    }
}

fn next_output_path(output_dir: &Path, mode: &str) -> PathBuf {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    output_dir.join(format!("{mode}-{stamp}-{}.wav", &suffix[..6]))
}

fn write_pcm_wav(path: &Path, data: &[u8], sample_rate: u32) -> Result<(), String> {
    let mut file =
        File::create(path).map_err(|error| format!("创建作品文件失败：{error}"))?;
    file.write_all(&wav_header(data.len() as u32, sample_rate))
        .map_err(|error| format!("保存作品失败：{error}"))?;
    file.write_all(data)
        .map_err(|error| format!("保存作品失败：{error}"))?;
    file.flush()
        .map_err(|error| format!("保存作品失败：{error}"))
}

async fn http_error(response: reqwest::Response) -> String {
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if status.as_u16() == 409 {
        return "引擎正在处理另一段声音，请稍候再试".into();
    }
    let message = serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|value| {
            let error = value.get("error")?;
            if let Some(text) = error.as_str() {
                Some(text.to_string())
            } else {
                error
                    .get("message")
                    .and_then(|message| message.as_str())
                    .map(str::to_string)
            }
        })
        .unwrap_or_else(|| body.trim().chars().take(300).collect());
    if message.is_empty() {
        format!("声音引擎返回 {status}")
    } else {
        format!("声音引擎返回 {status}：{message}")
    }
}

fn wav_info(bytes: &[u8]) -> Result<WavInfo, String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("不是有效的 WAV 文件".into());
    }
    let mut offset = 12usize;
    let mut format = None;
    let mut data_bytes = None;
    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;
        let body = offset + 8;
        if id == b"fmt " && size >= 16 && body + 16 <= bytes.len() {
            let channels = u16::from_le_bytes([bytes[body + 2], bytes[body + 3]]) as u32;
            let sample_rate = u32::from_le_bytes([
                bytes[body + 4],
                bytes[body + 5],
                bytes[body + 6],
                bytes[body + 7],
            ]);
            let bits = u16::from_le_bytes([bytes[body + 14], bytes[body + 15]]);
            format = Some((sample_rate, channels, bits));
        } else if id == b"data" {
            data_bytes = Some(size.min(bytes.len().saturating_sub(body)) as u64);
        }
        let advance = size.saturating_add(size & 1);
        if advance == 0 {
            break;
        }
        offset = body.saturating_add(advance);
    }
    let (sample_rate, channels, bits) = format.ok_or("WAV 缺少 fmt 信息")?;
    if sample_rate == 0 || channels == 0 || bits == 0 {
        return Err("WAV 采样信息无效".into());
    }
    Ok(WavInfo {
        sample_rate,
        channels,
        bits,
        data_bytes: data_bytes.unwrap_or(0),
    })
}

pub(crate) fn wav_header(data_len: u32, sample_rate: u32) -> [u8; 44] {
    let byte_rate = sample_rate * 2;
    let mut header = [0u8; 44];
    header[0..4].copy_from_slice(b"RIFF");
    header[4..8].copy_from_slice(&(36u32.saturating_add(data_len)).to_le_bytes());
    header[8..12].copy_from_slice(b"WAVE");
    header[12..16].copy_from_slice(b"fmt ");
    header[16..20].copy_from_slice(&16u32.to_le_bytes());
    header[20..22].copy_from_slice(&1u16.to_le_bytes());
    header[22..24].copy_from_slice(&1u16.to_le_bytes());
    header[24..28].copy_from_slice(&sample_rate.to_le_bytes());
    header[28..32].copy_from_slice(&byte_rate.to_le_bytes());
    header[32..34].copy_from_slice(&2u16.to_le_bytes());
    header[34..36].copy_from_slice(&16u16.to_le_bytes());
    header[36..40].copy_from_slice(b"data");
    header[40..44].copy_from_slice(&data_len.to_le_bytes());
    header
}

struct MultipartForm {
    boundary: String,
    body: Vec<u8>,
}

impl MultipartForm {
    fn new() -> Self {
        Self {
            boundary: format!("----aico{}", uuid::Uuid::new_v4().simple()),
            body: Vec::new(),
        }
    }

    fn text(&mut self, name: &str, value: &str) {
        self.body.extend_from_slice(
            format!(
                "--{}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n",
                self.boundary
            )
            .as_bytes(),
        );
        self.body.extend_from_slice(value.as_bytes());
        self.body.extend_from_slice(b"\r\n");
    }

    fn file(&mut self, name: &str, filename: &str, content_type: &str, bytes: &[u8]) {
        self.body.extend_from_slice(
            format!(
                "--{}\r\nContent-Disposition: form-data; name=\"{name}\"; filename=\"{filename}\"\r\nContent-Type: {content_type}\r\n\r\n",
                self.boundary
            )
            .as_bytes(),
        );
        self.body.extend_from_slice(bytes);
        self.body.extend_from_slice(b"\r\n");
    }

    fn content_type(&self) -> String {
        format!("multipart/form-data; boundary={}", self.boundary)
    }

    fn finish(mut self) -> Vec<u8> {
        self.body
            .extend_from_slice(format!("--{}--\r\n", self.boundary).as_bytes());
        self.body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav_bytes(data_len: usize) -> Vec<u8> {
        let header = wav_header(data_len as u32, 24_000);
        let mut bytes = header.to_vec();
        bytes.extend(std::iter::repeat(0u8).take(data_len));
        bytes
    }

    #[test]
    fn parses_wav_header() {
        let info = wav_info(&wav_bytes(4800)).unwrap();
        assert_eq!(info.sample_rate, 24_000);
        assert_eq!(info.channels, 1);
        assert_eq!(info.bits, 16);
        assert_eq!(info.data_bytes, 4800);
    }

    #[test]
    fn rejects_non_wav() {
        assert!(wav_info(b"hello world").is_err());
    }

    #[test]
    fn rejects_invalid_extract_range() {
        let root = std::env::temp_dir().join(format!(
            "aico-audio-extract-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let source = root.join("clip.mp4");
        fs::write(&source, b"not a real video").unwrap();
        let error = extract_reference(&root, source.to_string_lossy().as_ref(), 5.0, 4.0, None)
            .unwrap_err();
        assert!(error.contains("区间"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn validates_voice_names() {
        assert!(valid_voice_name("harbour_01"));
        assert!(valid_voice_name("a-b"));
        assert!(!valid_voice_name(""));
        assert!(!valid_voice_name("中文"));
        assert!(!valid_voice_name("a b"));
        assert!(!valid_voice_name(&"a".repeat(65)));
    }

    #[test]
    fn builds_multipart_body() {
        let mut form = MultipartForm::new();
        form.text("name", "harbour");
        form.file("ref_audio", "reference.wav", "audio/wav", b"RIFF");
        let content_type = form.content_type();
        let body = form.finish();
        let text = String::from_utf8_lossy(&body);
        assert!(content_type.starts_with("multipart/form-data; boundary="));
        assert!(text.contains("name=\"name\""));
        assert!(text.contains("filename=\"reference.wav\""));
        assert!(text.ends_with("--\r\n"));
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "需要真实 Breeze-TTS 引擎与约 4 GB 显存"]
    async fn real_generation_and_voice_clone() {
        let engine = match std::env::var("AICO_AUDIO_SMOKE_DIR") {
            Ok(value) if !value.trim().is_empty() => value,
            _ => return,
        };
        let data = std::env::temp_dir().join(format!(
            "aico-audio-gen-{}",
            uuid::Uuid::new_v4()
        ));
        let manager = crate::audio_runtime::process::AudioLocalManager::default();
        let started = manager.start(&engine, 8639, "", &data).expect("启动");
        assert_eq!(started.state, "starting");
        let deadline = std::time::Instant::now() + Duration::from_secs(150);
        while manager.status().state != "running" {
            if manager.status().state == "error" {
                let error = manager.status().error.unwrap_or_default();
                let _ = manager.stop();
                panic!("引擎启动失败：{error}");
            }
            if std::time::Instant::now() > deadline {
                let _ = manager.stop();
                panic!("引擎启动超时");
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }

        let outputs = data.join("audio").join("outputs");
        let mut chunks = 0usize;
        let design = AudioGenerateParams {
            mode: "design".into(),
            text: "Welcome aboard. Your journey begins now.".into(),
            instruction: Some("A warm, calm narrator with a clear delivery.".into()),
            cfg_scale: Some(1.0),
            seed: Some(42),
            ..Default::default()
        };
        let first = generate(&design, 8639, &outputs, &AtomicBool::new(false), |_, _, _| {
            chunks += 1;
        })
        .await
        .expect("生成失败");
        assert!(!first.cancelled);
        let output = first.output_path.expect("缺少输出文件");
        let size = fs::metadata(&output).unwrap().len();
        assert!(size > 44, "输出为空");
        assert!(first.duration_sec > 0.3, "音频过短");
        assert!(chunks > 0, "没有流式分片");

        let voice = save_voice(
            8639,
            "aico_smoke",
            &output,
            "Welcome aboard. Your journey begins now.",
            Some("smoke test"),
        )
        .await
        .expect("保存音色失败");
        assert_eq!(voice.id, "aico_smoke");
        let voices = list_voices(8639).await.expect("音色列表失败");
        assert!(voices.iter().any(|item| item.id == "aico_smoke"));

        let clone = AudioGenerateParams {
            mode: "clone".into(),
            text: "It is good to hear your voice again.".into(),
            voice_id: Some("aico_smoke".into()),
            cfg_scale: Some(1.0),
            seed: Some(7),
            ..Default::default()
        };
        let second = generate(&clone, 8639, &outputs, &AtomicBool::new(false), |_, _, _| {})
            .await
            .expect("克隆生成失败");
        assert!(second.output_path.is_some());
        assert!(second.duration_sec > 0.3);

        let convert_params = AudioConvertParams {
            source: second.output_path.clone().expect("缺少克隆输出"),
            voice_id: Some("aico_smoke".into()),
            text: Some("It is good to hear your voice again.".into()),
            cfg_scale: Some(1.0),
            seed: Some(11),
            keep_acoustic: Some(0),
            ..Default::default()
        };
        let converted = convert(
            &convert_params,
            8639,
            &outputs,
            &AtomicBool::new(false),
        )
        .await
        .expect("声音变换失败");
        assert_eq!(converted.mode, "convert");
        assert!(converted.output_path.is_some());
        assert!(converted.duration_sec > 0.3);

        let updated = update_voice(8639, "aico_smoke", Some("updated by smoke"), None)
            .await
            .expect("更新描述失败");
        assert_eq!(updated.description.as_deref(), Some("updated by smoke"));

        let files = crate::audio_runtime::outputs::list_outputs(&data).expect("作品列表失败");
        assert!(files.len() >= 3, "作品数量不足：{}", files.len());

        delete_voice(8639, "aico_smoke").await.expect("删除音色失败");
        let remaining = list_voices(8639).await.expect("音色列表失败");
        assert!(!remaining.iter().any(|item| item.id == "aico_smoke"));

        let stopped = manager.stop().expect("停止");
        assert_eq!(stopped.state, "stopped");
        let _ = fs::remove_dir_all(&data);
    }
}
