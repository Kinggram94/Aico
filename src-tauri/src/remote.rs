use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};
use tokio::io::{
    AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader,
};
use tokio::net::TcpListener;
use tokio::process::{Child, Command};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::llm::run::{self, EventEmitter};
use crate::models::{
    now_ms, ChatEvent, ConversationFilter, CreateConversationInput, RegenerateInput,
    RemoteSettings, SendMessageInput,
};
use crate::remote_comfy;
use crate::state::AppState;

fn device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Aico".into())
}

const MOBILE_HTML: &str = include_str!("remote_mobile.html");
const SESSION_TTL_MS: i64 = 30 * 24 * 60 * 60 * 1000;
const PAIR_CODE_TTL_MS: i64 = 5 * 60 * 1000;
const MAX_BODY_BYTES: usize = 1_000_000;
const MAX_UPLOAD_BYTES: usize = 25 * 1024 * 1024;
const MAX_RUNS: usize = 32;

fn body_limit(path: &str) -> usize {
    let segments: Vec<&str> = path.trim_matches('/').split('/').collect();
    if segments.len() == 4
        && segments[0] == "api"
        && segments[1] == "conversations"
        && segments[3] == "attachments"
    {
        MAX_UPLOAD_BYTES
    } else if path == "/api/comfy/proxy/upload/image" {
        MAX_UPLOAD_BYTES
    } else {
        MAX_BODY_BYTES
    }
}

static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
struct TunnelJob(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
unsafe impl Send for TunnelJob {}

#[cfg(windows)]
unsafe impl Sync for TunnelJob {}

#[cfg(windows)]
impl Drop for TunnelJob {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[cfg(windows)]
fn tunnel_job(child: &Child) -> Option<TunnelJob> {
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return None;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        ) == 0
        {
            windows_sys::Win32::Foundation::CloseHandle(job);
            return None;
        }
        let Some(process) = child.raw_handle() else {
            windows_sys::Win32::Foundation::CloseHandle(job);
            return None;
        };
        if AssignProcessToJobObject(job, process as _) == 0 {
            windows_sys::Win32::Foundation::CloseHandle(job);
            return None;
        }
        Some(TunnelJob(job))
    }
}

pub(crate) type HttpError = (u16, String);

struct RemoteRequest {
    method: String,
    path: String,
    query: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

impl RemoteRequest {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }

    fn query_param(&self, key: &str) -> Option<String> {
        url::form_urlencoded::parse(self.query.as_bytes())
            .find(|(item, _)| item == key)
            .map(|(_, value)| value.to_string())
    }

    fn json(&self) -> Result<Value, HttpError> {
        if self.body.is_empty() {
            return Ok(json!({}));
        }
        serde_json::from_slice(&self.body).map_err(|_| (400, "JSON 格式错误".into()))
    }
}

struct HttpResponse {
    status: u16,
    content_type: String,
    cache_control: Option<String>,
    body: Vec<u8>,
}

impl HttpResponse {
    fn json(status: u16, value: Value) -> Self {
        Self {
            status,
            content_type: "application/json; charset=utf-8".into(),
            cache_control: None,
            body: serde_json::to_vec(&value).unwrap_or_default(),
        }
    }

    fn text(status: u16, content: &str, content_type: &str) -> Self {
        Self {
            status,
            content_type: content_type.into(),
            cache_control: None,
            body: content.as_bytes().to_vec(),
        }
    }

    fn bytes(status: u16, content_type: &str, body: Vec<u8>) -> Self {
        Self {
            status,
            content_type: content_type.into(),
            cache_control: None,
            body,
        }
    }

