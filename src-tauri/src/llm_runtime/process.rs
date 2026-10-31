//! 本地模型服务子进程托管（移植自 CookLLM process.rs）。
//! 启动/停止、HTTP 就绪探测、进程树清理、残留进程检测，
//! 以及「运行中自动注册为 Aico 对话 Provider」的打通逻辑。

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::audio_runtime::{AudioGenerationState, AudioState};
use crate::error::{AppError, AppResult};
use crate::llm_runtime::launch::{build_server_launch, RequestLogTail};
use crate::llm_runtime::RUNTIME_PRESET_ID;
use crate::models::{now_ms, ProviderConfig};
use crate::state::AppState;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    pub running: bool,
    pub pid: Option<u32>,
    pub port: Option<u16>,
    pub model_id: Option<String>,
    pub model_name: Option<String>,
    pub profile_id: Option<String>,
    pub profile_name: Option<String>,
    pub started_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_type: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct LogPayload {
    stream: String,
    line: String,
    timestamp: i64,
}

pub struct ManagedProcess {
    pub child: Child,
    pub status: ServerStatus,
    /// NInfer --request-log-jsonl 增量 tail 读取游标（None = 未开启结构化请求日志）
    request_log: Option<RequestLogTail>,
}

/// 本进程托管的引擎子进程；None 表示未运行。
#[derive(Default)]
pub struct ProcessState(pub Mutex<Option<ManagedProcess>>);

/// 应用退出标志：置位后禁止再拉起引擎子进程。
/// 防止退出清理与在途的显存复位任务竞态——复位若在 shutdown 之后执行，
/// 会重新启动引擎并在应用退出后留下占端口占显存的孤儿进程。
pub static EXITING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 全局句柄：聊天发送前的 Provider 懒启动由命令之外的调用链触发。
static APP: OnceLock<AppHandle> = OnceLock::new();
/// 懒启动串行化：自动标题与聊天可能同时发现模型未运行。
static ENSURE_LOCK: Mutex<()> = Mutex::new(());

pub fn set_app_handle(app: AppHandle) {
    let _ = APP.set(app);
}

fn app() -> Option<&'static AppHandle> {
    APP.get()
}

/// 当前托管进程（清理已退出的残留状态）。
fn live_status() -> Option<ServerStatus> {
    let app = app()?;
    let state = app.try_state::<ProcessState>()?;
    let mut guard = state.0.lock().ok()?;
    let managed = guard.as_mut()?;
    match managed.child.try_wait() {
        Ok(Some(_)) => {
            *guard = None;
            None
        }
        Ok(None) => managed.status.running.then(|| managed.status.clone()),
        Err(_) => None,
    }
}

fn apply_runtime_status(provider: &ProviderConfig, status: &ServerStatus) -> ProviderConfig {
    let mut next = provider.clone();
    if let Some(port) = status.port {
        next.base_url = format!("http://127.0.0.1:{port}/v1");
    }
    if let Some(name) = status.model_name.as_deref().filter(|value| !value.is_empty()) {
        next.model = name.to_string();
    }
    next
}

fn preferred_launch_target(app: &AppHandle) -> Result<(String, String), AppError> {
    let state = app
        .try_state::<AppState>()
        .ok_or_else(|| AppError::msg("应用状态未初始化"))?;
    let config = crate::llm_runtime::read_config(&state.inner.data_dir)
        .map_err(|error| AppError::msg(format!("读取本地模型配置失败：{error}")))?;
    let model_id = config
        .preferred_model_id
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| AppError::msg("本地模型尚未选择，请先在「模型」页选择并启动一次"))?;
    let model = config
        .models
        .iter()
        .find(|item| item.id == model_id)
        .ok_or_else(|| AppError::msg("上次使用的本地模型已被移除，请重新选择"))?;
    let profile_id = config
        .preferred_profile_id
        .clone()
        .filter(|id| {
            config
                .profiles
                .iter()
                .any(|profile| profile.id == *id && profile.model_id.as_deref() == Some(model.id.as_str()))
        })
        .or_else(|| model.default_profile_id.clone())
        .filter(|id| config.profiles.iter().any(|profile| profile.id == *id))
        .ok_or_else(|| AppError::msg("本地模型缺少可用的启动预设"))?;
    Ok((model.id.clone(), profile_id))
}

