use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::comfy;
use crate::models::Attachment;

const MAX_FILES: usize = 80;
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_PREVIEW: usize = 52;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptTarget {
    pub node_id: String,
    pub class_type: String,
    pub input_name: String,
    pub title: String,
    pub role: String,
    pub primary: bool,
    pub confident: bool,
    pub structured: bool,
    pub current: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaTarget {
    pub node_id: String,
    pub class_type: String,
    pub input_name: String,
    pub title: String,
    pub kind: String,
    pub current: String,
}

impl MediaTarget {
    pub fn label(&self) -> String {
        if self.title.trim().is_empty() {
            format!("{} #{}", self.class_type, self.node_id)
        } else {
            format!("{} #{}", self.title.trim(), self.node_id)
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolutionTarget {
    pub node_id: String,
    pub class_type: String,
    pub title: String,
    pub kind: String,
    pub multiple: u32,
    pub current_width: Option<u32>,
    pub current_height: Option<u32>,
    pub current_ratio: Option<String>,
    pub current_megapixels: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SamplerTarget {
    pub node_id: String,
    pub class_type: String,
    pub title: String,
    pub steps: Option<u32>,
    pub cfg: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchTarget {
    pub node_id: String,
    pub class_type: String,
    pub title: String,
    pub current: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalWorkflow {
    pub filename: String,
    pub name: String,
    pub folder: String,
    pub kind: String,
    pub models: Vec<String>,
    pub prompt_targets: Vec<PromptTarget>,
    pub media_inputs: Vec<String>,
    pub media_targets: Vec<MediaTarget>,
    pub resolution_targets: Vec<ResolutionTarget>,
    pub sampler_targets: Vec<SamplerTarget>,
    pub batch_targets: Vec<BatchTarget>,
    pub node_classes: Vec<String>,
    pub outputs: Vec<String>,
    pub requires_media: bool,
    pub runnable: bool,
    pub run_note: Option<String>,
}

impl LocalWorkflow {
    pub fn primary_prompt(&self) -> Option<&PromptTarget> {
        self.prompt_targets
            .iter()
            .find(|target| target.primary && target.role == "positive")
    }

    pub fn negative_prompt(&self) -> Option<&PromptTarget> {
        self.prompt_targets
            .iter()
            .find(|target| target.role == "negative" && target.confident)
    }

    pub fn run_block_reason(&self) -> Option<String> {
        if self.outputs.is_empty() {
            return Some("未识别到图片或视频输出节点".into());
        }
        if self.requires_media && self.media_targets.is_empty() {
            return Some("素材在复合节点内部，当前不能自动填充；请在画布中打开".into());
        }
        None
    }

    pub fn media_note(&self) -> Option<String> {
        if self.requires_media {
            Some("需要参考素材；可在对话中附图，Aico 会自动填入工作流".into())
        } else {
            None
        }
    }

    pub fn prompt_note(&self) -> Option<String> {
        match self.primary_prompt() {
            None => Some("没有可写提示词节点，只沿用工作流默认设置".into()),
            Some(target) if target.structured => {
                Some("结构化提示词，只沿用默认值，不能自动改写".into())
            }
            Some(_) => None,
        }
    }
}

pub fn scan(portable_path: &str) -> Vec<LocalWorkflow> {
    let Some(root) = comfy::portable_root(portable_path) else {
        return Vec::new();
    };
    scan_workflows(&root.join("ComfyUI").join("user").join("default").join("workflows"))
}

fn scan_workflows(dir: &Path) -> Vec<LocalWorkflow> {
    let mut files = Vec::new();
    collect_json(dir, dir, 0, &mut files);
    files.sort();
    files.truncate(MAX_FILES);
    files
        .into_iter()
        .filter_map(|relative| parse_file(dir, &relative))
        .collect()
}

fn collect_json(root: &Path, dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 4 || out.len() >= MAX_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            collect_json(root, &path, depth + 1, out);
            continue;
        }
        if !name.to_ascii_lowercase().ends_with(".json")
            || name.to_ascii_lowercase().ends_with(".lock.json")
        {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_FILE_BYTES {
            continue;
        }
        if let Ok(relative) = path.strip_prefix(root) {
            out.push(relative.to_path_buf());
        }
    }
}

fn parse_file(root: &Path, relative: &Path) -> Option<LocalWorkflow> {
    let raw = fs::read_to_string(root.join(relative)).ok()?;
    let value: Value = serde_json::from_str(&raw).ok()?;
    let filename = relative.to_string_lossy().replace('\\', "/");
    parse_value(&filename, &value)
}

fn parse_value(filename: &str, value: &Value) -> Option<LocalWorkflow> {
    let nodes = value.get("nodes").and_then(Value::as_array)?;
    let name = Path::new(filename)
        .file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| filename.to_string());
    let folder = Path::new(filename)
        .parent()
        .map(|value| value.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();

    let mut node_map: HashMap<String, &Value> = HashMap::new();
    let mut node_order: Vec<&Value> = Vec::new();
    for node in nodes {
        let id = node_id(node);
        if id.is_empty() {
            continue;
        }
        node_map.insert(id, node);
        node_order.push(node);
    }
    let links = link_map(value);

    let mut prompt_targets: Vec<PromptTarget> = Vec::new();
    let mut seen_targets: HashSet<(String, String)> = HashSet::new();
    let mut base_samplers: Vec<&Value> = node_order
        .iter()
        .copied()
        .filter(|node| node_is_active(node) && is_sampler(node_type(node)))
        .filter(|node| sampler_uses_empty_latent(node, &node_map, &links))
        .collect();
    if base_samplers.is_empty() {
        base_samplers = node_order
            .iter()
            .copied()
            .filter(|node| node_is_active(node) && is_sampler(node_type(node)))
            .collect();
    }

    for sampler in &base_samplers {
        if let Some(link) = input_link(sampler, "positive") {
            if let Some(origin) = links.get(&link) {
                let mut first = true;
                for id in upstream_ids(&origin.to_string(), &node_map, &links) {
                    let Some(node) = node_map.get(&id) else {
                        continue;
                    };
                    if !node_is_active(node) {
                        continue;
                    }
                    let Some((input_name, widget_index)) = text_spec(node) else {
                        continue;
                    };
                    let key = (id.clone(), input_name.clone());
                    if seen_targets.contains(&key) {
                        continue;
                    }
                    seen_targets.insert(key);
                    let current = widget_text(node, widget_index);
                    prompt_targets.push(PromptTarget {
                        node_id: id,
                        class_type: node_type(node).to_string(),
                        input_name,
                        title: node_title(node),
                        role: "positive".into(),
                        primary: first,
                        confident: true,
                        structured: is_structured_prompt(&current),
                        current: preview(&current),
                    });
                    first = false;
                }
            }
        }
        if let Some(link) = input_link(sampler, "negative") {
            if let Some(origin) = links.get(&link) {
                for id in upstream_ids(&origin.to_string(), &node_map, &links) {
                    let Some(node) = node_map.get(&id) else {
                        continue;
                    };
                    if !node_is_active(node) {
                        continue;
                    }
                    let Some((input_name, widget_index)) = text_spec(node) else {
                        continue;
                    };
                    let key = (id.clone(), input_name.clone());
                    if seen_targets.contains(&key) {
                        continue;
                    }
                    seen_targets.insert(key);
                    let current = widget_text(node, widget_index);
                    prompt_targets.push(PromptTarget {
                        node_id: id,
                        class_type: node_type(node).to_string(),
                        input_name,
                        title: node_title(node),
                        role: "negative".into(),
                        primary: false,
                        confident: true,
                        structured: is_structured_prompt(&current),
                        current: preview(&current),
                    });
                }
            }
        }
    }

    if !prompt_targets.iter().any(|target| target.primary) {
        for node in &node_order {
            if !node_is_active(node) {
                continue;
            }
            let Some((input_name, widget_index)) = text_spec(node) else {
                continue;
            };
            let id = node_id(node);
            if id.is_empty() {
                continue;
            }
            let key = (id.clone(), input_name.clone());
            if seen_targets.contains(&key) {
                continue;
            }
            let title = node_title(node);
            let lower = title.to_lowercase();
            let role = if contains_any(&lower, &["负面", "反向", "negative"]) {
                "negative"
            } else if contains_any(&lower, &["主提示词", "正向", "positive", "main prompt"])
                || (lower.contains("提示词")
                    && !contains_any(
                        &lower,
                        &["增强", "提升", "优化", "反推", "编辑器", "enhance", "refine"],
                    ))
            {
                "positive"
            } else {
                continue;
            };
            seen_targets.insert(key);
            let current = widget_text(node, widget_index);
            prompt_targets.push(PromptTarget {
                node_id: id,
                class_type: node_type(node).to_string(),
                input_name,
                title,
                role: role.into(),
                primary: role == "positive",
                confident: true,
                structured: is_structured_prompt(&current),
                current: preview(&current),
            });
        }
    }

    // 文本节点可能藏在 Set/Get 后面、且没有标题标记；没有任何主提示词时
    // 再兜底选一个带内容的正向文本节点，避免用户提示词被整段忽略。
    if !prompt_targets.iter().any(|target| target.primary) {
        for node in &node_order {
            if !node_is_active(node) {
                continue;
            }
            let Some((input_name, widget_index)) = text_spec(node) else {
                continue;
            };
            let current = widget_text(node, widget_index);
            if current.trim().is_empty() {
                continue;
            }
            let title = node_title(node);
            let lower = title.to_lowercase();
            if contains_any(&lower, &["负面", "反向", "negative"]) {
                continue;
            }
            let id = node_id(node);
            if id.is_empty() || !seen_targets.insert((id.clone(), input_name.clone())) {
                continue;
            }
            prompt_targets.push(PromptTarget {
                node_id: id,
                class_type: node_type(node).to_string(),
                input_name,
                title,
                role: "positive".into(),
                primary: true,
                confident: false,
                structured: is_structured_prompt(&current),
                current: preview(&current),
            });
            break;
        }
    }

    let mut upstream_of_outputs: HashSet<String> = HashSet::new();
    for node in &node_order {
        if node_is_active(node) && is_output_node(node_type(node)) {
            let id = node_id(node);
            if !id.is_empty() {
                upstream_of_outputs.extend(upstream_ids(&id, &node_map, &links));
            }
        }
    }

    let mut media_inputs = Vec::new();
    let mut media_targets = Vec::new();
    let mut resolution_targets = Vec::new();
    let mut sampler_targets = Vec::new();
    let mut batch_targets = Vec::new();
    let mut node_classes: Vec<String> = Vec::new();
    let mut outputs = Vec::new();
    let mut models = Vec::new();
    // 编辑/放大工作流常把载图节点放在 Set/Get 或自定义节点后面，连接图走不到
    // 输出节点，但仍然需要用户提供图片；这两类目录允许收集未直连输出的载图节点。
    let loose_media = matches!(
        workflow_kind(&folder, &[], &node_order).as_str(),
        "edit" | "upscale"
    );
    for node in &node_order {
        let class = node_type(node);
        let id = node_id(node);
        let feeds_output =
            node_is_active(node) && !id.is_empty() && upstream_of_outputs.contains(&id);
        let media = media_spec(class)
            .map(|(input_name, kind)| (input_name, kind, widget_text(node, 0)))
            .or_else(|| custom_image_loader(node));
        if let Some((input_name, kind, current)) = media {
            if feeds_output || (loose_media && node_is_active(node)) {
                let detail = if current.trim().is_empty() {
                    class.to_string()
                } else {
                    format!("{class}:{}", preview(&current))
                };
                if !media_inputs.iter().any(|item| item == &detail) {
                    media_inputs.push(detail);
                }
                media_targets.push(MediaTarget {
                    node_id: id.clone(),
                    class_type: class.to_string(),
                    input_name: input_name.to_string(),
                    title: node_title(node),
                    kind: kind.to_string(),
                    current,
                });
            }
        }
        if feeds_output {
            if let Some(target) = resolution_target(node) {
                resolution_targets.push(target);
            }
        }
        if node_is_active(node) {
            if !class.is_empty() && !node_classes.iter().any(|item| item == class) {
                node_classes.push(class.to_string());
            }
            if let Some((steps, cfg)) = sampler_parameters(node) {
                sampler_targets.push(SamplerTarget {
                    node_id: id.clone(),
                    class_type: class.to_string(),
                    title: node_title(node),
                    steps,
                    cfg,
                });
            }
            if let Some(current) = batch_parameter(node) {
                batch_targets.push(BatchTarget {
                    node_id: id.clone(),
                    class_type: class.to_string(),
                    title: node_title(node),
                    current,
                });
            }
        }
        if node_is_active(node)
            && is_output_node(class)
            && !outputs.iter().any(|item| item == class)
        {
            outputs.push(class.to_string());
        }
        if let Some(model) = model_name(node) {
            if !model.is_empty() && !models.iter().any(|item| item == &model) {
                models.push(model);
            }
        }
    }

    let requires_media = !media_targets.is_empty()
        || node_order.iter().any(|node| {
            let id = node_id(node);
            node_is_active(node)
                && !id.is_empty()
                && upstream_of_outputs.contains(&id)
                && is_special_media_node(node_type(node))
        });
    let kind = workflow_kind(&folder, &outputs, &node_order);
    let mut workflow = LocalWorkflow {
        filename: filename.to_string(),
        name,
        folder,
        kind,
        models: models.into_iter().take(4).collect(),
        prompt_targets,
        media_inputs: media_inputs.into_iter().take(4).collect(),
        media_targets: media_targets.into_iter().take(8).collect(),
        resolution_targets: resolution_targets.into_iter().take(8).collect(),
        sampler_targets: sampler_targets.into_iter().take(8).collect(),
        batch_targets: batch_targets.into_iter().take(8).collect(),
        node_classes: node_classes.into_iter().take(128).collect(),
        outputs: outputs.into_iter().take(4).collect(),
        requires_media,
        runnable: false,
        run_note: None,
    };
    let reason = workflow.run_block_reason();
    workflow.runnable = reason.is_none();
    workflow.run_note = if reason.is_some() {
        reason
    } else {
        let notes: Vec<String> = [workflow.media_note(), workflow.prompt_note()]
            .into_iter()
            .flatten()
            .collect();
        (!notes.is_empty()).then(|| notes.join("；"))
    };
    Some(workflow)
}

pub fn catalog_hint(goal: &str, workflows: &[LocalWorkflow]) -> String {
    if workflows.is_empty() {
        return "## 本地工作流\n未在 ComfyUI 的 user/default/workflows 找到工作流。用户点名工作流时先说明没有扫描到，不要编造 filename。".into();
    }
    let mut ranked: Vec<(&LocalWorkflow, i32)> = workflows
        .iter()
        .map(|workflow| (workflow, relevance(workflow, goal)))
        .collect();
    ranked.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| b.0.runnable.cmp(&a.0.runnable))
            .then_with(|| a.0.filename.cmp(&b.0.filename))
    });
    ranked.truncate(30);
    let mut lines = vec![
        "## 本地工作流（ComfyUI user/default/workflows）".to_string(),
        format!(
            "共 {} 个；filename 是精确调用名。标记「可运行」= 已有输出节点；标「需素材」= 调用时把本轮附件 id 放进 run_local_workflow 的 media；标「无提示词」或「结构化」= 省略 prompt，沿用工作流默认值。不可运行的工作流先 get_workflow(action:\"analyze\") 理解结构，或让用户在画布中打开；不要编造 filename。",
            workflows.len()
        ),
    ];
    for (workflow, _) in ranked {
        let status = if workflow.runnable {
            let mut tags = vec!["可运行"];
            if !workflow.media_targets.is_empty() {
                tags.push("需素材");
            }
            if !workflow.resolution_targets.is_empty() {
                tags.push("可调分辨率");
            }
            match workflow.primary_prompt() {
                None => tags.push("无提示词"),
                Some(target) if target.structured => tags.push("结构化"),
                Some(_) => {}
            }
            tags.join("·")
        } else {
            workflow
                .run_note
                .clone()
                .unwrap_or_else(|| "未识别".into())
        };
        let primary = workflow
            .primary_prompt()
            .map(|target| {
                format!(
                    "#{} {}{}",
                    target.node_id,
                    target.class_type,
                    if target.structured { "·结构化" } else { "" }
                )
            })
            .unwrap_or_else(|| "无".into());
        let negative = workflow
            .negative_prompt()
            .map(|target| format!("#{}", target.node_id))
            .unwrap_or_else(|| "无".into());
        let models = if workflow.models.is_empty() {
            "未识别".into()
        } else {
            workflow.models.join(", ")
        };
        let mut line = format!(
            "- {} | {} | {} | 正向 {} | 负面 {} | 模型 {}",
            workflow.filename, workflow.kind, status, primary, negative, models
        );
        if !workflow.media_targets.is_empty() {
            let slots = workflow
                .media_targets
                .iter()
                .map(|target| {
                    format!(
                        "{} [{}] 节点{}",
                        target.label(),
                        target.kind,
                        target.node_id
                    )
                })
                .collect::<Vec<_>>()
                .join("；");
            line.push_str(&format!(" | 素材槽位 {slots}"));
        } else if !workflow.media_inputs.is_empty() {
            line.push_str(&format!(" | 素材 {}", workflow.media_inputs.join(", ")));
        }
        if !workflow.outputs.is_empty() {
            line.push_str(&format!(" | 输出 {}", workflow.outputs.join(", ")));
        }
        lines.push(line);
    }
    lines.join("\n")
}

pub fn mentions(goal: &str, workflows: &[LocalWorkflow]) -> bool {
    let goal_lower = goal.to_lowercase();
    let goal_compact = compact(&goal_lower);
    workflows.iter().any(|workflow| {
        let name_compact = compact(&workflow.name.to_lowercase());
        (!name_compact.is_empty() && goal_compact.contains(&name_compact))
            || name_tokens(&workflow.name).iter().any(|token| {
                token.chars().all(|ch| ch.is_ascii_alphanumeric())
                    && token.len() >= 2
                    && goal_lower.contains(&token.to_lowercase())
            })
    })
}

pub fn matched(goal: &str, workflows: &[LocalWorkflow], limit: usize) -> Vec<LocalWorkflow> {
    let mut ranked: Vec<(&LocalWorkflow, i32)> = workflows
        .iter()
        .map(|workflow| (workflow, relevance(workflow, goal)))
        .filter(|(_, score)| *score >= 20)
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.filename.cmp(&b.0.filename)));
    ranked
        .into_iter()
        .take(limit)
        .map(|(workflow, _)| workflow.clone())
        .collect()
}

pub fn best_for_kind<'a>(
    goal: &str,
    workflows: &'a [LocalWorkflow],
    kind: &str,
) -> Option<&'a LocalWorkflow> {
    let kind = kind.trim();
    workflows
        .iter()
        .filter(|workflow| workflow.runnable && workflow.kind == kind)
        .max_by(|a, b| {
            relevance(a, goal)
                .cmp(&relevance(b, goal))
                .then_with(|| b.filename.cmp(&a.filename))
        })
}

