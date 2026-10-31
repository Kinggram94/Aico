use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::mcp::McpClient;
use crate::models::now_ms;

const STORE_VERSION: u32 = 1;
const DEFAULT_CONNECTOR_ID: &str = "comfyui-mcp";
const DEFAULT_PORT: u16 = 9100;
const DEFAULT_PACKAGE: &str = "comfyui-mcp@0.52.206";
const MAX_LOG_LINES: usize = 400;
const START_TIMEOUT: Duration = Duration::from_secs(300);

pub const AGENT_DEFAULT_TOOLS: &[&str] = &[
    "get_system_stats",
    "generate_image",
    "create_workflow",
    "enqueue_workflow",
    "queue",
    "get_history",
    "get_image",
    "upload_image",
    "get_workflow",
    "workspace",
];

const RECOMMENDED_TOOLS: &[&str] = &[
    "generate_image",
    "create_workflow",
    "enqueue_workflow",
    "queue",
    "get_history",
    "get_system_stats",
    "get_workflow",
    "save_workflow",
    "get_image",
    "upload_image",
    "list_local_models",
    "search_custom_nodes",
    "install_custom_node",
    "download_model",
    "clear_vram",
    "restart_comfyui",
    "workspace",
    "list_packs",
    "apply_manifest",
    "batch",
];

const DANGEROUS_TOOLS: &[&str] = &[
    "install_custom_node",
    "download_model",
    "restart_comfyui",
    "install_comfyui",
    "apply_manifest",
    "save_workflow",
    "clear_vram",
    "batch",
    "train_start",
    "train_prepare_dataset",
    "node_pack",
    "comfy_cli",
];

