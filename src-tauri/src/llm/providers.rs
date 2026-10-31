use std::time::{Duration, Instant};

use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::llm::http;
use crate::llm::types::{ChatMessage, ChatRequest, StreamChunk};
use crate::models::{
    is_local_format, now_ms, validate_effort, validate_format, NetworkSettings, ProviderConfig,
    ProviderDraft, ProviderTestResult,
};
use crate::settings::SettingsStore;

pub fn resolve_draft(
    settings: &SettingsStore,
    draft: &ProviderDraft,
) -> AppResult<ProviderConfig> {
    let existing = draft
        .id
        .as_deref()
        .and_then(|id| settings.provider(id));
    let format = draft.request_format.trim().to_lowercase();
    if !validate_format(&format) {
        return Err(AppError::msg("不支持的请求格式"));
    }
    let base_url = if draft.base_url.trim().is_empty() {
        existing
            .as_ref()
            .map(|item| item.base_url.clone())
            .unwrap_or_default()
    } else {
        draft.base_url.trim().trim_end_matches('/').to_string()
    };
    if !(base_url.starts_with("http://") || base_url.starts_with("https://")) {
        return Err(AppError::msg("API URL 必须以 http:// 或 https:// 开头"));
    }
    let model = if draft.model.trim().is_empty() {
        existing
            .as_ref()
            .map(|item| item.model.clone())
            .unwrap_or_default()
    } else {
        draft.model.trim().to_string()
    };
    let effort = draft
        .reasoning_effort
        .clone()
        .or_else(|| existing.as_ref().map(|item| item.reasoning_effort.clone()))
        .unwrap_or_else(|| "auto".into())
        .to_lowercase();
    if !validate_effort(&effort) {
        return Err(AppError::msg("思维强度无效"));
    }
    let api_key = if draft.clear_api_key.unwrap_or(false) {
        String::new()
    } else {
        match draft.api_key.as_deref() {
            Some(value) if !value.trim().is_empty() => value.trim().to_string(),
            _ => existing
                .as_ref()
                .map(|item| item.api_key.clone())
                .unwrap_or_default(),
        }
    };
    let now = now_ms();
    Ok(ProviderConfig {
        id: draft
            .id
            .clone()
            .unwrap_or_else(|| "draft".to_string()),
        name: if draft.name.trim().is_empty() {
            "模型".into()
        } else {
            draft.name.trim().to_string()
        },
        kind: if is_local_format(&format) {
            "local"
        } else {
            "online"
        }
        .into(),
        base_url,
        request_format: format,
        model,
        api_key,
        context_window: draft
            .context_window
            .or_else(|| existing.as_ref().and_then(|item| item.context_window)),
        max_output_tokens: draft
            .max_output_tokens
            .or_else(|| existing.as_ref().and_then(|item| item.max_output_tokens)),
        temperature: draft
            .temperature
            .or_else(|| existing.as_ref().and_then(|item| item.temperature)),
        reasoning_effort: effort,
        supports_images: draft
            .supports_images
            .or_else(|| existing.as_ref().and_then(|item| item.supports_images)),
        pricing: Default::default(),
        preset_id: draft
            .preset_id
            .clone()
            .or_else(|| existing.as_ref().and_then(|item| item.preset_id.clone())),
        created_at: existing.as_ref().map(|item| item.created_at).unwrap_or(now),
        updated_at: now,
    })
}

pub async fn list_models(
    provider: ProviderConfig,
    network: NetworkSettings,
) -> AppResult<Vec<String>> {
    let client = http::build_client(&network)?;
    let headers = http::auth_headers(&provider)?;
    let value = match provider.request_format.as_str() {
        "ollama" => {
            let url = http::ollama_endpoint(&provider.base_url, "/api/tags")?;
            http::send_get_json(&client, &url, headers).await?
        }
        "gemini" => {
            let url = http::endpoint(&provider.base_url, "/v1beta/models")?;
            http::send_get_json(&client, &url, headers).await?
        }
        _ => {
            let url = http::models_url(&provider.request_format, &provider.base_url)?;
            http::send_get_json(&client, &url, headers).await?
        }
    };
    let models = collect_models(&value, &provider.request_format);
    if models.is_empty() {
        return Err(AppError::msg("接口返回的模型列表为空"));
    }
    Ok(models)
}

pub async fn test_provider(
    provider: ProviderConfig,
    network: NetworkSettings,
) -> AppResult<ProviderTestResult> {
    let started = Instant::now();
    let list_result = list_models(provider.clone(), network.clone()).await;
    if let Ok(models) = &list_result {
        return Ok(ProviderTestResult {
            ok: true,
            message: format!("连接成功，发现 {} 个可用模型", models.len()),
            latency_ms: started.elapsed().as_millis() as u64,
            models: Some(models.clone()),
        });
    }
    if provider.model.trim().is_empty() {
        let message = list_result
            .err()
            .map(|error| error.to_string())
            .unwrap_or_else(|| "连接失败".into());
        return Ok(ProviderTestResult {
            ok: false,
            message,
            latency_ms: started.elapsed().as_millis() as u64,
            models: None,
        });
    }
    test_chat(provider, network).await
}

