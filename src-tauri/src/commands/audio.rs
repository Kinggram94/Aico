use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;

use base64::Engine as _;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::audio_runtime::engine_http::{
    self, AudioConvertParams, AudioGenerateParams, AudioGenerationResult,
    AudioImportedReference, AudioVoice,
};
use crate::audio_runtime::outputs::{self, AudioOutputFile};
use crate::audio_runtime::probe::{self, AudioEngineProbe};
use crate::audio_runtime::process::{AudioEngineStatus, AudioState};
use crate::audio_runtime::AudioGenerationState;
use crate::models::{now_ms, AudioLocalSettings};
use crate::state::AppState;
use crate::vram::TaskClass;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AudioChunkPayload {
    pcm: String,
    sample_rate: u32,
    seconds: f64,
    request_id: Option<String>,
}

fn app_state(app: &AppHandle) -> Result<tauri::State<'_, AppState>, String> {
    app.try_state::<AppState>()
        .ok_or_else(|| "应用状态未初始化".to_string())
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app_state(app).map(|state| state.inner.data_dir.clone())
}

fn audio_settings(app: &AppHandle) -> Result<AudioLocalSettings, String> {
    app_state(app).map(|state| state.inner.settings.public().audio)
}

fn running_port(audio: &AudioState) -> Result<u16, String> {
    let status = audio.0.status();
    if status.state != "running" {
        return Err("声音引擎未运行，请先启动".into());
    }
    Ok(status.port)
}

fn voice_ref_path(data_dir: &Path, id: &str) -> Option<PathBuf> {
    let path = data_dir
        .join("audio")
        .join("voices")
        .join(format!("{id}.wav"));
    path.is_file().then_some(path)
}