    fn bytes_cached(status: u16, content_type: &str, body: Vec<u8>, cache_control: &str) -> Self {
        Self {
            status,
            content_type: content_type.into(),
            cache_control: Some(cache_control.into()),
            body,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteStatus {
    pub enabled: bool,
    pub running: bool,
    pub lan_enabled: bool,
    pub bind_host: String,
    pub port: u16,
    pub local_url: String,
    pub lan_url: Option<String>,
    pub public_url: Option<String>,
    pub access_token: String,
    pub pair_code: String,
    pub pair_code_expires_at: i64,
    pub paired_count: usize,
    pub tunnel_state: String,
    pub tunnel_mode: String,
    pub cloudflare_hostname: String,
    pub cloudflare_token_set: bool,
    pub error: Option<String>,
    pub device_name: String,
}

struct RemoteRun {
    events: Vec<Value>,
    finished: bool,
    started_at: i64,
}

struct RemoteRuntime {
    port: u16,
    lan_enabled: bool,
    bind_host: String,
    access_token: String,
    pair_code: String,
    pair_code_expires_at: i64,
    sessions: HashMap<String, i64>,
    sessions_file: PathBuf,
    cancel: CancellationToken,
    tunnel: Option<Child>,
    #[cfg(windows)]
    job: Option<TunnelJob>,
    tunnel_state: String,
    tunnel_mode: String,
    cloudflare_hostname: String,
    public_url: Option<String>,
    error: Option<String>,
    runs: HashMap<String, RemoteRun>,
}

pub struct RemoteManager {
    inner: Mutex<Option<RemoteRuntime>>,
}

static MANAGER: OnceLock<RemoteManager> = OnceLock::new();

pub(crate) fn manager() -> &'static RemoteManager {
    MANAGER.get_or_init(|| RemoteManager {
        inner: Mutex::new(None),
    })
}

impl RemoteManager {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<RemoteRuntime>> {
        self.inner.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub fn status(&self, settings: &RemoteSettings) -> RemoteStatus {
        let mut guard = self.lock();
        if let Some(runtime) = guard.as_mut() {
            let now = now_ms();
            if runtime.pair_code.is_empty() || runtime.pair_code_expires_at <= now {
                runtime.pair_code = generate_pair_code();
                runtime.pair_code_expires_at = now + PAIR_CODE_TTL_MS;
            }
            let before = runtime.sessions.len();
            runtime.sessions.retain(|_, expiry| *expiry > now);
            if runtime.sessions.len() != before {
                save_sessions(&runtime.sessions_file, &runtime.sessions);
            }
            let lan_url = if runtime.lan_enabled {
                if runtime.bind_host.is_empty() {
                    lan_ip(runtime.port)
                } else {
                    Some(format!("http://{}:{}", runtime.bind_host, runtime.port))
                }
            } else {
                None
            };
            return RemoteStatus {
                enabled: true,
                running: true,
                lan_enabled: runtime.lan_enabled,
                bind_host: runtime.bind_host.clone(),
                port: runtime.port,
                local_url: format!("http://127.0.0.1:{}", runtime.port),
                lan_url,
                public_url: runtime.public_url.clone(),
                access_token: runtime.access_token.clone(),
                pair_code: runtime.pair_code.clone(),
                pair_code_expires_at: runtime.pair_code_expires_at,
                paired_count: runtime
                    .sessions
                    .values()
                    .filter(|expiry| **expiry > now)
                    .count(),
                tunnel_state: runtime.tunnel_state.clone(),
                tunnel_mode: runtime.tunnel_mode.clone(),
                cloudflare_hostname: runtime.cloudflare_hostname.clone(),
                cloudflare_token_set: !settings.cloudflare_token.trim().is_empty(),
                error: runtime.error.clone(),
                device_name: device_name(),
            };
        }
        let lan_url = if settings.lan_enabled {
            if settings.bind_host.trim().is_empty() {
                lan_ip(settings.port)
            } else {
                Some(format!(
                    "http://{}:{}",
                    settings.bind_host.trim(),
                    settings.port
                ))
            }
        } else {
            None
        };
        RemoteStatus {
            enabled: settings.enabled,
            running: false,
            lan_enabled: settings.lan_enabled,
            bind_host: settings.bind_host.clone(),
            port: settings.port,
            local_url: format!("http://127.0.0.1:{}", settings.port),
            lan_url,
            public_url: None,
            access_token: settings.access_token.clone(),
            pair_code: String::new(),
            pair_code_expires_at: 0,
            paired_count: 0,
            tunnel_state: "off".into(),
            tunnel_mode: settings.tunnel_mode.clone(),
            cloudflare_hostname: settings.cloudflare_hostname.clone(),
            cloudflare_token_set: !settings.cloudflare_token.trim().is_empty(),
            error: None,
            device_name: device_name(),
        }
    }

    fn pair(&self, token: &str) -> Option<String> {
        let mut guard = self.lock();
        let runtime = guard.as_mut()?;
        let now = now_ms();
        if !pair_token_valid(
            &runtime.access_token,
            &runtime.pair_code,
            runtime.pair_code_expires_at,
            token,
            now,
        ) {
            return None;
        }
        let session = Uuid::new_v4().simple().to_string();
        runtime
            .sessions
            .insert(session.clone(), now + SESSION_TTL_MS);
        save_sessions(&runtime.sessions_file, &runtime.sessions);
        Some(session)
    }

    fn refresh_pair_code(&self) {
        if let Some(runtime) = self.lock().as_mut() {
            runtime.pair_code = generate_pair_code();
            runtime.pair_code_expires_at = now_ms() + PAIR_CODE_TTL_MS;
        }
    }

    fn revoke_pairs(&self, access_token: &str) {
        if let Some(runtime) = self.lock().as_mut() {
            runtime.access_token = access_token.to_string();
            runtime.sessions.clear();
            save_sessions(&runtime.sessions_file, &runtime.sessions);
            runtime.pair_code = generate_pair_code();
            runtime.pair_code_expires_at = now_ms() + PAIR_CODE_TTL_MS;
        }
    }

    fn valid_session_locked(&self, runtime: &RemoteRuntime, token: &str) -> bool {
        runtime
            .sessions
            .get(token)
            .is_some_and(|expiry| *expiry > now_ms())
    }

    pub(crate) fn push_event(&self, run_id: &str, event: &ChatEvent) {
        let value = serde_json::to_value(event).unwrap_or(Value::Null);
        let finished = matches!(
            event,
            ChatEvent::Done { .. } | ChatEvent::Error { .. } | ChatEvent::Cancelled { .. }
        );
        if let Some(runtime) = self.lock().as_mut() {
            if runtime.runs.len() >= MAX_RUNS && !runtime.runs.contains_key(run_id) {
                if let Some(oldest) = runtime
                    .runs
                    .iter()
                    .filter(|(_, run)| run.finished)
                    .min_by_key(|(_, run)| run.started_at)
                    .map(|(id, _)| id.clone())
                {
                    runtime.runs.remove(&oldest);
                }
            }
            let run = runtime.runs.entry(run_id.to_string()).or_insert(RemoteRun {
                events: Vec::new(),
                finished: false,
                started_at: now_ms(),
            });
            run.events.push(value);
            if finished {
                run.finished = true;
            }
        }
    }

    fn run_events(&self, run_id: &str, since: usize) -> Option<(Vec<Value>, bool, usize)> {
        let guard = self.lock();
        let runtime = guard.as_ref()?;
        let run = runtime.runs.get(run_id)?;
        let since = since.min(run.events.len());
        Some((run.events[since..].to_vec(), run.finished, run.events.len()))
    }

    fn set_tunnel_url(&self, url: String) {
        if let Some(runtime) = self.lock().as_mut() {
            runtime.public_url = Some(url);
            runtime.tunnel_state = "running".into();
            runtime.error = None;
        }
    }

    fn set_tunnel_error(&self, error: String) {
        if let Some(runtime) = self.lock().as_mut() {
            if runtime.tunnel_state != "running" {
                runtime.tunnel_state = "error".into();
            }
            runtime.error = Some(error);
        }
    }

    fn set_tunnel_state(&self, state: &str) {
        if let Some(runtime) = self.lock().as_mut() {
            runtime.tunnel_state = state.into();
        }
    }

    async fn stop(&self) {
        let (cancel, tunnel) = {
            let mut guard = self.lock();
            let Some(runtime) = guard.take() else {
                return;
            };
            (runtime.cancel, runtime.tunnel)
        };
        cancel.cancel();
        if let Some(mut child) = tunnel {
            kill_tunnel(&mut child);
            let _ = tokio::time::timeout(Duration::from_secs(3), child.wait()).await;
        }
    }
}

fn kill_tunnel(child: &mut Child) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if let Some(pid) = child.id() {
            let taskkill = std::env::var_os("SystemRoot")
                .map(|root| Path::new(&root).join("System32").join("taskkill.exe"))
                .unwrap_or_else(|| PathBuf::from("taskkill"));
            let _ = std::process::Command::new(taskkill)
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .creation_flags(0x0800_0000)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
    let _ = child.start_kill();
}

pub fn generate_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn generate_pair_code() -> String {
    const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let bytes = Uuid::new_v4().into_bytes();
    (0..8)
        .map(|index| CHARS[(bytes[index] as usize) % CHARS.len()] as char)
        .collect()
}

fn pair_token_valid(
    access_token: &str,
    pair_code: &str,
    pair_code_expires_at: i64,
    token: &str,
    now: i64,
) -> bool {
    token == access_token
        || (!pair_code.is_empty() && token == pair_code && pair_code_expires_at > now)
}

fn sessions_path(app: &AppState) -> PathBuf {
    app.inner.data_dir.join("remote-sessions.json")
}

fn load_sessions(path: &Path) -> HashMap<String, i64> {
    let now = now_ms();
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<HashMap<String, i64>>(&raw).ok())
        .map(|sessions| {
            sessions
                .into_iter()
                .filter(|(_, expiry)| *expiry > now)
                .collect()
        })
        .unwrap_or_default()
}

fn save_sessions(path: &Path, sessions: &HashMap<String, i64>) {
    if let Ok(raw) = serde_json::to_string(sessions) {
        let _ = std::fs::write(path, raw);
    }
}

pub async fn start(app: AppState, settings: RemoteSettings) -> AppResult<RemoteStatus> {
    {
        let guard = manager().lock();
        if guard.as_ref().is_some() {
            return Ok(manager().status(&settings));
        }
    }
    let requested_port = settings.port;
    let bind_host = if settings.public_tunnel {
        if settings.lan_enabled {
            "0.0.0.0".to_string()
        } else {
            "127.0.0.1".to_string()
        }
    } else if !settings.lan_enabled {
        "127.0.0.1".to_string()
    } else if settings.bind_host.trim().is_empty() {
        "0.0.0.0".to_string()
    } else {
        settings.bind_host.trim().to_string()
    };
    let display_bind_host = if settings.public_tunnel {
        String::new()
    } else {
        settings.bind_host.trim().to_string()
    };
    let listener = TcpListener::bind((bind_host.as_str(), requested_port))
        .await
        .map_err(|error| AppError::msg(format!("远程端口 {requested_port} 无法监听：{error}")))?;
    let port = listener
        .local_addr()
        .map(|address| address.port())
        .unwrap_or(requested_port);
    let access_token = if settings.access_token.trim().is_empty() {
        generate_token()
    } else {
        settings.access_token.clone()
    };
    let cancel = CancellationToken::new();
    let pair_code = generate_pair_code();
    let pair_code_expires_at = now_ms() + PAIR_CODE_TTL_MS;
    let sessions_file = sessions_path(&app);
    let sessions = load_sessions(&sessions_file);
    {
        let mut guard = manager().lock();
        if SHUTTING_DOWN.load(Ordering::SeqCst) {
            return Err(AppError::msg("Aico 正在退出"));
        }
        *guard = Some(RemoteRuntime {
            port,
            lan_enabled: settings.lan_enabled,
            bind_host: display_bind_host,
            access_token,
            pair_code,
            pair_code_expires_at,
            sessions,
            sessions_file,
            cancel: cancel.clone(),
            tunnel: None,
            #[cfg(windows)]
            job: None,
            tunnel_state: if settings.public_tunnel {
                "starting".into()
            } else {
                "off".into()
            },
            tunnel_mode: settings.tunnel_mode.clone(),
            cloudflare_hostname: settings.cloudflare_hostname.clone(),
            public_url: None,
            error: None,
            runs: HashMap::new(),
        });
    }
    let server_app = app.clone();
    tokio::spawn(async move {
        serve(listener, server_app, cancel).await;
    });
    if settings.public_tunnel {
        let mut tunnel_settings = settings.clone();
        tunnel_settings.port = port;
        if let Err(error) = start_tunnel(app, tunnel_settings).await {
            manager().set_tunnel_error(error.to_string());
        }
    }
    Ok(manager().status(&settings))
}

pub async fn stop() {
    manager().stop().await;
}

pub async fn download_cloudflared(app: &AppState) -> AppResult<String> {
    let (url, name) = cloudflared_release()?;
    let dir = app.inner.data_dir.join("bin");
    tokio::fs::create_dir_all(&dir).await?;
    let path = dir.join(name);
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|error| AppError::msg(format!("无法创建下载客户端：{error}")))?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|error| AppError::msg(format!("下载 cloudflared 失败：{error}")))?;
    if !response.status().is_success() {
        return Err(AppError::msg(format!(
            "下载 cloudflared 失败：HTTP {}",
            response.status()
        )));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|error| AppError::msg(format!("读取 cloudflared 失败：{error}")))?;
    if bytes.len() < 5_000_000 {
        return Err(AppError::msg("下载到的 cloudflared 文件异常，请稍后重试"));
    }
    tokio::fs::write(&path, &bytes).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = tokio::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).await;
    }
    let path = path.to_string_lossy().to_string();
    let mut settings = app.inner.settings.public().remote;
    settings.cloudflared_path = path.clone();
    app.inner.settings.update_remote(settings)?;
    Ok(path)
}