/// 聊天前确保本地模型可用：Provider 被保留（懒启动），服务未运行时按上次配置自动拉起。
/// 非本地托管 Provider 原样返回。
pub fn ensure_provider_ready_impl(provider: ProviderConfig) -> AppResult<ProviderConfig> {
    if provider.preset_id.as_deref() != Some(RUNTIME_PRESET_ID) {
        return Ok(provider);
    }
    let Some(app) = app() else {
        return Ok(provider);
    };
    if let Some(status) = live_status() {
        return Ok(apply_runtime_status(&provider, &status));
    }
    let _guard = ENSURE_LOCK
        .lock()
        .map_err(|_| AppError::msg("本地模型启动锁异常"))?;
    if let Some(status) = live_status() {
        return Ok(apply_runtime_status(&provider, &status));
    }
    if EXITING.load(Ordering::SeqCst) {
        return Err(AppError::msg("应用正在退出，本地模型不再启动"));
    }
    let (model_id, profile_id) = preferred_launch_target(app)?;
    emit_log(
        app,
        "system",
        "聊天请求触发：本地模型未运行，按上次配置自动启动",
    );
    let status = llm_start_server(
        app.clone(),
        app.state::<ProcessState>(),
        model_id,
        profile_id,
    )
    .map_err(|error| AppError::msg(format!("本地模型自动启动失败：{error}")))?;
    crate::llm_runtime::idle::touch_activity();
    Ok(apply_runtime_status(&provider, &status))
}

pub(crate) fn emit_log(app: &AppHandle, stream: &str, line: impl Into<String>) {
    let _ = app.emit(
        "llm-runtime-log",
        LogPayload {
            stream: stream.into(),
            line: line.into(),
            timestamp: now_ms(),
        },
    );
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ServerLifecyclePayload {
    phase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<ServerStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn emit_server_lifecycle(
    app: &AppHandle,
    phase: &str,
    status: Option<ServerStatus>,
    error: Option<String>,
) {
    let _ = app.emit(
        "llm-runtime-lifecycle",
        ServerLifecyclePayload {
            phase: phase.to_string(),
            status,
            error,
        },
    );
}

/// 运行中：把本地端点注册为 Aico 对话 Provider（OpenAI 兼容 /v1）。
/// 停止时保留该 Provider，聊天请求可按上次配置懒启动。
fn register_runtime_provider(
    app: &AppHandle,
    model_name: &str,
    port: u16,
    context_size: u32,
    default_max_tokens: u32,
) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let _ = state.inner.settings.upsert_provider(crate::models::ProviderDraft {
        id: Some("llm-runtime".into()),
        name: "本地模型".into(),
        kind: "local".into(),
        base_url: format!("http://127.0.0.1:{port}/v1"),
        request_format: "llama_cpp".into(),
        model: model_name.to_string(),
        api_key: None,
        clear_api_key: None,
        // 参数只读透传自推理框架启动器预设；前端不提供编辑入口
        context_window: Some(context_size),
        max_output_tokens: if default_max_tokens > 0 {
            Some(default_max_tokens)
        } else {
            None
        },
        temperature: None,
        reasoning_effort: None,
        supports_images: Some(true),
        preset_id: Some(RUNTIME_PRESET_ID.into()),
        pricing: None,
    });
    // 本地模型就绪即成为全局默认：新对话和未显式选模型的会话优先用它。
    let _ = state
        .inner
        .settings
        .set_default_provider("llm-runtime");
}

/// 引擎 HTTP 就绪探测：llama.cpp 系服务在模型/CUDA graph 加载完成前对 /health 返回 503，
/// 只有真正可服务时才回 200。未实现 /health 的引擎（Ninfer）回退到 /v1/models。
pub(crate) fn http_probe_ready(port: u16) -> bool {
    use std::{
        io::{Read, Write},
        net::{SocketAddr, TcpStream},
        time::Duration,
    };

    let get_status = |path: &str| -> Option<u16> {
        let mut stream = TcpStream::connect_timeout(
            &SocketAddr::from(([127, 0, 0, 1], port)),
            Duration::from_millis(400),
        )
        .ok()?;
        stream.set_write_timeout(Some(Duration::from_millis(800))).ok()?;
        stream.set_read_timeout(Some(Duration::from_millis(800))).ok()?;
        stream
            .write_all(
                format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n")
                    .as_bytes(),
            )
            .ok()?;
        let mut buf = Vec::with_capacity(128);
        let mut chunk = [0u8; 64];
        while buf.len() < 128 {
            let n = stream.read(&mut chunk).ok()?;
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            if buf.windows(2).any(|w| w == b"\r\n") {
                break;
            }
        }
        std::str::from_utf8(&buf)
            .ok()?
            .split_whitespace()
            .nth(1)?
            .parse::<u16>()
            .ok()
    };

    match get_status("/health") {
        Some(200) => true,
        Some(404) | Some(405) => get_status("/v1/models") == Some(200),
        _ => false,
    }
}

fn stream_reader<R: std::io::Read + Send + 'static>(app: AppHandle, stream: &'static str, reader: R) {
    std::thread::spawn(move || {
        for line in BufReader::with_capacity(65536, reader)
            .lines()
            .map_while(Result::ok)
        {
            emit_log(&app, stream, line);
        }
    });
}