pub async fn test_chat(
    provider: ProviderConfig,
    network: NetworkSettings,
) -> AppResult<ProviderTestResult> {
    let started = Instant::now();
    if provider.model.trim().is_empty() {
        return Ok(ProviderTestResult {
            ok: false,
            message: "请填写模型名称".into(),
            latency_ms: 0,
            models: None,
        });
    }
    let client = http::build_client(&network)?;
    let request = ChatRequest {
        model: provider.model.clone(),
        system: "You are a connectivity test. Reply with one short word.".into(),
        messages: vec![ChatMessage {
            role: "user".into(),
            content: "请只回复 OK".into(),
            images: Vec::new(),
            reasoning: None,
            tool_calls: Vec::new(),
            tool_call_id: None,
            name: None,
        }],
        temperature: None,
        max_tokens: 32,
        reasoning_effort: "auto".into(),
        tools: Vec::new(),
    };
    let cancel = tokio_util::sync::CancellationToken::new();
    let mut text = String::new();
    let mut finish = false;
    let mut sink = |chunk: StreamChunk| match chunk {
        StreamChunk::Content(value) => text.push_str(&value),
        StreamChunk::Finish(_) => finish = true,
        _ => {}
    };
    let stream = crate::llm::stream_chat(&client, &provider, &request, &cancel, &mut sink);
    let outcome = tokio::time::timeout(Duration::from_secs(75), stream).await;
    drop(sink);
    match outcome {
        Ok(Ok(())) if finish || !text.trim().is_empty() => Ok(ProviderTestResult {
            ok: true,
            message: format!("推理连接成功，模型返回：{}", http::truncate(text.trim(), 80)),
            latency_ms: started.elapsed().as_millis() as u64,
            models: None,
        }),
        Ok(Err(error)) => Ok(ProviderTestResult {
            ok: false,
            message: error.to_string(),
            latency_ms: started.elapsed().as_millis() as u64,
            models: None,
        }),
        Ok(Ok(())) => Ok(ProviderTestResult {
            ok: false,
            message: "连接成功，但模型没有返回内容".into(),
            latency_ms: started.elapsed().as_millis() as u64,
            models: None,
        }),
        Err(_) => Ok(ProviderTestResult {
            ok: false,
            message: "测试连接超时（75 秒）".into(),
            latency_ms: started.elapsed().as_millis() as u64,
            models: None,
        }),
    }
}

fn collect_models(value: &Value, format: &str) -> Vec<String> {
    if format == "pollinations" {
        let mut result = Vec::new();
        if let Some(items) = value.as_array() {
            for item in items {
                if !matches!(
                    item.get("tier").and_then(Value::as_str),
                    None | Some("anonymous")
                ) {
                    continue;
                }
                if let Some(name) = item.get("name").and_then(Value::as_str) {
                    result.push(name.to_string());
                }
            }
        }
        result.sort();
        result.dedup();
        return result;
    }
    let mut result = Vec::new();
    if let Some(items) = value.get("data").and_then(Value::as_array) {
        for item in items {
            if format == "kilo"
                && item.get("isFree").and_then(Value::as_bool) != Some(true)
            {
                continue;
            }
            if let Some(id) = item.get("id").and_then(Value::as_str) {
                result.push(id.to_string());
            }
        }
    }
    if let Some(items) = value.get("models").and_then(Value::as_array) {
        for item in items {
            if format == "gemini" {
                if let Some(methods) = item.get("supportedGenerationMethods").and_then(Value::as_array) {
                    if !methods.iter().any(|method| method.as_str() == Some("generateContent")) {
                        continue;
                    }
                }
            }
            if let Some(name) = item
                .get("name")
                .and_then(Value::as_str)
                .or_else(|| item.get("id").and_then(Value::as_str))
            {
                result.push(name.trim_start_matches("models/").to_string());
            }
        }
    }
    if let Some(items) = value.get("data").and_then(Value::as_array) {
        for item in items {
            if let Some(name) = item.get("name").and_then(Value::as_str) {
                result.push(name.trim_start_matches("models/").to_string());
            }
        }
    }
    result.sort();
    result.dedup();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live_provider(format: &str, base_url: &str, model: &str) -> ProviderConfig {
        let now = now_ms();
        ProviderConfig {
            id: format!("live-{format}"),
            name: format!("live {format}"),
            kind: "online".into(),
            base_url: base_url.into(),
            request_format: format.into(),
            model: model.into(),
            api_key: String::new(),
            context_window: None,
            max_output_tokens: Some(64),
            temperature: None,
            reasoning_effort: "auto".into(),
            supports_images: Some(false),
            preset_id: Some("free-api".into()),
            pricing: Default::default(),
            created_at: now,
            updated_at: now,
        }
    }

    #[tokio::test]
    #[ignore = "hits public free endpoints"]
    async fn live_kilo_chat_smoke() {
        let provider = live_provider("kilo", "https://api.kilo.ai/api/gateway", "kilo-auto/free");
        let result = test_chat(provider, NetworkSettings::default())
            .await
            .unwrap();
        assert!(result.ok, "{}", result.message);
        assert!(result.message.contains("OK") || result.message.contains("推理连接成功"));
    }

    #[tokio::test]
    #[ignore = "hits public free endpoints"]
    async fn live_pollinations_chat_smoke() {
        let provider = live_provider(
            "pollinations",
            "https://text.pollinations.ai",
            "openai-fast",
        );
        let result = test_chat(provider, NetworkSettings::default())
            .await
            .unwrap();
        assert!(result.ok, "{}", result.message);
    }
}
