//! 本地声音引擎（breeze-server）托管：隐藏启动、日志、/health 就绪与进程树清理。
//! 与 llm_runtime 保持同样的取舍：一次只托管一个实例，退出应用必定杀干净。

use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::models::{now_ms, DEFAULT_AUDIO_PORT};

use super::probe;

const MAX_LOGS: usize = 400;
const HEALTH_TIMEOUT: Duration = Duration::from_secs(180);
const HEALTH_TICK: Duration = Duration::from_millis(350);

/// 应用退出标志：置位后拒绝再拉起引擎，避免退出清理与在途启动竞态。
pub static EXITING: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioEngineStatus {
    pub state: String,
    pub detail: String,
    pub pid: Option<u32>,
    pub port: u16,
    pub engine_dir: String,
    pub model_name: String,
    pub model_size_bytes: u64,
    pub started_at: Option<i64>,
    pub last_used_at: Option<i64>,
    pub logs: Vec<String>,
    pub error: Option<String>,
}

struct Inner {
    child: Option<Child>,
    pid: Option<u32>,
    state: String,
    detail: String,
    port: u16,
    engine_dir: String,
    model_name: String,
    model_size_bytes: u64,
    started_at: Option<i64>,
    last_used_at: Option<i64>,
    logs: VecDeque<String>,
    error: Option<String>,
}

impl Default for Inner {
    fn default() -> Self {
        Self {
            child: None,
            pid: None,
            state: "stopped".into(),
            detail: "未运行".into(),
            port: DEFAULT_AUDIO_PORT,
            engine_dir: String::new(),
            model_name: String::new(),
            model_size_bytes: 0,
            started_at: None,
            last_used_at: None,
            logs: VecDeque::new(),
            error: None,
        }
    }
}

impl Inner {
    fn push(&mut self, line: impl Into<String>) {
        let line = line.into();
        let line = line.trim_end_matches(['\r', '\n']).to_string();
        if line.trim().is_empty() {
            return;
        }
        self.logs.push_back(line);
        while self.logs.len() > MAX_LOGS {
            self.logs.pop_front();
        }
    }

    fn snapshot(&self) -> AudioEngineStatus {
        AudioEngineStatus {
            state: self.state.clone(),
            detail: self.detail.clone(),
            pid: self.pid,
            port: self.port,
            engine_dir: self.engine_dir.clone(),
            model_name: self.model_name.clone(),
            model_size_bytes: self.model_size_bytes,
            started_at: self.started_at,
            last_used_at: self.last_used_at,
            logs: self.logs.iter().cloned().collect(),
            error: if self.state == "error" {
                self.error.clone()
            } else {
                None
            },
        }
    }
}

#[derive(Clone, Default)]
pub struct AudioLocalManager {
    inner: Arc<Mutex<Inner>>,
}

#[derive(Clone, Default)]
pub struct AudioState(pub AudioLocalManager);

impl AudioLocalManager {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    pub fn status(&self) -> AudioEngineStatus {
        self.refresh();
        self.lock().snapshot()
    }

    pub fn touch(&self) {
        let mut guard = self.lock();
        if guard.state == "running" {
            guard.last_used_at = Some(now_ms());
        }
    }

    fn refresh(&self) {
        let mut guard = self.lock();
        let exited = guard
            .child
            .as_mut()
            .and_then(|child| child.try_wait().ok().flatten());
        if let Some(status) = exited {
            guard.child = None;
            guard.pid = None;
            if matches!(guard.state.as_str(), "starting" | "running") {
                let message = format!("引擎进程已退出（{status}）");
                guard.state = "error".into();
                guard.detail = message.clone();
                guard.error = Some(message.clone());
                guard.push(message);
            }
        }
    }

    fn fail(&self, engine_dir: String, port: u16, message: String) -> String {
        let mut guard = self.lock();
        guard.state = "error".into();
        guard.detail = message.clone();
        guard.error = Some(message.clone());
        guard.engine_dir = engine_dir;
        guard.port = port;
        guard.push(message.clone());
        message
    }