/// 强制终止托管子进程：Windows 用 taskkill /T /F 杀整棵进程树（彻底释放显存），
/// 其余平台用 Child::kill；随后 5 秒超时轮询 wait 确保进程被回收。
pub fn kill_managed_child(managed: &mut ManagedProcess) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill")
            .args(["/PID", &managed.child.id().to_string(), "/T", "/F"])
            .creation_flags(0x08000000)
            .output();
    }
    #[cfg(not(windows))]
    {
        let _ = managed.child.kill();
    }
    let deadline = now_ms() + 5000;
    loop {
        match managed.child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if now_ms() >= deadline => break,
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(_) => break,
        }
    }
}

#[cfg(windows)]
fn get_process_path(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let handle: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() || handle == -1isize as HANDLE {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let success = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut size);
        CloseHandle(handle);
        if success != 0 && size > 0 {
            String::from_utf16(&buf[..size as usize]).ok()
        } else {
            None
        }
    }
}

#[cfg(not(windows))]
fn get_process_path(_pid: u32) -> Option<String> {
    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrphanProcessItem {
    pub pid: u32,
    pub name: String,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrphanServerInfo {
    pub has_orphan: bool,
    pub pids: Vec<u32>,
    pub processes: Vec<OrphanProcessItem>,
}

/// 收集配置中已登记的所有引擎可执行文件名
fn collect_configured_exe_names(data_dir: &Path) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(config) = crate::llm_runtime::read_config(data_dir) {
        for eng in &config.engines {
            let p = eng.path.trim();
            if !p.is_empty() {
                if let Some(n) = Path::new(p).file_name().and_then(|n| n.to_str()) {
                    let s = n.to_string();
                    if !names.contains(&s) {
                        names.push(s);
                    }
                }
            }
        }
    }
    names
}

/// 探测系统中未被当前生命周期托管的引擎进程
fn find_orphan_servers(managed_pid: Option<u32>, custom_exe_names: &[String]) -> Vec<OrphanProcessItem> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut queries = vec!["IMAGENAME eq llama*".to_string()];
        for custom in custom_exe_names {
            let custom_lower = custom.to_lowercase();
            if !custom_lower.starts_with("llama") && custom_lower.ends_with(".exe") {
                let q = format!("IMAGENAME eq {custom}");
                if !queries.contains(&q) {
                    queries.push(q);
                }
            }
        }

        let mut items = Vec::new();
        let mut seen_pids = Vec::new();

        for query in queries {
            let output = Command::new("tasklist")
                .args(["/FI", &query, "/FO", "CSV", "/NH"])
                .creation_flags(0x08000000)
                .output();
            let Ok(output) = output else { continue };
            let text = String::from_utf8_lossy(&output.stdout);
            for line in text.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with("INFO:") || line.starts_with("信息:") {
                    continue;
                }
                let parts: Vec<&str> = line.split(',').collect();
                if parts.len() >= 2 {
                    let name = parts[0].trim_matches('"').to_string();
                    let name_lower = name.to_lowercase();
                    let is_match = name_lower == "llama-server.exe"
                        || (name_lower.starts_with("llama") && name_lower.contains("server"))
                        || name_lower.starts_with("ninfer")
                        || custom_exe_names
                            .iter()
                            .any(|c| c.eq_ignore_ascii_case(&name));

                    if is_match {
                        if let Ok(pid) = parts[1].trim_matches('"').parse::<u32>() {
                            if managed_pid != Some(pid) && !seen_pids.contains(&pid) {
                                seen_pids.push(pid);
                                let path = get_process_path(pid);
                                items.push(OrphanProcessItem { pid, name, path });
                            }
                        }
                    }
                }
            }
        }
        items
    }
    #[cfg(not(windows))]
    {
        let _ = custom_exe_names;
        Vec::new()
    }
}