pub fn is_dangerous_tool(name: &str) -> bool {
    if DANGEROUS_TOOLS.contains(&name) {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    [
        "download",
        "install",
        "uninstall",
        "restart",
        "delete",
        "remove",
        "train_",
        "apply_manifest",
        "clear_vram",
        "shutdown",
        "kill",
        "comfy_cli",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorConfig {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub kind: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub port: u16,
    #[serde(default)]
    pub auto_start: bool,
    /// 是否把该连接器的工具并入 Agent 工具集（多 MCP 聚合）。
    #[serde(default)]
    pub agent_enabled: bool,
    #[serde(default)]
    pub built_in: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorDraft {
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub port: u16,
    #[serde(default)]
    pub auto_start: bool,
    /// None 表示不改（编辑时保留原值）；Some(v) 显式设置；新建默认 false。
    #[serde(default)]
    pub agent_enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorTool {
    pub name: String,
    pub description: String,
    pub recommended: bool,
    pub dangerous: bool,
    pub agent_default: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorRuntime {
    pub state: String,
    pub endpoint: String,
    pub pid: Option<u32>,
    pub detail: String,
    pub tool_count: usize,
    pub tools: Vec<ConnectorTool>,
    pub last_error: Option<String>,
    pub started_at: Option<i64>,
    pub checked_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorView {
    pub config: ConnectorConfig,
    pub runtime: ConnectorRuntime,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConnectorStore {
    version: u32,
    default_id: String,
    connectors: Vec<ConnectorConfig>,
}

impl Default for ConnectorStore {
    fn default() -> Self {
        Self {
            version: STORE_VERSION,
            default_id: DEFAULT_CONNECTOR_ID.into(),
            connectors: vec![default_connector()],
        }
    }
}

#[derive(Clone)]
pub struct ConnectorManager {
    inner: Arc<ConnectorInner>,
}

struct ConnectorInner {
    data_dir: PathBuf,
    store: Mutex<ConnectorStore>,
    runtimes: Mutex<HashMap<String, ConnectorRuntime>>,
    processes: Mutex<HashMap<String, u32>>,
    logs: Mutex<HashMap<String, VecDeque<String>>>,
    stop_requested: Mutex<HashSet<String>>,
}

fn default_connector() -> ConnectorConfig {
    let now = now_ms();
    ConnectorConfig {
        id: DEFAULT_CONNECTOR_ID.into(),
        name: "ComfyUI MCP".into(),
        description: "推荐执行端：深度接管工作流、队列、模型与自定义节点。".into(),
        kind: "managed_http".into(),
        url: format!("http://127.0.0.1:{DEFAULT_PORT}/mcp"),
        command: "npx".into(),
        args: vec![
            "-y".into(),
            DEFAULT_PACKAGE.into(),
            "--http".into(),
            "--port".into(),
            DEFAULT_PORT.to_string(),
        ],
        env: BTreeMap::from([("COMFYUI_URL".into(), String::new())]),
        port: DEFAULT_PORT,
        auto_start: false,
        agent_enabled: true,
        built_in: true,
        created_at: now,
        updated_at: now,
    }
}

fn default_runtime(config: &ConnectorConfig) -> ConnectorRuntime {
    ConnectorRuntime {
        state: "stopped".into(),
        endpoint: endpoint_for(config),
        pid: None,
        detail: "未启动".into(),
        tool_count: 0,
        tools: Vec::new(),
        last_error: None,
        started_at: None,
        checked_at: None,
    }
}

fn endpoint_for(config: &ConnectorConfig) -> String {
    if config.kind == "managed_http" {
        format!("http://127.0.0.1:{}/mcp", config.port.max(1))
    } else {
        config.url.trim().to_string()
    }
}

fn normalize_port_args(args: &mut Vec<String>, port: u16) {
    let port_text = port.to_string();
    if let Some(index) = args.iter().position(|value| value == "--port") {
        if index + 1 < args.len() {
            args[index + 1] = port_text;
        } else {
            args.push(port_text);
        }
    } else {
        args.push("--port".into());
        args.push(port_text);
    }
}

fn normalize_config(config: &mut ConnectorConfig) {
    config.id = config.id.trim().to_string();
    config.name = config.name.trim().chars().take(80).collect();
    config.kind = config.kind.trim().to_lowercase();
    if config.kind != "managed_http" && config.kind != "remote_http" {
        config.kind = "remote_http".into();
    }
    config.url = config.url.trim().trim_end_matches('/').to_string();
    config.command = config.command.trim().to_string();
    for item in &mut config.args {
        *item = item.trim().to_string();
    }
    config.env.retain(|key, value| !key.trim().is_empty() && !value.trim().is_empty());
    if config.kind == "managed_http" {
        if config.command.is_empty() {
            config.command = "npx".into();
        }
        if config.port == 0 {
            config.port = DEFAULT_PORT;
        }
        if config.args.is_empty() {
            config.args = vec![
                "-y".into(),
                DEFAULT_PACKAGE.into(),
                "--http".into(),
                "--port".into(),
                config.port.to_string(),
            ];
        } else {
            normalize_port_args(&mut config.args, config.port);
        }
        config.url = format!("http://127.0.0.1:{}/mcp", config.port);
    } else {
        config.port = 0;
        config.command.clear();
        config.args.clear();
    }
}

fn connector_store_path(data_dir: &Path) -> PathBuf {
    data_dir.join("connectors.json")
}

fn load_store(data_dir: &Path) -> ConnectorStore {
    let path = connector_store_path(data_dir);
    if !path.exists() {
        let store = ConnectorStore::default();
        if let Err(error) = save_store(data_dir, &store) {
            eprintln!("写入连接器配置失败：{error}");
        }
        return store;
    }
    match fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<ConnectorStore>(&raw).ok())
    {
        Some(mut store) => {
            if !store.connectors.iter().any(|item| item.id == DEFAULT_CONNECTOR_ID) {
                store.connectors.insert(0, default_connector());
            }
            for config in &mut store.connectors {
                normalize_config(config);
            }
            if store.default_id.trim().is_empty()
                || !store.connectors.iter().any(|item| item.id == store.default_id)
            {
                store.default_id = store
                    .connectors
                    .first()
                    .map(|item| item.id.clone())
                    .unwrap_or_default();
            }
            store.version = STORE_VERSION;
            store
        }
        None => {
            let broken = path.with_extension(format!(
                "broken-{}",
                chrono::Utc::now().format("%Y%m%d%H%M%S")
            ));
            let _ = fs::rename(&path, &broken);
            let store = ConnectorStore::default();
            if let Err(error) = save_store(data_dir, &store) {
                eprintln!("写入连接器配置失败：{error}");
            }
            store
        }
    }
}

fn save_store(data_dir: &Path, store: &ConnectorStore) -> AppResult<()> {
    let dir = data_dir.to_path_buf();
    fs::create_dir_all(&dir)?;
    let path = connector_store_path(data_dir);
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(store)
        .map_err(|error| AppError::msg(format!("序列化连接器配置失败：{error}")))?;
    fs::write(&tmp, json)?;
    fs::rename(&tmp, &path)?;
    Ok(())
}

impl ConnectorManager {
    pub fn new(data_dir: PathBuf) -> AppResult<Self> {
        fs::create_dir_all(&data_dir)?;
        let store = load_store(&data_dir);
        let mut runtimes = HashMap::new();
        for config in &store.connectors {
            runtimes.insert(config.id.clone(), default_runtime(config));
        }
        Ok(Self {
            inner: Arc::new(ConnectorInner {
                data_dir,
                store: Mutex::new(store),
                runtimes: Mutex::new(runtimes),
                processes: Mutex::new(HashMap::new()),
                logs: Mutex::new(HashMap::new()),
                stop_requested: Mutex::new(HashSet::new()),
            }),
        })
    }

    pub fn list(&self) -> AppResult<Vec<ConnectorView>> {
        let store = self
            .inner
            .store
            .lock()
            .map_err(|_| AppError::msg("连接器配置锁异常"))?
            .clone();
        let mut runtimes = self
            .inner
            .runtimes
            .lock()
            .map_err(|_| AppError::msg("连接器状态锁异常"))?;
        let mut views = Vec::new();
        for config in &store.connectors {
            let runtime = runtimes
                .entry(config.id.clone())
                .or_insert_with(|| default_runtime(config));
            views.push(ConnectorView {
                config: config.clone(),
                runtime: runtime.clone(),
                is_default: config.id == store.default_id,
            });
        }
        Ok(views)
    }

    pub fn view(&self, id: &str) -> AppResult<ConnectorView> {
        self.list()?
            .into_iter()
            .find(|item| item.config.id == id)
            .ok_or_else(|| AppError::msg("连接器不存在"))
    }

    pub fn save(&self, draft: ConnectorDraft) -> AppResult<ConnectorView> {
        let name = draft.name.trim();
        if name.is_empty() {
            return Err(AppError::msg("请填写连接器名称"));
        }
        let kind = if draft.kind.trim().is_empty() {
            if draft.command.trim().is_empty() {
                "remote_http"
            } else {
                "managed_http"
            }
        } else {
            draft.kind.trim()
        };
        if kind != "managed_http" && kind != "remote_http" {
            return Err(AppError::msg("不支持的连接器类型"));
        }
        if kind == "remote_http" {
            let url = draft.url.trim();
            if url.is_empty() {
                return Err(AppError::msg("请填写 MCP URL"));
            }
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return Err(AppError::msg("MCP URL 必须以 http:// 或 https:// 开头"));
            }
            url::Url::parse(url).map_err(|_| AppError::msg("MCP URL 格式无效"))?;
        }
        if kind == "managed_http" && draft.port == 0 {
            return Err(AppError::msg("端口必须在 1-65535 之间"));
        }

        let running = self
            .inner
            .processes
            .lock()
            .ok()
            .map(|items| items.contains_key(draft.id.as_deref().unwrap_or("")))
            .unwrap_or(false);
        if running {
            return Err(AppError::msg("请先停止连接器再修改配置"));
        }

        let mut store = self
            .inner
            .store
            .lock()
            .map_err(|_| AppError::msg("连接器配置锁异常"))?;
        let now = now_ms();
        let existing_index = draft
            .id
            .as_deref()
            .and_then(|id| store.connectors.iter().position(|item| item.id == id));
        let existing = existing_index.map(|index| store.connectors[index].clone());
        let id = draft
            .id
            .clone()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let mut config = ConnectorConfig {
            id: id.clone(),
            name: name.chars().take(80).collect(),
            description: existing
                .as_ref()
                .map(|item| item.description.clone())
                .unwrap_or_default(),
            kind: kind.into(),
            url: draft.url.trim().to_string(),
            command: draft.command.trim().to_string(),
            args: draft.args.clone(),
            env: draft.env.clone(),
            port: draft.port,
            auto_start: draft.auto_start,
            agent_enabled: draft
                .agent_enabled
                .unwrap_or_else(|| existing.as_ref().map(|item| item.agent_enabled).unwrap_or(false)),
            built_in: existing.as_ref().map(|item| item.built_in).unwrap_or(false),
            created_at: existing.as_ref().map(|item| item.created_at).unwrap_or(now),
            updated_at: now,
        };
        normalize_config(&mut config);

        if let Some(index) = existing_index {
            store.connectors[index] = config.clone();
        } else {
            store.connectors.push(config.clone());
        }
        if store.default_id.trim().is_empty() {
            store.default_id = id.clone();
        }
        save_store(&self.inner.data_dir, &store)?;
        drop(store);

        if let Ok(mut runtimes) = self.inner.runtimes.lock() {
            runtimes.insert(id.clone(), default_runtime(&config));
        }
        self.view(&id)
    }

    pub fn delete(&self, id: &str) -> AppResult<()> {
        let store = self
            .inner
            .store
            .lock()
            .map_err(|_| AppError::msg("连接器配置锁异常"))?;
        let Some(index) = store.connectors.iter().position(|item| item.id == id) else {
            return Err(AppError::msg("连接器不存在"));
        };
        if store.connectors[index].built_in {
            return Err(AppError::msg("内置连接器不能删除"));
        }
        drop(store);
        self.stop(id)?;
        let mut store = self
            .inner
            .store
            .lock()
            .map_err(|_| AppError::msg("连接器配置锁异常"))?;
        store.connectors.retain(|item| item.id != id);
        if store.default_id == id {
            store.default_id = store
                .connectors
                .first()
                .map(|item| item.id.clone())
                .unwrap_or_default();
        }
        save_store(&self.inner.data_dir, &store)?;
        drop(store);
        if let Ok(mut runtimes) = self.inner.runtimes.lock() {
            runtimes.remove(id);
        }
        if let Ok(mut logs) = self.inner.logs.lock() {
            logs.remove(id);
        }
        Ok(())
    }

    pub fn set_default(&self, id: &str) -> AppResult<Vec<ConnectorView>> {
        let mut store = self
            .inner
            .store
            .lock()
            .map_err(|_| AppError::msg("连接器配置锁异常"))?;
        if !store.connectors.iter().any(|item| item.id == id) {
            return Err(AppError::msg("连接器不存在"));
        }
        store.default_id = id.to_string();
        save_store(&self.inner.data_dir, &store)?;
        drop(store);
        self.list()
    }

    pub fn start(&self, id: &str) -> AppResult<ConnectorView> {
        let config = self.config(id)?;
        if config.kind == "remote_http" {
            self.set_state(id, "starting", None, "正在检测远程 MCP…");
            self.spawn_remote_probe(id.to_string(), endpoint_for(&config));
            return self.view(id);
        }
        if self
            .inner
            .processes
            .lock()
            .ok()
            .map(|items| items.contains_key(id))
            .unwrap_or(false)
        {
            return self.view(id);
        }

        let node = check_node_runtime()?;
        if std::net::TcpListener::bind(("127.0.0.1", config.port)).is_err() {
            // 上次实例异常退出会留下持有端口的孤儿进程：自动清理后重试一次
            let killed = kill_port_occupants(config.port);
            std::thread::sleep(std::time::Duration::from_millis(400));
            if killed > 0 && std::net::TcpListener::bind(("127.0.0.1", config.port)).is_ok() {
                self.set_state(
                    id,
                    "starting",
                    None,
                    &format!("已清理占用端口 {} 的残留进程", config.port),
                );
            } else {
                return Err(AppError::msg(format!(
                    "端口 {} 已被占用，请修改连接器端口",
                    config.port
                )));
            }
        }

        let mut command = build_command(&config);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (key, value) in &config.env {
            if !key.trim().is_empty() && !value.trim().is_empty() {
                command.env(key, value);
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        let mut child = command
            .spawn()
            .map_err(|error| AppError::msg(format!("无法启动 MCP 进程：{error}")))?;
        let pid = child.id();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        if let Some(stdout) = stdout {
            spawn_log_reader(self.inner.clone(), id.to_string(), stdout);
        }
        if let Some(stderr) = stderr {
            spawn_log_reader(self.inner.clone(), id.to_string(), stderr);
        }

        self.push_log(
            id,
            format!("启动命令：{} {}", config.command, config.args.join(" ")),
        );
        self.push_log(
            id,
            "首次启动会通过 npx 下载 MCP 运行时，可能需要几分钟。".to_string(),
        );
        self.set_state(
            id,
            "starting",
            Some(pid),
            format!("正在启动 MCP · Node {node}"),
        );
        if let Ok(mut processes) = self.inner.processes.lock() {
            processes.insert(id.to_string(), pid);
        }

        let inner = self.inner.clone();
        let waiter_id = id.to_string();
        std::thread::spawn(move || {
            let status = child.wait();
            let code = status.ok().and_then(|value| value.code());
            let requested = inner
                .stop_requested
                .lock()
                .ok()
                .map(|mut set| set.remove(&waiter_id))
                .unwrap_or(false);
            if let Ok(mut processes) = inner.processes.lock() {
                processes.remove(&waiter_id);
            }
            inner.push_log(
                &waiter_id,
                format!("MCP 进程已退出（code={:?}）", code),
            );
            if let Ok(mut runtimes) = inner.runtimes.lock() {
                if let Some(runtime) = runtimes.get_mut(&waiter_id) {
                    if runtime.pid == Some(pid) {
                        runtime.pid = None;
                        runtime.tools.clear();
                        runtime.tool_count = 0;
                        runtime.state = if requested || code == Some(0) {
                            "stopped".into()
                        } else {
                            "error".into()
                        };
                        if requested || code == Some(0) {
                            runtime.detail = "已停止".into();
                        } else {
                            runtime.detail = "MCP 进程异常退出，请查看日志".into();
                            runtime.last_error = Some(format!("MCP 进程退出，代码 {:?}", code));
                        }
                    }
                }
            }
        });

        let manager = self.clone();
        let ready_id = id.to_string();
        let endpoint = endpoint_for(&config);
        tauri::async_runtime::spawn(async move {
            let deadline = Instant::now() + START_TIMEOUT;
            let mut last_error: String;
            loop {
                if manager.state_of(&ready_id) != "starting" {
                    return;
                }
                match McpClient::from_endpoint(&endpoint) {
                    Ok(client) => match client.initialize().await {
                        Ok(_) => match client.tools_list().await {
                            Ok(tools) => {
                                manager.mark_running(&ready_id, tools);
                                return;
                            }
                            Err(error) => last_error = error.to_string(),
                        },
                        Err(error) => last_error = error.to_string(),
                    },
                    Err(error) => last_error = error.to_string(),
                }
                if Instant::now() >= deadline {
                    manager.stop(&ready_id).ok();
                    let detail = if last_error.is_empty() {
                        "尚未完成握手".to_string()
                    } else {
                        last_error
                    };
                    manager.mark_error(
                        &ready_id,
                        format!("启动超时；请查看日志。最后错误：{detail}"),
                    );
                    return;
                }
                tokio::time::sleep(Duration::from_millis(1000)).await;
            }
        });

        self.view(id)
    }

    pub fn stop(&self, id: &str) -> AppResult<ConnectorView> {
        let pid = self
            .inner
            .processes
            .lock()
            .ok()
            .and_then(|mut items| items.remove(id));
        if let Some(pid) = pid {
            if let Ok(mut set) = self.inner.stop_requested.lock() {
                set.insert(id.to_string());
            }
            kill_process(pid);
        }
        self.set_state(id, "stopped", None, "已停止");
        if let Ok(mut runtimes) = self.inner.runtimes.lock() {
            if let Some(runtime) = runtimes.get_mut(id) {
                runtime.tools.clear();
                runtime.tool_count = 0;
                runtime.last_error = None;
            }
        }
        self.view(id)
    }

    pub fn stop_all(&self) {
        let ids: Vec<String> = self
            .inner
            .processes
            .lock()
            .ok()
            .map(|items| items.keys().cloned().collect())
            .unwrap_or_default();
        for id in ids {
            let _ = self.stop(&id);
        }
    }

    pub async fn ensure_ready(&self, id: &str, timeout: Duration) -> AppResult<String> {
        let config = self.config(id)?;
        let endpoint = endpoint_for(&config);
        if self.state_of(id) != "running" {
            if self.state_of(id) != "starting" {
                // 兼容手动启动的 MCP 或上次进程遗留但管理器状态丢失的情况。
                self.set_state(id, "starting", None, "正在连接 MCP…");
                let mut reachable = false;
                if let Ok(client) = McpClient::from_endpoint(&endpoint) {
                    if client.initialize().await.is_ok() {
                        if let Ok(tools) = client.tools_list().await {
                            self.mark_running(id, tools);
                            reachable = true;
                        }
                    }
                }
                if reachable {
                    return Ok(endpoint);
                }
                self.set_state(id, "stopped", None, "未启动");
                self.start(id)?;
            }
            let deadline = Instant::now() + timeout;
            loop {
                match self.state_of(id).as_str() {
                    "running" => break,
                    "error" => {
                        let detail = self
                            .inner
                            .runtimes
                            .lock()
                            .ok()
                            .and_then(|runtimes| {
                                runtimes.get(id).and_then(|runtime| runtime.last_error.clone())
                            })
                            .unwrap_or_else(|| "连接器启动失败".into());
                        return Err(AppError::msg(format!("ComfyUI MCP 未就绪：{detail}")));
                    }
                    _ => {}
                }
                if Instant::now() >= deadline {
                    return Err(AppError::msg(
                        "ComfyUI MCP 启动超时，请先在「连接器」页启动并查看日志",
                    ));
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
        }
        Ok(endpoint)
    }

    pub async fn probe(&self, id: &str) -> AppResult<ConnectorView> {
        let config = self.config(id)?;
        let endpoint = endpoint_for(&config);
        if endpoint.is_empty() {
            return Err(AppError::msg("连接器缺少 MCP URL"));
        }
        self.set_state(id, "starting", None, "正在检测 MCP…");
        let client = McpClient::from_endpoint(&endpoint)?;
        match client.initialize().await {
            Ok(_) => match client.tools_list().await {
                Ok(tools) => {
                    self.mark_running(id, tools);
                    self.view(id)
                }
                Err(error) => {
                    self.mark_error(id, error.to_string());
                    Err(error)
                }
            },
            Err(error) => {
                self.mark_error(id, error.to_string());
                Err(error)
            }
        }
    }

    pub fn logs(&self, id: &str, limit: usize) -> Vec<String> {
        self.inner
            .logs
            .lock()
            .ok()
            .and_then(|logs| logs.get(id).cloned())
            .map(|lines| {
                let skip = lines.len().saturating_sub(limit.clamp(1, MAX_LOG_LINES));
                lines.into_iter().skip(skip).collect()
            })
            .unwrap_or_default()
    }

    fn config(&self, id: &str) -> AppResult<ConnectorConfig> {
        let store = self
            .inner
            .store
            .lock()
            .map_err(|_| AppError::msg("连接器配置锁异常"))?;
        store
            .connectors
            .iter()
            .find(|item| item.id == id)
            .cloned()
            .ok_or_else(|| AppError::msg("连接器不存在"))
    }

    fn state_of(&self, id: &str) -> String {
        self.inner
            .runtimes
            .lock()
            .ok()
            .and_then(|runtimes| runtimes.get(id).map(|runtime| runtime.state.clone()))
            .unwrap_or_else(|| "stopped".into())
    }

    fn set_state(&self, id: &str, state: &str, pid: Option<u32>, detail: impl Into<String>) {
        if let Ok(mut runtimes) = self.inner.runtimes.lock() {
            let runtime = runtimes.entry(id.to_string()).or_insert_with(|| ConnectorRuntime {
                state: state.into(),
                endpoint: String::new(),
                pid: None,
                detail: String::new(),
                tool_count: 0,
                tools: Vec::new(),
                last_error: None,
                started_at: None,
                checked_at: None,
            });
            runtime.state = state.into();
            runtime.pid = pid;
            runtime.detail = detail.into();
            if state == "starting" || state == "running" {
                runtime.started_at.get_or_insert_with(now_ms);
            }
            runtime.checked_at = Some(now_ms());
            if state == "starting" || state == "stopped" {
                runtime.tools.clear();
                runtime.tool_count = 0;
            }
            if state == "running" || state == "starting" {
                runtime.last_error = None;
            }
        }
    }

    fn mark_running(&self, id: &str, tools: Vec<Value>) {
        let mapped = map_tools(&tools);
        if let Ok(mut runtimes) = self.inner.runtimes.lock() {
            if let Some(runtime) = runtimes.get_mut(id) {
                if runtime.state != "starting" {
                    return;
                }
                runtime.state = "running".into();
                runtime.detail = format!("MCP 已连接 · {} 个工具", mapped.len());
                runtime.tool_count = mapped.len();
                runtime.tools = mapped;
                runtime.last_error = None;
                runtime.checked_at = Some(now_ms());
                runtime.pid = self
                    .inner
                    .processes
                    .lock()
                    .ok()
                    .and_then(|processes| processes.get(id).copied());
            }
        }
    }

    fn mark_error(&self, id: &str, message: impl Into<String>) {
        let message = message.into();
        if let Ok(mut runtimes) = self.inner.runtimes.lock() {
            if let Some(runtime) = runtimes.get_mut(id) {
                runtime.state = "error".into();
                runtime.detail = message.clone();
                runtime.last_error = Some(message);
                runtime.tool_count = 0;
                runtime.tools.clear();
                runtime.checked_at = Some(now_ms());
            }
        }
    }

    fn push_log(&self, id: &str, line: impl Into<String>) {
        self.inner.push_log(id, line);
    }

    fn spawn_remote_probe(&self, id: String, endpoint: String) {
        let manager = self.clone();
        tauri::async_runtime::spawn(async move {
            let client = match McpClient::from_endpoint(&endpoint) {
                Ok(client) => client,
                Err(error) => {
                    manager.mark_error(&id, error.to_string());
                    return;
                }
            };
            match client.initialize().await {
                Ok(_) => match client.tools_list().await {
                    Ok(tools) => manager.mark_running(&id, tools),
                    Err(error) => manager.mark_error(&id, error.to_string()),
                },
                Err(error) => manager.mark_error(&id, error.to_string()),
            }
        });
    }
}

/// 清理占用指定 TCP 端口的进程（上次实例异常退出留下的孤儿 MCP 等）。
/// Windows：netstat -ano 找出 LISTENING 的 PID 后 taskkill /T /F；返回清理数量。
fn kill_port_occupants(port: u16) -> usize {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let output = std::process::Command::new("netstat")
            .args(["-ano", "-p", "tcp"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        let Ok(output) = output else {
            return 0;
        };
        let text = String::from_utf8_lossy(&output.stdout);
        let needle = format!(":{port}");
        let mut pids: Vec<String> = Vec::new();
        for line in text.lines() {
            if !line.contains("LISTENING") {
                continue;
            }
            let fields: Vec<&str> = line.split_whitespace().collect();
            // 形如 TCP 127.0.0.1:9100 0.0.0.0:0 LISTENING 12345
            if fields.len() >= 5 && fields[1].ends_with(&needle) {
                let pid = fields[4].trim();
                if pid.parse::<u32>().is_ok() && !pids.iter().any(|item| item == pid) {
                    pids.push(pid.to_string());
                }
            }
        }
        let mut killed = 0;
        for pid in pids {
            let _ = std::process::Command::new("taskkill")
                .args(["/PID", &pid, "/T", "/F"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            killed += 1;
        }
        killed
    }
    #[cfg(not(windows))]
    {
        let _ = port;
        0
    }
}

fn build_command(config: &ConnectorConfig) -> Command {
    #[cfg(windows)]
    {
        let mut command = Command::new("cmd");
        command.arg("/C").arg(&config.command).args(&config.args);
        command
    }
    #[cfg(not(windows))]
    {
        let mut command = Command::new(&config.command);
        command.args(&config.args);
        command
    }
}

fn check_node_runtime() -> AppResult<String> {
    #[cfg(windows)]
    let mut command = {
        let mut command = Command::new("cmd");
        command.args(["/C", "node", "--version"]);
        command
    };
    #[cfg(not(windows))]
    let mut command = {
        let mut command = Command::new("node");
        command.arg("--version");
        command
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let output = command
        .output()
        .map_err(|_| AppError::msg("未找到 Node.js。请安装 Node.js 22+ 并确保 node/npx 在 PATH 中。"))?;
    if !output.status.success() {
        return Err(AppError::msg(
            "未找到可用的 Node.js。请安装 Node.js 22+ 并确保 node/npx 在 PATH 中。",
        ));
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let major = version
        .trim_start_matches('v')
        .split('.')
        .next()
        .and_then(|value| value.parse::<u32>().ok());
    if major.is_some_and(|value| value < 22) {
        return Err(AppError::msg(format!(
            "Node.js {version} 版本过低，comfyui-mcp 需要 Node.js 22+。"
        )));
    }
    Ok(version)
}

fn kill_process(pid: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = Command::new("taskkill");
        command.args(["/PID", &pid.to_string(), "/T", "/F"]);
        command.creation_flags(0x0800_0000);
        let _ = command.output();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .output();
    }
}

fn spawn_log_reader(
    inner: Arc<ConnectorInner>,
    id: String,
    reader: impl Read + Send + 'static,
) {
    std::thread::spawn(move || {
        let reader = BufReader::new(reader);
        for line in reader.lines().flatten() {
            inner.push_log(&id, line);
        }
    });
}

impl ConnectorInner {
    fn push_log(&self, id: &str, line: impl Into<String>) {
        let text = line.into();
        if text.trim().is_empty() {
            return;
        }
        let line = format!("[{}] {}", chrono::Local::now().format("%H:%M:%S"), text);
        if let Ok(mut logs) = self.logs.lock() {
            let buffer = logs.entry(id.to_string()).or_default();
            buffer.push_back(line);
            while buffer.len() > MAX_LOG_LINES {
                buffer.pop_front();
            }
        }
    }
}

fn map_tools(tools: &[Value]) -> Vec<ConnectorTool> {
    let mut mapped: Vec<ConnectorTool> = tools
        .iter()
        .filter_map(|tool| {
            let name = tool.get("name").and_then(Value::as_str)?.trim();
            if name.is_empty() {
                return None;
            }
            let description: String = tool
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .chars()
                .take(260)
                .collect();
            Some(ConnectorTool {
                name: name.to_string(),
                description,
                recommended: RECOMMENDED_TOOLS.contains(&name),
                dangerous: DANGEROUS_TOOLS.contains(&name),
                agent_default: AGENT_DEFAULT_TOOLS.contains(&name),
            })
        })
        .collect();
    mapped.sort_by(|a, b| {
        b.recommended
            .cmp(&a.recommended)
            .then_with(|| a.name.cmp(&b.name))
    });
    mapped
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aico-connectors-test-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..8]
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn seeds_recommended_connector() {
        let dir = temp_dir();
        let manager = ConnectorManager::new(dir.clone()).unwrap();
        let items = manager.list().unwrap();
        assert!(items.iter().any(|item| item.config.id == DEFAULT_CONNECTOR_ID));
        let view = manager.view(DEFAULT_CONNECTOR_ID).unwrap();
        assert_eq!(view.config.kind, "managed_http");
        assert_eq!(view.config.port, DEFAULT_PORT);
        assert_eq!(view.runtime.state, "stopped");
        assert!(view.config.built_in);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn saves_and_deletes_custom_connector() {
        let dir = temp_dir();
        let manager = ConnectorManager::new(dir.clone()).unwrap();
        let view = manager
            .save(ConnectorDraft {
                id: None,
                name: "My MCP".into(),
                kind: "remote_http".into(),
                url: "http://127.0.0.1:9999/mcp".into(),
                command: String::new(),
                args: Vec::new(),
                env: BTreeMap::new(),
                port: 0,
                auto_start: false,
                agent_enabled: None,
            })
            .unwrap();
        assert_eq!(view.config.name, "My MCP");
        assert_eq!(view.runtime.state, "stopped");
        manager.delete(&view.config.id).unwrap();
        assert!(!manager.list().unwrap().iter().any(|item| item.config.id == view.config.id));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn builds_recommended_tool_flags() {
        let tools = vec![
            json!({"name": "generate_image", "description": "generate"}),
            json!({"name": "download_model", "description": "download"}),
            json!({"name": "misc_tool", "description": "other"}),
        ];
        let mapped = map_tools(&tools);
        assert!(mapped.iter().any(|item| item.name == "generate_image" && item.recommended));
        assert!(mapped.iter().any(|item| item.name == "generate_image" && item.agent_default));
        assert!(mapped.iter().any(|item| item.name == "download_model" && item.dangerous));
        assert!(!mapped.iter().find(|item| item.name == "misc_tool").unwrap().recommended);
    }

    #[test]
    fn classifies_dangerous_tools() {
        assert!(is_dangerous_tool("clear_vram"));
        assert!(is_dangerous_tool("download_model"));
        assert!(is_dangerous_tool("delete_model_file"));
        assert!(!is_dangerous_tool("generate_image"));
        assert!(!is_dangerous_tool("get_system_stats"));
    }

    #[test]
    fn normalizes_managed_port_argument() {
        let mut args = vec!["-y".to_string(), "pkg".to_string(), "--port".to_string(), "9100".to_string()];
        normalize_port_args(&mut args, 9200);
        assert_eq!(args[3], "9200");
        let mut args = vec!["-y".to_string()];
        normalize_port_args(&mut args, 9201);
        assert_eq!(args, vec!["-y", "--port", "9201"]);
    }
}
