use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::models::now_ms;

pub const COMFY_PORT: u16 = 8188;
const MAX_LOGS: usize = 220;
/// stdout/stderr 日志超过该大小后裁剪，避免长期运行无限增长。
const LOG_MAX_BYTES: u64 = 8 * 1024 * 1024;
const LOG_KEEP_BYTES: u64 = 512 * 1024;
const START_TIMEOUT: Duration = Duration::from_secs(180);
const PORT_PROBE_TIMEOUT: Duration = Duration::from_millis(250);
const RESERVED_ARGS: &[&str] = &[
    "--port",
    "--windows-standalone-build",
    "--disable-auto-launch",
    "--auto-launch",
    "--base-directory",
];

#[derive(Clone)]
pub struct ComfyLocalManager {
    inner: Arc<Mutex<Inner>>,
}

struct Inner {
    child: Option<Child>,
    pid: Option<u32>,
    state: String,
    detail: String,
    logs: VecDeque<String>,
    started_at: Option<i64>,
    root: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComfyLocalStatus {
    pub state: String,
    pub detail: String,
    pub pid: Option<u32>,
    pub root: String,
    pub port: u16,
    pub started_at: Option<i64>,
    pub logs: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComfyMaintenanceStatus {
    pub kind: String,
    pub state: String,
    pub message: String,
    pub total: u32,
    pub done: u32,
    pub restart_required: bool,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
}

#[derive(Clone)]
pub struct ComfyMaintenance {
    inner: Arc<Mutex<MaintenanceInner>>,
}

struct MaintenanceInner {
    kind: String,
    state: String,
    message: String,
    total: u32,
    done: u32,
    restart_required: bool,
    started_at: Option<i64>,
    finished_at: Option<i64>,
    cancel: bool,
}

impl ComfyMaintenance {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(MaintenanceInner {
                kind: String::new(),
                state: "idle".into(),
                message: String::new(),
                total: 0,
                done: 0,
                restart_required: false,
                started_at: None,
                finished_at: None,
                cancel: false,
            })),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, MaintenanceInner> {
        self.inner.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub fn status(&self) -> ComfyMaintenanceStatus {
        let inner = self.lock();
        ComfyMaintenanceStatus {
            kind: inner.kind.clone(),
            state: inner.state.clone(),
            message: inner.message.clone(),
            total: inner.total,
            done: inner.done,
            restart_required: inner.restart_required,
            started_at: inner.started_at,
            finished_at: inner.finished_at,
        }
    }

    pub fn begin(&self, kind: &str) -> AppResult<()> {
        let mut inner = self.lock();
        if matches!(inner.state.as_str(), "starting" | "running") {
            return Err(AppError::msg("已有 ComfyUI 更新任务正在执行，请等待完成"));
        }
        *inner = MaintenanceInner {
            kind: kind.to_string(),
            state: "starting".into(),
            message: "正在准备任务…".into(),
            total: 0,
            done: 0,
            restart_required: false,
            started_at: Some(now_ms()),
            finished_at: None,
            cancel: false,
        };
        Ok(())
    }

    pub fn cancel(&self) {
        let mut inner = self.lock();
        if matches!(inner.state.as_str(), "starting" | "running") {
            inner.cancel = true;
            inner.message = "正在取消任务…".into();
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.lock().cancel
    }

    pub fn progress(&self, message: impl Into<String>, total: u32, done: u32) {
        let mut inner = self.lock();
        inner.state = "running".into();
        inner.message = message.into();
        inner.total = total;
        inner.done = done;
    }

    pub fn succeed(&self, message: impl Into<String>) {
        let mut inner = self.lock();
        inner.state = "done".into();
        inner.message = message.into();
        inner.restart_required = true;
        inner.finished_at = Some(now_ms());
    }

    pub fn fail(&self, message: impl Into<String>) {
        let mut inner = self.lock();
        if inner.cancel {
            inner.state = "cancelled".into();
            inner.message = "任务已取消".into();
        } else {
            inner.state = "error".into();
            inner.message = message.into();
        }
        inner.finished_at = Some(now_ms());
    }

    pub fn mark_restarted(&self) {
        let mut inner = self.lock();
        inner.restart_required = false;
        if inner.state == "done" {
            inner.state = "idle".into();
            inner.message = "ComfyUI 已重启".into();
        }
    }
}

impl Inner {
    fn snapshot(&self) -> ComfyLocalStatus {
        ComfyLocalStatus {
            state: self.state.clone(),
            detail: self.detail.clone(),
            pid: self.pid,
            root: self.root.clone(),
            port: COMFY_PORT,
            started_at: self.started_at,
            logs: self.logs.iter().cloned().collect(),
        }
    }

    fn push_log(&mut self, line: impl Into<String>) {
        let line: String = line.into().chars().take(500).collect();
        if line.trim().is_empty() {
            return;
        }
        self.logs.push_back(line);
        while self.logs.len() > MAX_LOGS {
            self.logs.pop_front();
        }
    }
}

impl ComfyLocalManager {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                child: None,
                pid: None,
                state: "stopped".into(),
                detail: "未运行".into(),
                logs: VecDeque::new(),
                started_at: None,
                root: String::new(),
            })),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub fn status(&self) -> ComfyLocalStatus {
        self.refresh();
        self.lock().snapshot()
    }

