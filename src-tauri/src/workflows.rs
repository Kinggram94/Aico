use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};

use crate::error::{AppError, AppResult};
use crate::mcp::McpClient;

pub struct Preset {
    pub id: &'static str,
    pub keywords: &'static [&'static str],
    pub kind: &'static str,
    pub stage: &'static str,
    pub label: &'static str,
    pub fallbacks: &'static [&'static str],
    pub note: &'static str,
    pub local: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetInfo {
    pub id: String,
    pub keywords: Vec<String>,
    pub kind: String,
    pub stage: String,
    pub label: String,
    pub fallbacks: Vec<String>,
    pub note: String,
    pub local: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub dir: String,
    pub created: Vec<String>,
    pub skipped: Vec<String>,
    pub bound: Vec<String>,
    pub errors: Vec<String>,
}

const PRESETS: &[Preset] = &[
    Preset {
        id: "krea2",
        keywords: &["krea2", "krea 2", "krea"],
        kind: "image",
        stage: "ComfyTV.ImageStage",
        label: "Krea2 4K文生图",
        fallbacks: &[],
        note: "本地 Krea2 4K 文生图工作流优先；已绑定 main_prompt，提示词会写入正向文本节点。",
        local: true,
    },
    Preset {
        id: "moss",
        keywords: &["moss", "moss image", "moss-image"],
        kind: "image",
        stage: "ComfyTV.ImageStage",
        label: "MOSS-Image T2I",
        fallbacks: &[],
        note: "使用内置 MOSS-Image T2I；它的 main_prompt 绑定完整，能稳定跟随本轮提示词。",
        local: false,
    },
    Preset {
        id: "qwen",
        keywords: &["qwenimage", "qwen image", "qwen", "qimage", "千问", "image2.1", "qwen 2.1"],
        kind: "image",
        stage: "ComfyTV.ImageStage",
        label: "Qwen Image 2.1 T2I",
        fallbacks: &[],
        note: "使用内置 Qwen Image 2.1 T2I；它的 main_prompt 绑定完整，能稳定跟随本轮提示词。",
        local: false,
    },
    Preset {
        id: "upscale",
        keywords: &["超分", "超分辨率", "放大", "修复放大", "4x", "upscale", "分辨率提升", "高清"],
        kind: "upscale",
        stage: "ComfyTV.UpscaleStage",
        label: "Ultrasharp 4x",
        fallbacks: &[],
        note: "超分放大需要输入图；用户没有提供图片时，先用 ImageStage 生成一张并用 connect_stages 接入 UpscaleStage，或先询问用户。",
        local: false,
    },
    Preset {
        id: "h3-flf2v",
        keywords: &["首尾帧", "首帧", "尾帧", "flf2v", "first last frame"],
        kind: "video",
        stage: "ComfyTV.VideoStage",
        label: "Local MiniMax H3 FLF2V",
        fallbacks: &["Local MiniMax H3 T2V"],
        note: "首尾帧视频需要两张图：首帧与尾帧；用 asset_refs 或上游图片接入。",
        local: false,
    },
    Preset {
        id: "h3-r2v",
        keywords: &["参考视频", "动作迁移", "r2v", "视频替换", "换人"],
        kind: "video",
        stage: "ComfyTV.VideoStage",
        label: "Local MiniMax H3 R2V",
        fallbacks: &["Local MiniMax H3 FLF2V", "Local MiniMax H3 T2V"],
        note: "参考视频/动作迁移需要参考视频或参考图；用 asset_refs 或上游接入。",
        local: false,
    },
    Preset {
        id: "h3-t2v",
        keywords: &["h3", "minimax h3", "文生视频", "t2v", "生成视频", "视频", "video"],
        kind: "video",
        stage: "ComfyTV.VideoStage",
        label: "Local MiniMax H3 T2V",
        fallbacks: &["Local MiniMax H3 FLF2V", "Local LTX 2.3 T2V"],
        note: "H3 视频默认 5 秒左右，等待时间较长；输出视频会自动回传聊天。",
        local: false,
    },
    Preset {
        id: "ltx",
        keywords: &["ltx", "ltx-video"],
        kind: "video",
        stage: "ComfyTV.VideoStage",
        label: "Local LTX 2.3 T2V",
        fallbacks: &["Local MiniMax H3 T2V"],
        note: "LTX 2.3 默认输出 5 秒 720p；视频会自动回传聊天。",
        local: false,
    },
];

struct LocalWorkflow {
    rel_path: &'static str,
    label: &'static str,
    kind: &'static str,
    prompt_binding: Option<(&'static str, &'static str)>,
}

const LOCAL_WORKFLOWS: &[LocalWorkflow] = &[
    LocalWorkflow {
        rel_path: "Krea2 4K文生图.json",
        label: "Krea2 4K文生图",
        kind: "image",
        prompt_binding: Some(("627", "text")),
    },
    LocalWorkflow {
        rel_path: "文生图/Krea2 4K自动重绘.json",
        label: "Krea2 4K自动重绘",
        kind: "image",
        prompt_binding: None,
    },
    LocalWorkflow {
        rel_path: "文生图/Image2.1文生图.json",
        label: "Image2.1文生图",
        kind: "image",
        prompt_binding: None,
    },
    LocalWorkflow {
        rel_path: "文生图/Moss Image文生图.json",
        label: "Moss Image文生图",
        kind: "image",
        prompt_binding: None,
    },
    LocalWorkflow {
        rel_path: "图像放大/图像超分放大V3.json",
        label: "图像超分放大V3",
        kind: "upscale",
        prompt_binding: None,
    },
    LocalWorkflow {
        rel_path: "图像放大/Qwenimage2.1修复放大.json",
        label: "Qwenimage2.1修复放大",
        kind: "upscale",
        prompt_binding: None,
    },
];

