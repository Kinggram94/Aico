use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::future::join_all;
use reqwest::header::HeaderMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::llm::http;
use crate::models::{now_ms, ProviderConfig, ProviderDraft, ProviderTestResult};
use crate::settings::SettingsStore;
use crate::state::AppState;

const PRESET_ID: &str = "free-api";
const CACHE_TTL_MS: i64 = 10 * 60 * 1000;
const DEFAULT_MODEL: &str = "kilo-auto/free";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FreeModel {
    pub source: String,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub context_window: Option<u32>,
    pub max_output_tokens: Option<u32>,
    pub supports_images: bool,
    pub supports_tools: bool,
    pub may_log_prompts: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FreeSource {
    pub id: String,
    pub name: String,
    pub description: String,
    pub models: Vec<FreeModel>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FreeCatalog {
    pub sources: Vec<FreeSource>,
    pub fetched_at: i64,
    pub stale: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FreePin {
    pub source: String,
    pub model: String,
    pub name: String,
    pub context_window: Option<u32>,
    pub max_output_tokens: Option<u32>,
    pub supports_images: bool,
    pub supports_tools: bool,
    pub may_log_prompts: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct FreeSettings {
    version: u32,
    initialized: bool,
    pins: Vec<FreePin>,
}

impl Default for FreeSettings {
    fn default() -> Self {
        Self {
            version: 1,
            initialized: false,
            pins: Vec::new(),
        }
    }
}

struct SourceDef {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    base_url: &'static str,
    format: &'static str,
}

static SOURCES: [SourceDef; 2] = [
    SourceDef {
        id: "kilo",
        name: "Kilo 公共免费池",
        description: "公开网关中标记为 isFree 的模型，无需账号或 API Key。",
        base_url: "https://api.kilo.ai/api/gateway",
        format: "kilo",
    },
    SourceDef {
        id: "pollinations",
        name: "Pollinations 匿名",
        description: "公开匿名模型，无需账号或 API Key；可用性由上游限流策略决定。",
        base_url: "https://text.pollinations.ai",
        format: "pollinations",
    },
];

fn source_def(id: &str) -> Option<&'static SourceDef> {
    SOURCES.iter().find(|item| item.id == id)
}

fn cache_path(data_dir: &Path) -> PathBuf {
    data_dir.join("free-api").join("cache.json")
}

fn legacy_cache_path(data_dir: &Path) -> PathBuf {
    data_dir.join("plugins").join("free-models.json")
}

fn read_cache(data_dir: &Path) -> Option<FreeCatalog> {
    let path = if cache_path(data_dir).exists() {
        cache_path(data_dir)
    } else {
        legacy_cache_path(data_dir)
    };
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn write_cache(data_dir: &Path, catalog: &FreeCatalog) -> AppResult<()> {
    let path = cache_path(data_dir);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string(catalog)
        .map_err(|error| AppError::msg(format!("序列化免费模型清单失败：{error}")))?;
    fs::write(path, json)?;
    Ok(())
}

pub async fn catalog(state: &AppState, refresh: bool) -> AppResult<FreeCatalog> {
    let data_dir = &state.inner.data_dir;
    if !refresh {
        if let Some(cache) = read_cache(data_dir) {
            if now_ms() - cache.fetched_at < CACHE_TTL_MS {
                return Ok(FreeCatalog {
                    stale: false,
                    ..cache
                });
            }
        }
    }

    let client = http::build_client(&state.inner.settings.public().network)?;
    let results = join_all(SOURCES.iter().map(|def| {
        let client = client.clone();
        async move {
            let result = tokio::time::timeout(
                Duration::from_secs(30),
                fetch_source(&client, def),
            )
            .await;
            (def, result)
        }
    }))
    .await;

    let mut sources = Vec::new();
    let mut failures: HashMap<String, String> = HashMap::new();
    let mut any_success = false;

    for (def, result) in results {
        let error = match result {
            Ok(Ok(models)) if !models.is_empty() => {
                any_success = true;
                sources.push(FreeSource {
                    id: def.id.into(),
                    name: def.name.into(),
                    description: def.description.into(),
                    models,
                    error: None,
                });
                continue;
            }
            Ok(Ok(_)) => "上游没有返回免费模型".to_string(),
            Ok(Err(error)) => error.to_string(),
            Err(_) => "请求超时（30 秒）".to_string(),
        };
        failures.insert(def.id.into(), error.clone());
        sources.push(FreeSource {
            id: def.id.into(),
            name: def.name.into(),
            description: def.description.into(),
            models: Vec::new(),
            error: Some(error),
        });
    }

    if !any_success {
        if let Some(mut cached) = read_cache(data_dir) {
            cached.stale = true;
            for source in &mut cached.sources {
                if let Some(error) = failures.get(&source.id) {
                    source.error = Some(error.clone());
                }
            }
            return Ok(cached);
        }
    }

    let catalog = FreeCatalog {
        sources,
        fetched_at: now_ms(),
        stale: false,
    };
    if let Err(error) = write_cache(data_dir, &catalog) {
        eprintln!("免费模型清单缓存写入失败：{error}");
    }
    Ok(catalog)
}

async fn fetch_source(client: &reqwest::Client, def: &SourceDef) -> AppResult<Vec<FreeModel>> {
    let url = http::endpoint(def.base_url, "/models")?;
    let value = http::send_get_json(client, &url, HeaderMap::new()).await?;
    let models = match def.id {
        "kilo" => parse_kilo(&value),
        "pollinations" => parse_pollinations(&value),
        _ => Vec::new(),
    };
    Ok(models)
}

pub(crate) fn parse_kilo(value: &Value) -> Vec<FreeModel> {
    let Some(items) = value.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter(|item| item.get("isFree").and_then(Value::as_bool) == Some(true))
        .filter_map(|item| {
            let id = item.get("id").and_then(Value::as_str)?.trim();
            if id.is_empty() {
                return None;
            }
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(id)
                .trim()
                .to_string();
            let description = item
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let context_window = item
                .get("context_length")
                .and_then(Value::as_u64)
                .or_else(|| {
                    item.pointer("/top_provider/context_length")
                        .and_then(Value::as_u64)
                })
                .and_then(|value| u32::try_from(value).ok());
            let max_output_tokens = item
                .pointer("/top_provider/max_completion_tokens")
                .and_then(Value::as_u64)
                .and_then(|value| u32::try_from(value).ok());
            let modalities = item
                .pointer("/architecture/input_modalities")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let supports_images = modalities
                .iter()
                .any(|item| item == "image" || item == "video");
            let supports_tools = item
                .get("supported_parameters")
                .and_then(Value::as_array)
                .map(|items| items.iter().any(|item| item.as_str() == Some("tools")))
                .unwrap_or(false);
            let may_log_prompts = item
                .get("mayTrainOnYourPrompts")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            Some(FreeModel {
                source: "kilo".into(),
                id: id.to_string(),
                name,
                description: http::truncate(&description, 360),
                context_window,
                max_output_tokens,
                supports_images,
                supports_tools,
                may_log_prompts,
            })
        })
        .collect()
}

pub(crate) fn parse_pollinations(value: &Value) -> Vec<FreeModel> {
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter(|item| {
            matches!(
                item.get("tier").and_then(Value::as_str),
                None | Some("anonymous")
            )
        })
        .filter_map(|item| {
            let id = item
                .get("name")
                .and_then(Value::as_str)
                .or_else(|| item.get("id").and_then(Value::as_str))?
                .trim();
            if id.is_empty() {
                return None;
            }
            let description = item
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let modalities = item
                .get("input_modalities")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let supports_images = item.get("vision").and_then(Value::as_bool).unwrap_or(false)
                || modalities.iter().any(|item| item == "image");
            let supports_tools = item
                .get("tools")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            Some(FreeModel {
                source: "pollinations".into(),
                id: id.to_string(),
                name: id.to_string(),
                description: http::truncate(&description, 360),
                context_window: None,
                max_output_tokens: None,
                supports_images,
                supports_tools,
                may_log_prompts: false,
            })
        })
        .collect()
}

fn default_pin() -> FreePin {
    FreePin {
        source: "kilo".into(),
        model: DEFAULT_MODEL.into(),
        name: "Auto Free".into(),
        context_window: Some(256_000),
        max_output_tokens: Some(32_768),
        supports_images: false,
        supports_tools: true,
        may_log_prompts: true,
    }
}

fn pin_from_model(model: &FreeModel) -> FreePin {
    FreePin {
        source: model.source.clone(),
        model: model.id.clone(),
        name: model.name.clone(),
        context_window: model.context_window,
        max_output_tokens: model.max_output_tokens,
        supports_images: model.supports_images,
        supports_tools: model.supports_tools,
        may_log_prompts: model.may_log_prompts,
    }
}

fn provider_id(source: &str, model: &str) -> String {
    format!("{PRESET_ID}:{source}:{model}")
}

fn provider_name(pin: &FreePin) -> String {
    let name = pin.name.trim();
    if name.is_empty() {
        format!("免费API · {}", pin.model)
    } else {
        format!("免费API · {name}")
    }
}

fn provider_draft(pin: &FreePin) -> AppResult<ProviderDraft> {
    let def = source_def(&pin.source)
        .ok_or_else(|| AppError::msg(format!("未知的免费模型来源：{}", pin.source)))?;
    Ok(ProviderDraft {
        id: Some(provider_id(&pin.source, &pin.model)),
        name: provider_name(pin),
        kind: "online".into(),
        base_url: def.base_url.into(),
        request_format: def.format.into(),
        model: pin.model.clone(),
        api_key: None,
        clear_api_key: Some(true),
        context_window: pin.context_window,
        max_output_tokens: pin.max_output_tokens,
        temperature: None,
        reasoning_effort: Some("auto".into()),
        supports_images: Some(pin.supports_images),
        pricing: Default::default(),
        preset_id: Some(PRESET_ID.into()),
    })
}

fn provider_config(pin: &FreePin) -> AppResult<ProviderConfig> {
    let def = source_def(&pin.source)
        .ok_or_else(|| AppError::msg(format!("未知的免费模型来源：{}", pin.source)))?;
    let now = now_ms();
    Ok(ProviderConfig {
        id: provider_id(&pin.source, &pin.model),
        name: provider_name(pin),
        kind: "online".into(),
        base_url: def.base_url.into(),
        request_format: def.format.into(),
        model: pin.model.clone(),
        api_key: String::new(),
        context_window: pin.context_window,
        max_output_tokens: pin.max_output_tokens,
        temperature: None,
        reasoning_effort: "auto".into(),
        supports_images: Some(pin.supports_images),
        preset_id: Some(PRESET_ID.into()),
        created_at: now,
        pricing: Default::default(),
        updated_at: now,
    })
}

fn settings_path(data_dir: &Path) -> PathBuf {
    data_dir.join("free-api.json")
}

fn legacy_settings_path(data_dir: &Path) -> PathBuf {
    data_dir.join("plugins").join("plugins.json")
}

fn read_settings(data_dir: &Path) -> FreeSettings {
    if let Ok(raw) = fs::read_to_string(settings_path(data_dir)) {
        if let Ok(settings) = serde_json::from_str(&raw) {
            return settings;
        }
    }
    read_legacy_settings(data_dir).unwrap_or_default()
}

fn read_legacy_settings(data_dir: &Path) -> Option<FreeSettings> {
    let raw = fs::read_to_string(legacy_settings_path(data_dir)).ok()?;
    let value: Value = serde_json::from_str(&raw).ok()?;
    serde_json::from_value(value.get("free-api")?.get("settings")?.clone()).ok()
}

fn write_settings(data_dir: &Path, settings: &FreeSettings) -> AppResult<()> {
    let json = serde_json::to_string_pretty(settings)
        .map_err(|error| AppError::msg(format!("序列化免费API设置失败：{error}")))?;
    fs::write(settings_path(data_dir), json)?;
    Ok(())
}

fn ensure_provider(settings: &SettingsStore, pin: &FreePin) -> AppResult<()> {
    settings.upsert_provider(provider_draft(pin)?)?;
    Ok(())
}

pub fn pins(state: &AppState) -> Vec<FreePin> {
    read_settings(&state.inner.data_dir).pins
}

pub fn restore(state: &AppState) {
    let mut settings = read_settings(&state.inner.data_dir);
    let first_run = !settings_path(&state.inner.data_dir).exists();
    let needs_write = first_run || !settings.initialized;
    if !settings.initialized {
        settings.initialized = true;
        settings.version = 1;
        if settings.pins.is_empty() {
            settings.pins.push(default_pin());
        }
    }
    if needs_write {
        if let Err(error) = write_settings(&state.inner.data_dir, &settings) {
            eprintln!("免费API设置写入失败：{error}");
        }
    }
    for pin in &settings.pins {
        if let Err(error) = ensure_provider(&state.inner.settings, pin) {
            eprintln!("免费API Provider 恢复失败：{error}");
        }
    }
}

pub async fn set_pin(
    state: &AppState,
    source: &str,
    model_id: &str,
    pinned: bool,
) -> AppResult<Vec<FreePin>> {
    let source = source.trim();
    let model_id = model_id.trim();
    if source.is_empty() || model_id.is_empty() {
        return Err(AppError::msg("缺少模型来源或模型名称"));
    }
    if source_def(source).is_none() {
        return Err(AppError::msg(format!("未知的免费模型来源：{source}")));
    }

    let mut settings = read_settings(&state.inner.data_dir);
    if !settings.initialized {
        settings.initialized = true;
        settings.version = 1;
    }

    if pinned {
        let model = find_model(state, source, model_id).await?;
        let pin = pin_from_model(&model);
        if !settings
            .pins
            .iter()
            .any(|item| item.source == pin.source && item.model == pin.model)
        {
            settings.pins.push(pin.clone());
        }
        write_settings(&state.inner.data_dir, &settings)?;
        ensure_provider(&state.inner.settings, &pin)?;
    } else {
        settings
            .pins
            .retain(|item| !(item.source == source && item.model == model_id));
        write_settings(&state.inner.data_dir, &settings)?;
        state.inner.settings.delete_provider(&provider_id(source, model_id))?;
    }
    Ok(settings.pins)
}

pub async fn test_model(
    state: &AppState,
    source: &str,
    model_id: &str,
) -> AppResult<ProviderTestResult> {
    let model = find_model(state, source.trim(), model_id.trim()).await?;
    let provider = provider_config(&pin_from_model(&model))?;
    crate::llm::providers::test_chat(provider, state.inner.settings.public().network).await
}

async fn find_model(state: &AppState, source: &str, model_id: &str) -> AppResult<FreeModel> {
    if let Some(cache) = read_cache(&state.inner.data_dir) {
        if let Some(model) = find_in_catalog(&cache, source, model_id) {
            return Ok(model);
        }
    }
    let catalog = catalog(state, true).await?;
    find_in_catalog(&catalog, source, model_id)
        .ok_or_else(|| AppError::msg("上游清单里找不到这个模型，请刷新后重试"))
}

fn find_in_catalog(catalog: &FreeCatalog, source: &str, model_id: &str) -> Option<FreeModel> {
    catalog
        .sources
        .iter()
        .find(|item| item.id == source)?
        .models
        .iter()
        .find(|item| item.id == model_id)
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kilo_catalog_keeps_only_free_models() {
        let value = serde_json::json!({
            "data": [
                {
                    "id": "kilo-auto/free",
                    "name": "Auto Free",
                    "description": "free route",
                    "context_length": 256000,
                    "top_provider": { "max_completion_tokens": 32768 },
                    "architecture": { "input_modalities": ["text", "image"] },
                    "supported_parameters": ["tools", "temperature"],
                    "isFree": true,
                    "mayTrainOnYourPrompts": true
                },
                { "id": "paid/model", "name": "Paid", "isFree": false }
            ]
        });
        let models = parse_kilo(&value);
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "kilo-auto/free");
        assert_eq!(models[0].context_window, Some(256000));
        assert_eq!(models[0].max_output_tokens, Some(32768));
        assert!(models[0].supports_images);
        assert!(models[0].supports_tools);
        assert!(models[0].may_log_prompts);
    }

    #[test]
    fn pollinations_catalog_keeps_only_anonymous_models() {
        let value = serde_json::json!([
            {
                "name": "openai-fast",
                "description": "anonymous",
                "tier": "anonymous",
                "tools": true,
                "vision": false,
                "input_modalities": ["text"]
            },
            { "name": "paid-model", "tier": "flower" }
        ]);
        let models = parse_pollinations(&value);
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "openai-fast");
        assert!(models[0].supports_tools);
        assert!(!models[0].supports_images);
    }

    #[test]
    fn pin_builds_managed_provider() {
        let draft = provider_draft(&default_pin()).unwrap();
        assert_eq!(draft.id.as_deref(), Some("free-api:kilo:kilo-auto/free"));
        assert_eq!(draft.name, "免费API · Auto Free");
        assert_eq!(draft.request_format, "kilo");
        assert_eq!(draft.base_url, "https://api.kilo.ai/api/gateway");
        assert!(draft.clear_api_key.unwrap());
        assert_eq!(draft.preset_id.as_deref(), Some("free-api"));
    }

    #[test]
    fn settings_defaults_are_explicit() {
        let settings = FreeSettings::default();
        assert_eq!(settings.version, 1);
        assert!(!settings.initialized);
        assert!(settings.pins.is_empty());
    }

    #[test]
    fn migrates_legacy_plugin_pins() {
        let dir = std::env::temp_dir().join(format!(
            "aico-free-api-test-{}-{}",
            std::process::id(),
            now_ms()
        ));
        fs::create_dir_all(dir.join("plugins")).unwrap();
        fs::write(
            dir.join("plugins").join("plugins.json"),
            serde_json::json!({
                "free-api": {
                    "enabled": false,
                    "settings": {
                        "version": 1,
                        "initialized": true,
                        "pins": [{
                            "source": "kilo",
                            "model": "kilo-auto/free",
                            "name": "Auto Free",
                            "contextWindow": 256000,
                            "maxOutputTokens": 32768,
                            "supportsImages": false,
                            "supportsTools": true,
                            "mayLogPrompts": true
                        }]
                    }
                }
            })
            .to_string(),
        )
        .unwrap();
        let settings = read_settings(&dir);
        assert!(settings.initialized);
        assert_eq!(settings.pins.len(), 1);
        assert_eq!(settings.pins[0].model, "kilo-auto/free");
        fs::remove_dir_all(&dir).ok();
    }
}