    pub fn ensure_started(&self, raw_path: &str, extra_args: &str) -> ComfyLocalStatus {
        let current = self.status();
        if matches!(
            current.state.as_str(),
            "starting" | "running" | "stopping" | "external"
        ) {
            return current;
        }
        if raw_path.trim().is_empty() {
            return current;
        }
        let _ = self.start(raw_path, extra_args);
        self.status()
    }

    pub fn start(&self, raw_path: &str, extra_args: &str) -> AppResult<ComfyLocalStatus> {
        let extra_args = match parse_launch_args(extra_args) {
            Ok(args) => args,
            Err(error) => {
                let mut inner = self.lock();
                inner.state = "error".into();
                inner.detail = error.clone();
                inner.push_log(error.clone());
                return Err(AppError::msg(error));
            }
        };
        let extra_label = extra_args.join(" ");
        let mut inner = self.lock();
        if let Some(child) = inner.child.as_mut() {
            if child.try_wait().ok().flatten().is_none() {
                return Ok(inner.snapshot());
            }
            inner.child = None;
            inner.pid = None;
            inner.started_at = None;
        }
        if inner.state == "starting" || inner.state == "stopping" {
            return Ok(inner.snapshot());
        }
        if port_open(COMFY_PORT) {
            inner.state = "external".into();
            inner.detail = format!(
                "端口 {COMFY_PORT} 已有服务（可能是外部 ComfyUI）。Aico 不会接管或关闭它。"
            );
            return Ok(inner.snapshot());
        }

        let root = match resolve_root(raw_path) {
            Ok(root) => root,
            Err(error) => {
                inner.state = "error".into();
                inner.detail = error.to_string();
                inner.push_log(error.to_string());
                return Err(error);
            }
        };
        let python = root.join("python_embeded").join("python.exe");
        let main = root.join("ComfyUI").join("main.py");
        inner.state = "starting".into();
        inner.detail = "正在启动 ComfyUI…".into();
        inner.started_at = Some(now_ms());
        inner.root = root.to_string_lossy().to_string();
        inner.logs.clear();
        inner.push_log(format!("启动 {}", python.display()));
        if !extra_label.is_empty() {
            inner.push_log(format!("附加参数：{extra_label}"));
        }

        let mut command = Command::new(&python);
        command
            .arg("-s")
            .arg(&main)
            .arg("--windows-standalone-build")
            .arg("--disable-auto-launch")
            .arg("--port")
            .arg(COMFY_PORT.to_string());
        for arg in &extra_args {
            command.arg(arg);
        }
        // stdout/stderr 指向日志文件而不是管道：Windows 上管道读端会随 Aico
        // 退出而失效，ComfyUI 之后向断管写入会抛 OSError [Errno 22]，导致
        // 节点执行失败（rgthree 等节点常见）。文件句柄不存在这个问题。
        let log_path = std::env::temp_dir().join("aico-comfyui.log");
        // append 模式：子进程的写入始终落在 EOF，运行时裁剪日志不会留下稀疏空洞。
        let (stdout_stdio, stderr_stdio) = match open_append_log(&log_path) {
            Ok(file) => {
                inner.push_log(format!("日志文件：{}", log_path.display()));
                let stderr = match file.try_clone() {
                    Ok(clone) => Stdio::from(clone),
                    Err(_) => Stdio::null(),
                };
                (Stdio::from(file), stderr)
            }
            Err(_) => {
                inner.push_log("无法创建日志文件，输出将被丢弃".to_string());
                (Stdio::null(), Stdio::null())
            }
        };
        command
            .current_dir(&root)
            .stdin(Stdio::null())
            .stdout(stdout_stdio)
            .stderr(stderr_stdio)
            .env(
                "PYTHONPYCACHEPREFIX",
                root.join("python_embeded").join("__pycache__"),
            )
            .env("PYTHONUNBUFFERED", "1")
            .env("PYTHONIOENCODING", "utf-8")
            // ComfyUI 官方对 Windows 重定向下 Errno 22 的缓解：禁用彩色输出。
            .env("NO_COLOR", "1");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }

