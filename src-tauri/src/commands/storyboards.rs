use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;
use tauri::State;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::llm::types::{ChatMessage, ChatRequest, StreamChunk};
use crate::models::{now_ms, Asset};
use crate::state::AppState;

const MAX_SCRIPT_CHARS: usize = 6000;
const MAX_SHOTS: usize = 40;
const GENERATE_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardGenerateInput {
    pub script_id: String,
    #[serde(default)]
    pub style: String,
    #[serde(default)]
    pub aspect_ratio: String,
    #[serde(default)]
    pub shot_count: Option<u32>,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardShot {
    pub id: String,
    pub index: u32,
    pub scene: String,
    pub shot: String,
    pub camera: String,
    pub duration: f64,
    pub description: String,
    pub prompt: String,
    pub negative: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardContent {
    pub version: u32,
    pub title: String,
    pub script_id: String,
    pub script_name: String,
    pub style: String,
    pub aspect_ratio: String,
    pub mode: String,
    pub shots: Vec<StoryboardShot>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawStoryboard {
    title: Option<String>,
    shots: Vec<RawShot>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawShot {
    scene: String,
    #[serde(alias = "shot_size", alias = "shot_type")]
    shot: String,
    camera: String,
    #[serde(default, deserialize_with = "deserialize_duration")]
    duration: Option<f64>,
    description: String,
    prompt: String,
    negative: String,
}

fn deserialize_duration<'de, D>(deserializer: D) -> Result<Option<f64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum NumberOrString {
        Number(f64),
        String(String),
    }
    let value = Option::<NumberOrString>::deserialize(deserializer)?;
    Ok(value.and_then(|value| match value {
        NumberOrString::Number(value) => Some(value),
        NumberOrString::String(value) => value
            .trim()
            .trim_end_matches('s')
            .trim()
            .parse::<f64>()
            .ok(),
    }))
}

const STORYBOARD_SYSTEM: &str = r#"你是 Aico 的分镜导演和 ComfyUI 提示词工程师。把用户给的剧本拆成可直接生成的镜头表。

只输出一个 JSON 对象，不要 Markdown 代码块，不要解释。格式：
{"title":"分镜标题","shots":[{"scene":"场次与地点","shot":"景别","camera":"运镜","duration":4,"description":"中文画面说明","prompt":"English generation prompt","negative":"English negative prompt"}]}

规则：
- 保持人物身份、服装、场景、关键道具和光线基调在镜头间一致。
- 按叙事顺序覆盖剧本的关键动作，不跳过剧情转折。
- 每个镜头只表达一个画面瞬间或一个连续动作。
- prompt 必须是英文，包含主体、动作、环境、光线、构图/镜头和统一风格；禁止“如图”“上一个镜头”这类指代。
- image 模式写静态画面；video 模式写单镜头连续动作与运镜，duration 2-8 秒。
- negative 用简短英文，没有就填空字符串。
- 镜头数遵循用户要求；未指定时输出 8-12 个镜头。
- 只输出 JSON。"#;

fn normalize_mode(value: Option<&str>) -> &'static str {
    match value.unwrap_or("").trim().to_lowercase().as_str() {
        "video" => "video",
        _ => "image",
    }
}

fn normalize_ratio(value: &str) -> String {
    let value = value.trim();
    if matches!(
        value,
        "1:1" | "2:3" | "3:2" | "3:4" | "4:3" | "9:16" | "16:9" | "21:9"
    ) {
        value.to_string()
    } else {
        "9:16".to_string()
    }
}

fn clip(value: &str, limit: usize) -> String {
    value.trim().chars().take(limit).collect()
}

fn build_user_prompt(
    script: &Asset,
    style: &str,
    aspect_ratio: &str,
    mode: &str,
    shot_count: u32,
    notes: &str,
) -> String {
    let count = if shot_count == 0 {
        "自动（8-12 个）".to_string()
    } else {
        format!("{shot_count} 个")
    };
    format!(
        "剧本名：{}\n画幅：{}\n模式：{}\n镜头数：{}\n视觉风格：{}\n补充要求：{}\n\n剧本正文：\n{}",
        script.name,
        aspect_ratio,
        if mode == "video" { "视频分镜" } else { "图片分镜" },
        count,
        if style.is_empty() { "沿用剧本气质，写实电影感" } else { style },
        if notes.is_empty() { "无" } else { notes },
        script.content.chars().take(MAX_SCRIPT_CHARS).collect::<String>(),
    )
}

fn extract_json(text: &str) -> AppResult<Value> {
    let trimmed = text.trim();
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        if value.is_object() || value.is_array() {
            return Ok(value);
        }
    }
    if let Some(start) = trimmed.find('{') {
        if let Some(end) = trimmed.rfind('}') {
            if end > start {
                if let Ok(value) = serde_json::from_str::<Value>(&trimmed[start..=end]) {
                    return Ok(value);
                }
            }
        }
    }
    if let Some(start) = trimmed.find('[') {
        if let Some(end) = trimmed.rfind(']') {
            if end > start {
                if let Ok(value) = serde_json::from_str::<Value>(&trimmed[start..=end]) {
                    return Ok(value);
                }
            }
        }
    }
    Err(AppError::msg("模型没有返回可解析的分镜 JSON，请重试"))
}