fn cloudflared_release() -> AppResult<(&'static str, &'static str)> {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        return Ok((
            "https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe",
            "cloudflared.exe",
        ));
    }
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return Ok((
            "https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-amd64",
            "cloudflared",
        ));
    }
    if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        return Ok((
            "https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-arm64",
            "cloudflared",
        ));
    }
    Err(AppError::msg(
        "当前平台不自动下载 cloudflared，请手动安装后填写路径",
    ))
}

async fn start_tunnel(app: AppState, settings: RemoteSettings) -> AppResult<()> {
    let path = resolve_cloudflared(&app, &settings);
    let named = settings.tunnel_mode == "named";
    let hostname = settings.cloudflare_hostname.trim().to_string();
    let token = settings.cloudflare_token.trim().to_string();
    if named && (token.is_empty() || hostname.is_empty()) {
        return Err(AppError::msg(
            "具名隧道需要填写 Cloudflare Tunnel Token 和公网域名",
        ));
    }
    let mut command = Command::new(path);
    if named {
        command
            .arg("tunnel")
            .arg("--no-autoupdate")
            .arg("run")
            .env("TUNNEL_TOKEN", token);
    } else {
        command
            .arg("tunnel")
            .arg("--url")
            .arg(format!("http://127.0.0.1:{}", settings.port))
            .arg("--no-autoupdate");
    }
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    command.kill_on_drop(true);
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| {
            AppError::msg(format!(
                "启动 cloudflared 失败（可在设置里填写路径或点击下载）：{error}"
            ))
        })?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| AppError::msg("无法读取 cloudflared 日志"))?;
    #[cfg(windows)]
    let job = tunnel_job(&child);
    if let Some(runtime) = manager().lock().as_mut() {
        runtime.tunnel = Some(child);
        #[cfg(windows)]
        {
            runtime.job = job;
        }
        runtime.tunnel_state = "starting".into();
        if named {
            runtime.public_url = Some(format!("https://{hostname}"));
        }
    }
    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if named {
                if line.contains("Registered tunnel connection") {
                    manager().set_tunnel_url(format!("https://{hostname}"));
                }
            } else if let Some(url) = extract_trycloudflare_url(&line) {
                manager().set_tunnel_url(url);
            }
            let lower = line.to_lowercase();
            if lower.contains("error") || lower.contains("failed") || lower.contains("err ") {
                manager().set_tunnel_error(line.trim().to_string());
            }
        }
        manager().set_tunnel_state("stopped");
    });
    Ok(())
}