        let child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                inner.state = "error".into();
                let detail = format!("无法启动 ComfyUI：{error}");
                inner.detail = detail.clone();
                inner.push_log(detail.clone());
                inner.started_at = None;
                return Err(AppError::msg(detail));
            }
        };
        let pid = child.id();
        inner.child = Some(child);
        inner.pid = Some(pid);
        inner.detail = format!("正在启动 ComfyUI（PID {pid}）…");
        drop(inner);

        spawn_log_tail(self.clone(), log_path.clone(), pid);
        spawn_log_rotator(self.clone(), log_path, pid);
        spawn_monitor(self.clone(), pid);
        Ok(self.status())
    }

    pub fn stop(&self) -> AppResult<ComfyLocalStatus> {
        let pid = {
            let mut inner = self.lock();
            let Some(child) = inner.child.as_mut() else {
                if inner.state == "external" {
                    return Err(AppError::msg(
                        "外部 ComfyUI 不由 Aico 管理，不会自动关闭。",
                    ));
                }
                inner.state = "stopped".into();
                inner.detail = "未运行".into();
                inner.pid = None;
                inner.started_at = None;
                return Ok(inner.snapshot());
            };
            if child.try_wait().ok().flatten().is_some() {
                inner.child = None;
                inner.pid = None;
                inner.started_at = None;
                inner.state = "stopped".into();
                inner.detail = "未运行".into();
                return Ok(inner.snapshot());
            }
            let pid = child.id();
            inner.state = "stopping".into();
            inner.detail = "正在停止 ComfyUI…".into();
            pid
        };

        kill_tree(pid);
        let mut inner = self.lock();
        if let Some(mut child) = inner.child.take() {
            let mut exited = false;
            for _ in 0..30 {
                match child.try_wait() {
                    Ok(Some(_)) => {
                        exited = true;
                        break;
                    }
                    Ok(None) => thread::sleep(Duration::from_millis(100)),
                    Err(_) => {
                        exited = true;
                        break;
                    }
                }
            }
            if !exited {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        inner.pid = None;
        inner.started_at = None;
        inner.state = "stopped".into();
        inner.detail = "已停止".into();
        inner.push_log("ComfyUI 已停止");
        Ok(inner.snapshot())
    }

    fn refresh(&self) {
        let mut inner = self.lock();
        if let Some(child) = inner.child.as_mut() {
            match child.try_wait() {
                Ok(Some(status)) => {
                    inner.child = None;
                    inner.pid = None;
                    inner.started_at = None;
                    inner.state = "error".into();
                    let detail = match status.code() {
                        Some(code) => format!("ComfyUI 进程已退出（退出码 {code}）。请查看日志。"),
                        None => "ComfyUI 进程已退出。请查看日志。".into(),
                    };
                    inner.detail = detail.clone();
                    inner.push_log(detail);
                }
                Ok(None) => {
                    if inner.state == "starting" && port_open(COMFY_PORT) {
                        inner.state = "running".into();
                        inner.detail = "ComfyUI 正在运行".into();
                        inner.push_log(format!("ComfyUI 已就绪：http://127.0.0.1:{COMFY_PORT}"));
                    }
                }
                Err(_) => {}
            }
            return;
        }
        if inner.state == "starting" || inner.state == "stopping" {
            return;
        }
        if port_open(COMFY_PORT) {
            if inner.state != "external" {
                inner.state = "external".into();
                inner.detail = format!(
                    "端口 {COMFY_PORT} 已有服务（可能是外部 ComfyUI）。Aico 不会接管或关闭它。"
                );
            }
        } else if inner.state == "external" {
            inner.state = "stopped".into();
            inner.detail = "未运行".into();
        }
    }

    fn push_log(&self, line: impl Into<String>) {
        self.lock().push_log(line);
    }
}

impl Default for ComfyLocalManager {
    fn default() -> Self {
        Self::new()
    }
}

pub fn port_open(port: u16) -> bool {
    TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], port)),
        PORT_PROBE_TIMEOUT,
    )
    .is_ok()
}