pub fn presets() -> Vec<PresetInfo> {
    PRESETS
        .iter()
        .map(|preset| PresetInfo {
            id: preset.id.into(),
            keywords: preset.keywords.iter().map(|item| item.to_string()).collect(),
            kind: preset.kind.into(),
            stage: preset.stage.into(),
            label: preset.label.into(),
            fallbacks: preset.fallbacks.iter().map(|item| item.to_string()).collect(),
            note: preset.note.into(),
            local: preset.local,
        })
        .collect()
}

pub async fn ensure_local_workflows(
    mcp: &McpClient,
    gallery_output: &str,
) -> AppResult<SyncReport> {
    let root = workflows_root(gallery_output)
        .ok_or_else(|| AppError::msg("没有找到本地 ComfyUI user/default/workflows 目录"))?;
    let listed = mcp
        .call_tool("list_workflows", json!({}), Duration::from_secs(15))
        .await?;
    let text = tool_text(&listed);
    let parsed: Value = serde_json::from_str(&text)
        .map_err(|error| AppError::msg(format!("读取工作流列表失败：{error}")))?;
    let existing: std::collections::HashSet<(String, String)> = parsed
        .get("workflows")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let kind = item.get("kind").and_then(Value::as_str)?;
                    let label = item.get("label").and_then(Value::as_str)?;
                    Some((kind.to_string(), label.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();

    let mut report = SyncReport {
        dir: root.to_string_lossy().to_string(),
        ..Default::default()
    };
    for local in LOCAL_WORKFLOWS {
        if existing.contains(&(local.kind.to_string(), local.label.to_string())) {
            report.skipped.push(format!("{} · {}", local.kind, local.label));
            continue;
        }
        let path = root.join(local.rel_path);
        if !path.exists() {
            report.errors.push(format!("文件不存在：{}", path.to_string_lossy()));
            continue;
        }
        let graph: Value = match fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
        {
            Some(value) => value,
            None => {
                report
                    .errors
                    .push(format!("无法读取工作流 JSON：{}", local.rel_path));
                continue;
            }
        };
        let result = mcp
            .call_tool(
                "workflow_create",
                json!({
                    "kind": local.kind,
                    "label": local.label,
                    "description": format!("本地 {} 工作流（由 Aico 自动同步）", local.label),
                    "graph": graph
                }),
                Duration::from_secs(60),
            )
            .await;
        match result {
            Ok(value) if !value.get("isError").and_then(Value::as_bool).unwrap_or(false) => {
                report
                    .created
                    .push(format!("{} · {}", local.kind, local.label));
            }
            Ok(value) => {
                report
                    .errors
                    .push(format!("{}：{}", local.label, tool_text(&value)));
            }
            Err(error) => report
                .errors
                .push(format!("{}：{}", local.label, error)),
        }
    }
    for local in LOCAL_WORKFLOWS {
        let Some((node_id, input_name)) = local.prompt_binding else {
            continue;
        };
        let Ok(info) = mcp
            .call_tool(
                "workflow_get",
                json!({"kind": local.kind, "label": local.label}),
                Duration::from_secs(20),
            )
            .await
        else {
            continue;
        };
        let Ok(parsed) = serde_json::from_str::<Value>(&tool_text(&info)) else {
            continue;
        };
        let bound = parsed
            .get("bindings")
            .and_then(Value::as_array)
            .map(|items| {
                items.iter().any(|item| {
                    item.get("from").and_then(Value::as_str) == Some("main_prompt")
                })
            })
            .unwrap_or(false);
        if bound {
            continue;
        }
        let edit = mcp
            .call_tool(
                "workflow_edit",
                json!({
                    "kind": local.kind,
                    "label": local.label,
                    "ops": [{
                        "op": "bind",
                        "node_id": node_id,
                        "input_name": input_name,
                        "from": "main_prompt",
                        "required": true
                    }]
                }),
                Duration::from_secs(30),
            )
            .await;
        match edit {
            Ok(value) if !value.get("isError").and_then(Value::as_bool).unwrap_or(false) => {
                report
                    .bound
                    .push(format!("{} · {}.{}", local.label, node_id, input_name));
            }
            Ok(value) => report
                .errors
                .push(format!("{} 绑定失败：{}", local.label, tool_text(&value))),
            Err(error) => report
                .errors
                .push(format!("{} 绑定失败：{}", local.label, error)),
        }
    }
    Ok(report)
}

fn workflows_root(gallery_output: &str) -> Option<PathBuf> {
    let gallery_output = gallery_output.trim();
    if !gallery_output.is_empty() {
        if let Some(parent) = Path::new(gallery_output).parent() {
            let candidate = parent.join("user").join("default").join("workflows");
            if candidate.is_dir() {
                return Some(candidate);
            }
        }
    }
    [
        "E:/ComfyUI/ComfyUI/user/default/workflows",
        "E:/ComfyUI_windows_portable/ComfyUI/user/default/workflows",
        "C:/ComfyUI/user/default/workflows",
        "D:/ComfyUI/user/default/workflows",
    ]
    .iter()
    .map(PathBuf::from)
    .find(|path| path.is_dir())
}

fn tool_text(result: &Value) -> String {
    result
        .get("content")
        .and_then(Value::as_array)
        .map(|blocks| {
            blocks
                .iter()
                .filter_map(|block| block.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

