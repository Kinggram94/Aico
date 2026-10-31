use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::webview::{NewWindowResponse, WebviewBuilder};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, WebviewUrl,
};
use url::Url;

use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use crate::comfy::{ComfyLocalStatus, ComfyMaintenance, ComfyMaintenanceStatus, COMFY_PORT};
use crate::error::{AppError, AppResult};
use crate::state::AppState;

const UPDATE_DEADLINE: Duration = Duration::from_secs(30 * 60);
const UPDATE_POLL: Duration = Duration::from_secs(2);

const CHECK_UPDATES_CONCURRENCY: usize = 4;
const GIT_QUERY_TIMEOUT: Duration = Duration::from_secs(60);
const GIT_CHECK_FETCH_TIMEOUT: Duration = Duration::from_secs(180);
const GIT_UPDATE_TIMEOUT: Duration = Duration::from_secs(300);
const GIT_CLONE_TIMEOUT: Duration = Duration::from_secs(900);
const DEPENDENCY_TIMEOUT: Duration = Duration::from_secs(1800);

fn silent_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = Command::new(program);
        command.creation_flags(0x0800_0000);
        command
    }
    #[cfg(not(windows))]
    {
        Command::new(program)
    }
}

fn git_command() -> Command {
    let mut command = silent_command("git");
    command.env("GIT_TERMINAL_PROMPT", "0");
    command
}

fn collect_pipe(handle: Option<std::thread::JoinHandle<Vec<u8>>>) -> Vec<u8> {
    handle
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default()
}