    pub fn start(
        &self,
        raw_dir: &str,
        port: u16,
        launch_args: &str,
        data_dir: &Path,
    ) -> Result<AudioEngineStatus, String> {
        if EXITING.load(Ordering::SeqCst) {
            return Err("应用正在退出，声音引擎不再启动".into());
        }
        let probe = probe::probe(raw_dir);
        if !probe.valid {
            let message = probe
                .error
                .clone()
                .unwrap_or_else(|| "声音引擎目录不可用".into());
            return Err(self.fail(probe.engine_dir, port, message));
        }
        {
            let mut guard = self.lock();
            if matches!(guard.state.as_str(), "starting" | "running" | "stopping") {
                return Ok(guard.snapshot());
            }
            if let Some(mut stale) = guard.child.take() {
                let _ = stale.kill();
            }
            guard.pid = None;
            guard.state = "starting".into();
            guard.detail = format!("正在加载 {}", probe.model_name);
            guard.error = None;
            guard.port = port;
            guard.engine_dir = probe.engine_dir.clone();
            guard.model_name = probe.model_name.clone();
            guard.model_size_bytes = probe.model_size_bytes;
            guard.started_at = Some(now_ms());
            guard.last_used_at = Some(now_ms());
            guard.logs.clear();
            guard.push(format!("引擎目录：{}", probe.engine_dir));
            guard.push(format!(
                "模型：{}（{:.1} GB）",
                probe.model_name,
                probe.model_size_bytes as f64 / 1024.0 / 1024.0 / 1024.0
            ));
        }

        if port_open(port) {
            let message = format!(
                "端口 {port} 已被占用，请先停止占用进程或更换端口"
            );
            return Err(self.fail(probe.engine_dir, port, message));
        }

        let audio_dir = data_dir.join("audio");
        let voices_dir = audio_dir.join("voices");
        let logs_dir = audio_dir.join("logs");
        if let Err(error) = fs::create_dir_all(&voices_dir).and_then(|_| fs::create_dir_all(&logs_dir)) {
            return Err(self.fail(
                probe.engine_dir,
                port,
                format!("无法创建音坊目录：{error}"),
            ));
        }
        let log_path = logs_dir.join("breeze.log");

        let mut command = Command::new(&probe.server_path);
        command
            .current_dir(&probe.engine_dir)
            .arg(&probe.model_path)
            .arg("--host")
            .arg("127.0.0.1")
            .arg("--port")
            .arg(port.to_string())
            .arg("--voices-dir")
            .arg(&voices_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let extra_args = split_args(launch_args);
        for arg in &extra_args {
            command.arg(arg);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }

        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                return Err(self.fail(
                    probe.engine_dir,
                    port,
                    format!("无法启动 breeze-server：{error}"),
                ));
            }
        };
        let pid = child.id();
        if EXITING.load(Ordering::SeqCst) {
            let _ = child.kill();
            kill_tree(pid);
            return Err(self.fail(
                probe.engine_dir,
                port,
                "应用正在退出，已取消启动".into(),
            ));
        }
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        {
            let mut guard = self.lock();
            guard.child = Some(child);
            guard.pid = Some(pid);
            guard.detail = format!("正在加载模型（PID {pid}）…");
            guard.push(format!("进程 PID {pid}，端口 {port}"));
            if !extra_args.is_empty() {
                guard.push(format!("附加参数：{}", extra_args.join(" ")));
            }
        }
        if let Some(reader) = stdout {
            spawn_reader(reader, self.inner.clone(), log_path.clone());
        }
        if let Some(reader) = stderr {
            spawn_reader(reader, self.inner.clone(), log_path);
        }
        spawn_health_watch(self.inner.clone(), pid, port);
        Ok(self.status())
    }

    pub fn stop(&self) -> Result<AudioEngineStatus, String> {
        let pending = {
            let mut guard = self.lock();
            if guard.state == "stopping" {
                return Ok(guard.snapshot());
            }
            match guard.child.take() {
                Some(child) => {
                    let pid = guard.pid.unwrap_or_else(|| child.id());
                    guard.state = "stopping".into();
                    guard.detail = "正在停止声音引擎…".into();
                    Some((pid, child))
                }
                None => {
                    guard.state = "stopped".into();
                    guard.detail = "未运行".into();
                    guard.pid = None;
                    guard.started_at = None;
                    guard.last_used_at = None;
                    guard.error = None;
                    return Ok(guard.snapshot());
                }
            }
        };

        if let Some((pid, mut child)) = pending {
            kill_tree(pid);
            let deadline = Instant::now() + Duration::from_secs(6);
            while Instant::now() < deadline {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) => thread::sleep(Duration::from_millis(100)),
                    Err(_) => break,
                }
            }
        }

        let mut guard = self.lock();
        guard.child = None;
        guard.pid = None;
        guard.started_at = None;
        guard.last_used_at = None;
        guard.state = "stopped".into();
        guard.detail = "未运行".into();
        guard.error = None;
        guard.push("引擎已停止");
        Ok(guard.snapshot())
    }

    /// 应用退出兜底：不写日志、不等待 UI，只保证不留下孤儿进程。
    pub fn shutdown(&self) {
        EXITING.store(true, Ordering::SeqCst);
        let pending = {
            let mut guard = self.lock();
            guard.state = "stopping".into();
            guard.child.take().map(|child| {
                let pid = guard.pid.unwrap_or_else(|| child.id());
                (pid, child)
            })
        };
        if let Some((pid, mut child)) = pending {
            kill_tree(pid);
            for _ in 0..20 {
                if child.try_wait().ok().flatten().is_some() {
                    break;
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
        let mut guard = self.lock();
        guard.child = None;
        guard.pid = None;
        guard.started_at = None;
        guard.last_used_at = None;
        guard.state = "stopped".into();
        guard.detail = "未运行".into();
    }
}

const MAX_LOG_BYTES: u64 = 4 * 1024 * 1024;

/// 引擎每次启动前轮转日志：超过 4MB 时只保留上一份 breeze.log.1，避免无限增长。
fn rotate_log(path: &Path) {
    let Ok(meta) = fs::metadata(path) else {
        return;
    };
    if meta.len() < MAX_LOG_BYTES {
        return;
    }
    let rotated = path.with_extension("log.1");
    let _ = fs::remove_file(&rotated);
    let _ = fs::rename(path, &rotated);
}

fn spawn_reader<R: Read + Send + 'static>(
    reader: R,
    inner: Arc<Mutex<Inner>>,
    log_path: PathBuf,
) {
    thread::spawn(move || {
        rotate_log(&log_path);
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .ok();
        let reader = BufReader::new(reader);
        for line in reader.lines() {
            let Ok(line) = line else {
                break;
            };
            if let Some(file) = file.as_mut() {
                let _ = writeln!(file, "{line}");
                let _ = file.flush();
            }
            let mut guard = inner.lock().unwrap_or_else(|error| error.into_inner());
            guard.push(line);
        }
    });
}

fn spawn_health_watch(inner: Arc<Mutex<Inner>>, pid: u32, port: u16) {
    thread::spawn(move || {
        let deadline = Instant::now() + HEALTH_TIMEOUT;
        loop {
            {
                let mut guard = inner.lock().unwrap_or_else(|error| error.into_inner());
                if guard.pid != Some(pid) || guard.state != "starting" {
                    return;
                }
                let exited = guard
                    .child
                    .as_mut()
                    .and_then(|child| child.try_wait().ok().flatten());
                if let Some(status) = exited {
                    guard.child = None;
                    guard.pid = None;
                    let message = format!("引擎进程已退出（{status}）");
                    guard.state = "error".into();
                    guard.detail = message.clone();
                    guard.error = Some(message.clone());
                    guard.push(message);
                    return;
                }
                if guard.child.is_none() {
                    return;
                }
            }

            if health_ok(port) {
                let mut guard = inner.lock().unwrap_or_else(|error| error.into_inner());
                if guard.pid == Some(pid) && guard.state == "starting" {
                    guard.state = "running".into();
                    guard.detail = "引擎运行中".into();
                    guard.error = None;
                    guard.last_used_at = Some(now_ms());
                    guard.push("引擎已就绪");
                }
                return;
            }

            if Instant::now() >= deadline {
                let mut pending = None;
                {
                    let mut guard = inner.lock().unwrap_or_else(|error| error.into_inner());
                    if guard.pid == Some(pid) && guard.state == "starting" {
                        pending = guard.child.take();
                        guard.pid = None;
                        let message = "启动超时：180 秒内引擎未就绪".to_string();
                        guard.state = "error".into();
                        guard.detail = message.clone();
                        guard.error = Some(message.clone());
                        guard.push(message);
                    }
                }
                if let Some(mut child) = pending {
                    kill_tree(pid);
                    let _ = child.kill();
                }
                return;
            }
            thread::sleep(HEALTH_TICK);
        }
    });
}

fn health_ok(port: u16) -> bool {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = TcpStream::connect_timeout(&address, Duration::from_millis(300)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(700)));
    if stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .is_err()
    {
        return false;
    }
    let mut buffer = [0u8; 64];
    match stream.read(&mut buffer) {
        Ok(read) if read > 0 => {
            let text = String::from_utf8_lossy(&buffer[..read]);
            text.starts_with("HTTP/1.1 200") || text.starts_with("HTTP/1.0 200")
        }
        _ => false,
    }
}