/// 检查是否存在后台残留的引擎进程
#[tauri::command]
pub fn llm_check_orphan_server(
    app: AppHandle,
    state: State<'_, ProcessState>,
) -> Result<OrphanServerInfo, String> {
    let managed_pid = {
        let mut guard = state.0.lock().map_err(|_| "进程状态锁已损坏")?;
        if let Some(managed) = guard.as_mut() {
            match managed.child.try_wait() {
                Ok(Some(_)) => {
                    *guard = None;
                    None
                }
                Ok(None) => Some(managed.child.id()),
                Err(_) => None,
            }
        } else {
            None
        }
    };

    let data_dir = app
        .try_state::<AppState>()
        .map(|state| state.inner.data_dir.clone());
    let custom_exe_names = data_dir
        .as_deref()
        .map(collect_configured_exe_names)
        .unwrap_or_default();
    let processes = find_orphan_servers(managed_pid, &custom_exe_names);
    let pids = processes.iter().map(|p| p.pid).collect();
    Ok(OrphanServerInfo {
        has_orphan: !processes.is_empty(),
        pids,
        processes,
    })
}

/// 终止指定的（或全部未托管的）后台残留引擎进程
#[tauri::command]
pub fn llm_kill_orphan_server(
    app: AppHandle,
    state: State<'_, ProcessState>,
    pids: Option<Vec<u32>>,
) -> Result<usize, String> {
    let managed_pid = {
        let guard = state.0.lock().map_err(|_| "进程状态锁已损坏")?;
        guard.as_ref().map(|m| m.child.id())
    };

    let target_pids: Vec<u32> = match pids {
        Some(list) if !list.is_empty() => list
            .into_iter()
            .filter(|&pid| Some(pid) != managed_pid)
            .collect(),
        _ => {
            let data_dir = app
                .try_state::<AppState>()
                .map(|state| state.inner.data_dir.clone());
            let custom_exe_names = data_dir
                .as_deref()
                .map(collect_configured_exe_names)
                .unwrap_or_default();
            find_orphan_servers(managed_pid, &custom_exe_names)
                .into_iter()
                .map(|p| p.pid)
                .collect()
        }
    };

    let count = target_pids.len();
    if count == 0 {
        return Ok(0);
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        for pid in &target_pids {
            let _ = Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .creation_flags(0x08000000)
                .output();
        }
    }

    #[cfg(not(windows))]
    {
        for pid in &target_pids {
            let _ = Command::new("kill").args(["-9", &pid.to_string()]).output();
        }
    }

    std::thread::sleep(std::time::Duration::from_millis(300));
    Ok(count)
}

/// 一键清理：卸载 ComfyUI 模型/缓存、结束残留引擎进程，并整理相关进程工作集。
#[tauri::command]
pub async fn llm_free_memory(app: AppHandle) -> Result<String, String> {
    let comfy_pid = app
        .try_state::<AppState>()
        .and_then(|state| state.inner.comfy.status().pid);
    let engine_pid = app
        .try_state::<ProcessState>()
        .and_then(|state| state.0.lock().ok().and_then(|guard| guard.as_ref().map(|item| item.child.id())));
    let before_used = crate::llm_runtime::metrics::query_gpu_stats()
        .and_then(|stats| stats.memory_used_mb);

    // ComfyUI 的模型和 pinned/torch 缓存是常见的大头；先让它自己卸载。
    crate::vram::comfy_free().await;

    let killed = llm_kill_orphan_server(app.clone(), app.state::<ProcessState>(), None)
        .unwrap_or(0);
    let mut trimmed = trim_own_working_set();
    if let Some(pid) = comfy_pid {
        trimmed |= trim_process_working_set(pid);
    }
    if let Some(pid) = engine_pid {
        trimmed |= trim_process_working_set(pid);
    }
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let after_used = crate::llm_runtime::metrics::query_gpu_stats()
        .and_then(|stats| stats.memory_used_mb);

    let mut parts = Vec::new();
    if let (Some(before), Some(after)) = (before_used, after_used) {
        parts.push(format!(
            "显存 {:.1} → {:.1} GiB",
            before / 1024.0,
            after / 1024.0
        ));
    }
    parts.push(if killed > 0 {
        format!("结束 {killed} 个残留引擎进程")
    } else {
        "未发现残留引擎进程".into()
    });
    parts.push(if comfy_pid.is_some() {
        "已请求 ComfyUI 卸载模型/缓存（进程保持运行）".into()
    } else {
        "ComfyUI 未运行，跳过 /free".into()
    });
    if trimmed {
        parts.push("工作集已整理".into());
    }
    Ok(parts.join("；"))
}