/// 解析本机 ComfyUI 的最小 HTTP 响应：状态码 2xx 时返回正文。
fn comfy_http_body(raw: &str) -> Result<String, String> {
    let (head, body) = raw
        .split_once("\r\n\r\n")
        .ok_or_else(|| "ComfyUI 返回格式异常".to_string())?;
    let status = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|value| value.parse::<u16>().ok())
        .ok_or_else(|| "ComfyUI 返回状态异常".to_string())?;
    if !(200..300).contains(&status) {
        return Err(format!("ComfyUI 返回 {status}"));
    }
    Ok(body.to_string())
}

/// ComfyUI /queue：运行中或排队中的任务都算忙。
fn comfy_queue_busy_from_json(body: &str) -> Result<bool, String> {
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|error| format!("ComfyUI 队列响应无法解析：{error}"))?;
    let busy = |key: &str| {
        value
            .get(key)
            .and_then(|item| item.as_array())
            .is_some_and(|items| !items.is_empty())
    };
    Ok(busy("queue_running") || busy("queue_pending"))
}

fn comfy_http(
    method: &str,
    path: &str,
    body: Option<&str>,
    timeout: Duration,
) -> Result<String, String> {
    let mut stream = TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], COMFY_PORT)),
        Duration::from_millis(800),
    )
    .map_err(|error| format!("连接 ComfyUI 失败：{error}"))?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|error| format!("ComfyUI 读超时设置失败：{error}"))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(|error| format!("ComfyUI 写超时设置失败：{error}"))?;
    let body = body.unwrap_or("");
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{COMFY_PORT}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|error| format!("发送 ComfyUI 请求失败：{error}"))?;
    let mut raw = String::new();
    stream
        .read_to_string(&mut raw)
        .map_err(|error| format!("读取 ComfyUI 响应失败：{error}"))?;
    comfy_http_body(&raw)
}

/// 读取 ComfyUI 队列状态；服务未运行视为空闲，接口异常返回错误由调用方决定是否保守跳过。
pub fn comfy_queue_busy() -> Result<bool, String> {
    if !port_open(COMFY_PORT) {
        return Ok(false);
    }
    let body = comfy_http("GET", "/queue", None, Duration::from_secs(2))?;
    comfy_queue_busy_from_json(&body)
}