fn normalize_storyboard(
    value: Value,
    script_id: &str,
    script_name: &str,
    mode: &str,
    aspect_ratio: &str,
    style: &str,
) -> AppResult<(String, StoryboardContent)> {
    let raw: RawStoryboard = serde_json::from_value(value)
        .map_err(|error| AppError::msg(format!("分镜 JSON 字段不完整：{error}")))?;
    let mut shots = Vec::new();
    for item in raw.shots.into_iter().take(MAX_SHOTS) {
        let description = clip(&item.description, 600);
        let prompt = if item.prompt.trim().is_empty() {
            description.clone()
        } else {
            clip(&item.prompt, 2000)
        };
        if prompt.is_empty() {
            continue;
        }
        let duration = item
            .duration
            .unwrap_or(if mode == "video" { 4.0 } else { 0.0 })
            .clamp(0.0, 15.0);
        shots.push(StoryboardShot {
            id: Uuid::new_v4().to_string(),
            index: (shots.len() + 1) as u32,
            scene: clip(&item.scene, 120),
            shot: clip(&item.shot, 40),
            camera: clip(&item.camera, 120),
            duration,
            description,
            prompt,
            negative: clip(&item.negative, 800),
        });
    }
    if shots.is_empty() {
        return Err(AppError::msg("模型没有生成有效镜头，请补充剧本或重试"));
    }
    let title = raw
        .title
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| clip(value, 80))
        .unwrap_or_else(|| format!("分镜 · {}", script_name.chars().take(60).collect::<String>()));
    let content = StoryboardContent {
        version: 1,
        title: title.clone(),
        script_id: script_id.to_string(),
        script_name: script_name.to_string(),
        style: style.to_string(),
        aspect_ratio: aspect_ratio.to_string(),
        mode: mode.to_string(),
        shots,
    };
    Ok((title, content))
}

#[tauri::command]
pub async fn generate_storyboard(
    state: State<'_, AppState>,
    input: StoryboardGenerateInput,
) -> AppResult<Asset> {
    generate_storyboard_for_state(&state, input).await
}