/// 让系统回收本应用物理页（EmptyWorkingSet），减轻内存占用。
fn trim_own_working_set() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        unsafe { K32EmptyWorkingSet(GetCurrentProcess()) != 0 }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// 尽量回收 ComfyUI/本地引擎进程的物理页（共享缓存/工作集），不结束进程。
#[cfg(windows)]
fn trim_process_working_set(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA,
    };
    unsafe {
        let handle = OpenProcess(
            PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA,
            0,
            pid,
        );
        if handle.is_null() {
            return false;
        }
        let trimmed = K32EmptyWorkingSet(handle) != 0;
        CloseHandle(handle);
        trimmed
    }
}

#[cfg(not(windows))]
fn trim_process_working_set(_pid: u32) -> bool {
    false
}

/// start/stop 专用串行化锁：kill 旧进程最长 5 秒的等待只占用这把锁，
/// 不长时间持有 ProcessState 锁，避免重启/停止期间状态轮询全部卡住。
static PROCESS_LIFECYCLE_LOCK: Mutex<()> = Mutex::new(());

/// 停止本地模型与音坊，并卸载 ComfyUI 模型；用于“全部释放”按钮。
#[tauri::command]
pub async fn release_all_resources(app: AppHandle) -> Result<String, String> {
    let before_used = crate::llm_runtime::metrics::query_gpu_stats()
        .and_then(|stats| stats.memory_used_mb);
    if let Some(generation) = app.try_state::<AudioGenerationState>() {
        generation
            .cancel
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }
    let audio = app
        .try_state::<AudioState>()
        .map(|state| state.0.stop())
        .transpose();
    let llm = llm_stop_server(
        app.clone(),
        app.state::<ProcessState>(),
    );
    crate::vram::comfy_free().await;
    let cleanup = match llm_free_memory(app.clone()).await {
        Ok(message) => message,
        Err(error) => format!("缓存清理失败：{error}"),
    };
    let after_used = crate::llm_runtime::metrics::query_gpu_stats()
        .and_then(|stats| stats.memory_used_mb);
    let vram = match (before_used, after_used) {
        (Some(before), Some(after)) => format!(
            "显存 {:.1} → {:.1} GiB",
            before / 1024.0,
            after / 1024.0
        ),
        _ => "显存读数不可用".into(),
    };
    let mut parts = vec!["已停止本地模型与音坊".to_string()];
    if let Err(error) = audio {
        parts.push(format!("音坊停止失败：{error}"));
    }
    if let Err(error) = llm {
        parts.push(format!("本地模型停止失败：{error}"));
    }
    parts.push("ComfyUI 已卸载模型缓存".into());
    parts.push(cleanup);
    parts.push(vram);
    Ok(parts.join("；"))
}

fn current_free_vram_mb() -> Option<f64> {
    let stats = crate::llm_runtime::metrics::query_gpu_stats()?;
    Some(stats.memory_total_mb? - stats.memory_used_mb?)
}

fn stop_audio_for_llm(app: &AppHandle) {
    let Some(audio) = app.try_state::<AudioState>() else {
        return;
    };
    let status = audio.0.status();
    if !matches!(status.state.as_str(), "running" | "starting") {
        return;
    }
    if let Some(generation) = app.try_state::<AudioGenerationState>() {
        generation
            .cancel
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }
    match audio.0.stop() {
        Ok(_) => emit_log(
            app,
            "system",
            "显存调度：本地大模型优先，音坊已卸载（不自动拉起）",
        ),
        Err(error) => emit_log(
            app,
            "system",
            format!("显存调度：音坊停止失败：{error}（继续启动本地模型）"),
        ),
    }
}