pub fn find<'a>(workflows: &'a [LocalWorkflow], requested: &str) -> Result<&'a LocalWorkflow, String> {
    let requested = requested
        .trim()
        .trim_matches(['"', '\'', '`'])
        .replace('\\', "/");
    let requested = requested
        .strip_prefix("workflows/")
        .unwrap_or(&requested)
        .trim()
        .to_string();
    if requested.is_empty() {
        return Err("filename 不能为空".into());
    }
    let lower = requested.to_lowercase();
    let mut candidates: Vec<&LocalWorkflow> = workflows
        .iter()
        .filter(|workflow| workflow.filename.to_lowercase() == lower)
        .collect();
    if candidates.is_empty() {
        let without_ext = lower.trim_end_matches(".json");
        candidates = workflows
            .iter()
            .filter(|workflow| {
                let file_lower = workflow.filename.to_lowercase();
                file_lower.trim_end_matches(".json") == without_ext
                    || workflow.name.to_lowercase() == without_ext
                    || Path::new(&workflow.filename)
                        .file_name()
                        .map(|value| value.to_string_lossy().to_lowercase())
                        .is_some_and(|value| {
                            value == lower || value.trim_end_matches(".json") == without_ext
                        })
            })
            .collect();
    }
    match candidates.len() {
        1 => Ok(candidates[0]),
        0 => Err(format!(
            "没有找到工作流「{requested}」。可用的工作流：{}",
            workflows
                .iter()
                .take(12)
                .map(|workflow| workflow.filename.as_str())
                .collect::<Vec<_>>()
                .join("；")
        )),
        _ => Err(format!(
            "工作流「{requested}」匹配到多个文件，请用完整 filename：{}",
            candidates
                .iter()
                .take(8)
                .map(|workflow| workflow.filename.as_str())
                .collect::<Vec<_>>()
                .join("；")
        )),
    }
}

#[derive(Debug, Clone)]
pub struct MediaInput {
    pub attachment_id: String,
    pub asset_id: Option<String>,
    pub slot: Option<String>,
    pub target: Option<String>,
}

impl MediaInput {
    pub fn key(&self) -> &str {
        self.asset_id.as_deref().unwrap_or(&self.attachment_id)
    }

    pub fn is_last(&self) -> bool {
        self.target.as_deref() == Some("last")
    }
}

pub fn parse_media_inputs(value: Option<&Value>) -> Result<Vec<MediaInput>, String> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    if value.is_null() {
        return Ok(Vec::new());
    }
    let items = value
        .as_array()
        .ok_or_else(|| "media 必须是数组".to_string())?;
    if items.len() > 8 {
        return Err("一次最多填入 8 个素材".into());
    }
    let mut inputs = Vec::new();
    for item in items {
        let (attachment_id, asset_id, slot, target) = match item {
            Value::String(id) => (id.trim().to_string(), None, None, None),
            Value::Object(object) => {
                let attachment_id = object
                    .get("attachmentId")
                    .or_else(|| object.get("attachment_id"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let asset_id = object
                    .get("assetId")
                    .or_else(|| object.get("asset_id"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_string);
                let slot = object
                    .get("slot")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_string);
                let target = object
                    .get("target")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_string);
                (attachment_id, asset_id, slot, target)
            }
            _ => return Err("media 的每一项必须是附件 id、资产 id 或对象".into()),
        };
        let last = target.as_deref() == Some("last");
        if target.is_some() && !last {
            return Err("media 的 target 目前只支持 \"last\"".into());
        }
        if last {
            if !attachment_id.is_empty() || asset_id.is_some() {
                return Err("target:\"last\" 不能同时提供 attachment_id 或 asset_id".into());
            }
        } else {
            if !attachment_id.is_empty() && asset_id.is_some() {
                return Err("media 项不能同时提供 attachment_id 和 asset_id".into());
            }
            if attachment_id.is_empty() && asset_id.is_none() {
                return Err("media 里有空的素材 id".into());
            }
        }
        inputs.push(MediaInput {
            attachment_id,
            asset_id,
            slot,
            target,
        });
    }
    Ok(inputs)
}