pub(crate) async fn generate_storyboard_for_state(
    state: &AppState,
    input: StoryboardGenerateInput,
) -> AppResult<Asset> {
    let script = state
        .inner
        .db
        .get_asset(&input.script_id)?
        .ok_or_else(|| AppError::msg("剧本不存在"))?;
    if script.kind != "script" {
        return Err(AppError::msg("只有剧本资产可以生成分镜"));
    }
    if script.content.trim().is_empty() {
        return Err(AppError::msg("剧本正文为空，无法生成分镜"));
    }
    let provider = state
        .inner
        .settings
        .resolve_provider(None)
        .ok_or_else(|| AppError::msg("还没有可用的模型，请先在设置里配置 Provider"))?;
    if provider.model.trim().is_empty() {
        return Err(AppError::msg("默认 Provider 没有设置模型"));
    }
    let settings = state.inner.settings.public();
    let client = crate::llm::http::build_client(&settings.network)?;
    let style = clip(&input.style, 200);
    let aspect_ratio = normalize_ratio(&input.aspect_ratio);
    let mode = normalize_mode(input.mode.as_deref());
    let shot_count = input.shot_count.unwrap_or(0).min(MAX_SHOTS as u32);
    let notes = clip(&input.notes, 1000);
    let request = ChatRequest {
        model: provider.model.clone(),
        system: STORYBOARD_SYSTEM.to_string(),
        messages: vec![ChatMessage {
            role: "user".into(),
            content: build_user_prompt(
                &script,
                &style,
                &aspect_ratio,
                mode,
                shot_count,
                &notes,
            ),
            images: Vec::new(),
            reasoning: None,
            tool_calls: Vec::new(),
            tool_call_id: None,
            name: None,
        }],
        temperature: Some(0.4),
        max_tokens: provider.max_output_tokens.unwrap_or(4096).clamp(1024, 8192),
        reasoning_effort: "auto".into(),
        tools: Vec::new(),
    };
    let cancel = CancellationToken::new();
    let mut text = String::new();
    let outcome = tokio::time::timeout(
        GENERATE_TIMEOUT,
        crate::llm::stream_chat(
            &client,
            &provider,
            &request,
            &cancel,
            &mut |chunk| {
                if let StreamChunk::Content(content) = chunk {
                    text.push_str(&content);
                }
            },
        ),
    )
    .await;
    match outcome {
        Err(_) => {
            return Err(AppError::msg("分镜生成超时（180 秒），请稍后重试"));
        }
        Ok(Err(error)) => return Err(error),
        Ok(Ok(())) => {}
    }
    if text.trim().is_empty() {
        return Err(AppError::msg("模型没有返回分镜内容"));
    }
    let value = extract_json(&text)?;
    let (title, content) = normalize_storyboard(
        value,
        &script.id,
        &script.name,
        mode,
        &aspect_ratio,
        &style,
    )?;
    let content_json = serde_json::to_string(&content)?;
    let asset = Asset {
        id: Uuid::new_v4().to_string(),
        kind: "storyboard".into(),
        subtype: "other".into(),
        name: title.chars().take(80).collect(),
        content: content_json.clone(),
        path: String::new(),
        thumb_path: None,
        mime: "application/json".into(),
        size: content_json.len() as i64,
        width: None,
        height: None,
        model: provider.model.clone(),
        tags: vec!["storyboard".into(), mode.into()],
        source: "agent".into(),
        created_at: now_ms(),
    };
    state.inner.db.insert_asset(&asset)?;
    if let Some(project_id) = state.inner.db.asset_project_id(&script.id)? {
        state.inner.db.set_asset_project(&asset.id, Some(&project_id))?;
    }
    Ok(asset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn script(content: &str) -> Asset {
        Asset {
            id: "script-1".into(),
            kind: "script".into(),
            subtype: "other".into(),
            name: "雨夜入城".into(),
            content: content.into(),
            path: String::new(),
            thumb_path: None,
            mime: "text/plain".into(),
            size: content.len() as i64,
            width: None,
            height: None,
            model: String::new(),
            tags: Vec::new(),
            source: "user".into(),
            created_at: 0,
        }
    }

    #[test]
    fn extracts_json_from_markdown_fence() {
        let text = "```json\n{\"title\":\"测试\",\"shots\":[]}\n```";
        let value = extract_json(text).unwrap();
        assert_eq!(value["title"], "测试");
    }

    #[test]
    fn normalizes_shots_and_falls_back_to_description() {
        let value = json!({
            "title": "雨夜",
            "shots": [
                {
                    "scene": "第一场 · 城门",
                    "shot": "全景",
                    "camera": "缓慢推近",
                    "duration": 20,
                    "description": "雨夜，主角走进城门。",
                    "prompt": "",
                    "negative": ""
                },
                {
                    "description": "主角抬头看向城楼。",
                    "duration": "5s",
                    "prompt": "A young warrior looking up at a gate tower, rainy night, cinematic"
                },
                {
                    "prompt": "   "
                }
            ]
        });
        let (title, content) = normalize_storyboard(
            value,
            "script-1",
            "雨夜入城",
            "video",
            "9:16",
            "写实电影感",
        )
        .unwrap();
        assert_eq!(title, "雨夜");
        assert_eq!(content.shots.len(), 2);
        assert_eq!(content.shots[0].index, 1);
        assert_eq!(content.shots[0].duration, 15.0);
        assert_eq!(content.shots[0].prompt, "雨夜，主角走进城门。");
        assert_eq!(content.shots[1].index, 2);
        assert_eq!(content.shots[1].duration, 5.0);
        assert_eq!(content.mode, "video");
        assert_eq!(content.aspect_ratio, "9:16");
    }

    #[test]
    fn user_prompt_includes_script_and_defaults() {
        let prompt = build_user_prompt(
            &script("雨夜，主角入城。"),
            "",
            "16:9",
            "image",
            0,
            "",
        );
        assert!(prompt.contains("雨夜，主角入城。"));
        assert!(prompt.contains("16:9"));
        assert!(prompt.contains("自动（8-12 个）"));
        assert!(prompt.contains("写实电影感"));
    }

    #[tokio::test]
    #[ignore = "requires live default provider API key"]
    async fn live_storyboard_generation() {
        use std::collections::HashMap;
        use std::sync::{Arc, Mutex};

        use crate::attachments::AttachmentManager;
        use crate::comfy::{ComfyLocalManager, ComfyMaintenance};
        use crate::connectors::ConnectorManager;
        use crate::db::Db;
        use crate::settings::SettingsStore;
        use crate::state::AppStateInner;

        let source_config = std::env::var("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .expect("LOCALAPPDATA")
            .join("com.aico.desktop")
            .join("config.json");
        assert!(source_config.is_file(), "需要本机已配置 Provider");
        let dir = std::env::temp_dir().join(format!(
            "aico-storyboard-live-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(&source_config, dir.join("config.json")).unwrap();
        let state = AppState {
            inner: Arc::new(AppStateInner {
                data_dir: dir.clone(),
                db: Db::new(dir.join("chat.db")).unwrap(),
                settings: SettingsStore::load(dir.join("config.json")).unwrap(),
                attachments: AttachmentManager::new(&dir).unwrap(),
                connectors: ConnectorManager::new(dir.clone()).unwrap(),
                comfy: ComfyLocalManager::new(),
                comfy_maintenance: ComfyMaintenance::new(),
                jobs: crate::jobs::JobManager::default(),
                runs: Mutex::new(HashMap::new()),
                conversation_runs: Mutex::new(HashMap::new()),
                approvals: Mutex::new(HashMap::new()),
                interjections: Mutex::new(HashMap::new()),
                todos: Mutex::new(HashMap::new()),
            }),
        };
        let script = script(
            "第一场，夜。城门下着雨。年轻剑客背着旧剑走进城门，抬头看见城楼上的红灯笼。\n\
             第二场，客栈。他把剑放在桌上，向掌柜打听失踪的师兄。",
        );
        state.inner.db.insert_asset(&script).unwrap();
        let asset = generate_storyboard_for_state(
            &state,
            StoryboardGenerateInput {
                script_id: script.id.clone(),
                style: "写实电影感，冷色雨夜".into(),
                aspect_ratio: "9:16".into(),
                shot_count: Some(4),
                mode: Some("image".into()),
                notes: "主角穿深色旧袍，佩旧剑".into(),
            },
        )
        .await
        .unwrap();
        assert_eq!(asset.kind, "storyboard");
        let value: Value = serde_json::from_str(&asset.content).unwrap();
        let shots = value["shots"].as_array().unwrap();
        assert!(!shots.is_empty());
        assert!(shots.iter().all(|shot| shot["prompt"]
            .as_str()
            .is_some_and(|prompt| !prompt.trim().is_empty())));
        drop(state);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