/// 启动大模型前的优先级清理：ComfyUI 生成中则拒绝启动；
/// 空闲时卸载音坊与 ComfyUI 模型，等显存回落后再加载大模型。
fn prepare_for_llm_start(app: &AppHandle, model_size_bytes: u64) -> Result<(), String> {
    if model_size_bytes == 0 {
        return Ok(());
    }
    let Some(state) = app.try_state::<AppState>() else {
        return Ok(());
    };
    let settings = state.inner.settings.public();
    if !settings.vram.enabled {
        return Ok(());
    }

    stop_audio_for_llm(app);

    if crate::comfy::port_open(crate::comfy::COMFY_PORT) {
        let queue_busy = match crate::comfy::comfy_queue_busy() {
            Ok(busy) => Some(busy),
            Err(error) => {
                emit_log(
                    app,
                    "system",
                    format!("显存调度：无法确认 ComfyUI 状态（{error}）"),
                );
                None
            }
        };
        if crate::vram_policy::comfy_blocks_llm_start(queue_busy) {
            return Err(if queue_busy == Some(true) {
                "ComfyUI 正在生成或排队，请等当前任务完成后再启动本地模型".into()
            } else {
                "无法确认 ComfyUI 状态，已取消启动本地模型".into()
            });
        }
        emit_log(
            app,
            "system",
            "显存调度：本地大模型优先，ComfyUI 空闲，先卸载其模型",
        );
        if let Err(error) = crate::comfy::free_models_blocking() {
            emit_log(
                app,
                "system",
                format!("显存调度：ComfyUI /free 失败：{error}"),
            );
        }
    }

    let need_mb = crate::vram_policy::llm_vram_need_mb(
        model_size_bytes,
        f64::from(settings.vram.safety_margin_mb),
    );
    let Some(free_mb) = current_free_vram_mb() else {
        return Ok(());
    };
    if free_mb >= need_mb {
        emit_log(
            app,
            "system",
            format!(
                "显存调度：启动本地模型前空闲 {free_mb:.0}MiB ≥ 需求 {need_mb:.0}MiB"
            ),
        );
        return Ok(());
    }
    emit_log(
        app,
        "system",
        format!(
            "显存调度：等待显存释放（空闲 {free_mb:.0}MiB < 需求 {need_mb:.0}MiB）…"
        ),
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        if current_free_vram_mb().is_some_and(|free| free >= need_mb) {
            break;
        }
        if std::time::Instant::now() >= deadline {
            emit_log(
                app,
                "system",
                "显存调度：等待显存释放超时，继续启动本地模型",
            );
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    if let Some(free) = current_free_vram_mb() {
        emit_log(
            app,
            "system",
            format!("显存调度：启动本地模型前空闲 {free:.0}MiB"),
        );
    }
    Ok(())
}

#[tauri::command]
pub fn llm_start_server(
    app: AppHandle,
    state: State<'_, ProcessState>,
    model_id: String,
    profile_id: String,
) -> Result<ServerStatus, String> {
    let data_dir = app
        .try_state::<AppState>()
        .map(|s| s.inner.data_dir.clone())
        .ok_or("应用状态未初始化")?;
    if std::sync::atomic::AtomicBool::load(
        &EXITING,
        std::sync::atomic::Ordering::SeqCst,
    ) {
        return Err("应用正在退出，本地模型不再启动".into());
    }
    let config = crate::llm_runtime::read_config(&data_dir).map_err(|e| e.to_string())?;
    let model_size_bytes = config
        .models
        .iter()
        .find(|model| model.id == model_id)
        .map(|model| model.size_bytes)
        .unwrap_or(0);

    let lifecycle = PROCESS_LIFECYCLE_LOCK.lock().map_err(|_| "进程生命周期锁已损坏")?;
    let previous = {
        let mut guard = state.0.lock().map_err(|_| "进程状态锁已损坏")?;
        let prev = guard.take();
        // 旧服务切换终止同样属于主动停止：在 take() 生效前广播 stopped，
        // 避免前端轮询在 kill 等待窗口内捕捉到 running=false 误判为「服务异常」
        if prev.is_some() {
            emit_server_lifecycle(&app, "stopped", Some(ServerStatus::default()), None);
        }
        prev
    };
    if let Some(mut running) = previous {
        // 切换推理架构/模型时旧进程刚被杀，显存释放有延迟；
        // 新引擎立即加载会因残留占用失败，最多等 3 秒回落到安全水位。
        let used_before = crate::llm_runtime::metrics::query_gpu_stats()
            .and_then(|stats| stats.memory_used_mb);
        kill_managed_child(&mut running);
        if let Some(used_before) = used_before {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            loop {
                let released = crate::llm_runtime::metrics::query_gpu_stats()
                    .and_then(|stats| stats.memory_used_mb)
                    .is_some_and(|used| used + 256.0 <= used_before);
                if released || std::time::Instant::now() >= deadline {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        }
    }

    prepare_for_llm_start(&app, model_size_bytes)?;
    let mut plan = build_server_launch(&config, &data_dir, &model_id, &profile_id)?;    let command = &mut plan.command;
    command.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }

    emit_log(
        &app,
        "system",
        format!(
            "launch: {} · {} [engine: {}]",
            plan.model_name, plan.profile_name, plan.engine_name
        ),
    );
    let mut child = command.spawn().map_err(|error| format!("启动失败：{error}"))?;
    let pid = child.id();
    crate::llm_runtime::idle::touch_activity();
    if let Some(stdout) = child.stdout.take() {
        stream_reader(app.clone(), "stdout", stdout);
    }
    if let Some(stderr) = child.stderr.take() {
        stream_reader(app.clone(), "stderr", stderr);
    }
    let status = ServerStatus {
        running: true,
        pid: Some(pid),
        port: Some(plan.port),
        model_id: Some(plan.model_id.clone()),
        model_name: Some(plan.model_name.clone()),
        profile_id: Some(plan.profile_id),
        profile_name: Some(plan.profile_name),
        started_at: Some(now_ms()),
        engine_name: Some(plan.engine_name.clone()),
        engine_type: Some(plan.engine_type.clone()),
    };
    let port = plan.port;
    {
        let mut guard = state.0.lock().map_err(|_| "进程状态锁已损坏")?;
        *guard = Some(ManagedProcess {
            child,
            status: status.clone(),
            request_log: plan.request_log,
        });
    }
    drop(lifecycle);

    emit_server_lifecycle(&app, "starting", Some(status.clone()), None);

    // 就绪探测线程：HTTP 可服务后广播 ready 并注册 Provider
    let app_probe = app.clone();
    let probe_model_name = plan.model_name.clone();
    let probe_port = port;
    let probe_pid = pid;
    let probe_context_size = plan.context_size;
    let probe_default_max_tokens = plan.default_max_tokens;
    std::thread::spawn(move || {
        use std::time::{Duration, Instant};

        let start_time = Instant::now();
        let timeout = Duration::from_secs(120);

        loop {
            let is_alive = {
                let state = app_probe.try_state::<ProcessState>();
                let mut alive = false;
                if let Some(state) = state {
                    if let Ok(mut guard) = state.0.lock() {
                        if let Some(managed) = guard.as_mut() {
                            if managed.status.pid == Some(probe_pid) {
                                match managed.child.try_wait() {
                                    Ok(None) => alive = true,
                                    _ => {
                                        *guard = None;
                                    }
                                }
                            }
                        }
                    }
                }
                alive
            };

            if !is_alive {
                emit_server_lifecycle(
                    &app_probe,
                    "failed",
                    None,
                    Some("服务启动后意外退出，请查看日志".into()),
                );
                return;
            }

            // 端口可连接 ≠ 已就绪：必须等 HTTP 接口真正可服务（权重 / CUDA graph 加载完成）
            if http_probe_ready(probe_port) {
                emit_log(
                    &app_probe,
                    "system",
                    format!("服务已就绪 (http://127.0.0.1:{probe_port})"),
                );
                // 先注册 Provider 并切换默认，再广播 ready：前端收到事件后
                // 重新拉取设置时就能看到本地模型和新的默认 Provider。
                register_runtime_provider(
                    &app_probe,
                    &probe_model_name,
                    probe_port,
                    probe_context_size,
                    probe_default_max_tokens,
                );
                emit_server_lifecycle(&app_probe, "ready", None, None);
                return;
            }

            if start_time.elapsed() > timeout {
                emit_server_lifecycle(
                    &app_probe,
                    "failed",
                    None,
                    Some("服务启动超时 (接口未就绪)".into()),
                );
                return;
            }

            std::thread::sleep(Duration::from_millis(350));
        }
    });

    Ok(status)
}

#[tauri::command]
pub fn llm_stop_server(app: AppHandle, state: State<'_, ProcessState>) -> Result<ServerStatus, String> {
    let lifecycle = PROCESS_LIFECYCLE_LOCK.lock().map_err(|_| "进程生命周期锁已损坏")?;

    // 先广播 stopped，保证事件先于任何轮询观察到 running=false，
    // 前端据此把本次退出标记为主动停止，绝不误判为「服务异常」
    emit_server_lifecycle(&app, "stopped", Some(ServerStatus::default()), None);

    let managed = { state.0.lock().map_err(|_| "进程状态锁已损坏")?.take() };
    if let Some(mut managed) = managed {
        crate::llm_runtime::idle::clear_activity();
        kill_managed_child(&mut managed);
        emit_log(&app, "system", "本地模型服务已停止");
    } else {
        emit_log(&app, "system", "本地模型服务未在运行");
    }
    drop(lifecycle);
    Ok(ServerStatus::default())
}

#[tauri::command]
pub fn llm_server_status(state: State<'_, ProcessState>) -> Result<ServerStatus, String> {
    let mut guard = state.0.lock().map_err(|_| "进程状态锁已损坏")?;
    if let Some(managed) = guard.as_mut() {
        match managed.child.try_wait() {
            Ok(Some(_)) => {
                *guard = None;
                Ok(ServerStatus::default())
            }
            Ok(None) => Ok(managed.status.clone()),
            Err(error) => Err(error.to_string()),
        }
    } else {
        Ok(ServerStatus::default())
    }
}

/// 增量读取 NInfer --request-log-jsonl 新写入的记录。
/// 前端轮询调用：只返回自上次调用以来追加的完整行；轮转时游标归零重读。
#[tauri::command]
pub fn llm_read_request_log(state: State<'_, ProcessState>) -> Result<Vec<serde_json::Value>, String> {
    let mut guard = state.0.lock().map_err(|_| "进程状态锁已损坏")?;
    let Some(tail) = guard.as_mut().and_then(|m| m.request_log.as_mut()) else {
        return Ok(Vec::new());
    };
    let size = match fs::metadata(&tail.path) {
        Ok(meta) => meta.len(),
        Err(_) => return Ok(Vec::new()),
    };
    if size < tail.offset {
        tail.offset = 0;
    }
    if size <= tail.offset {
        return Ok(Vec::new());
    }
    let want = ((size - tail.offset) as usize).min(4 * 1024 * 1024);
    let buf = {
        use std::io::{Read, Seek, SeekFrom};
        let mut file = fs::File::open(&tail.path).map_err(|error| error.to_string())?;
        file.seek(SeekFrom::Start(tail.offset))
            .map_err(|error| error.to_string())?;
        let mut buf = vec![0u8; want];
        file.read_exact(&mut buf).map_err(|error| error.to_string())?;
        buf
    };
    // 只消费到最后一个完整换行为止：半行残片留给下次调用拼接
    let consumed = match buf.iter().rposition(|&b| b == b'\n') {
        Some(pos) => tail.offset + (pos as u64) + 1,
        None => return Ok(Vec::new()),
    };
    let text = String::from_utf8_lossy(&buf[..(consumed - tail.offset) as usize]).to_string();
    tail.offset = consumed;
    let mut records = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(line) {
            let event = value.get("event").and_then(|v| v.as_str()).unwrap_or("");
            if event == "throughput" {
                continue;
            }
            records.push(value);
        }
    }
    Ok(records)
}

/// 应用退出时调用：确保引擎子进程不会滞留后台占用显存。
pub fn shutdown(state: &ProcessState) {
    std::sync::atomic::AtomicBool::store(&EXITING, true, std::sync::atomic::Ordering::SeqCst);
    // 与 llm_start_server 串行化：若启动正在进行，等它落位后再杀，杜绝"启动后置孤儿"
    let _lifecycle = PROCESS_LIFECYCLE_LOCK.lock();
    if let Ok(mut guard) = state.0.lock() {
        if let Some(mut managed) = guard.take() {
            kill_managed_child(&mut managed);
        }
    }
}