/// 同步 POST /free：卸载 ComfyUI 模型并清空缓存（供启动本地大模型前调用）。
pub fn free_models_blocking() -> Result<(), String> {
    if !port_open(COMFY_PORT) {
        return Ok(());
    }
    comfy_http(
        "POST",
        "/free",
        Some(r#"{"unload_models":true,"free_memory":true}"#),
        Duration::from_secs(8),
    )?;
    Ok(())
}

pub(crate) fn portable_root(raw: &str) -> Option<PathBuf> {
    resolve_root(raw).ok()
}

fn resolve_root(raw: &str) -> AppResult<PathBuf> {
    let raw = raw.trim().trim_matches('"');
    if raw.is_empty() {
        return Err(AppError::msg(
            "请先选择 ComfyUI 便携包文件夹（需包含 ComfyUI 与 python_embeded）。",
        ));
    }
    let selected = PathBuf::from(raw);
    if !selected.is_dir() {
        return Err(AppError::msg(format!("文件夹不存在：{}", selected.display())));
    }

    if is_portable_root(&selected) {
        return Ok(selected);
    }
    let nested = selected.join("ComfyUI_windows_portable");
    if nested.is_dir() && is_portable_root(&nested) {
        return Ok(nested);
    }
    if selected.join("main.py").is_file()
        && selected
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("ComfyUI"))
    {
        if let Some(parent) = selected.parent() {
            if is_portable_root(parent) {
                return Ok(parent.to_path_buf());
            }
        }
    }
    if selected.join("python.exe").is_file()
        && selected
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("python_embeded"))
    {
        if let Some(parent) = selected.parent() {
            if is_portable_root(parent) {
                return Ok(parent.to_path_buf());
            }
        }
    }
    Err(AppError::msg(format!(
        "未在 {} 找到 ComfyUI/main.py 或 python_embeded/python.exe；请选择便携包根目录。",
        selected.display()
    )))
}

fn is_portable_root(path: &Path) -> bool {
    path.join("ComfyUI").join("main.py").is_file()
        && path.join("python_embeded").join("python.exe").is_file()
}

fn parse_launch_args(raw: &str) -> Result<Vec<String>, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        match quote {
            Some(expected) => {
                if ch == expected {
                    quote = None;
                } else if ch == '\\' && expected == '"' {
                    match chars.peek().copied() {
                        Some('"') | Some('\\') => {
                            if let Some(next) = chars.next() {
                                current.push(next);
                            }
                        }
                        _ => current.push(ch),
                    }
                } else {
                    current.push(ch);
                }
            }
            None => {
                if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                } else if ch.is_whitespace() {
                    if !current.is_empty() {
                        args.push(std::mem::take(&mut current));
                    }
                } else {
                    current.push(ch);
                }
            }
        }
    }
    if quote.is_some() {
        return Err("启动参数中的引号没有闭合".into());
    }
    if !current.is_empty() {
        args.push(current);
    }
    if args.len() > 32 {
        return Err("附加启动参数最多 32 项".into());
    }
    for arg in &args {
        let flag = arg.split('=').next().unwrap_or(arg);
        if RESERVED_ARGS.iter().any(|reserved| *reserved == flag) {
            return Err(format!(
                "{flag} 由 Aico 管理，不能放进附加启动参数；固定使用 --windows-standalone-build --disable-auto-launch --port {COMFY_PORT}"
            ));
        }
        if arg.contains('\0') {
            return Err("启动参数包含无效字符".into());
        }
    }
    Ok(args)
}