pub fn humanize_workflow_error(raw: &str) -> String {
    let text = raw.trim();
    if text.is_empty() {
        return "ComfyUI 执行失败".into();
    }
    let lower = text.to_lowercase();
    if lower.contains("cuda out of memory") || lower.contains("outofmemory") {
        return "显存不足：请降低分辨率、批量数量，或先释放显存后重试".into();
    }
    if lower.contains("value_bigger_than_max") && lower.contains("seed") {
        return "随机种子超出工作流节点允许范围；请换一个种子或留空".into();
    }
    if lower.contains("prompt outputs failed validation") {
        if lower.contains("value not in list") || lower.contains("not in list") {
            return "工作流校验失败：有模型或选项不在 ComfyUI 列表中，请先补齐模型".into();
        }
        return "工作流校验失败：请检查模型、节点和参数是否完整".into();
    }
    if lower.contains("does not exist") || lower.contains("not found") {
        return "工作流依赖的节点或模型不存在，请检查节点管理或模型目录".into();
    }
    let compact = text.chars().take(300).collect::<String>();
    compact
}

pub fn patch_sampler_params(
    graph: &mut Value,
    steps: Option<u32>,
    cfg: Option<f64>,
) -> (bool, bool) {
    let mut steps_applied = false;
    let mut cfg_applied = false;
    let Some(nodes) = graph.as_object_mut() else {
        return (false, false);
    };
    for node in nodes.values_mut() {
        let Some(inputs) = node.get_mut("inputs").and_then(Value::as_object_mut) else {
            continue;
        };
        if let Some(steps) = steps {
            if inputs
                .get("steps")
                .is_some_and(|value| value.is_i64() || value.is_u64())
            {
                inputs.insert("steps".into(), Value::Number(steps.into()));
                steps_applied = true;
            }
        }
        if let Some(cfg) = cfg {
            if inputs.get("cfg").is_some_and(Value::is_number) {
                inputs.insert("cfg".into(), serde_json::json!(cfg));
                cfg_applied = true;
            }
        }
    }
    (steps_applied, cfg_applied)
}

pub fn patch_batch(
    graph: &mut Value,
    workflow: &LocalWorkflow,
    batch: Option<u32>,
) -> bool {
    let Some(batch) = batch.filter(|value| *value >= 1) else {
        return false;
    };
    let mut applied = false;
    for target in &workflow.batch_targets {
        let Some(node) = graph.get_mut(&target.node_id) else {
            continue;
        };
        let Some(inputs) = node.get_mut("inputs").and_then(Value::as_object_mut) else {
            continue;
        };
        if inputs
            .get("batch_size")
            .is_some_and(|value| value.is_i64() || value.is_u64())
        {
            inputs.insert("batch_size".into(), Value::Number(batch.into()));
            applied = true;
        }
    }
    applied
}

pub fn patch_seed(graph: &mut Value, seed: Option<i64>) -> Option<i64> {
    // rgthree 等节点的 seed 上限是 2^50-1，超过会被 ComfyUI 拒绝。
    const MAX_SEED: i64 = (1i64 << 50) - 1;
    let target = seed
        .map(|value| value.clamp(0, MAX_SEED))
        .unwrap_or_else(|| {
            let bytes = uuid::Uuid::new_v4().into_bytes();
            let mut value = 0u64;
            for byte in &bytes[..8] {
                value = (value << 8) | u64::from(*byte);
            }
            (value & MAX_SEED as u64) as i64
        });
    let nodes = graph.as_object_mut()?;
    let mut patched = false;
    for node in nodes.values_mut() {
        let Some(inputs) = node.get_mut("inputs").and_then(Value::as_object_mut) else {
            continue;
        };
        for key in ["seed", "noise_seed"] {
            let is_number = inputs
                .get(key)
                .is_some_and(|value| value.is_i64() || value.is_u64());
            if is_number {
                inputs.insert(key.to_string(), Value::Number(target.into()));
                patched = true;
            }
        }
    }
    patched.then_some(target)
}

pub fn resolve_last_media(
    inputs: &mut [MediaInput],
    workflow: &LocalWorkflow,
    attachments: &[Attachment],
) -> Result<(), String> {
    let mut used = HashSet::new();
    for input in inputs.iter_mut().filter(|input| input.is_last()) {
        let slot = input.slot.clone();
        let wanted = slot
            .as_deref()
            .and_then(|slot| {
                let slot = slot.trim().to_lowercase();
                workflow.media_targets.iter().find(|target| {
                    target.node_id.eq_ignore_ascii_case(&slot)
                        || (!target.title.is_empty() && target.title.to_lowercase() == slot)
                        || target.class_type.eq_ignore_ascii_case(&slot)
                })
            })
            .map(|target| target.kind.as_str())
            .or_else(|| {
                let mut kinds = workflow
                    .media_targets
                    .iter()
                    .map(|target| target.kind.as_str());
                let first = kinds.next()?;
                kinds.all(|kind| kind == first).then_some(first)
            });
        let Some(kind) = wanted else {
            return Err(if workflow.media_targets.is_empty() {
                "这个工作流没有可自动填充的素材槽位".into()
            } else {
                "这个工作流有多个不同类型的素材槽位；target:\"last\" 需要配合 slot 指定类型"
                    .into()
            });
        };
        let Some(attachment) = attachments
            .iter()
            .find(|item| item.kind == kind && !used.contains(&item.id))
        else {
            return Err(format!(
                "最近对话里没有可用的{kind}素材；请先附图，或显式传 attachment_id"
            ));
        };
        used.insert(attachment.id.clone());
        input.attachment_id = attachment.id.clone();
        input.asset_id = None;
        input.target = None;
    }
    Ok(())
}

pub fn match_media_targets<'a>(
    workflow: &'a LocalWorkflow,
    inputs: &'a [MediaInput],
    kinds: &HashMap<String, String>,
) -> Result<Vec<(&'a MediaTarget, &'a MediaInput)>, String> {
    if inputs.is_empty() {
        return Ok(Vec::new());
    }
    if workflow.media_targets.is_empty() {
        return Err("该工作流没有可自动填充的素材槽位".into());
    }
    let mut used = HashSet::new();
    let mut matched = Vec::new();
    for input in inputs {
        let media_key = input.key();
        let kind = kinds
            .get(media_key)
            .filter(|kind| !kind.is_empty())
            .ok_or_else(|| format!("找不到素材 {media_key} 的类型"))?;
        let target = if let Some(slot) = input.slot.as_deref() {
            let normalized = slot.trim().to_lowercase();
            workflow.media_targets.iter().find(|target| {
                !used.contains(&target.node_id)
                    && (target.node_id.eq_ignore_ascii_case(&normalized)
                        || (!target.title.is_empty()
                            && target.title.to_lowercase() == normalized)
                        || target.class_type.eq_ignore_ascii_case(&normalized))
            })
        } else {
            workflow
                .media_targets
                .iter()
                .find(|target| !used.contains(&target.node_id) && target.kind == kind.as_str())
        };
        let Some(target) = target else {
            let available = workflow
                .media_targets
                .iter()
                .filter(|target| !used.contains(&target.node_id))
                .map(|target| format!("{} [{}]", target.label(), target.kind))
                .collect::<Vec<_>>()
                .join("；");
            return Err(if let Some(slot) = input.slot.as_deref() {
                format!("工作流没有可用素材槽位「{slot}」；可用：{available}")
            } else {
                format!("没有可用于 {kind} 的素材槽位；可用：{available}")
            });
        };
        if target.kind != kind.as_str() {
            return Err(format!(
                "素材槽位「{}」需要 {}，但素材 {} 是 {}",
                target.label(),
                target.kind,
                media_key,
                kind
            ));
        }
        used.insert(target.node_id.clone());
        matched.push((target, input));
    }
    Ok(matched)
}

#[derive(Debug, Clone)]
pub struct ResolutionRequest {
    pub aspect_ratio: String,
    pub megapixels: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolutionPatch {
    pub width: u32,
    pub height: u32,
    pub aspect_ratio: String,
    pub megapixels: f64,
    pub multiple: u32,
}

#[derive(Debug, Clone)]
pub struct GraphPatch {
    pub prompt_applied: bool,
    pub prompt_note: Option<String>,
}

pub fn prepare_graph(
    graph: &mut Value,
    workflow: &LocalWorkflow,
    prompt: Option<&str>,
    negative_prompt: Option<&str>,
) -> Result<GraphPatch, String> {
    if graph.get("nodes").is_some() {
        return Err("MCP 返回的仍是 UI 工作流，需要 API 格式才能入队".into());
    }
    let prompt = prompt.map(str::trim).filter(|value| !value.is_empty());
    let mut patch = GraphPatch {
        prompt_applied: false,
        prompt_note: None,
    };
    match workflow.primary_prompt() {
        Some(primary) if primary.structured => {
            if prompt.is_some() {
                return Err("该工作流的正向提示词是结构化模板，自动改写不安全；请省略 prompt（沿用默认值）或在画布中修改".into());
            }
            patch.prompt_note = Some("结构化提示词，已沿用工作流默认值".into());
        }
        Some(primary) => {
            if let Some(prompt) = prompt {
                set_node_input(graph, primary, prompt)?;
                patch.prompt_applied = true;
            } else {
                patch.prompt_note = Some("未提供提示词，已沿用工作流默认值".into());
            }
        }
        None => {
            patch.prompt_note = Some("工作流没有可写提示词节点，prompt 未写入".into());
        }
    }
    if let Some(negative) = negative_prompt
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        if let Some(target) = workflow.negative_prompt() {
            if !target.structured {
                set_node_input(graph, target, negative)?;
            }
        }
    }
    sanitize_save_prefixes(graph, &workflow.name);
    Ok(patch)
}

pub fn unmet_media_targets(
    workflow: &LocalWorkflow,
    supplied: &HashSet<String>,
    input_dir: Option<&Path>,
) -> Vec<String> {
    workflow
        .media_targets
        .iter()
        .filter(|target| {
            if supplied.contains(&target.node_id) {
                return false;
            }
            if target.current.trim().is_empty() {
                return true;
            }
            if target.kind == "image" {
                if let Some(dir) = input_dir {
                    return !dir.join(target.current.trim()).is_file();
                }
            }
            false
        })
        .map(MediaTarget::label)
        .collect()
}

fn aspect_ratio_spec(value: &str) -> Option<(&'static str, (u32, u32))> {
    let lower = value.trim().to_lowercase();
    let key = lower.split_whitespace().next().unwrap_or("");
    match key {
        "1:1" => Some(("1:1 (Square)", (1, 1))),
        "2:3" => Some(("2:3 (Portrait Photo)", (2, 3))),
        "3:2" => Some(("3:2 (Photo)", (3, 2))),
        "3:4" => Some(("3:4 (Portrait Standard)", (3, 4))),
        "4:3" => Some(("4:3 (Standard)", (4, 3))),
        "9:16" => Some(("9:16 (Portrait Widescreen)", (9, 16))),
        "16:9" => Some(("16:9 (Widescreen)", (16, 9))),
        "21:9" => Some(("21:9 (Ultrawide)", (21, 9))),
        _ => None,
    }
}