fn port_open(port: u16) -> bool {
    TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(250),
    )
    .is_ok()
}

fn kill_tree(pid: u32) {
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill")
            .args(["-9", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

fn split_args(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for ch in raw.chars() {
        match quote {
            Some(mark) if ch == mark => quote = None,
            Some(_) => current.push(ch),
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch.is_whitespace() => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
            None => current.push(ch),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{split_args, AudioLocalManager};

    #[test]
    fn splits_plain_args() {
        assert_eq!(
            split_args("--chunk-max 40 --no-warmup"),
            vec!["--chunk-max", "40", "--no-warmup"]
        );
    }

    #[test]
    fn keeps_quoted_paths_together() {
        assert_eq!(
            split_args("--voices-dir \"D:\\Aico Data\\voices\" --cpu"),
            vec!["--voices-dir", "D:\\Aico Data\\voices", "--cpu"]
        );
    }

    #[test]
    fn empty_args_produce_empty_list() {
        assert!(split_args("   ").is_empty());
    }

    /// 手动冒烟：AICO_AUDIO_SMOKE_DIR=E:\llamacpp\breeze-tts-2-v0.1.3
    /// cargo test --lib real_engine_start_stop -- --ignored --nocapture
    #[test]
    #[ignore = "需要真实 Breeze-TTS 引擎与约 4 GB 显存"]
    fn real_engine_start_stop() {
        let engine = match std::env::var("AICO_AUDIO_SMOKE_DIR") {
            Ok(value) if !value.trim().is_empty() => value,
            _ => return,
        };
        let data = std::env::temp_dir().join(format!(
            "aico-audio-smoke-{}",
            uuid::Uuid::new_v4()
        ));
        let manager = AudioLocalManager::default();
        let started = manager.start(&engine, 8630, "", &data).expect("启动");
        assert_eq!(started.state, "starting");

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(150);
        let failure = loop {
            let status = manager.status();
            if status.state == "running" {
                break None;
            }
            if status.state == "error" {
                break Some(format!(
                    "引擎启动失败：{}",
                    status.error.unwrap_or_default()
                ));
            }
            if std::time::Instant::now() > deadline {
                break Some(format!("引擎启动超时：{status:?}"));
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        };
        let stopped = manager.stop().expect("停止");
        assert_eq!(stopped.state, "stopped");
        let _ = std::fs::remove_dir_all(&data);
        if let Some(message) = failure {
            panic!("{message}");
        }
    }
}

pub(crate) fn should_idle_stop(
    status: &AudioEngineStatus,
    busy: bool,
    idle_minutes: u32,
    now: i64,
) -> bool {
    if idle_minutes == 0 || busy || status.state != "running" {
        return false;
    }
    status
        .last_used_at
        .is_some_and(|last| now.saturating_sub(last) >= idle_minutes as i64 * 60_000)
}

#[cfg(test)]
mod idle_tests {
    use super::*;

    fn status(state: &str, last_used_at: Option<i64>) -> AudioEngineStatus {
        AudioEngineStatus {
            state: state.into(),
            detail: String::new(),
            pid: None,
            port: DEFAULT_AUDIO_PORT,
            engine_dir: String::new(),
            model_name: String::new(),
            model_size_bytes: 0,
            started_at: None,
            last_used_at,
            logs: Vec::new(),
            error: None,
        }
    }

    #[test]
    fn stops_only_idle_running_engines() {
        let now = 10 * 60_000;
        assert!(should_idle_stop(&status("running", Some(0)), false, 5, now));
        assert!(!should_idle_stop(&status("running", Some(now)), false, 5, now));
        assert!(!should_idle_stop(&status("running", Some(0)), true, 5, now));
        assert!(!should_idle_stop(&status("starting", Some(0)), false, 5, now));
        assert!(!should_idle_stop(&status("running", Some(0)), false, 0, now));
        assert!(!should_idle_stop(&status("running", None), false, 5, now));
    }
}
