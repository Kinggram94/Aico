use serde::Serialize;
use tauri::State;

use crate::connectors::{ConnectorDraft, AGENT_DEFAULT_TOOLS};
use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// Agent 运行环境健康检查项。fix 为空表示只能靠用户手动处理；
/// 其余 fix 值对应 agent_health_fix 的动作或前端直接调用的现有命令。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthItem {
    pub id: String,
    /// ok / warn / error
    pub level: String,
    pub title: String,
    pub detail: String,
    /// 可选修复动作：fix_trio / enable_connector；启动类（start_comfy /
    /// start_connector）由前端直接调 comfy_local_start / connector_start。
    pub fix: Option<String>,
}

const TRIO: &[&str] = &["get_workflow", "enqueue_workflow", "queue"];

#[tauri::command]
pub fn agent_health_check(state: State<'_, AppState>) -> AppResult<Vec<HealthItem>> {
    let mut items = Vec::new();

    let providers = state.inner.settings.providers();
    let usable = providers
        .iter()
        .any(|item| item.has_api_key || item.kind == "local");
    items.push(HealthItem {
        id: "provider".into(),
        level: if usable { "ok".into() } else { "error".into() },
        title: if usable {
            "模型供应商已就绪".into()
        } else {
            "还没有可用的模型供应商".into()
        },
        detail: if usable {
            format!("已配置 {} 个供应商", providers.len())
        } else {
            "在设置 → API 连接里添加供应商并填入 API Key（本地服务可不填）。".into()
        },
        fix: None,
    });

    let comfy = state.inner.settings.public().comfyui;
    let comfy_running = crate::comfy::port_open(crate::comfy::COMFY_PORT);
    items.push(HealthItem {
        id: "comfy_port".into(),
        level: if comfy_running { "ok".into() } else { "warn".into() },
        title: if comfy_running {
            "ComfyUI 正在运行".into()
        } else {
            "ComfyUI 未运行".into()
        },
        detail: if comfy_running {
            format!("端口 {} 可连接", crate::comfy::COMFY_PORT)
        } else if comfy.portable_path.trim().is_empty() {
            "设置 → ComfyUI 里选择便携包路径后可一键启动；或手动启动你的 ComfyUI。".into()
        } else {
            "点击右侧按钮一键启动（Agent 生图与本地工作流都依赖它）。".into()
        },
        fix: if comfy_running || comfy.portable_path.trim().is_empty() {
            None
        } else {
            Some("start_comfy".into())
        },
    });

    let connectors = state.inner.connectors.list()?;
    let agent_connector = connectors
        .iter()
        .find(|view| view.config.agent_enabled)
        .cloned();
    let Some(connector) = agent_connector else {
        items.push(HealthItem {
            id: "connector".into(),
            level: "error".into(),
            title: "没有启用 Agent 工具的连接器".into(),
            detail: "comfyui-mcp 提供 ComfyUI 工具（生图、查队列、跑工作流）。点击修复会开启默认连接器。".into(),
            fix: Some("enable_connector".into()),
        });
        return Ok(items);
    };

    let mcp_port = if connector.config.port > 0 {
        connector.config.port
    } else {
        9100
    };
    let mcp_ready = crate::comfy::port_open(mcp_port);
    items.push(HealthItem {
        id: "mcp_port".into(),
        level: if mcp_ready { "ok".into() } else { "warn".into() },
        title: if mcp_ready {
            format!("MCP 服务（{}）可连接", connector.config.name)
        } else {
            format!("MCP 服务（{}）未启动", connector.config.name)
        },
        detail: if mcp_ready {
            format!("端口 {mcp_port} 监听中")
        } else {
            format!(
                "端口 {mcp_port} 未监听。点击启动让 Aico 拉起 comfyui-mcp（需要本机 Node 运行时）。"
            )
        },
        fix: if mcp_ready {
            None
        } else {
            Some("start_connector".into())
        },
    });

    let agent = state.inner.settings.public().agent;
    let configured = &agent.connector_tools;
    let missing: Vec<&str> = if configured.is_empty() {
        // 空白名单 = 使用默认集合，默认已含 trio。
        TRIO
            .iter()
            .copied()
            .filter(|name| !AGENT_DEFAULT_TOOLS.contains(name))
            .collect()
    } else {
        TRIO
            .iter()
            .copied()
            .filter(|name| !configured.iter().any(|item| item == name))
            .collect()
    };
    items.push(HealthItem {
        id: "trio".into(),
        level: if missing.is_empty() { "ok".into() } else { "warn".into() },
        title: if missing.is_empty() {
            "本地工作流工具白名单完整".into()
        } else {
            "工具白名单缺少本地工作流三件套".into()
        },
        detail: if missing.is_empty() {
            "get_workflow / enqueue_workflow / queue 均已允许".into()
        } else {
            format!(
                "缺少 {}；run_local_workflow 依赖这三项。点击修复自动补齐。",
                missing.join("、")
            )
        },
        fix: if missing.is_empty() {
            None
        } else {
            Some("fix_trio".into())
        },
    });

    Ok(items)
}

/// 健康检查的可自动修复项。
#[tauri::command]
pub fn agent_health_fix(state: State<'_, AppState>, action: String) -> AppResult<String> {
    match action.as_str() {
        "fix_trio" => {
            let mut agent = state.inner.settings.public().agent;
            for name in TRIO {
                if !agent.connector_tools.iter().any(|item| item == name) {
                    agent
                        .connector_tools
                        .push(name.to_string());
                }
            }
            state.inner.settings.update_agent(agent)?;
            Ok("已补齐 get_workflow / enqueue_workflow / queue 白名单".into())
        }
        "enable_connector" => {
            let connectors = state.inner.connectors.list()?;
            let target = connectors
                .into_iter()
                .find(|view| view.config.built_in || view.config.id == "comfyui-mcp")
                .map(|view| view.config)
                .ok_or_else(|| AppError::msg("找不到 comfyui-mcp 连接器"))?;
            let draft = ConnectorDraft {
                id: Some(target.id.clone()),
                name: target.name,
                kind: target.kind,
                url: target.url,
                command: target.command,
                args: target.args,
                env: target.env,
                port: target.port,
                auto_start: target.auto_start,
                agent_enabled: Some(true),
            };
            state.inner.connectors.save(draft)?;
            Ok("已开启 comfyui-mcp 的 Agent 工具".into())
        }
        other => Err(AppError::msg(format!("未知的修复动作：{other}"))),
    }
}