fn attach_reference_path(voice: &mut AudioVoice, data_dir: &Path) {
    if !engine_http::valid_voice_name(&voice.id) {
        return;
    }
    voice.reference_path = voice_ref_path(data_dir, &voice.id)
        .map(|path| path.to_string_lossy().to_string());
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioVoiceExport {
    pub breeze_path: String,
    wav_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioVoiceImport {
    pub id: String,
    pub wav: bool,
    pub requires_restart: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioCacheInfo {
    pub imports_bytes: u64,
    pub imports_count: u64,
    pub outputs_bytes: u64,
    pub outputs_count: u64,
    pub voices_bytes: u64,
    pub voices_count: u64,
    pub logs_bytes: u64,
    pub logs_count: u64,
}

#[cfg(windows)]
fn hidden_command(program: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new(program);
    command.creation_flags(0x0800_0000);
    command
}

#[cfg(not(windows))]
fn hidden_command(program: &str) -> Command {
    Command::new(program)
}

fn listening_pid(port: u16) -> Option<u32> {
    let mut command = hidden_command("netstat");
    command
        .args(["-ano", "-p", "tcp"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let output = command.output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let suffix = format!(":{port}");
    for line in text.lines() {
        let columns: Vec<&str> = line.split_whitespace().collect();
        if columns.len() >= 5
            && columns[0].eq_ignore_ascii_case("TCP")
            && columns[1].ends_with(&suffix)
            && columns[3].eq_ignore_ascii_case("LISTENING")
        {
            if let Ok(pid) = columns[4].parse::<u32>() {
                return Some(pid);
            }
        }
    }
    None
}

fn process_name(pid: u32) -> Option<String> {
    let mut command = hidden_command("tasklist");
    command
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let output = command.output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().find(|line| line.starts_with('"'))?;
    let name = line.split('"').nth(1)?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

#[tauri::command]
pub fn audio_kill_port_owner(app: AppHandle) -> Result<String, String> {
    let port = audio_settings(&app)?.port;
    let pid = listening_pid(port)
        .ok_or_else(|| format!("端口 {port} 当前没有监听进程，可以直接重新启动"))?;
    let name = process_name(pid).unwrap_or_default();
    if !name.eq_ignore_ascii_case("breeze-server.exe") {
        return Err(format!(
            "端口 {port} 被{}占用，请在设置中更换端口或结束该程序",
            if name.is_empty() {
                "其他进程".to_string()
            } else {
                format!(" {name} ")
            }
        ));
    }
    let mut command = hidden_command("taskkill");
    command
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let _ = command.status();
    Ok(format!("已结束旧声音引擎（PID {pid}）"))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioCacheCleanResult {
    pub removed: u64,
    pub freed_bytes: u64,
}

fn dir_stats(dir: &Path, extension: Option<&str>) -> (u64, u64) {
    let mut bytes = 0u64;
    let mut count = 0u64;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if !meta.is_file() {
                continue;
            }
            bytes = bytes.saturating_add(meta.len());
            let matches = extension.map_or(true, |wanted| {
                entry
                    .path()
                    .extension()
                    .map(|ext| ext.to_string_lossy().eq_ignore_ascii_case(wanted))
                    .unwrap_or(false)
            });
            if matches {
                count += 1;
            }
        }
    }
    (bytes, count)
}

#[tauri::command]
pub fn audio_cache_info(app: AppHandle) -> Result<AudioCacheInfo, String> {
    let audio_dir = data_dir(&app)?.join("audio");
    let (imports_bytes, imports_count) = dir_stats(&audio_dir.join("imports"), None);
    let (outputs_bytes, outputs_count) = dir_stats(&audio_dir.join("outputs"), Some("wav"));
    let (voices_bytes, voices_count) = dir_stats(&audio_dir.join("voices"), Some("breeze"));
    let (logs_bytes, logs_count) = dir_stats(&audio_dir.join("logs"), None);
    Ok(AudioCacheInfo {
        imports_bytes,
        imports_count,
        outputs_bytes,
        outputs_count,
        voices_bytes,
        voices_count,
        logs_bytes,
        logs_count,
    })
}

/// 清理引擎日志：轮转文件随时可删；运行中的 breeze.log 删除会失败，自动跳过。
#[tauri::command]
pub fn audio_clean_logs(app: AppHandle) -> Result<AudioCacheCleanResult, String> {
    let dir = data_dir(&app)?.join("audio").join("logs");
    if !dir.is_dir() {
        return Ok(AudioCacheCleanResult { removed: 0, freed_bytes: 0 });
    }
    let mut removed = 0u64;
    let mut freed_bytes = 0u64;
    for entry in fs::read_dir(&dir)
        .map_err(|error| format!("读取引擎日志失败：{error}"))?
        .flatten()
    {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        if fs::remove_file(&path).is_ok() {
            removed += 1;
            freed_bytes = freed_bytes.saturating_add(meta.len());
        }
    }
    Ok(AudioCacheCleanResult { removed, freed_bytes })
}

#[tauri::command]
pub fn audio_clean_imports(
    app: AppHandle,
    keep: Vec<String>,
) -> Result<AudioCacheCleanResult, String> {
    let dir = data_dir(&app)?.join("audio").join("imports");
    if !dir.is_dir() {
        return Ok(AudioCacheCleanResult { removed: 0, freed_bytes: 0 });
    }
    let dir = fs::canonicalize(&dir).map_err(|_| "参考音频目录不存在".to_string())?;
    let keep: std::collections::HashSet<PathBuf> = keep
        .into_iter()
        .filter_map(|value| fs::canonicalize(value.trim()).ok())
        .collect();
    let now = std::time::SystemTime::now();
    let mut removed = 0u64;
    let mut freed_bytes = 0u64;
    let entries = fs::read_dir(&dir).map_err(|error| format!("读取参考缓存失败：{error}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let Ok(canonical) = fs::canonicalize(&path) else { continue };
        if canonical.parent() != Some(dir.as_path()) || keep.contains(&canonical) {
            continue;
        }
        let recent = meta
            .modified()
            .ok()
            .and_then(|time| now.duration_since(time).ok())
            .map(|age| age.as_secs() < 60)
            .unwrap_or(false);
        if recent {
            continue;
        }
        if fs::remove_file(&canonical).is_ok() {
            removed += 1;
            freed_bytes = freed_bytes.saturating_add(meta.len());
        }
    }
    Ok(AudioCacheCleanResult { removed, freed_bytes })
}

#[tauri::command]
pub fn audio_engine_probe(engine_dir: String) -> AudioEngineProbe {
    probe::probe(&engine_dir)
}

#[tauri::command]
pub fn audio_engine_status(
    app: AppHandle,
    state: State<'_, AudioState>,
) -> Result<AudioEngineStatus, String> {
    let audio = audio_settings(&app)?;
    let probe = probe::probe(&audio.engine_dir);
    let mut status = state.0.status();
    if matches!(status.state.as_str(), "stopped" | "error") {
        status.port = audio.port;
        if !probe.engine_dir.is_empty() {
            status.engine_dir = probe.engine_dir.clone();
        }
        if !probe.model_name.is_empty() {
            status.model_name = probe.model_name.clone();
            status.model_size_bytes = probe.model_size_bytes;
        }
        if status.state == "stopped" && !audio.engine_dir.trim().is_empty() && !probe.valid {
            status.detail = probe.error.clone().unwrap_or_else(|| "引擎未就绪".into());
            status.error = probe.error;
        }
    }
    Ok(status)
}

#[tauri::command]
pub fn audio_engine_start(
    app: AppHandle,
    state: State<'_, AudioState>,
) -> Result<AudioEngineStatus, String> {
    let audio = audio_settings(&app)?;
    let data_dir = data_dir(&app)?;
    state
        .0
        .start(&audio.engine_dir, audio.port, &audio.launch_args, &data_dir)
}

#[tauri::command]
pub fn audio_engine_stop(state: State<'_, AudioState>) -> Result<AudioEngineStatus, String> {
    state.0.stop()
}

#[tauri::command]
pub async fn audio_import_reference(
    app: AppHandle,
    source_path: String,
) -> Result<AudioImportedReference, String> {
    let data_dir = data_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        engine_http::import_reference(&data_dir, &source_path)
    })
    .await
    .map_err(|error| format!("导入音频失败：{error}"))?
}

#[tauri::command]
pub fn audio_allow_media(app: AppHandle, path: String) -> Result<(), String> {
    let path = path.trim().trim_matches('"');
    if path.is_empty() {
        return Err("媒体路径为空".into());
    }
    app.asset_protocol_scope()
        .allow_file(path)
        .map_err(|error| format!("无法预览该视频：{error}"))
}

#[tauri::command]
pub async fn audio_extract_reference(
    app: AppHandle,
    source_path: String,
    start_sec: f64,
    end_sec: f64,
    name: Option<String>,
) -> Result<AudioImportedReference, String> {
    let data_dir = data_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        engine_http::extract_reference(
            &data_dir,
            &source_path,
            start_sec,
            end_sec,
            name.as_deref(),
        )
    })
    .await
    .map_err(|error| format!("截取音频片段失败：{error}"))?
}

#[tauri::command]
pub async fn audio_generate(
    app: AppHandle,
    audio: State<'_, AudioState>,
    generation: State<'_, AudioGenerationState>,
    params: AudioGenerateParams,
) -> Result<AudioGenerationResult, String> {
    let port = running_port(&audio)?;
    let data_dir = data_dir(&app)?;
    let busy = generation.busy.clone();
    let cancel = generation.cancel.clone();
    if busy.swap(true, Ordering::SeqCst) {
        return Err("正在生成声音，请稍候".into());
    }
    cancel.store(false, Ordering::SeqCst);
    let _vram_guard = match crate::vram::yield_for_task(TaskClass::AudioTts) {
        Ok(guard) => guard,
        Err(error) => {
            busy.store(false, Ordering::SeqCst);
            return Err(error);
        }
    };
    audio.0.touch();
    let output_dir = data_dir.join("audio").join("outputs");
    let request_id = params.request_id.clone();
    let result = engine_http::generate(
        &params,
        port,
        &output_dir,
        &cancel,
        |pcm, sample_rate, seconds| {
            let _ = app.emit(
                "audio-generation-chunk",
                AudioChunkPayload {
                    pcm: base64::engine::general_purpose::STANDARD.encode(pcm),
                    sample_rate,
                    seconds,
                    request_id: request_id.clone(),
                },
            );
        },
    )
    .await;
    if let Ok(ok) = &result {
        if !ok.cancelled {
            if let Some(path) = ok.output_path.as_deref() {
                let meta = outputs::AudioOutputMeta {
                    title: outputs::title_from_text(&params.text),
                    text: params.text.trim().to_string(),
                    mode: ok.mode.clone(),
                    voice_id: params.voice_id.clone(),
                    instruction: params.instruction.clone(),
                    created_at: now_ms(),
                };
                let _ = outputs::write_meta(Path::new(path), &meta);
            }
        }
    }
    busy.store(false, Ordering::SeqCst);
    result
}

#[tauri::command]
pub fn audio_cancel_generation(generation: State<'_, AudioGenerationState>) -> bool {
    let active = generation.busy.load(Ordering::SeqCst);
    if active {
        generation.cancel.store(true, Ordering::SeqCst);
    }
    active
}

#[tauri::command]
pub async fn audio_convert(
    app: AppHandle,
    audio: State<'_, AudioState>,
    generation: State<'_, AudioGenerationState>,
    params: AudioConvertParams,
) -> Result<AudioGenerationResult, String> {
    let port = running_port(&audio)?;
    let data_dir = data_dir(&app)?;
    let busy = generation.busy.clone();
    let cancel = generation.cancel.clone();
    if busy.swap(true, Ordering::SeqCst) {
        return Err("正在生成声音，请稍候".into());
    }
    cancel.store(false, Ordering::SeqCst);
    let _vram_guard = match crate::vram::yield_for_task(TaskClass::AudioTts) {
        Ok(guard) => guard,
        Err(error) => {
            busy.store(false, Ordering::SeqCst);
            return Err(error);
        }
    };
    audio.0.touch();
    let output_dir = data_dir.join("audio").join("outputs");
    let result = engine_http::convert(&params, port, &output_dir, &cancel).await;
    if let Ok(ok) = &result {
        if !ok.cancelled {
            if let Some(path) = ok.output_path.as_deref() {
                let text = params.text.as_deref().unwrap_or("").trim().to_string();
                let meta = outputs::AudioOutputMeta {
                    title: outputs::title_from_text(&text),
                    text,
                    mode: ok.mode.clone(),
                    voice_id: params.voice_id.clone(),
                    instruction: None,
                    created_at: now_ms(),
                };
                let _ = outputs::write_meta(Path::new(path), &meta);
            }
        }
    }
    busy.store(false, Ordering::SeqCst);
    result
}

#[tauri::command]
pub fn audio_list_outputs(app: AppHandle) -> Result<Vec<AudioOutputFile>, String> {
    let data_dir = data_dir(&app)?;
    outputs::list_outputs(&data_dir)
}

#[tauri::command]
pub fn audio_delete_output(app: AppHandle, path: String) -> Result<(), String> {
    let data_dir = data_dir(&app)?;
    outputs::delete_output(&data_dir, &path)
}

#[tauri::command]
pub fn audio_rename_output(app: AppHandle, path: String, title: String) -> Result<(), String> {
    let data_dir = data_dir(&app)?;
    outputs::rename_output(&data_dir, &path, &title)
}

#[tauri::command]
pub async fn audio_save_voice(
    app: AppHandle,
    audio: State<'_, AudioState>,
    name: String,
    ref_audio: String,
    ref_text: String,
    description: Option<String>,
) -> Result<AudioVoice, String> {
    let port = running_port(&audio)?;
    let mut voice =
        engine_http::save_voice(port, &name, &ref_audio, &ref_text, description.as_deref())
            .await?;
    let data_dir = data_dir(&app)?;
    if engine_http::valid_voice_name(&voice.id) {
        let voices_dir = data_dir.join("audio").join("voices");
        if fs::create_dir_all(&voices_dir).is_ok() {
            let dest = voices_dir.join(format!("{}.wav", voice.id));
            if fs::copy(&ref_audio, &dest).is_ok() {
                voice.reference_path = Some(dest.to_string_lossy().to_string());
            }
        }
    }
    Ok(voice)
}

#[tauri::command]
pub async fn audio_list_voices(
    app: AppHandle,
    audio: State<'_, AudioState>,
) -> Result<Vec<AudioVoice>, String> {
    let port = running_port(&audio)?;
    let mut voices = engine_http::list_voices(port).await?;
    let data_dir = data_dir(&app)?;
    for voice in &mut voices {
        attach_reference_path(voice, &data_dir);
    }
    Ok(voices)
}

#[tauri::command]
pub fn audio_export_voice(
    app: AppHandle,
    id: String,
    dest_dir: String,
) -> Result<AudioVoiceExport, String> {
    if !engine_http::valid_voice_name(&id) {
        return Err("音色名称无效".into());
    }
    let data_dir = data_dir(&app)?;
    let source = data_dir
        .join("audio")
        .join("voices")
        .join(format!("{id}.breeze"));
    if !source.is_file() {
        return Err("音色文件不存在，临时音色不能导出".into());
    }
    let dest = PathBuf::from(dest_dir.trim().trim_matches('"'));
    if !dest.is_dir() {
        return Err("导出目录不存在".into());
    }
    let breeze_path = dest.join(format!("{id}.breeze"));
    fs::copy(&source, &breeze_path).map_err(|error| format!("导出音色文件失败：{error}"))?;
    let wav_path = voice_ref_path(&data_dir, &id).and_then(|wav| {
        let target = dest.join(format!("{id}.wav"));
        fs::copy(&wav, &target).ok().map(|_| target.to_string_lossy().to_string())
    });
    Ok(AudioVoiceExport {
        breeze_path: breeze_path.to_string_lossy().to_string(),
        wav_path,
    })
}

#[tauri::command]
pub fn audio_import_voice(app: AppHandle, path: String) -> Result<AudioVoiceImport, String> {
    let source = PathBuf::from(path.trim().trim_matches('"'));
    if !source.is_file() {
        return Err("音色文件不存在".into());
    }
    let is_breeze = source
        .extension()
        .map(|ext| ext.to_string_lossy().eq_ignore_ascii_case("breeze"))
        .unwrap_or(false);
    if !is_breeze {
        return Err("请选择 .breeze 音色文件".into());
    }
    let id = source
        .file_stem()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    if !engine_http::valid_voice_name(&id) {
        return Err("音色文件名只能包含字母、数字、- 和 _".into());
    }
    let data_dir = data_dir(&app)?;
    let voices_dir = data_dir.join("audio").join("voices");
    fs::create_dir_all(&voices_dir).map_err(|error| format!("创建音色目录失败：{error}"))?;
    let target = voices_dir.join(format!("{id}.breeze"));
    if target.is_file() {
        return Err("已存在同名音色，请先删除旧音色再导入".into());
    }
    fs::copy(&source, &target).map_err(|error| format!("导入音色文件失败：{error}"))?;
    let wav_source = source.with_extension("wav");
    let wav = wav_source.is_file()
        && fs::copy(&wav_source, voices_dir.join(format!("{id}.wav"))).is_ok();
    Ok(AudioVoiceImport {
        id,
        wav,
        requires_restart: true,
    })
}

#[tauri::command]
pub async fn audio_update_voice(
    audio: State<'_, AudioState>,
    id: String,
    description: Option<String>,
    metadata: Option<serde_json::Value>,
) -> Result<AudioVoice, String> {
    let port = running_port(&audio)?;
    engine_http::update_voice(port, &id, description.as_deref(), metadata).await
}

#[tauri::command]
pub async fn audio_delete_voice(
    app: AppHandle,
    audio: State<'_, AudioState>,
    id: String,
    purge: bool,
) -> Result<(), String> {
    let port = running_port(&audio)?;
    engine_http::delete_voice(port, &id).await?;
    if purge {
        if !engine_http::valid_voice_name(&id) {
            return Err("音色名称无效".into());
        }
        let voices_dir = data_dir(&app)?.join("audio").join("voices");
        let path = voices_dir.join(format!("{id}.breeze"));
        if path.is_file() {
            fs::remove_file(&path).map_err(|error| format!("删除音色文件失败：{error}"))?;
        }
        let wav = voices_dir.join(format!("{id}.wav"));
        let _ = fs::remove_file(wav);
    }
    Ok(())
}