fn run_command(
    mut command: Command,
    timeout: Duration,
    maintenance: Option<&ComfyMaintenance>,
) -> Result<Output, String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("无法启动进程：{error}"))?;
    let stdout = child.stdout.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut data = Vec::new();
            let _ = pipe.read_to_end(&mut data);
            data
        })
    });
    let stderr = child.stderr.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut data = Vec::new();
            let _ = pipe.read_to_end(&mut data);
            data
        })
    });
    let started = Instant::now();
    loop {
        if maintenance.is_some_and(ComfyMaintenance::is_cancelled) {
            crate::comfy::kill_tree(child.id());
            let _ = child.wait();
            let _ = collect_pipe(stdout);
            let _ = collect_pipe(stderr);
            return Err("任务已取消".into());
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                return Ok(Output {
                    status,
                    stdout: collect_pipe(stdout),
                    stderr: collect_pipe(stderr),
                });
            }
            Ok(None) => {}
            Err(error) => {
                crate::comfy::kill_tree(child.id());
                let _ = child.wait();
                return Err(format!("等待进程失败：{error}"));
            }
        }
        if started.elapsed() >= timeout {
            crate::comfy::kill_tree(child.id());
            let _ = child.wait();
            let _ = collect_pipe(stdout);
            let _ = collect_pipe(stderr);
            return Err(format!("命令执行超时（{} 秒）", timeout.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn git_output(path: &Path, args: &[&str]) -> Result<Output, String> {
    let mut command = git_command();
    command.args(["-C"]).arg(path).args(args);
    run_command(command, GIT_QUERY_TIMEOUT, None)
}

fn git_output_controlled(
    path: &Path,
    args: &[&str],
    timeout: Duration,
    maintenance: &ComfyMaintenance,
) -> Result<Output, String> {
    let mut command = git_command();
    command.args(["-C"]).arg(path).args(args);
    run_command(command, timeout, Some(maintenance))
}

const EMBEDDED_LABEL: &str = "comfy-embedded";
const EMBEDDED_URL: &str = "http://127.0.0.1:8188/";
static EMBEDDED_READY: AtomicBool = AtomicBool::new(false);

fn embedded_webview(app: &AppHandle) -> Option<tauri::Webview<tauri::Wry>> {
    app.get_window("main")?
        .webviews()
        .into_iter()
        .find(|webview| webview.label() == EMBEDDED_LABEL)
}

#[tauri::command]
pub async fn comfy_embedded_place(
    app: AppHandle,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    visible: bool,
) -> AppResult<()> {
    let width = width.max(1.0);
    let height = height.max(1.0);
    if let Some(webview) = embedded_webview(&app) {
        webview
            .set_position(LogicalPosition::new(x, y))
            .map_err(|error| AppError::msg(format!("定位内嵌画布失败：{error}")))?;
        webview
            .set_size(LogicalSize::new(width, height))
            .map_err(|error| AppError::msg(format!("调整内嵌画布失败：{error}")))?;
        if visible {
            webview
                .show()
                .map_err(|error| AppError::msg(format!("显示内嵌画布失败：{error}")))?;
        } else {
            webview
                .hide()
                .map_err(|error| AppError::msg(format!("隐藏内嵌画布失败：{error}")))?;
        }
        return Ok(());
    }

    let Some(window) = app.get_window("main") else {
        return Err(AppError::msg("主窗口不可用"));
    };
    let url = Url::parse(EMBEDDED_URL)
        .map_err(|error| AppError::msg(format!("画布地址无效：{error}")))?;
    EMBEDDED_READY.store(false, Ordering::SeqCst);
    let handle = app.clone();
    let builder = WebviewBuilder::new(EMBEDDED_LABEL, WebviewUrl::External(url))
        .on_new_window(|_url, _features| NewWindowResponse::Deny)
        .on_page_load(move |_webview, _payload| {
            EMBEDDED_READY.store(true, Ordering::SeqCst);
            let _ = handle.emit("comfy-embedded-loaded", ());
        });
    let webview = window
        .add_child(
            builder,
            LogicalPosition::new(x, y),
            LogicalSize::new(width, height),
        )
        .map_err(|error| AppError::msg(format!("创建内嵌画布失败：{error}")))?;
    if visible {
        webview
            .show()
            .map_err(|error| AppError::msg(format!("显示内嵌画布失败：{error}")))?;
    } else {
        webview
            .hide()
            .map_err(|error| AppError::msg(format!("隐藏内嵌画布失败：{error}")))?;
    }
    Ok(())
}

#[tauri::command]
pub fn comfy_embedded_hide(app: AppHandle) -> AppResult<()> {
    if let Some(webview) = embedded_webview(&app) {
        webview
            .hide()
            .map_err(|error| AppError::msg(format!("隐藏内嵌画布失败：{error}")))?;
    }
    Ok(())
}

#[tauri::command]
pub fn comfy_embedded_reload(app: AppHandle) -> AppResult<()> {
    if let Some(webview) = embedded_webview(&app) {
        EMBEDDED_READY.store(false, Ordering::SeqCst);
        webview
            .hide()
            .map_err(|error| AppError::msg(format!("隐藏内嵌画布失败：{error}")))?;
        webview
            .reload()
            .map_err(|error| AppError::msg(format!("刷新内嵌画布失败：{error}")))?;
    }
    Ok(())
}

#[tauri::command]
pub fn comfy_embedded_ready() -> bool {
    EMBEDDED_READY.load(Ordering::SeqCst)
}

#[tauri::command]
pub fn comfy_local_status(state: State<'_, AppState>) -> ComfyLocalStatus {
    state.inner.comfy.status()
}

/// 以局域网地址访问本地 ComfyUI（仅在画布以 --listen 0.0.0.0 启动时可用）。
#[tauri::command]
pub fn comfy_lan_url() -> Option<String> {
    crate::remote::lan_ip(COMFY_PORT)
}

/// 取消一个 ComfyUI 生成任务：排队中的从队列移除，进行中的中断。
/// 走 ComfyUI 原生 HTTP 接口，不依赖 MCP 连接。
#[tauri::command]
pub async fn comfy_cancel_generation(prompt_id: String) -> AppResult<String> {
    let base = format!("http://127.0.0.1:{COMFY_PORT}");
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|error| AppError::msg(format!("创建请求失败：{error}")))?;
    let queue: Value = client
        .get(format!("{base}/queue"))
        .send()
        .await
        .map_err(|error| AppError::msg(format!("无法连接 ComfyUI：{error}")))?
        .json()
        .await
        .map_err(|error| AppError::msg(format!("读取队列失败：{error}")))?;
    let in_queue = |list: &str| {
        queue
            .get(list)
            .and_then(Value::as_array)
            .map(|items| {
                items.iter().any(|item| {
                    item.get("prompt")
                        .and_then(Value::as_array)
                        .and_then(|parts| parts.last())
                        .and_then(Value::as_str)
                        == Some(prompt_id.as_str())
                })
            })
            .unwrap_or(false)
    };
    if in_queue("queue_running") {
        client
            .post(format!("{base}/interrupt"))
            .send()
            .await
            .map_err(|error| AppError::msg(format!("中断生成失败：{error}")))?;
        return Ok("已中断正在生成的任务".into());
    }
    if in_queue("queue_pending") {
        client
            .post(format!("{base}/queue"))
            .json(&serde_json::json!({ "delete": [prompt_id] }))
            .send()
            .await
            .map_err(|error| AppError::msg(format!("移除队列任务失败：{error}")))?;
        return Ok("已从队列移除任务".into());
    }
    Ok("任务已不在队列中（可能已完成或已被取消）".into())
}

#[tauri::command]
pub fn comfy_local_start(state: State<'_, AppState>) -> AppResult<ComfyLocalStatus> {
    let settings = state.inner.settings.public().comfyui;
    let result = state
        .inner
        .comfy
        .start(&settings.portable_path, &settings.launch_args)?;
    if result.state != "external" {
        state.inner.comfy_maintenance.mark_restarted();
    }
    Ok(result)
}

#[tauri::command]
pub fn comfy_local_stop(state: State<'_, AppState>) -> AppResult<ComfyLocalStatus> {
    state.inner.comfy.stop()
}

#[tauri::command]
pub fn comfy_local_restart(state: State<'_, AppState>) -> AppResult<ComfyLocalStatus> {
    let maintenance = state.inner.comfy_maintenance.status();
    if matches!(maintenance.state.as_str(), "starting" | "running") {
        return Err(AppError::msg("更新任务正在执行，完成后才能重启 ComfyUI"));
    }
    let settings = state.inner.settings.public().comfyui;
    if settings.portable_path.trim().is_empty() {
        return Err(AppError::msg("请先选择 ComfyUI 便携包文件夹"));
    }
    let current = state.inner.comfy.status();
    if current.state == "external" {
        return Err(AppError::msg(
            "外部 ComfyUI 不由 Aico 管理，请在启动它的程序中重启",
        ));
    }
    if matches!(
        current.state.as_str(),
        "running" | "starting" | "error"
    ) {
        let _ = state.inner.comfy.stop()?;
    }
    let result = state
        .inner
        .comfy
        .start(&settings.portable_path, &settings.launch_args)?;
    state.inner.comfy_maintenance.mark_restarted();
    Ok(result)
}

#[tauri::command]
pub fn comfy_maintenance_status(state: State<'_, AppState>) -> ComfyMaintenanceStatus {
    state.inner.comfy_maintenance.status()
}

#[tauri::command]
pub fn comfy_maintenance_cancel(state: State<'_, AppState>) -> ComfyMaintenanceStatus {
    state.inner.comfy_maintenance.cancel();
    state.inner.comfy_maintenance.status()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComfyNodeView {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub has_git: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComfyNodeUpdateView {
    pub id: String,
    pub has_update: bool,
    pub behind: u32,
    pub error: Option<String>,
}

fn nodes_context(state: &AppState) -> AppResult<(PathBuf, PathBuf)> {
    let settings = state.inner.settings.public().comfyui;
    let root = crate::comfy::portable_root(&settings.portable_path)
        .ok_or_else(|| AppError::msg("请先选择有效的 ComfyUI 便携包路径"))?;
    let custom_nodes = root.join("ComfyUI").join("custom_nodes");
    if !custom_nodes.is_dir() {
        return Err(AppError::msg("未找到 ComfyUI/custom_nodes 目录"));
    }
    Ok((
        custom_nodes,
        root.join("python_embeded").join("python.exe"),
    ))
}

fn ensure_nodes_stopped(state: &AppState) -> AppResult<()> {
    let status = state.inner.comfy.status();
    if matches!(
        status.state.as_str(),
        "running" | "starting" | "stopping" | "external"
    ) {
        return Err(AppError::msg("请先停止画布，再管理自定义节点"));
    }
    Ok(())
}

fn valid_node_id(id: &str) -> bool {
    !id.is_empty()
        && id != "."
        && id != ".."
        && !id.contains(['/', '\\'])
        && !id.contains(':')
}

fn find_node_path(custom_nodes: &Path, id: &str) -> Option<PathBuf> {
    if !valid_node_id(id) {
        return None;
    }
    let direct = custom_nodes.join(id);
    if direct.is_dir() {
        return Some(direct);
    }
    let disabled = custom_nodes.join(format!("{id}.disabled"));
    disabled.is_dir().then_some(disabled)
}

fn list_nodes(custom_nodes: &Path) -> Vec<ComfyNodeView> {
    let mut nodes: BTreeMap<String, ComfyNodeView> = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir(custom_nodes) else {
        return Vec::new();
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() || file_type.is_symlink() {
            continue;
        }
        let raw = entry.file_name().to_string_lossy().to_string();
        if raw.starts_with('.') || raw == "__pycache__" {
            continue;
        }
        let (id, enabled) = if let Some(stripped) = raw.strip_suffix(".disabled") {
            (stripped.to_string(), false)
        } else {
            (raw.clone(), true)
        };
        if id.is_empty() {
            continue;
        }
        let has_git = entry.path().join(".git").is_dir();
        let view = ComfyNodeView {
            id: id.clone(),
            name: id.clone(),
            enabled,
            has_git,
        };
        match nodes.get(&id) {
            Some(existing) if existing.enabled => {}
            _ => {
                nodes.insert(id, view);
            }
        }
    }
    nodes.into_values().collect()
}

#[tauri::command]
pub fn comfy_nodes_list(state: State<'_, AppState>) -> AppResult<Vec<ComfyNodeView>> {
    let (custom_nodes, _) = nodes_context(&state)?;
    Ok(list_nodes(&custom_nodes))
}

#[tauri::command]
pub async fn comfy_nodes_check_updates(
    state: State<'_, AppState>,
) -> AppResult<Vec<ComfyNodeUpdateView>> {
    if matches!(
        state.inner.comfy_maintenance.status().state.as_str(),
        "starting" | "running"
    ) {
        return Err(AppError::msg("已有 ComfyUI 维护任务正在执行，请等待完成"));
    }
    let (custom_nodes, _) = nodes_context(&state)?;
    let targets: Vec<(String, PathBuf)> = list_nodes(&custom_nodes)
        .into_iter()
        .filter(|node| node.has_git)
        .filter_map(|node| {
            find_node_path(&custom_nodes, &node.id).map(|path| (node.id, path))
        })
        .collect();
    tauri::async_runtime::spawn_blocking(move || {
        let mut pending = targets.into_iter();
        let mut results = Vec::new();
        loop {
            let batch: Vec<_> = pending
                .by_ref()
                .take(CHECK_UPDATES_CONCURRENCY)
                .collect();
            if batch.is_empty() {
                break;
            }
            let handles: Vec<_> = batch
                .into_iter()
                .map(|(id, path)| {
                    std::thread::spawn(move || match node_behind_count(&path) {
                        Ok(behind) => ComfyNodeUpdateView {
                            id,
                            has_update: behind > 0,
                            behind,
                            error: None,
                        },
                        Err(error) => ComfyNodeUpdateView {
                            id,
                            has_update: false,
                            behind: 0,
                            error: Some(error),
                        },
                    })
                })
                .collect();
            results.extend(handles.into_iter().filter_map(|handle| handle.join().ok()));
        }
        results
    })
    .await
    .map_err(|error| AppError::msg(format!("检测节点更新失败：{error}")))
}

#[tauri::command]
pub fn comfy_node_set_enabled(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> AppResult<Vec<ComfyNodeView>> {
    ensure_nodes_stopped(&state)?;
    let (custom_nodes, _) = nodes_context(&state)?;
    let path = find_node_path(&custom_nodes, &id)
        .ok_or_else(|| AppError::msg("节点不存在"))?;
    let currently_disabled = path
        .file_name()
        .map(|name| name.to_string_lossy().ends_with(".disabled"))
        .unwrap_or(false);
    if enabled == !currently_disabled {
        return Ok(list_nodes(&custom_nodes));
    }
    let target = if enabled {
        path.with_file_name(&id)
    } else {
        path.with_file_name(format!("{id}.disabled"))
    };
    if target.exists() {
        return Err(AppError::msg("目标节点目录已存在"));
    }
    std::fs::rename(&path, &target)?;
    Ok(list_nodes(&custom_nodes))
}

#[tauri::command]
pub fn comfy_node_uninstall(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<Vec<ComfyNodeView>> {
    ensure_nodes_stopped(&state)?;
    let (custom_nodes, _) = nodes_context(&state)?;
    let path = find_node_path(&custom_nodes, &id)
        .ok_or_else(|| AppError::msg("节点不存在"))?;
    std::fs::remove_dir_all(&path)?;
    Ok(list_nodes(&custom_nodes))
}

#[tauri::command]
pub fn comfy_node_update(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<ComfyMaintenanceStatus> {
    ensure_nodes_stopped(&state)?;
    let (custom_nodes, python) = nodes_context(&state)?;
    let path = find_node_path(&custom_nodes, &id)
        .ok_or_else(|| AppError::msg("节点不存在"))?;
    if !path.join(".git").is_dir() {
        return Err(AppError::msg("该节点不是 Git 仓库，无法自动更新"));
    }
    if matches!(
        state.inner.comfy_maintenance.status().state.as_str(),
        "starting" | "running"
    ) {
        return Err(AppError::msg("已有 ComfyUI 维护任务正在执行，请等待完成"));
    }
    state.inner.comfy_maintenance.begin("node-update")?;
    let maintenance = state.inner.comfy_maintenance.clone();
    let name = id.clone();
    std::thread::spawn(move || {
        if let Err(error) = run_update_node(&maintenance, &name, &path, &python) {
            maintenance.fail(error);
        }
    });
    Ok(state.inner.comfy_maintenance.status())
}

#[tauri::command]
pub fn comfy_kernel_update(
    state: State<'_, AppState>,
    channel: String,
) -> AppResult<ComfyMaintenanceStatus> {
    let channel = channel.trim().to_lowercase();
    if !matches!(channel.as_str(), "stable" | "dev") {
        return Err(AppError::msg("不支持的 ComfyUI 更新通道"));
    }
    ensure_nodes_stopped(&state)?;
    let settings = state.inner.settings.public().comfyui;
    let root = crate::comfy::portable_root(&settings.portable_path)
        .ok_or_else(|| AppError::msg("请先选择有效的 ComfyUI 便携包路径"))?;
    let comfy_dir = root.join("ComfyUI");
    if !comfy_dir.join(".git").is_dir() {
        return Err(AppError::msg(
            "当前 ComfyUI 不是 Git 仓库，无法在停止状态更新内核",
        ));
    }
    if matches!(
        state.inner.comfy_maintenance.status().state.as_str(),
        "starting" | "running"
    ) {
        return Err(AppError::msg("已有 ComfyUI 维护任务正在执行，请等待完成"));
    }
    state.inner.comfy_maintenance.begin("kernel-update")?;
    let maintenance = state.inner.comfy_maintenance.clone();
    let python = root.join("python_embeded").join("python.exe");
    std::thread::spawn(move || {
        if let Err(error) = run_update_kernel(&maintenance, &comfy_dir, &python, &channel) {
            maintenance.fail(error);
        }
    });
    Ok(state.inner.comfy_maintenance.status())
}

#[tauri::command]
pub fn comfy_install_node(
    state: State<'_, AppState>,
    git_url: String,
) -> AppResult<ComfyMaintenanceStatus> {
    let url = git_url.trim().to_string();
    if url.len() > 500
        || !["https://", "http://", "ssh://", "git://", "git@"]
            .iter()
            .any(|prefix| url.starts_with(prefix))
    {
        return Err(AppError::msg("请输入有效的 Git 仓库地址"));
    }
    let settings = state.inner.settings.public().comfyui;
    let root = crate::comfy::portable_root(&settings.portable_path)
        .ok_or_else(|| AppError::msg("请先选择有效的 ComfyUI 便携包路径"))?;
    let custom_nodes = root.join("ComfyUI").join("custom_nodes");
    if !custom_nodes.is_dir() {
        return Err(AppError::msg("未找到 ComfyUI/custom_nodes 目录"));
    }
    let name = repo_name(&url)?;
    let dest = custom_nodes.join(&name);
    if dest.exists() {
        return Err(AppError::msg(format!(
            "节点目录已存在：{}",
            dest.display()
        )));
    }
    ensure_nodes_stopped(&state)?;
    if matches!(
        state.inner.comfy_maintenance.status().state.as_str(),
        "starting" | "running"
    ) {
        return Err(AppError::msg("已有 ComfyUI 维护任务正在执行，请等待完成"));
    }
    state.inner.comfy_maintenance.begin("install")?;
    let maintenance = state.inner.comfy_maintenance.clone();
    let python = root.join("python_embeded").join("python.exe");
    std::thread::spawn(move || {
        if let Err(error) = run_install_node(&maintenance, &url, &name, &dest, &python) {
            maintenance.fail(error);
        }
    });
    Ok(state.inner.comfy_maintenance.status())
}

fn repo_name(url: &str) -> AppResult<String> {
    let trimmed = url.trim_end_matches('/').trim_end_matches(".git");
    let last = trimmed
        .rsplit(|ch| ch == '/' || ch == ':')
        .next()
        .unwrap_or("")
        .trim();
    let mut name = String::new();
    for ch in last.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == '.' {
            name.push(ch);
        } else if !name.ends_with('-') {
            name.push('-');
        }
    }
    let name = name
        .trim_matches(|ch| ch == '-' || ch == '.')
        .to_string();
    if name.is_empty() || name == "." || name == ".." {
        return Err(AppError::msg("无法从 Git 地址识别节点目录名"));
    }
    Ok(name)
}

fn run_install_node(
    maintenance: &ComfyMaintenance,
    url: &str,
    name: &str,
    dest: &Path,
    python: &Path,
) -> Result<(), String> {
    maintenance.progress(format!("正在克隆 {name}…"), 0, 0);
    let mut clone_command = git_command();
    clone_command.args(["clone", "--depth", "1", url]).arg(dest);
    let clone = run_command(clone_command, GIT_CLONE_TIMEOUT, Some(maintenance))?;
    if !clone.status.success() {
        let _ = std::fs::remove_dir_all(dest);
        return Err(format!("git clone 失败：{}", command_tail(&clone)));
    }
    maintenance.progress("正在初始化子模块…", 0, 0);
    sync_submodules(dest, maintenance)?;
    run_node_dependencies(maintenance, dest, python)?;
    maintenance.succeed(format!("已安装 {name}，重启 ComfyUI 后生效"));
    Ok(())
}

fn sync_submodules(path: &Path, maintenance: &ComfyMaintenance) -> Result<(), String> {
    let output = git_output_controlled(
        path,
        &["submodule", "update", "--init", "--recursive"],
        GIT_UPDATE_TIMEOUT,
        maintenance,
    )?;
    if !output.status.success() {
        return Err(format!("同步子模块失败：{}", command_tail(&output)));
    }
    Ok(())
}

fn git_text(path: &Path, args: &[&str]) -> Result<String, String> {
    let output = git_output(path, args)?;
    if !output.status.success() {
        return Err(command_tail(&output));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn fetch_repo(
    path: &Path,
    timeout: Duration,
    maintenance: Option<&ComfyMaintenance>,
) -> Result<(), String> {
    let mut command = git_command();
    command
        .args(["-C"])
        .arg(path)
        .args(["fetch", "--all", "--tags", "--prune"]);
    let output = run_command(command, timeout, maintenance)?;
    if !output.status.success() {
        return Err(format!("git fetch 失败：{}", command_tail(&output)));
    }
    Ok(())
}

fn current_branch(path: &Path) -> Option<String> {
    let output = git_output(path, &["symbolic-ref", "--quiet", "--short", "HEAD"]).ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!value.is_empty()).then_some(value)
}

fn remote_default_branch(path: &Path) -> Option<String> {
    if let Ok(output) = git_output(path, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
    {
        if output.status.success() {
            let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if let Some(name) = value.strip_prefix("origin/").filter(|name| !name.is_empty()) {
                return Some(name.to_string());
            }
        }
    }
    if let Ok(output) = git_output(path, &["ls-remote", "--symref", "origin", "HEAD"]) {
        if output.status.success() {
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                if let Some(rest) = line.strip_prefix("ref: refs/heads/") {
                    if let Some(name) = rest.split_whitespace().next() {
                        return Some(name.to_string());
                    }
                }
            }
        }
    }
    for candidate in ["main", "master"] {
        let target = format!("origin/{candidate}");
        if git_output(path, &["rev-parse", "--verify", &target])
            .ok()
            .is_some_and(|output| output.status.success())
        {
            return Some(candidate.to_string());
        }
    }
    None
}

fn latest_stable_tag(path: &Path) -> Option<String> {
    let tags = git_text(path, &["tag", "--sort=-v:refname"]).ok()?;
    tags.lines().map(str::trim).find_map(|tag| {
        let bare = tag
            .strip_prefix('v')
            .or_else(|| tag.strip_prefix('V'))
            .unwrap_or(tag);
        let parts: Vec<&str> = bare.split('.').collect();
        (parts.len() >= 2
            && !bare.contains('-')
            && parts
                .iter()
                .all(|part| !part.is_empty() && part.chars().all(|ch| ch.is_ascii_digit())))
        .then_some(tag.to_string())
    })
}

fn node_behind_count(path: &Path) -> Result<u32, String> {
    fetch_repo(path, GIT_CHECK_FETCH_TIMEOUT, None)?;
    let target = if let Some(branch) = current_branch(path) {
        let upstream = git_text(path, &["rev-parse", "--abbrev-ref", "@{u}"])
            .ok()
            .filter(|value| !value.is_empty());
        if let Some(upstream) = upstream {
            upstream
        } else {
            let remote_branch = format!("origin/{branch}");
            if git_output(path, &["rev-parse", "--verify", &remote_branch])
                .ok()
                .is_some_and(|output| output.status.success())
            {
                remote_branch
            } else {
                return Err(format!("当前分支 {branch} 没有可用的远端分支"));
            }
        }
    } else {
        let branch = remote_default_branch(path)
            .ok_or_else(|| "无法识别远端默认分支".to_string())?;
        format!("origin/{branch}")
    };
    let count = git_text(path, &["rev-list", "--count", &format!("HEAD..{target}")])?;
    count
        .parse::<u32>()
        .map_err(|_| format!("无法解析远端领先提交数：{count}"))
}

fn update_git_checkout(
    path: &Path,
    maintenance: &ComfyMaintenance,
) -> Result<String, String> {
    fetch_repo(path, GIT_UPDATE_TIMEOUT, Some(maintenance))?;
    if let Some(branch) = current_branch(path) {
        let upstream = git_output(path, &["rev-parse", "--abbrev-ref", "@{u}"])
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
            .filter(|value| !value.is_empty());
        if let Some(upstream) = upstream {
            let merged = git_output_controlled(
                path,
                &["merge", "--ff-only", &upstream],
                GIT_UPDATE_TIMEOUT,
                maintenance,
            )?;
            if !merged.status.success() {
                return Err(format!("git merge 失败：{}", command_tail(&merged)));
            }
            return Ok(branch);
        }
        let remote_branch = format!("origin/{branch}");
        if git_output(path, &["rev-parse", "--verify", &remote_branch])
            .ok()
            .is_some_and(|output| output.status.success())
        {
            let merged = git_output_controlled(
                path,
                &["merge", "--ff-only", &remote_branch],
                GIT_UPDATE_TIMEOUT,
                maintenance,
            )?;
            if !merged.status.success() {
                return Err(format!("git merge 失败：{}", command_tail(&merged)));
            }
            return Ok(branch);
        }
        return Err(format!("当前分支 {branch} 没有可用的远端分支"));
    }
    let branch =
        remote_default_branch(path).ok_or_else(|| "无法识别远端默认分支".to_string())?;
    let target = format!("origin/{branch}");
    let checkout = git_output_controlled(
        path,
        &["checkout", "-B", &branch, &target],
        GIT_UPDATE_TIMEOUT,
        maintenance,
    )?;
    if !checkout.status.success() {
        return Err(format!(
            "节点处于 detached HEAD，切换到 {branch} 失败（可能有本地修改）：{}",
            command_tail(&checkout)
        ));
    }
    Ok(branch)
}

fn run_update_kernel(
    maintenance: &ComfyMaintenance,
    comfy_dir: &Path,
    python: &Path,
    channel: &str,
) -> Result<(), String> {
    maintenance.progress("正在获取 ComfyUI 更新…", 0, 0);
    fetch_repo(comfy_dir, GIT_UPDATE_TIMEOUT, Some(maintenance))?;
    if channel == "dev" {
        let branch = remote_default_branch(comfy_dir)
            .ok_or_else(|| "无法识别 ComfyUI 开发分支".to_string())?;
        maintenance.progress(format!("正在切换到开发版 {branch}…"), 0, 0);
        let checkout = git_output_controlled(
            comfy_dir,
            &["checkout", "-f", "-B", &branch, &format!("origin/{branch}")],
            GIT_UPDATE_TIMEOUT,
            maintenance,
        )?;
        if !checkout.status.success() {
            return Err(format!("切换开发版失败：{}", command_tail(&checkout)));
        }
    } else {
        let tag = latest_stable_tag(comfy_dir)
            .ok_or_else(|| "未找到稳定版标签，请切换到开发版".to_string())?;
        maintenance.progress(format!("正在切换到稳定版 {tag}…"), 0, 0);
        let checkout = git_output_controlled(
            comfy_dir,
            &["checkout", "-f", &tag],
            GIT_UPDATE_TIMEOUT,
            maintenance,
        )?;
        if !checkout.status.success() {
            return Err(format!("切换稳定版失败：{}", command_tail(&checkout)));
        }
    }
    sync_submodules(comfy_dir, maintenance)?;
    run_requirements(maintenance, comfy_dir, python)?;
    maintenance.succeed(format!(
        "ComfyUI 已更新到{}，重启画布后生效",
        if channel == "dev" { "开发版" } else { "稳定版" }
    ));
    Ok(())
}

fn run_update_node(
    maintenance: &ComfyMaintenance,
    name: &str,
    path: &Path,
    python: &Path,
) -> Result<(), String> {
    maintenance.progress(format!("正在更新 {name}…"), 0, 0);
    let branch = update_git_checkout(path, maintenance)?;
    maintenance.progress(format!("已更新 {name}（{branch}），正在同步子模块…"), 0, 0);
    sync_submodules(path, maintenance)?;
    run_node_dependencies(maintenance, path, python)?;
    maintenance.succeed(format!("{name} 已更新，重启 ComfyUI 后生效"));
    Ok(())
}

fn run_requirements(
    maintenance: &ComfyMaintenance,
    path: &Path,
    python: &Path,
) -> Result<(), String> {
    let requirements = path.join("requirements.txt");
    if !requirements.is_file() {
        return Ok(());
    }
    maintenance.progress("正在安装依赖（requirements.txt）…", 0, 0);
    let mut install_command = silent_command(python);
    install_command
        .args(["-s", "-m", "pip", "install", "--disable-pip-version-check", "-r"])
        .arg(&requirements)
        .current_dir(path);
    let install = run_command(install_command, DEPENDENCY_TIMEOUT, Some(maintenance))?;
    if !install.status.success() {
        return Err(format!("依赖安装失败：{}", command_tail(&install)));
    }
    Ok(())
}

fn run_node_dependencies(
    maintenance: &ComfyMaintenance,
    path: &Path,
    python: &Path,
) -> Result<(), String> {
    run_requirements(maintenance, path, python)?;

    let install_py = path.join("install.py");
    if install_py.is_file() {
        maintenance.progress("正在执行节点安装脚本（install.py）…", 0, 0);
        let mut install_command = silent_command(python);
        install_command.arg("-s").arg(&install_py).current_dir(path);
        let install = run_command(install_command, DEPENDENCY_TIMEOUT, Some(maintenance))?;
        if !install.status.success() {
            return Err(format!("install.py 执行失败：{}", command_tail(&install)));
        }
    }
    Ok(())
}

#[cfg(test)]
mod install_tests {
    use super::{git_command, node_behind_count, repo_name};
    use std::path::Path;

    fn git(cwd: &Path, args: &[&str]) {
        let output = git_command()
            .arg("-C")
            .arg(cwd)
            .args(args)
            .output()
            .expect("git should be available");
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn extracts_repo_directory_names() {
        assert_eq!(
            repo_name("https://github.com/owner/node.git").unwrap(),
            "node"
        );
        assert_eq!(
            repo_name("git@github.com:owner/My-Node.git").unwrap(),
            "My-Node"
        );
        assert_eq!(repo_name("https://github.com/owner").unwrap(), "owner");
        assert!(repo_name("https://github.com/---").is_err());
    }

    #[test]
    fn counts_commits_behind_remote() {
        let root = std::env::temp_dir().join(format!(
            "aico-node-check-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let remote = root.join("remote.git");
        let work = root.join("work");
        let clone = root.join("clone");
        std::fs::create_dir_all(&root).unwrap();
        let remote_text = remote.to_string_lossy().to_string();
        let work_text = work.to_string_lossy().to_string();
        let clone_text = clone.to_string_lossy().to_string();

        git(&root, &["init", "--bare", &remote_text]);
        git(&root, &["clone", &remote_text, &work_text]);
        git(&work, &["config", "user.email", "test@aico.local"]);
        git(&work, &["config", "user.name", "Aico Test"]);
        std::fs::write(work.join("first.txt"), "one").unwrap();
        git(&work, &["add", "."]);
        git(&work, &["commit", "-m", "first"]);
        git(&work, &["push", "-u", "origin", "HEAD"]);
        git(&root, &["clone", &remote_text, &clone_text]);
        assert_eq!(node_behind_count(&clone).unwrap(), 0);

        std::fs::write(work.join("second.txt"), "two").unwrap();
        git(&work, &["add", "."]);
        git(&work, &["commit", "-m", "second"]);
        git(&work, &["push"]);
        assert_eq!(node_behind_count(&clone).unwrap(), 1);

        let _ = std::fs::remove_dir_all(&root);
    }
}

fn command_tail(output: &std::process::Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stderr).to_string();
    if text.trim().is_empty() {
        text = String::from_utf8_lossy(&output.stdout).to_string();
    }
    let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    let tail = lines
        .iter()
        .rev()
        .take(4)
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("\n");
    let tail: String = tail.chars().take(800).collect();
    if tail.is_empty() {
        format!("命令退出码 {:?}", output.status.code())
    } else {
        tail
    }
}

#[tauri::command]
pub async fn comfy_maintenance_update(
    state: State<'_, AppState>,
    kind: String,
) -> AppResult<ComfyMaintenanceStatus> {
    let kind = kind.trim().to_lowercase();
    if kind != "core" && kind != "nodes" {
        return Err(AppError::msg("不支持的更新类型"));
    }
    ensure_managed_running(&state)?;
    let client = manager_client()?;
    manager_version(&client).await.map_err(AppError::msg)?;
    state.inner.comfy_maintenance.begin(&kind)?;
    let maintenance = state.inner.comfy_maintenance.clone();
    let job_kind = kind.clone();
    tauri::async_runtime::spawn(async move {
        run_maintenance_job(maintenance, client, job_kind).await;
    });
    Ok(state.inner.comfy_maintenance.status())
}

fn ensure_managed_running(state: &AppState) -> AppResult<()> {
    let status = state.inner.comfy.status();
    if status.state == "external" {
        return Err(AppError::msg(
            "外部 ComfyUI 不由 Aico 更新，请在启动它的环境中更新",
        ));
    }
    if status.state != "running" {
        return Err(AppError::msg("请先启动本地 ComfyUI 再检查更新"));
    }
    if status.root.trim().is_empty() {
        return Err(AppError::msg("未识别到 Aico 管理的 ComfyUI 实例"));
    }
    Ok(())
}

fn manager_client() -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| AppError::msg(format!("无法创建更新客户端：{error}")))
}

fn manager_url(path: &str) -> String {
    format!("http://127.0.0.1:{COMFY_PORT}{path}")
}

async fn manager_version(client: &reqwest::Client) -> Result<String, String> {
    let response = client
        .get(manager_url("/manager/version"))
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .map_err(|error| format!("无法连接 ComfyUI Manager：{error}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "未检测到 ComfyUI-Manager（HTTP {}）；请确认自定义节点已安装且 ComfyUI 已启动",
            response.status().as_u16()
        ));
    }
    Ok(response
        .text()
        .await
        .unwrap_or_else(|_| "ComfyUI Manager".into())
        .trim()
        .to_string())
}

async fn run_maintenance_job(
    maintenance: ComfyMaintenance,
    client: reqwest::Client,
    kind: String,
) {
    if let Err(error) = run_maintenance_inner(&maintenance, &client, &kind).await {
        maintenance.fail(error);
    }
}

async fn run_maintenance_inner(
    maintenance: &ComfyMaintenance,
    client: &reqwest::Client,
    kind: &str,
) -> Result<(), String> {
    let (path, body, label) = if kind == "core" {
        (
            "/manager/queue/update_comfyui",
            serde_json::json!({}),
            "ComfyUI 内核",
        )
    } else {
        (
            "/manager/queue/update_all",
            serde_json::json!({ "mode": "default" }),
            "自定义节点",
        )
    };
    maintenance.progress(format!("正在提交{label}更新任务…"), 0, 0);
    let response = client
        .post(manager_url(path))
        .json(&body)
        .timeout(Duration::from_secs(300))
        .send()
        .await
        .map_err(|error| format!("提交更新任务失败：{error}"))?;
    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(match status.as_u16() {
            401 => "已有 ComfyUI 更新任务正在执行，请等待完成".into(),
            403 => format!(
                "ComfyUI Manager 安全策略拒绝更新：{}",
                first_line(&text, 240)
            ),
            _ => format!(
                "ComfyUI Manager 返回 HTTP {}：{}",
                status.as_u16(),
                first_line(&text, 240)
            ),
        });
    }

    let start = client
        .post(manager_url("/manager/queue/start"))
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|error| format!("启动更新队列失败：{error}"))?;
    if !start.status().is_success() {
        return Err(format!(
            "启动更新队列失败（HTTP {}）",
            start.status().as_u16()
        ));
    }

    let deadline = Instant::now() + UPDATE_DEADLINE;
    let started = Instant::now();
    let mut last_total = 0;
    loop {
        if Instant::now() >= deadline {
            return Err("更新超时（30 分钟），请查看 ComfyUI Manager 日志".into());
        }
        tokio::time::sleep(UPDATE_POLL).await;
        let response = client
            .get(manager_url("/manager/queue/status"))
            .timeout(Duration::from_secs(15))
            .send()
            .await
            .map_err(|error| format!("读取更新进度失败：{error}"))?;
        if !response.status().is_success() {
            return Err(format!(
                "读取更新进度失败（HTTP {}）",
                response.status().as_u16()
            ));
        }
        let value: Value = response
            .json()
            .await
            .map_err(|error| format!("更新进度格式无效：{error}"))?;
        let total = value
            .get("total_count")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32;
        let done = value
            .get("done_count")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32;
        let processing = value
            .get("is_processing")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if total > 0 {
            last_total = total;
        }
        let total = if last_total > 0 { last_total } else { total };
        maintenance.progress(
            if total > 0 {
                format!("正在更新{label}…（{done}/{total}）")
            } else {
                format!("正在更新{label}…")
            },
            total,
            done,
        );
        if !processing && total > 0 && done >= total {
            maintenance.succeed(format!(
                "{label}更新任务已结束，重启 ComfyUI 后生效；如有失败请查看 Manager 日志"
            ));
            return Ok(());
        }
        if !processing && total == 0 && started.elapsed() >= Duration::from_secs(20) {
            return Err("更新任务没有启动，请查看 ComfyUI Manager 日志".into());
        }
    }
}

fn first_line(text: &str, limit: usize) -> String {
    let line = text.lines().next().unwrap_or("").trim();
    let mut value: String = line.chars().take(limit).collect();
    if line.chars().count() > limit {
        value.push('…');
    }
    if value.is_empty() {
        "无详细信息".into()
    } else {
        value
    }
}

#[cfg(all(test, windows))]
mod runtime_tests {
    use super::{run_command, silent_command};
    use crate::comfy::ComfyMaintenance;
    use std::time::{Duration, Instant};

    #[test]
    fn cancels_running_command_and_kills_process() {
        let maintenance = ComfyMaintenance::new();
        maintenance.begin("test").unwrap();
        maintenance.cancel();
        let mut command = silent_command("cmd");
        command.args(["/C", "ping", "-n", "5", "127.0.0.1"]);
        let started = Instant::now();
        let result = run_command(command, Duration::from_secs(10), Some(&maintenance));
        assert_eq!(result.unwrap_err(), "任务已取消");
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn times_out_long_running_command() {
        let mut command = silent_command("cmd");
        command.args(["/C", "ping", "-n", "5", "127.0.0.1"]);
        let started = Instant::now();
        let result = run_command(command, Duration::from_millis(150), None);
        assert!(result.unwrap_err().contains("超时"));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