fn resolve_cloudflared(app: &AppState, settings: &RemoteSettings) -> String {
    let configured = settings.cloudflared_path.trim();
    if !configured.is_empty() && std::path::Path::new(configured).is_file() {
        return configured.to_string();
    }
    let name = if cfg!(windows) {
        "cloudflared.exe"
    } else {
        "cloudflared"
    };
    let local = app.inner.data_dir.join("bin").join(name);
    if local.is_file() {
        return local.to_string_lossy().to_string();
    }
    "cloudflared".into()
}

fn extract_trycloudflare_url(line: &str) -> Option<String> {
    let start = line.find("https://")?;
    let rest = &line[start..];
    let end = rest
        .find(|ch: char| ch.is_whitespace() || ch == '"' || ch == '\'' || ch == '|')
        .unwrap_or(rest.len());
    let url = rest[..end].trim_end_matches(|ch: char| ch == '.' || ch == ',' || ch == ')');
    url.contains(".trycloudflare.com")
        .then(|| url.to_string())
}

pub(crate) fn lan_ip(port: u16) -> Option<String> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_loopback()).then(|| format!("http://{ip}:{port}"))
}

async fn serve(listener: TcpListener, app: AppState, cancel: CancellationToken) {
    loop {
        tokio::select! {
            _ = cancel.cancelled() => break,
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else { break; };
                let app = app.clone();
                tokio::spawn(async move {
                    if let Err(error) = serve_connection(stream, app).await {
                        eprintln!("remote connection error: {error}");
                    }
                });
            }
        }
    }
}

async fn serve_connection<S>(stream: S, app: AppState) -> Result<(), String>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut reader = BufReader::new(read_half);
    let request = match read_request(&mut reader).await {
        Ok(request) => request,
        Err((status, message)) => {
            let response = HttpResponse::json(status, json!({ "error": message }));
            let _ = write_response(&mut write_half, response).await;
            return Ok(());
        }
    };
    let response = match route(request, &app).await {
        Ok(response) => response,
        Err((status, message)) => HttpResponse::json(status, json!({ "error": message })),
    };
    write_response(&mut write_half, response).await
}

async fn read_request<R>(reader: &mut R) -> Result<RemoteRequest, HttpError>
where
    R: AsyncBufRead + Unpin,
{
    let mut request_line = String::new();
    let read = reader
        .read_line(&mut request_line)
        .await
        .map_err(|error| (400, error.to_string()))?;
    if read == 0 {
        return Err((400, "empty request".into()));
    }
    let parts: Vec<&str> = request_line.trim_end().split_whitespace().collect();
    if parts.len() < 2 {
        return Err((400, "invalid request line".into()));
    }
    let method = parts[0].to_string();
    let (path, query) = parts[1].split_once('?').unwrap_or((parts[1], ""));
    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        let read = reader
            .read_line(&mut line)
            .await
            .map_err(|error| (400, error.to_string()))?;
        if read == 0 {
            break;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((key, value)) = trimmed.split_once(':') {
            headers.insert(
                key.trim().to_ascii_lowercase(),
                value.trim().to_string(),
            );
        }
    }
    let length = headers
        .get("content-length")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    if length > MAX_BODY_BYTES && !authorized_parts(path, query, &headers) {
        return Err((401, "请先配对".into()));
    }
    let limit = body_limit(path);
    if length > limit {
        // Consume the declared body before closing: closing with unread data
        // makes Windows send RST, which can discard the 413 response. The drain
        // is bounded in bytes and time so a stalled client cannot block it.
        let mut drain = reader.take(length.min(32 * 1024 * 1024) as u64);
        let mut sink = tokio::io::sink();
        let _ = tokio::time::timeout(
            Duration::from_secs(2),
            tokio::io::copy(&mut drain, &mut sink),
        )
        .await;
        return Err((413, "请求体过大".into()));
    }
    let mut body = vec![0; length];
    if length > 0 {
        reader
            .read_exact(&mut body)
            .await
            .map_err(|error| (400, error.to_string()))?;
    }
    Ok(RemoteRequest {
        method,
        path: path.to_string(),
        query: query.to_string(),
        headers,
        body,
    })
}

async fn write_response<W>(writer: &mut W, response: HttpResponse) -> Result<(), String>
where
    W: AsyncWrite + Unpin,
{
    let reason = match response.status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        409 => "Conflict",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "OK",
    };
    let cache_control = response.cache_control.as_deref().unwrap_or("no-store");
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: {cache_control}\r\nConnection: close\r\n\r\n",
        response.status,
        reason,
        response.content_type,
        response.body.len()
    );
    writer
        .write_all(head.as_bytes())
        .await
        .map_err(|error| error.to_string())?;
    writer
        .write_all(&response.body)
        .await
        .map_err(|error| error.to_string())?;
    let _ = writer.shutdown().await;
    Ok(())
}

fn status_payload() -> Value {
    json!({
        "ok": true,
        "time": now_ms(),
        "protocol": 2,
        "version": env!("CARGO_PKG_VERSION"),
        "capabilities": ["chat", "comfy", "thumb", "skills"]
    })
}