fn spawn_log_tail(manager: ComfyLocalManager, log_path: PathBuf, pid: u32) {
    thread::spawn(move || {
        let mut file = None;
        for _ in 0..150 {
            if let Ok(handle) = std::fs::File::open(&log_path) {
                file = Some(handle);
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        let Some(file) = file else {
            return;
        };
        let mut reader = BufReader::new(file);
        let mut position: u64 = 0;
        let mut buffer = Vec::new();
        loop {
            buffer.clear();
            match reader.read_until(b'\n', &mut buffer) {
                Ok(0) => {
                    // 追到文件末尾：稍等再试；日志被裁剪后重新从文件头跟随。
                    if manager.lock().pid != Some(pid) {
                        return;
                    }
                    let len = std::fs::metadata(&log_path).map(|meta| meta.len()).unwrap_or(0);
                    if len < position {
                        if let Ok(handle) = std::fs::File::open(&log_path) {
                            reader = BufReader::new(handle);
                            position = 0;
                        }
                    }
                    thread::sleep(Duration::from_millis(350));
                }
                Ok(read) => {
                    position += read as u64;
                    let line = String::from_utf8_lossy(&buffer);
                    let line = line.trim_end_matches(|ch| ch == '\r' || ch == '\n');
                    if !line.trim().is_empty() {
                        manager.push_log(format!("[out] {line}"));
                    }
                }
                Err(_) => return,
            }
        }
    });
}

fn spawn_log_rotator(manager: ComfyLocalManager, log_path: PathBuf, pid: u32) {
    thread::spawn(move || loop {
        if manager.lock().pid != Some(pid) {
            return;
        }
        if let Ok(true) = trim_log_if_needed(&log_path) {
            manager.push_log(format!(
                "[log] 日志超过 {} MB，已保留最近 {} KB",
                LOG_MAX_BYTES / 1024 / 1024,
                LOG_KEEP_BYTES / 1024
            ));
        }
        thread::sleep(Duration::from_secs(5));
    });
}

fn trim_log_if_needed(path: &Path) -> std::io::Result<bool> {
    trim_log(path, LOG_MAX_BYTES, LOG_KEEP_BYTES)
}

/// Windows 不允许 append 句柄与 truncate 同时打开；先截断再以 append 打开。
fn open_append_log(path: &Path) -> std::io::Result<std::fs::File> {
    let truncated = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(path)?;
    drop(truncated);
    std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(true)
        .open(path)
}

/// 把超限日志裁剪为最近 `keep_bytes` 字节；ComfyUI 以 append 模式持有句柄，
/// 裁剪后继续写入不会产生空洞。
fn trim_log(path: &Path, max_bytes: u64, keep_bytes: u64) -> std::io::Result<bool> {
    let len = std::fs::metadata(path)?.len();
    if len <= max_bytes {
        return Ok(false);
    }
    let start = len.saturating_sub(keep_bytes.min(len));
    let mut source = std::fs::File::open(path)?;
    source.seek(SeekFrom::Start(start))?;
    let mut tail = Vec::new();
    source.read_to_end(&mut tail)?;
    drop(source);

    let truncated = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(path)?;
    drop(truncated);
    let mut target = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(true)
        .open(path)?;
    let marker = format!(
        "[aico] 日志超过 {} MB，已保留最近 {} KB\n",
        max_bytes / 1024 / 1024,
        keep_bytes / 1024
    );
    target.write_all(marker.as_bytes())?;
    target.write_all(&tail)?;
    target.flush()?;
    Ok(true)
}

fn spawn_monitor(manager: ComfyLocalManager, pid: u32) {
    thread::spawn(move || {
        let deadline = Instant::now() + START_TIMEOUT;
        while Instant::now() < deadline {
            thread::sleep(Duration::from_millis(650));
            let mut inner = manager.lock();
            if inner.pid != Some(pid) {
                return;
            }
            if let Some(child) = inner.child.as_mut() {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        inner.child = None;
                        inner.pid = None;
                        inner.started_at = None;
                        inner.state = "error".into();
                        let detail = match status.code() {
                            Some(code) => {
                                format!("ComfyUI 进程已退出（退出码 {code}）。请查看日志。")
                            }
                            None => "ComfyUI 进程已退出。请查看日志。".into(),
                        };
                        inner.detail = detail.clone();
                        inner.push_log(detail);
                        return;
                    }
                    Ok(None) => {}
                    Err(_) => {}
                }
            } else {
                return;
            }
            if port_open(COMFY_PORT) {
                inner.state = "running".into();
                inner.detail = "ComfyUI 正在运行".into();
                inner.push_log(format!("ComfyUI 已就绪：http://127.0.0.1:{COMFY_PORT}"));
                return;
            }
        }
        let mut inner = manager.lock();
        if inner.pid == Some(pid) {
            inner.state = "error".into();
            let detail = "ComfyUI 启动超时（180 秒），请查看日志。".to_string();
            inner.detail = detail.clone();
            inner.push_log(detail);
        }
    });
}