pub fn resolution_size(aspect_ratio: &str, megapixels: f64, multiple: u32) -> Option<(u32, u32)> {
    let (_, (width_ratio, height_ratio)) = aspect_ratio_spec(aspect_ratio)?;
    if !megapixels.is_finite() || !(0.1..=16.0).contains(&megapixels) {
        return None;
    }
    let multiple = multiple.clamp(1, 128) as f64;
    let total_pixels = megapixels * 1024.0 * 1024.0;
    let scale = (total_pixels / (width_ratio as f64 * height_ratio as f64)).sqrt();
    let width = (((width_ratio as f64 * scale / multiple).round() * multiple).max(multiple)) as u32;
    let height = (((height_ratio as f64 * scale / multiple).round() * multiple).max(multiple)) as u32;
    Some((width, height))
}

pub fn parse_resolution_request(value: &Value) -> Result<Option<ResolutionRequest>, String> {
    let aspect_ratio = value
        .get("aspect_ratio")
        .or_else(|| value.get("aspectRatio"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let megapixels = value.get("megapixels").and_then(|value| {
        value
            .as_f64()
            .or_else(|| value.as_str().and_then(|raw| raw.parse().ok()))
    });
    match (aspect_ratio, megapixels) {
        (None, None) => Ok(None),
        (Some(aspect_ratio), Some(megapixels)) => {
            if aspect_ratio_spec(aspect_ratio).is_none() {
                return Err(format!("不支持的比例：{aspect_ratio}"));
            }
            if !megapixels.is_finite() || !(0.1..=16.0).contains(&megapixels) {
                return Err("分辨率档位需在 0.1–16 MP 之间".into());
            }
            Ok(Some(ResolutionRequest {
                aspect_ratio: aspect_ratio.to_string(),
                megapixels,
            }))
        }
        _ => Err("分辨率和宽高比例需要同时提供".into()),
    }
}

pub fn patch_resolution_graph(
    graph: &mut Value,
    workflow: &LocalWorkflow,
    request: &ResolutionRequest,
) -> Result<ResolutionPatch, String> {
    if graph.get("nodes").is_some() {
        return Err("MCP 返回的仍是 UI 工作流，需要 API 格式才能入队".into());
    }
    if workflow.resolution_targets.is_empty() {
        return Err("该工作流不支持调整分辨率".into());
    }
    let Some((official_ratio, _)) = aspect_ratio_spec(&request.aspect_ratio) else {
        return Err(format!("不支持的比例：{}", request.aspect_ratio));
    };
    let multiple = workflow
        .resolution_targets
        .iter()
        .find(|target| target.kind == "ratio")
        .map(|target| target.multiple)
        .filter(|value| *value > 0)
        .unwrap_or(8);
    let (width, height) = resolution_size(official_ratio, request.megapixels, multiple)
        .ok_or_else(|| "无法计算目标分辨率".to_string())?;
    let has_primary = workflow
        .resolution_targets
        .iter()
        .any(|target| matches!(target.kind.as_str(), "latent" | "ratio"));
    for target in &workflow.resolution_targets {
        let node = graph
            .get_mut(&target.node_id)
            .ok_or_else(|| format!("工作流图里找不到分辨率节点 {}", target.node_id))?;
        let inputs = node
            .get_mut("inputs")
            .and_then(Value::as_object_mut)
            .ok_or_else(|| format!("分辨率节点 {} 缺少 inputs", target.node_id))?;
        match target.kind.as_str() {
            "latent" => {
                set_integer_input(inputs, "width", width, &target.node_id)?;
                set_integer_input(inputs, "height", height, &target.node_id)?;
            }
            "ratio" => {
                set_string_input(inputs, "aspect_ratio", official_ratio, &target.node_id)?;
                set_number_input(inputs, "megapixels", request.megapixels, &target.node_id)?;
                if inputs.contains_key("multiple") {
                    set_integer_input(inputs, "multiple", target.multiple, &target.node_id)?;
                }
            }
            "output" => {
                if has_primary {
                    continue;
                }
                set_number_input(inputs, "megapixels", request.megapixels, &target.node_id)?;
            }
            _ => {}
        }
    }
    Ok(ResolutionPatch {
        width,
        height,
        aspect_ratio: official_ratio.to_string(),
        megapixels: request.megapixels,
        multiple,
    })
}

fn set_integer_input(
    inputs: &mut serde_json::Map<String, Value>,
    key: &str,
    value: u32,
    node_id: &str,
) -> Result<(), String> {
    if !inputs.contains_key(key) {
        return Err(format!("分辨率节点 {node_id} 没有输入 {key}"));
    }
    inputs.insert(key.to_string(), serde_json::json!(value));
    Ok(())
}

fn set_number_input(
    inputs: &mut serde_json::Map<String, Value>,
    key: &str,
    value: f64,
    node_id: &str,
) -> Result<(), String> {
    if !inputs.contains_key(key) {
        return Err(format!("分辨率节点 {node_id} 没有输入 {key}"));
    }
    inputs.insert(key.to_string(), serde_json::json!(value));
    Ok(())
}

fn set_string_input(
    inputs: &mut serde_json::Map<String, Value>,
    key: &str,
    value: &str,
    node_id: &str,
) -> Result<(), String> {
    if !inputs.contains_key(key) {
        return Err(format!("分辨率节点 {node_id} 没有输入 {key}"));
    }
    inputs.insert(key.to_string(), Value::String(value.to_string()));
    Ok(())
}

pub fn patch_media_graph(
    graph: &mut Value,
    assignments: &[(MediaTarget, String)],
) -> Result<(), String> {
    if graph.get("nodes").is_some() {
        return Err("MCP 返回的仍是 UI 工作流，需要 API 格式才能入队".into());
    }
    for (target, filename) in assignments {
        let node = graph
            .get_mut(&target.node_id)
            .ok_or_else(|| format!("工作流图里找不到素材节点 {}", target.node_id))?;
        let inputs = node
            .get_mut("inputs")
            .and_then(Value::as_object_mut)
            .ok_or_else(|| format!("素材节点 {} 缺少 inputs", target.node_id))?;
        if inputs.contains_key(&target.input_name) {
            inputs.insert(target.input_name.clone(), Value::String(filename.clone()));
            continue;
        }
        let fallback = ["image", "video", "file", "audio"]
            .into_iter()
            .find(|name| inputs.contains_key(*name))
            .ok_or_else(|| {
                format!(
                    "素材节点 {} 没有可写入的输入（期望 {}）",
                    target.node_id, target.input_name
                )
            })?;
        inputs.insert(fallback.to_string(), Value::String(filename.clone()));
    }
    Ok(())
}

pub fn stage_media_file(input_dir: &Path, attachment: &Attachment) -> Result<String, String> {
    if !matches!(attachment.kind.as_str(), "image" | "video" | "audio") {
        return Err(format!("附件「{}」不是可用的素材类型", attachment.name));
    }
    let source = Path::new(&attachment.path);
    if !source.is_file() {
        return Err(format!("附件「{}」的文件已丢失", attachment.name));
    }
    let extension = source
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .filter(|value| {
            !value.is_empty() && value.chars().all(|ch| ch.is_ascii_alphanumeric())
        })
        .unwrap_or_else(|| match attachment.kind.as_str() {
            "video" => "mp4".into(),
            "audio" => "wav".into(),
            _ => "png".into(),
        });
    let safe_id: String = attachment
        .id
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_')
        .take(48)
        .collect();
    let safe_id = if safe_id.is_empty() {
        "media".to_string()
    } else {
        safe_id
    };
    let filename = format!("aico-{safe_id}.{extension}");
    fs::create_dir_all(input_dir)
        .map_err(|error| format!("无法创建 ComfyUI input 目录：{error}"))?;
    let destination = input_dir.join(&filename);
    fs::copy(source, &destination)
        .map_err(|error| format!("无法复制素材到 ComfyUI input：{error}"))?;
    Ok(filename)
}

fn sanitize_save_prefixes(graph: &mut Value, workflow_name: &str) {
    let Some(nodes) = graph.as_object_mut() else {
        return;
    };
    let safe_prefix = format!("Aico/{}", safe_file_stem(workflow_name));
    for node in nodes.values_mut() {
        let class = node
            .get("class_type")
            .and_then(Value::as_str)
            .unwrap_or("");
        if !(class.contains("SaveImage")
            || class.contains("VHS_VideoCombine")
            || class.contains("SaveVideo"))
        {
            continue;
        }
        let Some(inputs) = node.get_mut("inputs").and_then(Value::as_object_mut) else {
            continue;
        };
        let Some(prefix) = inputs.get("filename_prefix").and_then(Value::as_str) else {
            continue;
        };
        if prefix_is_unsafe(prefix) {
            inputs.insert("filename_prefix".into(), Value::String(safe_prefix.clone()));
        }
    }
}

fn prefix_is_unsafe(prefix: &str) -> bool {
    prefix.contains('%')
        || prefix.contains("..")
        || prefix
            .chars()
            .any(|ch| ['<', '>', ':', '"', '|', '?', '*'].contains(&ch))
}

fn safe_file_stem(name: &str) -> String {
    let value: String = name
        .chars()
        .map(|ch| {
            if ['<', '>', ':', '"', '/', '\\', '|', '?', '*'].contains(&ch) {
                '-'
            } else {
                ch
            }
        })
        .collect();
    let trimmed = value.trim().trim_matches('.').trim();
    if trimmed.is_empty() {
        "local-workflow".into()
    } else {
        trimmed.chars().take(48).collect()
    }
}

fn set_node_input(graph: &mut Value, target: &PromptTarget, value: &str) -> Result<(), String> {
    let node = graph
        .get_mut(&target.node_id)
        .ok_or_else(|| format!("工作流图里找不到节点 {}", target.node_id))?;
    let inputs = node
        .get_mut("inputs")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| format!("节点 {} 缺少 inputs", target.node_id))?;
    if !inputs.contains_key(&target.input_name) {
        return Err(format!(
            "节点 {} 没有输入 {}，可能工作流结构已变化",
            target.node_id, target.input_name
        ));
    }
    inputs.insert(target.input_name.clone(), Value::String(value.to_string()));
    Ok(())
}

fn relevance(workflow: &LocalWorkflow, goal: &str) -> i32 {
    let goal_lower = goal.to_lowercase();
    let goal_compact = compact(&goal_lower);
    let name_lower = workflow.name.to_lowercase();
    let name_compact = compact(&name_lower);
    let mut score = 0;
    if !name_compact.is_empty() && goal_compact.contains(&name_compact) {
        score += 100;
    }
    for token in name_tokens(&workflow.name) {
        let token_lower = token.to_lowercase();
        if token.chars().all(|ch| ch.is_ascii_alphanumeric()) {
            if token_lower.len() >= 2 && goal_lower.contains(&token_lower) {
                score += 18;
            }
        } else if token.chars().count() >= 3 && goal_lower.contains(&token_lower) {
            score += 12;
        }
    }
    let kind = workflow.kind.as_str();
    if kind == "video" && contains_any(&goal_lower, &["视频", "动画", "片段", "镜头", "video", "clip", "h3"])
    {
        score += 24;
    }
    if kind == "image"
        && contains_any(&goal_lower, &["图片", "图像", "照片", "出图", "画", "image", "picture"])
    {
        score += 12;
    }
    if kind == "upscale"
        && contains_any(
            &goal_lower,
            &["放大", "超分", "清晰", "修复", "锐化", "upscale", "2x", "4x"],
        )
    {
        score += 30;
    }
    if kind == "edit"
        && contains_any(
            &goal_lower,
            &[
                "编辑", "换装", "换脸", "换背景", "换衣服", "换风格", "重绘",
                "修图", "去掉", "移除", "替换", "换成", "变成", "扩图", "抠图",
                "edit", "inpaint",
            ],
        )
    {
        score += 24;
    }
    if workflow.runnable {
        score += 2;
    }
    score
}

fn compact(value: &str) -> String {
    value
        .chars()
        .filter(|ch| !ch.is_whitespace() && !"/\\|·_-".contains(*ch))
        .collect()
}

fn name_tokens(name: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut last_kind = 0u8;
    for ch in name.chars() {
        let kind = if ch.is_ascii_alphanumeric() {
            1
        } else if ch.is_alphanumeric() {
            2
        } else {
            0
        };
        if kind == 0 {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
            last_kind = 0;
            continue;
        }
        if last_kind != 0 && kind != last_kind {
            tokens.push(std::mem::take(&mut current));
        }
        current.push(ch);
        last_kind = kind;
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn workflow_kind(folder: &str, outputs: &[String], nodes: &[&Value]) -> String {
    if folder.contains("视频")
        || outputs.iter().any(|item| {
            item.contains("Video") || item.contains("Animated")
        })
        || nodes.iter().any(|node| {
            let class = node_type(node);
            class.contains("MiniMaxH3") || class.contains("LTX") || class.contains("WanVideo")
        })
    {
        return "video".into();
    }
    if folder.contains("放大")
        || folder.contains("超分")
        || nodes.iter().any(|node| node_type(node).contains("Upscale"))
    {
        return "upscale".into();
    }
    if folder.contains("编辑") || folder.contains("重绘") {
        return "edit".into();
    }
    if folder.contains("工具") {
        return "tool".into();
    }
    if folder.contains("资产") {
        return "asset".into();
    }
    "image".into()
}

fn is_sampler(class: &str) -> bool {
    let lower = class.to_lowercase();
    lower.contains("ksampler") || lower.contains("sampler")
}

fn sampler_uses_empty_latent(
    sampler: &Value,
    nodes: &HashMap<String, &Value>,
    links: &HashMap<i64, i64>,
) -> bool {
    let Some(link) = input_link(sampler, "latent_image") else {
        return false;
    };
    let Some(origin) = links.get(&link) else {
        return false;
    };
    upstream_ids(&origin.to_string(), nodes, links)
        .iter()
        .any(|id| {
            nodes
                .get(id)
                .is_some_and(|node| node_type(node).contains("EmptyLatent"))
        })
}

fn upstream_ids(
    start: &str,
    nodes: &HashMap<String, &Value>,
    links: &HashMap<i64, i64>,
) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut queue = VecDeque::from([start.to_string()]);
    let mut ordered = Vec::new();
    while let Some(current) = queue.pop_front() {
        if !seen.insert(current.clone()) {
            continue;
        }
        let Some(node) = nodes.get(&current) else {
            continue;
        };
        ordered.push(current);
        if let Some(inputs) = node.get("inputs").and_then(Value::as_array) {
            for input in inputs {
                if let Some(link) = input_link_value(input) {
                    if let Some(origin) = links.get(&link) {
                        queue.push_back(origin.to_string());
                    }
                }
            }
        }
    }
    ordered
}

fn link_map(value: &Value) -> HashMap<i64, i64> {
    let mut map = HashMap::new();
    let Some(items) = value.get("links").and_then(Value::as_array) else {
        return map;
    };
    for item in items {
        if let Some(array) = item.as_array() {
            let id = array.first().and_then(number_value);
            let origin = array.get(1).and_then(number_value);
            if let (Some(id), Some(origin)) = (id, origin) {
                map.insert(id, origin);
            }
            continue;
        }
        if let Some(object) = item.as_object() {
            let id = object.get("id").and_then(number_value);
            let origin = object
                .get("origin_id")
                .or_else(|| object.get("origin"))
                .and_then(number_value);
            if let (Some(id), Some(origin)) = (id, origin) {
                map.insert(id, origin);
            }
        }
    }
    map
}

fn number_value(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(|raw| raw.parse().ok()))
}

fn input_link(node: &Value, name: &str) -> Option<i64> {
    node.get("inputs")
        .and_then(Value::as_array)?
        .iter()
        .find(|input| input.get("name").and_then(Value::as_str) == Some(name))
        .and_then(input_link_value)
}

fn input_link_value(input: &Value) -> Option<i64> {
    input.get("link").and_then(number_value)
}

fn text_spec(node: &Value) -> Option<(String, usize)> {
    let class = node_type(node);
    let spec: Option<(&str, usize)> = match class {
        "CLIPTextEncode" | "AUSBOSS_NODES_Text" => Some(("text", 0)),
        "MiniMaxH3Director" => Some(("global_prompt", 1)),
        "TextEncodeKrea2OstrisEdit"
        | "TextEncodeQwenImage21"
        | "TextEncodeQwenImageEditPlus"
        | "TextEncodeQwenImageEdit" => Some(("prompt", 0)),
        _ if class.contains("TextEncode") || class.contains("Prompt") => {
            ["prompt", "text", "positive", "positive_prompt", "global_prompt"]
                .iter()
                .find(|name| node_has_input(node, name))
                .map(|name| (*name, 0))
        }
        _ if class.contains("Text") => {
            if widget_text(node, 0).trim().is_empty() {
                return None;
            }
            ["text", "prompt"]
                .iter()
                .find(|name| node_has_input(node, name))
                .map(|name| (*name, 0))
        }
        _ => None,
    };
    let (input_name, index) = spec?;
    // 提示词由上游节点通过链接提供时，不能把编码器输入改写成字符串，
    // 让上游遍历去识别真正持有文本的节点。
    if input_link(node, input_name).is_some() {
        return None;
    }
    Some((input_name.to_string(), index))
}

fn node_has_input(node: &Value, name: &str) -> bool {
    node.get("inputs")
        .and_then(Value::as_array)
        .is_some_and(|inputs| {
            inputs
                .iter()
                .any(|input| input.get("name").and_then(Value::as_str) == Some(name))
        })
}

fn widget_text(node: &Value, index: usize) -> String {
    node.get("widgets_values")
        .and_then(Value::as_array)
        .and_then(|values| values.get(index))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn widget_index(node: &Value, name: &str) -> Option<usize> {
    let inputs = node.get("inputs").and_then(Value::as_array)?;
    let mut index = 0;
    for input in inputs {
        if input.get("widget").is_none() {
            continue;
        }
        if input.get("name").and_then(Value::as_str) == Some(name) {
            return Some(index);
        }
        index += 1;
    }
    None
}

fn sampler_parameters(node: &Value) -> Option<(Option<u32>, Option<f64>)> {
    let class = node_type(node);
    let (steps_index, cfg_index) = if class == "KSampler" {
        (2, 3)
    } else if class.contains("KSamplerAdvanced") {
        (3, 4)
    } else {
        return None;
    };
    let steps = widget_number(node, steps_index).map(|value| value.max(0.0) as u32);
    let cfg = widget_number(node, cfg_index);
    (steps.is_some() || cfg.is_some()).then_some((steps, cfg))
}

fn batch_parameter(node: &Value) -> Option<u32> {
    let class = node_type(node);
    let index = widget_index(node, "batch_size")
        .or_else(|| (class.contains("Empty") && class.contains("Latent")).then_some(2))?;
    let value = widget_number(node, index)?;
    (value >= 1.0).then_some(value as u32)
}

fn widget_number(node: &Value, index: usize) -> Option<f64> {
    node.get("widgets_values")
        .and_then(Value::as_array)
        .and_then(|values| values.get(index))
        .and_then(|value| {
            value
                .as_f64()
                .or_else(|| value.as_str().and_then(|raw| raw.parse().ok()))
        })
}

fn node_id(node: &Value) -> String {
    node.get("id")
        .and_then(|value| {
            value
                .as_str()
                .map(str::to_string)
                .or_else(|| value.as_i64().map(|number| number.to_string()))
        })
        .unwrap_or_default()
}

fn node_type(node: &Value) -> &str {
    node.get("type").and_then(Value::as_str).unwrap_or("")
}

fn node_is_active(node: &Value) -> bool {
    node.get("mode").and_then(Value::as_i64).unwrap_or(0) == 0
}

fn node_title(node: &Value) -> String {
    node.get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// 自定义载图节点（如 AUSBOSS 的 Crop/Rotate/Pad）用 upload + image 部件接收文件，
/// 连接图中通常没有输入链接，需要按部件识别。
fn custom_image_loader(node: &Value) -> Option<(&'static str, &'static str, String)> {
    let inputs = node.get("inputs").and_then(Value::as_array)?;
    let has_upload = inputs.iter().any(|input| {
        input.get("name").and_then(Value::as_str) == Some("upload")
    });
    if !has_upload {
        return None;
    }
    let has_image_widget = inputs.iter().any(|input| {
        input.get("name").and_then(Value::as_str) == Some("image")
            && input.get("widget").is_some()
    });
    if !has_image_widget {
        return None;
    }
    let current = node
        .get("widgets_values")
        .and_then(Value::as_object)
        .and_then(|values| values.get("image"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Some(("image", "image", current))
}

fn media_spec(class: &str) -> Option<(&'static str, &'static str)> {
    match class {
        "LoadImage" | "LoadImageMask" => Some(("image", "image")),
        "VHS_LoadVideo" => Some(("video", "video")),
        "LoadVideo" => Some(("file", "video")),
        "LoadAudio" => Some(("audio", "audio")),
        _ => None,
    }
}

fn is_special_media_node(class: &str) -> bool {
    class.contains("ReferenceToVideo")
        || class.contains("VideoToVideo")
        || class.contains("MiniMaxH3Director")
}

fn resolution_target(node: &Value) -> Option<ResolutionTarget> {
    let class = node_type(node);
    let node_id = node_id(node);
    if node_id.is_empty() {
        return None;
    }
    if class.contains("Empty") && class.contains("Latent") && class.contains("Image") {
        return Some(ResolutionTarget {
            node_id,
            class_type: class.to_string(),
            title: node_title(node),
            kind: "latent".into(),
            multiple: 8,
            current_width: widget_number(node, 0).map(|value| value.max(0.0) as u32),
            current_height: widget_number(node, 1).map(|value| value.max(0.0) as u32),
            current_ratio: None,
            current_megapixels: None,
        });
    }
    if class == "ResolutionSelector" {
        let ratio = widget_text(node, 0);
        return Some(ResolutionTarget {
            node_id,
            class_type: class.to_string(),
            title: node_title(node),
            kind: "ratio".into(),
            multiple: widget_number(node, 2)
                .map(|value| value.max(1.0) as u32)
                .unwrap_or(32),
            current_width: None,
            current_height: None,
            current_ratio: (!ratio.trim().is_empty()).then(|| ratio.trim().to_string()),
            current_megapixels: widget_number(node, 1),
        });
    }
    if class.contains("ImageScaleToTotalPixels") {
        return Some(ResolutionTarget {
            node_id,
            class_type: class.to_string(),
            title: node_title(node),
            kind: "output".into(),
            multiple: 8,
            current_width: None,
            current_height: None,
            current_ratio: None,
            current_megapixels: widget_number(node, 1),
        });
    }
    None
}

fn is_output_node(class: &str) -> bool {
    class.contains("SaveImage")
        || class.contains("SaveVideo")
        || class.contains("SaveAudio")
        || class.contains("VHS_VideoCombine")
        || class.contains("SaveAnimated")
}

fn model_name(node: &Value) -> Option<String> {
    let class = node_type(node);
    if !matches!(
        class,
        "UNETLoader"
            | "CheckpointLoaderSimple"
            | "CLIPLoader"
            | "VAELoader"
            | "LoraLoaderModelOnly"
            | "UpscaleModelLoader"
    ) {
        return None;
    }
    let raw = widget_text(node, 0);
    if raw.trim().is_empty() {
        return None;
    }
    Some(
        raw.replace('\\', "/")
            .rsplit('/')
            .next()
            .unwrap_or(&raw)
            .to_string(),
    )
}

fn is_structured_prompt(text: &str) -> bool {
    let trimmed = text.trim_start();
    trimmed.starts_with('{')
        || trimmed.starts_with("`{")
        || trimmed.contains("\"summary\"")
}

fn preview(text: &str) -> String {
    let line = text.replace(['\r', '\n'], " ");
    let trimmed = line.trim();
    let mut value: String = trimmed.chars().take(MAX_PREVIEW).collect();
    if trimmed.chars().count() > MAX_PREVIEW {
        value.push('…');
    }
    value
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| haystack.contains(needle))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_workflow() -> Value {
        json!({
            "nodes": [
                {"id": 1, "type": "EmptyLatentImage", "widgets_values": [888, 1336, 1]},
                {
                    "id": 2,
                    "type": "KSampler",
                    "inputs": [
                        {"name": "model", "link": null},
                        {"name": "positive", "link": 10},
                        {"name": "negative", "link": 11},
                        {"name": "latent_image", "link": 12}
                    ],
                    "widgets_values": [42, "randomize", 8, 1, "euler", "normal", 1]
                },
                {
                    "id": 3,
                    "type": "CLIPTextEncode",
                    "title": "正面提示词",
                    "inputs": [{"name": "clip", "link": null}, {"name": "text", "link": null}],
                    "widgets_values": ["a cat on a roof"]
                },
                {
                    "id": 4,
                    "type": "CLIPTextEncode",
                    "title": "负面提示词",
                    "inputs": [{"name": "clip", "link": null}, {"name": "text", "link": null}],
                    "widgets_values": ["blurry"]
                },
                {"id": 5, "type": "SaveImage", "widgets_values": ["out"]}
            ],
            "links": [
                [10, 3, 0, 2, 1, "CONDITIONING"],
                [11, 4, 0, 2, 2, "CONDITIONING"],
                [12, 1, 0, 2, 3, "LATENT"]
            ]
        })
    }

    fn workflow_with_media() -> Value {
        let mut value = sample_workflow();
        value["nodes"].as_array_mut().unwrap().push(json!({
            "id": 6,
            "type": "LoadImage",
            "widgets_values": ["input.png", "image"],
            "inputs": [{"name": "image", "link": null}, {"name": "upload", "link": null}]
        }));
        value["nodes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|node| node["id"] == 5)
            .unwrap()["inputs"] = json!([{"name": "images", "link": 20}]);
        value["links"] = json!([
            [10, 3, 0, 2, 1, "CONDITIONING"],
            [11, 4, 0, 2, 2, "CONDITIONING"],
            [12, 1, 0, 2, 3, "LATENT"],
            [20, 6, 0, 5, 0, "IMAGE"]
        ]);
        value
    }

    fn workflow_with_media_only() -> Value {
        let mut value = workflow_with_media();
        value["nodes"]
            .as_array_mut()
            .unwrap()
            .retain(|node| node["id"] != 3 && node["id"] != 4);
        value["links"] = json!([
            [12, 1, 0, 2, 3, "LATENT"],
            [20, 6, 0, 5, 0, "IMAGE"]
        ]);
        value
    }

    fn workflow_with_image_and_video_media() -> Value {
        let mut value = workflow_with_media();
        value["nodes"].as_array_mut().unwrap().push(json!({
            "id": 7,
            "type": "VHS_LoadVideo",
            "widgets_values": ["", "25", "0", "0", "0"]
        }));
        value["nodes"].as_array_mut().unwrap().push(json!({
            "id": 8,
            "type": "SaveVideo",
            "inputs": [{"name": "video", "link": 21}],
            "widgets_values": []
        }));
        value["links"]
            .as_array_mut()
            .unwrap()
            .push(json!([21, 7, 0, 8, 0, "VIDEO"]));
        value
    }

    fn workflow_with_output_resolution_only() -> Value {
        json!({
            "nodes": [
                {
                    "id": 1,
                    "type": "ImageScaleToTotalPixels",
                    "widgets_values": ["lanczos", 1.0, 8],
                    "inputs": [
                        {"name": "image", "link": null},
                        {"name": "upscale_method", "link": null},
                        {"name": "megapixels", "link": null},
                        {"name": "resolution_steps", "link": null}
                    ]
                },
                {
                    "id": 2,
                    "type": "SaveImage",
                    "inputs": [{"name": "images", "link": 11}],
                    "widgets_values": ["out"]
                }
            ],
            "links": [[11, 1, 0, 2, 0, "IMAGE"]]
        })
    }

    fn workflow_with_resolution() -> Value {
        let mut value = sample_workflow();
        value["nodes"][0]["inputs"] = json!([
            {"name": "width", "link": 20},
            {"name": "height", "link": 21},
            {"name": "batch_size", "link": null}
        ]);
        value["nodes"].as_array_mut().unwrap().push(json!({
            "id": 6,
            "type": "VAEDecode",
            "inputs": [
                {"name": "samples", "link": 13},
                {"name": "vae", "link": null}
            ]
        }));
        value["nodes"].as_array_mut().unwrap().push(json!({
            "id": 7,
            "type": "ResolutionSelector",
            "widgets_values": ["9:16 (Portrait Widescreen)", 1.5, 32],
            "inputs": [
                {"name": "aspect_ratio", "link": null},
                {"name": "megapixels", "link": null},
                {"name": "multiple", "link": null},
                {"name": "preview", "link": null}
            ]
        }));
        value["nodes"].as_array_mut().unwrap().push(json!({
            "id": 8,
            "type": "ImageScaleToTotalPixels",
            "widgets_values": ["lanczos", 1.0, 8],
            "inputs": [
                {"name": "image", "link": 15},
                {"name": "upscale_method", "link": null},
                {"name": "megapixels", "link": null},
                {"name": "resolution_steps", "link": null}
            ]
        }));
        value["nodes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|node| node["id"] == 5)
            .unwrap()["inputs"] = json!([{"name": "images", "link": 14}]);
        value["links"] = json!([
            [10, 3, 0, 2, 1, "CONDITIONING"],
            [11, 4, 0, 2, 2, "CONDITIONING"],
            [12, 1, 0, 2, 3, "LATENT"],
            [13, 2, 0, 6, 0, "LATENT"],
            [14, 8, 0, 5, 0, "IMAGE"],
            [15, 6, 0, 8, 0, "IMAGE"],
            [20, 7, 0, 1, 0, "INT"],
            [21, 7, 1, 1, 1, "INT"]
        ]);
        value
    }

    #[test]
    fn detects_primary_and_negative_prompt_nodes() {
        let workflow = parse_value("文生图/cat.json", &sample_workflow()).unwrap();
        assert_eq!(workflow.kind, "image");
        assert!(workflow.runnable);
        assert!(workflow.requires_media == false);
        let primary = workflow.primary_prompt().unwrap();
        assert_eq!(primary.node_id, "3");
        assert_eq!(primary.input_name, "text");
        assert_eq!(primary.role, "positive");
        assert_eq!(workflow.negative_prompt().unwrap().node_id, "4");
        assert!(workflow.outputs.iter().any(|item| item == "SaveImage"));
    }

    #[test]
    fn releases_media_workflows_instead_of_blocking() {
        let workflow = parse_value("图像编辑/cat.json", &workflow_with_media()).unwrap();
        assert!(workflow.requires_media);
        assert!(workflow.runnable);
        assert!(workflow.run_block_reason().is_none());
        assert!(workflow.run_note.as_deref().unwrap_or("").contains("素材"));
    }

    #[test]
    fn exposes_media_targets_for_graph_patching() {
        let workflow = parse_value("图像编辑/cat.json", &workflow_with_media()).unwrap();
        assert_eq!(workflow.media_targets.len(), 1);
        let target = &workflow.media_targets[0];
        assert_eq!(target.node_id, "6");
        assert_eq!(target.class_type, "LoadImage");
        assert_eq!(target.input_name, "image");
        assert_eq!(target.kind, "image");
        assert_eq!(target.current, "input.png");
    }

    #[test]
    fn ignores_media_nodes_that_do_not_feed_outputs() {
        let mut value = sample_workflow();
        value["nodes"].as_array_mut().unwrap().push(json!({
            "id": 6,
            "type": "LoadImage",
            "widgets_values": ["input.png", "image"]
        }));
        let workflow = parse_value("文生图/cat.json", &value).unwrap();
        assert!(!workflow.requires_media);
        assert!(workflow.media_targets.is_empty());
        assert!(workflow.runnable);
    }

    #[test]
    fn parses_media_arguments() {
        let value = json!([
            "attachment-a",
            {"attachmentId": "attachment-b", "slot": "6"},
            {"attachment_id": "attachment-c"}
        ]);
        let inputs = parse_media_inputs(Some(&value)).unwrap();
        assert_eq!(inputs.len(), 3);
        assert_eq!(inputs[0].attachment_id, "attachment-a");
        assert_eq!(inputs[0].slot, None);
        assert_eq!(inputs[1].attachment_id, "attachment-b");
        assert_eq!(inputs[1].slot.as_deref(), Some("6"));
        assert_eq!(inputs[2].attachment_id, "attachment-c");
        assert!(parse_media_inputs(Some(&json!({"id": "x"}))).is_err());
    }

    #[test]
    fn parses_asset_media_arguments() {
        let inputs = parse_media_inputs(Some(&json!([
            {"assetId": "asset-1", "slot": "351"}
        ])))
        .unwrap();
        assert_eq!(inputs.len(), 1);
        assert_eq!(inputs[0].asset_id.as_deref(), Some("asset-1"));
        assert_eq!(inputs[0].attachment_id, "");
        assert_eq!(inputs[0].slot.as_deref(), Some("351"));
    }

    #[test]
    fn parses_last_media_target() {
        let inputs = parse_media_inputs(Some(&json!([{"target": "last"}]))).unwrap();
        assert_eq!(inputs.len(), 1);
        assert!(inputs[0].is_last());
        assert_eq!(inputs[0].attachment_id, "");
        assert!(parse_media_inputs(Some(&json!([{"target": "first"}]))).is_err());
    }

    #[test]
    fn resolves_last_media_to_newest_matching_attachment() {
        let workflow = parse_value("图像编辑/cat.json", &workflow_with_media()).unwrap();
        let attachment = |id: &str, kind: &str| Attachment {
            id: id.into(),
            name: format!("{id}.{kind}"),
            mime: String::new(),
            kind: kind.into(),
            size: 1,
            width: None,
            height: None,
            path: format!("C:/tmp/{id}"),
            thumb_path: None,
            created_at: 0,
            missing: false,
        };
        let attachments = vec![
            attachment("video-1", "video"),
            attachment("image-1", "image"),
        ];
        let mut inputs = vec![MediaInput {
            attachment_id: String::new(),
            asset_id: None,
            slot: None,
            target: Some("last".into()),
        }];
        resolve_last_media(&mut inputs, &workflow, &attachments).unwrap();
        assert_eq!(inputs[0].attachment_id, "image-1");
        assert!(inputs[0].target.is_none());

        let mut missing = vec![MediaInput {
            attachment_id: String::new(),
            asset_id: None,
            slot: None,
            target: Some("last".into()),
        }];
        assert!(resolve_last_media(&mut missing, &workflow, &[]).is_err());
    }

    #[test]
    fn matches_media_inputs_by_kind_and_slot() {
        let workflow =
            parse_value("视频/cat.json", &workflow_with_image_and_video_media()).unwrap();
        assert_eq!(workflow.media_targets.len(), 2);
        let kinds = HashMap::from([
            ("attachment-image".to_string(), "image".to_string()),
            ("attachment-video".to_string(), "video".to_string()),
        ]);
        let inputs = vec![
            MediaInput {
                attachment_id: "attachment-image".into(),
                asset_id: None,
                slot: None,
                target: None,
            },
            MediaInput {
                attachment_id: "attachment-video".into(),
                asset_id: None,
                slot: None,
                target: None,
            },
        ];
        let matched = match_media_targets(&workflow, &inputs, &kinds).unwrap();
        assert_eq!(matched[0].0.kind, "image");
        assert_eq!(matched[1].0.kind, "video");

        let inputs = vec![MediaInput {
            attachment_id: "attachment-image".into(),
            asset_id: None,
            slot: Some("7".into()),
            target: None,
        }];
        assert!(match_media_targets(&workflow, &inputs, &kinds).is_err());
    }

    #[test]
    fn ignores_bypassed_media_nodes() {
        let mut value = workflow_with_media();
        value["nodes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|node| node["id"] == 6)
            .unwrap()["mode"] = json!(4);
        let workflow = parse_value("图像编辑/cat.json", &value).unwrap();
        assert!(!workflow.requires_media);
        assert!(workflow.media_targets.is_empty());
        assert!(workflow.runnable);
    }

    #[test]
    fn reports_unfilled_media_slots() {
        let workflow =
            parse_value("视频/cat.json", &workflow_with_image_and_video_media()).unwrap();
        let supplied = HashSet::from(["6".to_string()]);
        let missing = unmet_media_targets(&workflow, &supplied, None);
        assert_eq!(missing.len(), 1);
        assert!(missing[0].contains("VHS_LoadVideo"));
    }

    #[test]
    fn reports_media_targets_with_missing_current_files() {
        let root = std::env::temp_dir().join(format!(
            "aico-media-missing-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let workflow = parse_value("图像编辑/cat.json", &workflow_with_media()).unwrap();
        let supplied = HashSet::new();
        let missing = unmet_media_targets(&workflow, &supplied, Some(&root));
        assert_eq!(missing.len(), 1);
        assert!(missing[0].contains("LoadImage"));
        fs::write(root.join("input.png"), b"image").unwrap();
        assert!(unmet_media_targets(&workflow, &supplied, Some(&root)).is_empty());
        let supplied = HashSet::from(["6".to_string()]);
        fs::remove_file(root.join("input.png")).unwrap();
        assert!(unmet_media_targets(&workflow, &supplied, Some(&root)).is_empty());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn media_workflows_without_writable_prompts_are_runnable() {
        let workflow = parse_value("图像编辑/cat.json", &workflow_with_media_only()).unwrap();
        assert!(workflow.requires_media);
        assert!(workflow.primary_prompt().is_none());
        assert!(workflow.runnable);
        assert!(workflow.run_note.as_deref().unwrap_or("").contains("提示词"));
    }

    #[test]
    fn structured_prompts_run_with_defaults_but_are_not_rewritten() {
        let mut structured = sample_workflow();
        structured["nodes"][2]["widgets_values"] = json!(["{\"summary\":{\"caption\":\"cat\"}}"]);
        let workflow = parse_value("文生图/structured.json", &structured).unwrap();
        assert!(workflow.primary_prompt().unwrap().structured);
        assert!(workflow.runnable);
        assert!(workflow.run_note.as_deref().unwrap_or("").contains("结构化"));
    }

    #[test]
    fn patches_api_graph_and_rejects_ui_graph() {
        let workflow = parse_value("文生图/cat.json", &sample_workflow()).unwrap();
        let mut graph = json!({
            "3": {"class_type": "CLIPTextEncode", "inputs": {"text": "old", "clip": ["1", 0]}},
            "4": {"class_type": "CLIPTextEncode", "inputs": {"text": "old negative"}}
        });
        prepare_graph(
            &mut graph,
            &workflow,
            Some("new prompt"),
            Some("new negative"),
        )
        .unwrap();
        assert_eq!(graph["3"]["inputs"]["text"], "new prompt");
        assert_eq!(graph["4"]["inputs"]["text"], "new negative");

        let mut ui = sample_workflow();
        assert!(prepare_graph(&mut ui, &workflow, Some("x"), None).is_err());
    }

    #[test]
    fn exposes_active_resolution_targets() {
        let workflow = parse_value("文生图/res.json", &workflow_with_resolution()).unwrap();
        assert_eq!(workflow.resolution_targets.len(), 3);
        let latent = workflow
            .resolution_targets
            .iter()
            .find(|target| target.kind == "latent")
            .unwrap();
        assert_eq!(latent.current_width, Some(888));
        assert_eq!(latent.current_height, Some(1336));
        let ratio = workflow
            .resolution_targets
            .iter()
            .find(|target| target.kind == "ratio")
            .unwrap();
        assert_eq!(
            ratio.current_ratio.as_deref(),
            Some("9:16 (Portrait Widescreen)")
        );
        assert_eq!(ratio.current_megapixels, Some(1.5));
        assert_eq!(ratio.multiple, 32);
        let output = workflow
            .resolution_targets
            .iter()
            .find(|target| target.kind == "output")
            .unwrap();
        assert_eq!(output.current_megapixels, Some(1.0));
    }

    #[test]
    fn ignores_bypassed_resolution_nodes() {
        let mut value = workflow_with_resolution();
        value["nodes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|node| node["id"] == 7)
            .unwrap()["mode"] = json!(4);
        let workflow = parse_value("文生图/res.json", &value).unwrap();
        assert!(!workflow
            .resolution_targets
            .iter()
            .any(|target| target.kind == "ratio"));
    }

    #[test]
    fn computes_resolution_size_like_comfy_selector() {
        assert_eq!(
            resolution_size("9:16 (Portrait Widescreen)", 1.5, 32),
            Some((928, 1664))
        );
        assert_eq!(resolution_size("1:1", 1.0, 8), Some((1024, 1024)));
        assert!(resolution_size("bad ratio", 1.0, 8).is_none());
    }

    #[test]
    fn patches_resolution_graph() {
        let workflow = parse_value("文生图/res.json", &workflow_with_resolution()).unwrap();
        let mut graph = json!({
            "1": {
                "class_type": "EmptyLatentImage",
                "inputs": {"width": 888, "height": 1336, "batch_size": 1}
            },
            "7": {
                "class_type": "ResolutionSelector",
                "inputs": {
                    "aspect_ratio": "9:16 (Portrait Widescreen)",
                    "megapixels": 1.5,
                    "multiple": 32,
                    "preview": ""
                }
            },
            "8": {
                "class_type": "ImageScaleToTotalPixels",
                "inputs": {
                    "image": ["6", 0],
                    "upscale_method": "lanczos",
                    "megapixels": 1.0,
                    "resolution_steps": 8
                }
            }
        });
        let patch = patch_resolution_graph(
            &mut graph,
            &workflow,
            &ResolutionRequest {
                aspect_ratio: "16:9".into(),
                megapixels: 2.0,
            },
        )
        .unwrap();
        assert_eq!(patch.width, 1920);
        assert_eq!(patch.height, 1088);
        assert_eq!(patch.multiple, 32);
        assert_eq!(graph["1"]["inputs"]["width"], 1920);
        assert_eq!(graph["1"]["inputs"]["height"], 1088);
        assert_eq!(graph["7"]["inputs"]["aspect_ratio"], "16:9 (Widescreen)");
        assert_eq!(graph["7"]["inputs"]["megapixels"], 2.0);
        assert_eq!(graph["8"]["inputs"]["megapixels"], 1.0);
    }

    #[test]
    fn patches_output_pixels_when_workflow_has_no_primary_resolution_node() {
        let workflow =
            parse_value("图像编辑/scale.json", &workflow_with_output_resolution_only()).unwrap();
        assert_eq!(workflow.resolution_targets.len(), 1);
        assert_eq!(workflow.resolution_targets[0].kind, "output");
        let mut graph = json!({
            "1": {
                "class_type": "ImageScaleToTotalPixels",
                "inputs": {
                    "image": ["6", 0],
                    "upscale_method": "lanczos",
                    "megapixels": 1.0,
                    "resolution_steps": 8
                }
            }
        });
        patch_resolution_graph(
            &mut graph,
            &workflow,
            &ResolutionRequest {
                aspect_ratio: "16:9".into(),
                megapixels: 2.0,
            },
        )
        .unwrap();
        assert_eq!(graph["1"]["inputs"]["megapixels"], 2.0);
    }

    #[test]
    fn rejects_resolution_when_workflow_has_no_targets() {
        let value = json!({
            "nodes": [{"id": 1, "type": "SaveImage", "widgets_values": ["out"]}],
            "links": []
        });
        let workflow = parse_value("工具/plain.json", &value).unwrap();
        assert!(workflow.resolution_targets.is_empty());
        let mut graph = json!({});
        assert!(patch_resolution_graph(
            &mut graph,
            &workflow,
            &ResolutionRequest {
                aspect_ratio: "1:1".into(),
                megapixels: 1.0,
            },
        )
        .is_err());
    }

    #[test]
    fn parses_resolution_arguments() {
        let request = parse_resolution_request(&json!({
            "aspect_ratio": "9:16",
            "megapixels": 1.5
        }))
        .unwrap()
        .unwrap();
        assert_eq!(request.aspect_ratio, "9:16");
        assert_eq!(request.megapixels, 1.5);
        assert!(parse_resolution_request(&json!({"aspect_ratio": "9:16"})).is_err());
        assert!(parse_resolution_request(&json!({})).unwrap().is_none());
    }

    #[test]
    fn prepares_media_only_graph_without_prompt() {
        let workflow = parse_value("图像编辑/cat.json", &workflow_with_media_only()).unwrap();
        let mut graph = json!({
            "6": {"class_type": "LoadImage", "inputs": {"image": "old.png"}},
            "5": {
                "class_type": "SaveImage",
                "inputs": {"images": ["6", 0], "filename_prefix": "image/%date:hhmmss%"}
            }
        });
        let patch = prepare_graph(&mut graph, &workflow, None, None).unwrap();
        assert!(!patch.prompt_applied);
        assert!(patch.prompt_note.unwrap().contains("提示词"));
        assert_eq!(graph["5"]["inputs"]["filename_prefix"], "Aico/cat");
    }

    #[test]
    fn rejects_prompt_rewrite_for_structured_workflow() {
        let mut structured = sample_workflow();
        structured["nodes"][2]["widgets_values"] = json!(["{\"summary\":{\"caption\":\"cat\"}}"]);
        let workflow = parse_value("文生图/structured.json", &structured).unwrap();
        let mut graph = json!({
            "3": {"class_type": "CLIPTextEncode", "inputs": {"text": "old"}}
        });
        assert!(prepare_graph(&mut graph, &workflow, Some("new prompt"), None).is_err());
        let patch = prepare_graph(&mut graph, &workflow, None, None).unwrap();
        assert!(!patch.prompt_applied);
        assert_eq!(graph["3"]["inputs"]["text"], "old");
    }

    #[test]
    fn patches_media_graph_with_staged_files() {
        let workflow = parse_value("图像编辑/cat.json", &workflow_with_media()).unwrap();
        let target = workflow.media_targets[0].clone();
        let mut graph = json!({
            "6": {"class_type": "LoadImage", "inputs": {"image": "old.png"}},
            "3": {"class_type": "CLIPTextEncode", "inputs": {"text": "old"}}
        });
        patch_media_graph(
            &mut graph,
            &[(target, "aico-abc123.png".to_string())],
        )
        .unwrap();
        assert_eq!(graph["6"]["inputs"]["image"], "aico-abc123.png");
    }

    #[test]
    fn stages_media_into_comfy_input_with_safe_name() {
        let root =
            std::env::temp_dir().join(format!("aico-media-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let source = root.join("source image.png");
        fs::write(&source, b"fake-image").unwrap();
        let attachment = crate::models::Attachment {
            id: "abc-123".into(),
            name: "source image.png".into(),
            mime: "image/png".into(),
            kind: "image".into(),
            size: 10,
            width: None,
            height: None,
            path: source.to_string_lossy().to_string(),
            thumb_path: None,
            created_at: 0,
            missing: false,
        };
        let input_dir = root.join("input");
        let staged = stage_media_file(&input_dir, &attachment).unwrap();
        assert_eq!(staged, "aico-abc-123.png");
        assert_eq!(
            fs::read(input_dir.join(&staged)).unwrap(),
            b"fake-image"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn sanitizes_unsafe_save_prefixes_but_keeps_safe_ones() {
        let workflow = parse_value("文生图/cat.json", &sample_workflow()).unwrap();
        let mut graph = json!({
            "3": {"class_type": "CLIPTextEncode", "inputs": {"text": "old"}},
            "4": {"class_type": "CLIPTextEncode", "inputs": {"text": "old negative"}},
            "732": {
                "class_type": "SaveImage",
                "inputs": {"filename_prefix": "image/%date:yyyy-MM-dd%/Krea2-%date:hhmmss%"}
            },
            "999": {
                "class_type": "VHS_VideoCombine",
                "inputs": {"filename_prefix": "AnimateDiff"}
            }
        });
        prepare_graph(&mut graph, &workflow, Some("new prompt"), None).unwrap();
        assert_eq!(graph["732"]["inputs"]["filename_prefix"], "Aico/cat");
        assert_eq!(graph["999"]["inputs"]["filename_prefix"], "AnimateDiff");
    }

    #[test]
    fn finds_workflow_by_full_name_or_stem() {
        let workflow = parse_value("文生图/cat.json", &sample_workflow()).unwrap();
        let list = vec![workflow];
        assert_eq!(
            find(&list, "文生图/cat.json").unwrap().filename,
            "文生图/cat.json"
        );
        assert_eq!(find(&list, "cat").unwrap().filename, "文生图/cat.json");
        assert!(find(&list, "dog").is_err());
    }

    #[test]
    fn patches_sampler_and_noise_seeds() {
        let mut graph = json!({
            "1": {"class_type": "KSampler", "inputs": {"seed": 42, "steps": 20}},
            "2": {"class_type": "RandomNoise", "inputs": {"noise_seed": 7}},
            "3": {"class_type": "SaveImage", "inputs": {}}
        });
        assert_eq!(patch_seed(&mut graph, Some(1234)), Some(1234));
        assert_eq!(graph["1"]["inputs"]["seed"], 1234);
        assert_eq!(graph["2"]["inputs"]["noise_seed"], 1234);
        assert_eq!(patch_seed(&mut graph, Some(5)), Some(5));
        assert_eq!(graph["1"]["inputs"]["seed"], 5);
        let mut no_seed = json!({"1": {"inputs": {"steps": 20}}});
        assert!(patch_seed(&mut no_seed, Some(1)).is_none());
    }

    #[test]
    fn picks_best_runnable_workflow_by_kind() {
        let image = parse_value("文生图/cat.json", &sample_workflow()).unwrap();
        let upscale = parse_value("图像放大/up.json", &workflow_with_media()).unwrap();
        let list = vec![image, upscale];
        assert_eq!(
            best_for_kind("放大这张图", &list, "upscale")
                .unwrap()
                .filename,
            "图像放大/up.json"
        );
        assert!(best_for_kind("放大这张图", &list, "video").is_none());
    }

    #[test]
    fn exposes_sampler_and_batch_parameters() {
        let workflow = parse_value("文生图/cat.json", &sample_workflow()).unwrap();
        let sampler = workflow.sampler_targets.first().expect("sampler");
        assert_eq!(sampler.steps, Some(8));
        assert_eq!(sampler.cfg, Some(1.0));
        assert_eq!(
            workflow.batch_targets.first().map(|item| item.current),
            Some(1)
        );
        let mut graph = json!({
            "1": {"class_type": "EmptyLatentImage", "inputs": {"width": 888, "height": 1336, "batch_size": 1}},
            "2": {"class_type": "KSampler", "inputs": {"steps": 20, "cfg": 7.0, "seed": 1}}
        });
        let (steps, cfg) = patch_sampler_params(&mut graph, Some(30), Some(4.5));
        assert!(steps && cfg);
        assert_eq!(graph["2"]["inputs"]["steps"], 30);
        assert_eq!(graph["2"]["inputs"]["cfg"], 4.5);
        assert!(patch_batch(&mut graph, &workflow, Some(4)));
        assert_eq!(graph["1"]["inputs"]["batch_size"], 4);
    }

    #[test]
    fn humanizes_workflow_errors() {
        assert!(humanize_workflow_error(
            "{\"error\":\"Prompt outputs failed validation\",\"details\":\"Value not in list\"}"
        )
        .contains("模型"));
        assert!(humanize_workflow_error("CUDA out of memory").contains("显存"));
        assert!(humanize_workflow_error("value_bigger_than_max seed").contains("种子"));
    }

    #[test]
    fn detects_custom_text_encoders() {
        let value = json!({
            "nodes": [
                {"id": 1, "type": "EmptyLatentImage", "widgets_values": [512, 512, 1]},
                {
                    "id": 2,
                    "type": "KSampler",
                    "inputs": [
                        {"name": "positive", "link": 10},
                        {"name": "negative", "link": 11},
                        {"name": "latent_image", "link": 12}
                    ],
                    "widgets_values": [42, "randomize", 8, 1, "euler", "normal", 1]
                },
                {
                    "id": 3,
                    "type": "TextEncodeKrea2OstrisEdit",
                    "inputs": [{"name": "prompt", "link": null}],
                    "widgets_values": ["a cat"]
                },
                {
                    "id": 4,
                    "type": "TextEncodeQwenImage21",
                    "inputs": [{"name": "prompt", "link": null}],
                    "widgets_values": ["a dog"]
                },
                {"id": 5, "type": "SaveImage", "widgets_values": ["out"]}
            ],
            "links": [
                [10, 3, 0, 2, 1, "CONDITIONING"],
                [11, 4, 0, 2, 2, "CONDITIONING"],
                [12, 1, 0, 2, 3, "LATENT"]
            ]
        });
        let workflow = parse_value("图像编辑/text.json", &value).unwrap();
        let primary = workflow.primary_prompt().expect("primary prompt");
        assert_eq!(primary.node_id, "3");
        assert_eq!(primary.input_name, "prompt");
        assert_eq!(workflow.negative_prompt().unwrap().node_id, "4");
    }

    #[test]
    fn follows_linked_prompt_to_text_node() {
        let value = json!({
            "nodes": [
                {"id": 1, "type": "EmptyLatentImage", "widgets_values": [512, 512, 1]},
                {
                    "id": 2,
                    "type": "KSampler",
                    "inputs": [
                        {"name": "positive", "link": 10},
                        {"name": "negative", "link": 11},
                        {"name": "latent_image", "link": 12}
                    ],
                    "widgets_values": [42, "randomize", 8, 1, "euler", "normal", 1]
                },
                {
                    "id": 3,
                    "type": "TextEncodeQwenImageEditPlus",
                    "inputs": [{"name": "prompt", "link": 13}],
                    "widgets_values": [""]
                },
                {
                    "id": 4,
                    "type": "CLIPTextEncode",
                    "inputs": [{"name": "text", "link": null}],
                    "widgets_values": ["bad"]
                },
                {"id": 6, "type": "AUSBOSS_NODES_Text", "inputs": [{"name": "text", "link": null}], "widgets_values": ["edit this"]},
                {"id": 5, "type": "SaveImage", "widgets_values": ["out"]}
            ],
            "links": [
                [10, 3, 0, 2, 1, "CONDITIONING"],
                [11, 4, 0, 2, 2, "CONDITIONING"],
                [12, 1, 0, 2, 3, "LATENT"],
                [13, 6, 0, 3, 0, "STRING"]
            ]
        });
        let workflow = parse_value("图像编辑/linked.json", &value).unwrap();
        let primary = workflow.primary_prompt().expect("primary prompt");
        assert_eq!(primary.node_id, "6");
        assert_eq!(primary.input_name, "text");
    }

    #[test]
    fn detects_unlinked_edit_loader() {
        let mut value = sample_workflow();
        value["nodes"].as_array_mut().unwrap().push(json!({
            "id": 6,
            "type": "LoadImage",
            "widgets_values": ["input.png", "image"],
            "inputs": [
                {"name": "image", "link": null, "widget": {"name": "image"}},
                {"name": "upload", "link": null}
            ]
        }));
        let workflow = parse_value("图像编辑/unlinked.json", &value).unwrap();
        let target = workflow
            .media_targets
            .iter()
            .find(|item| item.node_id == "6")
            .expect("unlinked edit loader");
        assert_eq!(target.kind, "image");
        assert_eq!(target.current, "input.png");
    }

    #[test]
    fn detects_custom_object_widget_loader() {
        let mut value = sample_workflow();
        value["nodes"].as_array_mut().unwrap().push(json!({
            "id": 7,
            "type": "AUSBOSS_NODES_ImageCropRotatePad",
            "widgets_values": {"image": "photo.jpg"},
            "inputs": [
                {"name": "image", "link": null, "widget": {"name": "image"}},
                {"name": "upload", "link": null}
            ]
        }));
        let workflow = parse_value("图像放大/custom.json", &value).unwrap();
        let target = workflow
            .media_targets
            .iter()
            .find(|item| item.node_id == "7")
            .expect("custom loader");
        assert_eq!(target.kind, "image");
        assert_eq!(target.current, "photo.jpg");
    }

    #[test]
    fn catalog_mentions_runnable_and_media_requirements() {
        let workflow = parse_value("文生图/cat.json", &sample_workflow()).unwrap();
        let media = parse_value("图像编辑/cat.json", &workflow_with_media()).unwrap();
        let hint = catalog_hint("用工作流改图", &[workflow, media]);
        assert!(hint.contains("可运行"));
        assert!(hint.contains("需素材"));
        assert!(hint.contains("media"));
        assert!(hint.contains("#3 CLIPTextEncode"));
        assert!(hint.contains("文生图/cat.json"));
    }

}