fn comfy_proxy_allowed(method: &str, rest: &str) -> bool {
    if rest.is_empty() || rest.split('/').any(|part| part == "..") {
        return false;
    }
    match method {
        "GET" => {
            rest == "system_stats"
                || rest == "queue"
                || rest == "history"
                || rest.starts_with("history/")
                || rest.starts_with("object_info/")
                || rest == "view"
        }
        "POST" => matches!(rest, "prompt" | "queue" | "interrupt" | "upload/image"),
        _ => false,
    }
}

async fn proxy_comfy(req: &RemoteRequest, rest: &str) -> Result<HttpResponse, HttpError> {
    if !comfy_proxy_allowed(&req.method, rest) {
        return Err((404, "ComfyUI 接口不存在".into()));
    }
    let base = format!("http://127.0.0.1:{}/{}", crate::comfy::COMFY_PORT, rest);
    let url = if req.query.is_empty() {
        base
    } else {
        format!("{base}?{}", req.query)
    };
    let method = reqwest::Method::from_bytes(req.method.as_bytes())
        .map_err(|_| (400, "请求方法无效".into()))?;
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    let client = CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(180))
            .build()
            .unwrap_or_default()
    });
    let mut request = client.request(method, url);
    if let Some(content_type) = req.header("content-type") {
        request = request.header(reqwest::header::CONTENT_TYPE, content_type);
    }
    if !req.body.is_empty() {
        request = request.body(req.body.clone());
    }
    let response = request
        .send()
        .await
        .map_err(|error| (502, format!("无法通过 Aico 代理连接 ComfyUI：{error}")))?;
    let status = response.status().as_u16();
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_string();
    let bytes = response
        .bytes()
        .await
        .map_err(|error| (502, format!("读取 ComfyUI 响应失败：{error}")))?;
    Ok(HttpResponse::bytes(status, &content_type, bytes.to_vec()))
}

async fn route(req: RemoteRequest, app: &AppState) -> Result<HttpResponse, HttpError> {
    let method = req.method.as_str();
    let path = req.path.as_str();
    if method == "GET" && path == "/" {
        return Ok(HttpResponse::text(
            200,
            MOBILE_HTML,
            "text/html; charset=utf-8",
        ));
    }
    if method == "POST" && path == "/api/pair" {
        let body = req.json()?;
        let token = body
            .get("token")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if token.is_empty() {
            return Err((401, "配对码无效".into()));
        }
        let session = manager()
            .pair(token)
            .ok_or_else(|| (401, "配对码无效或已过期".to_string()))?;
        return Ok(HttpResponse::json(200, json!({ "session": session })));
    }
    if !authorized(&req) {
        return Err((401, "请先配对".into()));
    }
    if let Some(rest) = path.strip_prefix("/api/comfy/proxy/") {
        return proxy_comfy(&req, rest).await;
    }

    let segments: Vec<&str> = path.trim_matches('/').split('/').collect();
    match (method, segments.as_slice()) {
        ("GET", ["api", "status"]) => Ok(HttpResponse::json(200, status_payload())),
        ("GET", ["api", "skills"]) => {
            let ids = app.inner.settings.public().agent.active_skill_ids;
            let skills = crate::skills::list_active(&app.inner.data_dir, &ids);
            Ok(HttpResponse::json(200, json!(skills)))
        }
        ("GET", ["api", "comfy", "workflows"]) => {
            Ok(HttpResponse::json(200, remote_comfy::workflows_json(app)))
        }
        ("POST", ["api", "comfy", "runs"]) => {
            let body = req.json()?;
            let request: remote_comfy::RemoteRunRequest =
                serde_json::from_value(body).map_err(|_| (400, "参数格式错误".into()))?;
            let (run_id, conversation_id) =
                remote_comfy::start_remote_workflow(app, request)?;
            Ok(HttpResponse::json(
                200,
                json!({ "runId": run_id, "conversationId": conversation_id }),
            ))
        }
        ("GET", ["api", "conversations"]) => {
            let conversations = app
                .inner
                .db
                .list_conversations(&ConversationFilter::default())
                .map_err(internal)?;
            Ok(HttpResponse::json(200, json!(conversations)))
        }
        ("POST", ["api", "conversations"]) => {
            let conversation = app
                .inner
                .db
                .create_conversation(CreateConversationInput::default())
                .map_err(internal)?;
            Ok(HttpResponse::json(200, json!(conversation)))
        }
        ("DELETE", ["api", "conversations", id]) => {
            app.inner.db.delete_conversation(id).map_err(|error| match error {
                AppError::Message(message) if message == "对话不存在" => (404, message),
                other => internal(other),
            })?;
            Ok(HttpResponse::json(200, json!({ "ok": true })))
        }
        ("GET", ["api", "conversations", id, "messages"]) => {
            let messages = app.inner.db.list_messages(id).map_err(internal)?;
            Ok(HttpResponse::json(200, json!(messages)))
        }
        ("POST", ["api", "conversations", id, "messages"]) => {
            let body = req.json()?;
            let content = body
                .get("content")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            let attachment_ids = parse_attachment_ids(&body);
            if content.is_empty() && attachment_ids.is_empty() {
                return Err((400, "消息不能为空".into()));
            }
            let skill_ids = parse_skill_ids(&body);
            let run_id = start_remote_run(app, id, content, attachment_ids, skill_ids)
                .map_err(internal)?;
            Ok(HttpResponse::json(
                200,
                json!({
                    "runId": run_id,
                    "conversationId": id
                }),
            ))
        }
        ("POST", ["api", "conversations", id, "branch"]) => {
            let body = req.json()?;
            let message_id = body
                .get("messageId")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if message_id.is_empty() {
                return Err((400, "缺少分支消息".into()));
            }
            let include_target = app
                .inner
                .db
                .get_message(message_id)
                .ok()
                .flatten()
                .map(|message| message.role == "assistant")
                .unwrap_or(false);
            let (conversation, prefill) = app
                .inner
                .db
                .branch_conversation_from(id, message_id, include_target)
                .map_err(internal)?;
            Ok(HttpResponse::json(
                200,
                json!({ "conversation": conversation, "prefill": prefill }),
            ))
        }
        ("POST", ["api", "conversations", id, "messages", message_id, "regenerate"]) => {
            let run_id = start_remote_regenerate(app, id, message_id).map_err(internal)?;
            Ok(HttpResponse::json(
                200,
                json!({ "runId": run_id, "conversationId": id }),
            ))
        }
        ("GET", ["api", "runs", id, "events"]) => {
            let since = req
                .query_param("since")
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(0);
            let (events, finished, next) = manager()
                .run_events(id, since)
                .ok_or_else(|| (404, "任务不存在或已结束".to_string()))?;
            Ok(HttpResponse::json(
                200,
                json!({
                    "events": events,
                    "finished": finished,
                    "next": next
                }),
            ))
        }
        ("POST", ["api", "runs", id, "cancel"]) => {
            app.cancel_run(id).map_err(internal)?;
            Ok(HttpResponse::json(200, json!({ "ok": true })))
        }
        ("POST", ["api", "approvals", id]) => {
            let body = req.json()?;
            let approved = body
                .get("approved")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            app.resolve_approval(id, approved).map_err(internal)?;
            Ok(HttpResponse::json(200, json!({ "ok": true })))
        }
        ("POST", ["api", "conversations", id, "attachments"]) => {
            let content_type = req.header("content-type").unwrap_or("").to_string();
            let filename = req.header("x-filename").unwrap_or("upload").to_string();
            let attachment =
                remote_comfy::save_upload(app, id, &content_type, &filename, &req.body)?;
            Ok(HttpResponse::json(200, json!(attachment)))
        }
        ("GET", ["api", "attachments", id, "thumb"]) => serve_attachment_thumb(app, id).await,
        ("GET", ["api", "attachments", id]) => serve_attachment(app, id).await,
        _ => Err((404, "接口不存在".into())),
    }
}