pub(crate) fn kill_tree(pid: u32) {    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = Command::new("taskkill");
        command
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(0x0800_0000);
        let _ = command.output();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .output();
    }
}

/// 找到监听指定端口的进程 PID 并整树结束。用于退出时兜底清理
/// （含非 Aico 拉起或前次进程残留的实例），幂等：没人监听就不动。
#[cfg(windows)]
fn kill_port_listeners(port: u16) {
    use std::os::windows::process::CommandExt;
    let output = match Command::new("netstat")
        .args(["-ano", "-p", "tcp"])
        .creation_flags(0x0800_0000)
        .output()
    {
        Ok(output) => output,
        Err(_) => return,
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let suffix = format!(":{port}");
    let mut pids: Vec<String> = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let _protocol = parts.next();
        let (Some(local), Some(_remote), Some(state), Some(pid)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if !state.eq_ignore_ascii_case("LISTENING") || !local.ends_with(&suffix) {
            continue;
        }
        if pid == "0" || pids.iter().any(|item| item == pid) {
            continue;
        }
        pids.push(pid.to_string());
    }
    for pid in pids {
        let _ = Command::new("taskkill")
            .args(["/PID", &pid, "/T", "/F"])
            .creation_flags(0x0800_0000)
            .output();
    }
}

impl ComfyLocalManager {
    /// 退出 Aico 时的同步停止：先按正常流程停自己拉起的实例，
    /// 再兜底清掉端口上残留的监听进程（external / 孤儿）。
    pub fn stop_for_exit(&self) {
        let _ = self.stop();
        #[cfg(windows)]
        kill_port_listeners(COMFY_PORT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_http_body_and_status() {
        assert_eq!(
            comfy_http_body("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}").unwrap(),
            "{}"
        );
        assert!(comfy_http_body("HTTP/1.1 500 Internal Server Error\r\n\r\nboom").is_err());
        assert!(comfy_http_body("not-http").is_err());
    }

    #[test]
    fn treats_running_or_pending_queue_as_busy() {
        assert!(!comfy_queue_busy_from_json(r#"{"queue_running":[],"queue_pending":[]}"#).unwrap());
        assert!(comfy_queue_busy_from_json(r#"{"queue_running":[[1]],"queue_pending":[]}"#).unwrap());
        assert!(comfy_queue_busy_from_json(r#"{"queue_running":[],"queue_pending":[[2]]}"#).unwrap());
        assert!(comfy_queue_busy_from_json("not-json").is_err());
    }

    fn fixture() -> PathBuf {
        let root = std::env::temp_dir().join(format!("aico-comfy-{}", now_ms()));
        std::fs::create_dir_all(root.join("ComfyUI")).unwrap();
        std::fs::create_dir_all(root.join("python_embeded")).unwrap();
        std::fs::write(root.join("ComfyUI").join("main.py"), b"").unwrap();
        std::fs::write(root.join("python_embeded").join("python.exe"), b"").unwrap();
        root
    }

    #[test]
    fn resolves_portable_root_and_children() {
        let root = fixture();
        assert_eq!(resolve_root(&root.to_string_lossy()).unwrap(), root);
        assert_eq!(
            resolve_root(&root.join("ComfyUI").to_string_lossy()).unwrap(),
            root
        );
        assert_eq!(
            resolve_root(&root.join("python_embeded").to_string_lossy()).unwrap(),
            root
        );
        let missing = root.join("missing");
        assert!(resolve_root(&missing.to_string_lossy()).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn parses_launch_args_with_quotes() {
        assert_eq!(
            parse_launch_args("--lowvram --preview-method auto").unwrap(),
            vec!["--lowvram", "--preview-method", "auto"]
        );
        assert_eq!(
            parse_launch_args("--extra-model-paths \"E:/My Models\"").unwrap(),
            vec!["--extra-model-paths", "E:/My Models"]
        );
        assert_eq!(
            parse_launch_args("--foo 'a b'").unwrap(),
            vec!["--foo", "a b"]
        );
        assert_eq!(
            parse_launch_args("--listen 0.0.0.0").unwrap(),
            vec!["--listen", "0.0.0.0"]
        );
        assert!(parse_launch_args("--foo \"unterminated").is_err());
    }

    #[test]
    fn rejects_reserved_launch_args() {
        assert!(parse_launch_args("--port 8190").is_err());
        assert!(parse_launch_args("--port=8190").is_err());
        assert!(parse_launch_args("--foo --auto-launch").is_err());
        assert!(parse_launch_args("--windows-standalone-build").is_err());
    }

    #[test]
    fn maintenance_state_machine_tracks_progress_and_restart() {
        let maintenance = ComfyMaintenance::new();
        assert_eq!(maintenance.status().state, "idle");
        maintenance.begin("core").unwrap();
        assert_eq!(maintenance.status().state, "starting");
        assert!(maintenance.begin("nodes").is_err());
        maintenance.progress("正在更新内核…（1/3）", 3, 1);
        let status = maintenance.status();
        assert_eq!(status.state, "running");
        assert_eq!((status.total, status.done), (3, 1));
        maintenance.succeed("更新完成");
        let status = maintenance.status();
        assert_eq!(status.state, "done");
        assert!(status.restart_required);
        maintenance.mark_restarted();
        let status = maintenance.status();
        assert_eq!(status.state, "idle");
        assert!(!status.restart_required);
    }

    #[test]
    fn rejects_external_stop() {
        let manager = ComfyLocalManager::new();
        manager.lock().state = "external".into();
        assert!(manager.stop().is_err());
        let inner = manager.lock();
        assert_eq!(inner.state, "external");
        assert!(inner.child.is_none());
    }

    #[test]
    fn opens_append_log_truncated_and_append_only() {
        let dir = std::env::temp_dir().join(format!("aico-comfy-log-open-{}", now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("comfy.log");
        std::fs::write(&path, b"old-content").unwrap();
        let mut handle = open_append_log(&path).unwrap();
        writeln!(handle, "new-line").unwrap();
        handle.flush().unwrap();
        drop(handle);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new-line\n");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn trims_oversized_log_and_keeps_append_handle_usable() {
        let dir = std::env::temp_dir().join(format!("aico-comfy-log-{}", now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("comfy.log");
        let mut append_handle = open_append_log(&path).unwrap();
        writeln!(append_handle, "old-content").unwrap();
        append_handle.flush().unwrap();
        for index in 0..200 {
            writeln!(append_handle, "line-{index:04}-abcdefghij").unwrap();
        }
        append_handle.flush().unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() > 2_000);

        assert!(trim_log(&path, 2_000, 600).unwrap());
        let after_trim = std::fs::read_to_string(&path).unwrap();
        assert!(after_trim.contains("aico"));
        assert!(after_trim.len() < 2_000);

        // 子进程句柄仍可继续追加，且不会在文件尾部留下空洞。
        writeln!(append_handle, "after-trim").unwrap();
        append_handle.flush().unwrap();
        let after_write = std::fs::read_to_string(&path).unwrap();
        assert!(after_write.ends_with("after-trim\n"));
        assert!(!after_write.contains('\0'));
        drop(append_handle);
        let _ = std::fs::remove_dir_all(dir);
    }
}