fn authorized(req: &RemoteRequest) -> bool {
    authorized_parts(&req.path, &req.query, &req.headers)
}

fn authorized_parts(_path: &str, query: &str, headers: &HashMap<String, String>) -> bool {
    let manager = manager();
    let guard = manager.lock();
    let Some(runtime) = guard.as_ref() else {
        return false;
    };
    if let Some(token) = headers
        .get("authorization")
        .and_then(|value| value.strip_prefix("Bearer "))
    {
        if token == runtime.access_token || manager.valid_session_locked(runtime, token) {
            return true;
        }
    }
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        if (key == "session" && manager.valid_session_locked(runtime, &value))
            || (key == "token" && value == runtime.access_token)
        {
            return true;
        }
    }
    false
}

async fn serve_attachment(app: &AppState, id: &str) -> Result<HttpResponse, HttpError> {
    let item = app
        .inner
        .db
        .get_attachment(id)
        .map_err(internal)?
        .ok_or_else(|| (404, "附件不存在".to_string()))?;
    let bytes = tokio::fs::read(&item.path)
        .await
        .map_err(|_| (404, "附件文件已丢失".to_string()))?;
    let mime = if item.mime.trim().is_empty() {
        "application/octet-stream"
    } else {
        item.mime.as_str()
    };
    Ok(HttpResponse::bytes(200, mime, bytes))
}

async fn serve_attachment_thumb(app: &AppState, id: &str) -> Result<HttpResponse, HttpError> {
    let item = app
        .inner
        .db
        .get_attachment(id)
        .map_err(internal)?
        .ok_or_else(|| (404, "附件不存在".to_string()))?;
    let thumb = item
        .thumb_path
        .as_deref()
        .map(Path::new)
        .filter(|path| path.is_file());
    let (path, mime) = match thumb {
        Some(path) => (path.to_path_buf(), "image/jpeg"),
        None => (PathBuf::from(&item.path), item.mime.as_str()),
    };
    let bytes = tokio::fs::read(path)
        .await
        .map_err(|_| (404, "附件文件已丢失".to_string()))?;
    Ok(HttpResponse::bytes_cached(
        200,
        if mime.trim().is_empty() {
            "application/octet-stream"
        } else {
            mime
        },
        bytes,
        "public, max-age=86400",
    ))
}

fn parse_skill_ids(body: &Value) -> Vec<String> {
    body.get("skillIds")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_attachment_ids(body: &Value) -> Vec<String> {
    body.get("attachmentIds")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn start_remote_regenerate(
    app: &AppState,
    conversation_id: &str,
    assistant_message_id: &str,
) -> AppResult<String> {
    let input = RegenerateInput {
        base: SendMessageInput {
            conversation_id: conversation_id.to_string(),
            content: String::new(),
            attachment_ids: Vec::new(),
            provider_id: None,
            model: None,
            role_id: None,
            reasoning_effort: None,
            stream: Some(true),
            agent_mode: Some(true),
            skill_ids: None,
        },
        assistant_message_id: assistant_message_id.to_string(),
    };
    let prepared = run::prepare_regenerate(app, input)?;
    let run_id = prepared.start.run_id.clone();
    let event_run_id = run_id.clone();
    let emitter: EventEmitter = std::sync::Arc::new(move |event| {
        manager().push_event(&event_run_id, &event);
        true
    });
    run::launch(app.clone(), emitter, prepared)?;
    Ok(run_id)
}

fn start_remote_run(
    app: &AppState,
    conversation_id: &str,
    content: &str,
    attachment_ids: Vec<String>,
    skill_ids: Vec<String>,
) -> AppResult<String> {
    let active: HashSet<String> = app
        .inner
        .settings
        .public()
        .agent
        .active_skill_ids
        .into_iter()
        .collect();
    let skill_ids: Vec<String> = skill_ids
        .into_iter()
        .filter(|id| active.contains(id))
        .collect();
    let input = SendMessageInput {
        conversation_id: conversation_id.to_string(),
        content: content.to_string(),
        attachment_ids,
        provider_id: None,
        model: None,
        role_id: None,
        reasoning_effort: None,
        stream: Some(true),
        agent_mode: Some(true),
        skill_ids: (!skill_ids.is_empty()).then_some(skill_ids),
    };
    let prepared = run::prepare_send(app, input)?;
    let run_id = prepared.start.run_id.clone();
    let event_run_id = run_id.clone();
    let emitter: EventEmitter = std::sync::Arc::new(move |event| {
        manager().push_event(&event_run_id, &event);
        true
    });
    run::launch(app.clone(), emitter, prepared)?;
    Ok(run_id)
}

fn internal(error: AppError) -> HttpError {
    (500, error.to_string())
}

#[tauri::command]
pub fn remote_status(state: tauri::State<'_, AppState>) -> RemoteStatus {
    let settings = state.inner.settings.public().remote;
    manager().status(&settings)
}

#[tauri::command]
pub async fn remote_start(state: tauri::State<'_, AppState>) -> AppResult<RemoteStatus> {
    let app = state.inner().clone();
    let mut settings = app.inner.settings.public().remote;
    if settings.access_token.trim().is_empty() {
        settings.access_token = generate_token();
    }
    if !settings.lan_enabled && !settings.public_tunnel {
        settings.lan_enabled = true;
    }
    settings.enabled = true;
    app.inner.settings.update_remote(settings.clone())?;
    start(app, settings).await
}

#[tauri::command]
pub async fn remote_stop(state: tauri::State<'_, AppState>) -> AppResult<RemoteStatus> {
    let app = state.inner().clone();
    let mut settings = app.inner.settings.public().remote;
    settings.enabled = false;
    app.inner.settings.update_remote(settings.clone())?;
    stop().await;
    Ok(manager().status(&settings))
}

#[tauri::command]
pub async fn remote_rotate_token(state: tauri::State<'_, AppState>) -> AppResult<RemoteStatus> {
    let app = state.inner().clone();
    let mut settings = app.inner.settings.public().remote;
    settings.access_token = generate_token();
    app.inner.settings.update_remote(settings.clone())?;
    let running = manager().lock().as_ref().is_some();
    if running {
        stop().await;
        start(app, settings).await
    } else {
        Ok(manager().status(&settings))
    }
}

#[tauri::command]
pub fn remote_refresh_pair_code(state: tauri::State<'_, AppState>) -> RemoteStatus {
    manager().refresh_pair_code();
    let settings = state.inner.settings.public().remote;
    manager().status(&settings)
}

#[tauri::command]
pub fn remote_revoke_pairs(state: tauri::State<'_, AppState>) -> AppResult<RemoteStatus> {
    let app = state.inner().clone();
    let mut settings = app.inner.settings.public().remote;
    settings.access_token = generate_token();
    app.inner.settings.update_remote(settings.clone())?;
    manager().revoke_pairs(&settings.access_token);
    Ok(manager().status(&settings))
}

#[tauri::command]
pub async fn remote_download_cloudflared(
    state: tauri::State<'_, AppState>,
) -> AppResult<String> {
    let app = state.inner().clone();
    download_cloudflared(&app).await
}

pub fn reset_on_launch(state: &AppState) {
    let mut settings = state.inner.settings.public().remote;
    if settings.enabled || settings.public_tunnel {
        settings.enabled = false;
        settings.public_tunnel = false;
        let _ = state.inner.settings.update_remote(settings);
    }
}

pub fn stop_for_exit(state: &AppState) {
    let mut settings = state.inner.settings.public().remote;
    let mut changed = false;
    if settings.enabled {
        settings.enabled = false;
        changed = true;
    }
    if settings.public_tunnel {
        settings.public_tunnel = false;
        changed = true;
    }
    if changed {
        let _ = state.inner.settings.update_remote(settings);
    }
    shutdown();
}

pub fn shutdown() {
    SHUTTING_DOWN.store(true, Ordering::SeqCst);
    let mut guard = manager().lock();
    if let Some(mut runtime) = guard.take() {
        runtime.cancel.cancel();
        if let Some(mut child) = runtime.tunnel.take() {
            kill_tunnel(&mut child);
            let _ = child.try_wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_cloudflare_quick_tunnel_url() {
        assert_eq!(
            extract_trycloudflare_url(
                "INF |  https://random-words-here.trycloudflare.com  |"
            )
            .as_deref(),
            Some("https://random-words-here.trycloudflare.com")
        );
        assert!(extract_trycloudflare_url("https://example.com").is_none());
        assert!(extract_trycloudflare_url("no url here").is_none());
    }

    #[test]
    fn generates_long_access_token() {
        let token = generate_token();
        assert_eq!(token.len(), 64);
        assert_ne!(token, generate_token());
    }

    #[test]
    fn accepts_access_token_or_unexpired_pair_code() {
        assert!(pair_token_valid("access", "ABCD2345", 2000, "access", 1000));
        assert!(pair_token_valid("access", "ABCD2345", 2000, "ABCD2345", 1000));
        assert!(!pair_token_valid("access", "ABCD2345", 1000, "ABCD2345", 1000));
        assert!(!pair_token_valid("access", "", 2000, "", 1000));
        assert!(!pair_token_valid("access", "ABCD2345", 2000, "WRONG", 1000));
    }

    #[test]
    fn pair_code_is_short_and_unambiguous() {
        let code = generate_pair_code();
        assert_eq!(code.len(), 8);
        assert!(code.chars().all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit()));
        assert!(!code.contains(['I', 'O', '0', '1']));
        assert_ne!(code, generate_pair_code());
    }

    #[test]
    fn launch_reset_disables_persisted_tunnel() {
        let state = AppState::for_tests();
        let mut remote = state.inner.settings.public().remote;
        remote.enabled = true;
        remote.public_tunnel = true;
        state.inner.settings.update_remote(remote).unwrap();

        reset_on_launch(&state);

        let after = state.inner.settings.public().remote;
        assert!(!after.enabled);
        assert!(!after.public_tunnel);
    }

    #[test]
    fn persists_sessions_and_drops_expired() {
        let path = std::env::temp_dir().join(format!(
            "aico-remote-sessions-{}.json",
            Uuid::new_v4()
        ));
        let now = now_ms();
        let mut sessions = HashMap::new();
        sessions.insert("valid".to_string(), now + 60_000);
        sessions.insert("expired".to_string(), now - 1);
        save_sessions(&path, &sessions);
        let loaded = load_sessions(&path);
        assert!(loaded.contains_key("valid"));
        assert!(!loaded.contains_key("expired"));
        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn parses_http_request_and_writes_response() {
        let (mut client, server) = tokio::io::duplex(4096);
        client
            .write_all(b"POST /api/pair?x=1 HTTP/1.1\r\nContent-Length: 2\r\n\r\n{}")
            .await
            .unwrap();
        let mut reader = BufReader::new(server);
        let request = read_request(&mut reader).await.unwrap();
        assert_eq!(request.method, "POST");
        assert_eq!(request.path, "/api/pair");
        assert_eq!(request.query, "x=1");
        assert_eq!(request.json().unwrap(), json!({}));

        let (mut server, mut client) = tokio::io::duplex(4096);
        write_response(
            &mut server,
            HttpResponse::json(200, json!({"ok": true})),
        )
        .await
        .unwrap();
        let mut response = String::new();
        client.read_to_string(&mut response).await.unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.ends_with(r#"{"ok":true}"#));
    }

    #[test]
    fn parses_attachment_ids_from_message_body() {
        let body = json!({ "attachmentIds": ["a", "b", 3] });
        assert_eq!(
            parse_attachment_ids(&body),
            vec!["a".to_string(), "b".to_string()]
        );
        assert!(parse_attachment_ids(&json!({})).is_empty());
    }

    #[test]
    fn parses_skill_ids_from_message_body() {
        let body = json!({ "skillIds": ["skill-a", " skill-b ", 4] });
        assert_eq!(
            parse_skill_ids(&body),
            vec!["skill-a".to_string(), "skill-b".to_string()]
        );
        assert!(parse_skill_ids(&json!({})).is_empty());
    }

    #[test]
    fn upload_route_has_larger_body_limit() {
        assert_eq!(body_limit("/api/conversations/c1/attachments"), MAX_UPLOAD_BYTES);
        assert_eq!(body_limit("/api/comfy/runs"), MAX_BODY_BYTES);
        assert_eq!(body_limit("/api/conversations/c1/messages"), MAX_BODY_BYTES);
    }

    fn install_test_runtime(access_token: &str) {
        *manager().lock() = Some(RemoteRuntime {
            port: 0,
            lan_enabled: false,
            bind_host: String::new(),
            access_token: access_token.to_string(),
            pair_code: String::new(),
            pair_code_expires_at: 0,
            sessions: HashMap::new(),
            sessions_file: PathBuf::new(),
            cancel: CancellationToken::new(),
            tunnel: None,
            #[cfg(windows)]
            job: None,
            tunnel_state: "off".into(),
            tunnel_mode: String::new(),
            cloudflare_hostname: String::new(),
            public_url: None,
            error: None,
            runs: HashMap::new(),
        });
    }

    #[tokio::test]
    async fn oversized_unauthenticated_body_is_rejected_with_401() {
        let (mut client, server) = tokio::io::duplex(4096);
        client
            .write_all(
                format!(
                    "POST /api/conversations/c1/attachments HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
                    MAX_BODY_BYTES + 1
                )
                .as_bytes(),
            )
            .await
            .unwrap();
        let mut reader = BufReader::new(server);
        let error = read_request(&mut reader).await.err().unwrap();
        assert_eq!(error, (401, "请先配对".to_string()));
    }

    #[tokio::test]
    async fn authenticated_body_limits_allow_uploads_and_reject_normal_oversize() {
        install_test_runtime("secret");
        let oversized = MAX_BODY_BYTES + 1;
        let (mut client, server) = tokio::io::duplex(8192);
        client
            .write_all(
                format!(
                    "POST /api/comfy/runs HTTP/1.1\r\nAuthorization: Bearer secret\r\nContent-Length: {oversized}\r\n\r\n"
                )
                .as_bytes(),
            )
            .await
            .unwrap();
        let mut reader = BufReader::new(server);
        let normal_error = read_request(&mut reader).await.err().unwrap();

        let (mut client, server) = tokio::io::duplex(oversized + 8192);
        let mut payload = format!(
            "POST /api/conversations/c1/attachments HTTP/1.1\r\nAuthorization: Bearer secret\r\nContent-Length: {oversized}\r\n\r\n"
        )
        .into_bytes();
        payload.resize(payload.len() + oversized, 0);
        client.write_all(&payload).await.unwrap();
        let mut reader = BufReader::new(server);
        let upload = read_request(&mut reader).await.unwrap();
        manager().lock().take();

        assert_eq!(normal_error, (413, "请求体过大".to_string()));
        assert_eq!(upload.body.len(), oversized);
    }

    #[test]
    fn status_payload_reports_protocol_and_capabilities() {
        let value = status_payload();
        assert_eq!(value.get("protocol").and_then(Value::as_u64), Some(2));
        assert_eq!(
            value.get("version").and_then(Value::as_str),
            Some(env!("CARGO_PKG_VERSION"))
        );
        let capabilities: Vec<_> = value
            .get("capabilities")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(capabilities.contains(&"chat"));
        assert!(capabilities.contains(&"comfy"));
        assert!(capabilities.contains(&"thumb"));
        assert!(capabilities.contains(&"skills"));
    }

    #[tokio::test]
    async fn thumbnail_route_serves_cached_jpeg() {
        let app = AppState::for_tests();
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            4,
            4,
            image::Rgba([30, 120, 200, 255]),
        ))
        .write_to(
            &mut std::io::Cursor::new(&mut png),
            image::ImageFormat::Png,
        )
        .unwrap();
        let attachment = app
            .inner
            .attachments
            .save_bytes("test.png", &png)
            .unwrap();
        app.inner
            .db
            .insert_attachment(None, None, &attachment)
            .unwrap();

        let response = serve_attachment_thumb(&app, &attachment.id).await.unwrap();

        assert_eq!(response.status, 200);
        assert_eq!(response.content_type, "image/jpeg");
        assert_eq!(
            response.cache_control.as_deref(),
            Some("public, max-age=86400")
        );
        assert_eq!(&response.body[..2], &[0xFF, 0xD8]);
    }

    #[test]
    fn comfy_proxy_allows_only_required_endpoints() {
        assert!(comfy_proxy_allowed("GET", "system_stats"));
        assert!(comfy_proxy_allowed("GET", "queue"));
        assert!(comfy_proxy_allowed("GET", "history/prompt-1"));
        assert!(comfy_proxy_allowed("GET", "object_info/KSampler"));
        assert!(comfy_proxy_allowed("GET", "view"));
        assert!(comfy_proxy_allowed("POST", "prompt"));
        assert!(comfy_proxy_allowed("POST", "upload/image"));
        assert!(!comfy_proxy_allowed("GET", "prompt"));
        assert!(!comfy_proxy_allowed("POST", "system_stats"));
        assert!(!comfy_proxy_allowed("GET", "ws"));
        assert!(!comfy_proxy_allowed("GET", "../config"));
        assert!(!comfy_proxy_allowed("DELETE", "queue"));
    }
}
