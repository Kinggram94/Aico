use std::time::Duration;

use futures_util::StreamExt;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use reqwest::{Client, Response, StatusCode};
use serde_json::Value;
use tokio_util::sync::CancellationToken;
use url::Url;

use crate::error::{AppError, AppResult};
use crate::models::{NetworkSettings, ProviderConfig, APP_VERSION};

pub fn build_client(network: &NetworkSettings) -> AppResult<Client> {
    let mut builder = Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .pool_idle_timeout(Duration::from_secs(90))
        .user_agent(format!("Aico/{APP_VERSION}"));
    match network.proxy_mode.as_str() {
        "manual" => {
            let proxy = reqwest::Proxy::all(&network.proxy_url)
                .map_err(|error| AppError::msg(format!("代理地址无效：{error}")))?;
            builder = builder.proxy(proxy);
        }
        "system" => {
            if let Some(proxy) = system_proxy() {
                if let Ok(proxy) = reqwest::Proxy::all(proxy) {
                    builder = builder.proxy(proxy);
                } else {
                    builder = builder.no_proxy();
                }
            } else {
                builder = builder.no_proxy();
            }
        }
        _ => {
            builder = builder.no_proxy();
        }
    }
    builder
        .build()
        .map_err(|error| AppError::msg(format!("初始化网络客户端失败：{error}")))
}

fn system_proxy() -> Option<String> {
    for key in [
        "HTTPS_PROXY",
        "https_proxy",
        "HTTP_PROXY",
        "http_proxy",
        "ALL_PROXY",
        "all_proxy",
    ] {
        if let Ok(value) = std::env::var(key) {
            if !value.trim().is_empty() {
                return Some(value);
            }
        }
    }
    None
}

pub fn endpoint(base_url: &str, suffix: &str) -> AppResult<String> {
    let mut url = Url::parse(base_url)
        .map_err(|_| AppError::msg("API URL 格式无效，请检查是否包含 https://"))?;
    let base_path = url.path().trim_end_matches('/').to_string();
    let target = if suffix.starts_with('/') {
        suffix.to_string()
    } else {
        format!("/{suffix}")
    };
    if base_path.ends_with(&target) || (base_path.is_empty() && target == "/") {
        return Ok(url.to_string());
    }
    let mut path = if base_path.ends_with("/v1") && target.starts_with("/v1/") {
        format!("{base_path}{}", &target[3..])
    } else if base_path.ends_with("/v1beta") && target.starts_with("/v1beta/") {
        format!("{base_path}{}", &target[7..])
    } else if base_path.ends_with("/api") && target.starts_with("/api/") {
        format!("{base_path}{}", &target[4..])
    } else if is_version_path(&base_path) && target.starts_with("/v1/") {
        format!("{base_path}{}", &target[3..])
    } else if base_path.is_empty() {
        target
    } else {
        format!("{base_path}{target}")
    };
    if path.is_empty() {
        path = "/".into();
    }
    url.set_path(&path);
    Ok(url.to_string())
}

fn is_version_path(path: &str) -> bool {
    let last = path.rsplit('/').next().unwrap_or("");
    last.len() > 1
        && last.starts_with('v')
        && last[1..].chars().all(|value| value.is_ascii_digit())
}

pub fn chat_url(format: &str, base_url: &str) -> AppResult<String> {
    match format {
        "kilo" => endpoint(base_url, "/chat/completions"),
        "pollinations" => endpoint(base_url, "/openai"),
        _ => endpoint(base_url, "/v1/chat/completions"),
    }
}

pub fn models_url(format: &str, base_url: &str) -> AppResult<String> {
    match format {
        "kilo" | "pollinations" => endpoint(base_url, "/models"),
        _ => endpoint(base_url, "/v1/models"),
    }
}

pub fn gemini_endpoint(base_url: &str, model: &str, stream: bool) -> AppResult<String> {
    let mut url = Url::parse(base_url)
        .map_err(|_| AppError::msg("API URL 格式无效，请检查是否包含 https://"))?;
    let action = if stream {
        "streamGenerateContent"
    } else {
        "generateContent"
    };
    let path = url.path().trim_end_matches('/').to_string();
    let needs_version = !path.ends_with("/v1beta");
    {
        let mut segments = url
            .path_segments_mut()
            .map_err(|_| AppError::msg("Gemini API URL 不支持此路径形式"))?;
        segments.pop_if_empty();
        if needs_version {
            segments.push("v1beta");
        }
        segments.push("models");
        segments.push(&format!("{model}:{action}"));
    }
    if stream {
        url.query_pairs_mut().append_pair("alt", "sse");
    }
    Ok(url.to_string())
}

pub fn ollama_endpoint(base_url: &str, suffix: &str) -> AppResult<String> {
    let mut normalized = base_url.trim().trim_end_matches('/').to_string();
    for suffix in ["/v1", "/api"] {
        if normalized.ends_with(suffix) {
            normalized.truncate(normalized.len() - suffix.len());
        }
    }
    endpoint(&normalized, suffix)
}

pub fn auth_headers(provider: &ProviderConfig) -> AppResult<HeaderMap> {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    match provider.request_format.as_str() {
        "claude" => {
            if !provider.api_key.trim().is_empty() {
                headers.insert(
                    "x-api-key",
                    HeaderValue::from_str(provider.api_key.trim())
                        .map_err(|_| AppError::msg("API Key 含有非法字符"))?,
                );
            }
            headers.insert("anthropic-version", HeaderValue::from_static("2023-06-01"));
        }
        "gemini" => {
            if !provider.api_key.trim().is_empty() {
                headers.insert(
                    "x-goog-api-key",
                    HeaderValue::from_str(provider.api_key.trim())
                        .map_err(|_| AppError::msg("API Key 含有非法字符"))?,
                );
            }
        }
        _ => {
            if !provider.api_key.trim().is_empty() {
                let value = format!("Bearer {}", provider.api_key.trim());
                headers.insert(
                    AUTHORIZATION,
                    HeaderValue::from_str(&value).map_err(|_| AppError::msg("API Key 含有非法字符"))?,
                );
            }
        }
    }
    Ok(headers)
}

pub async fn send_json(
    client: &Client,
    url: &str,
    headers: HeaderMap,
    payload: &Value,
) -> AppResult<Response> {
    let response = client
        .post(url)
        .headers(headers)
        .json(payload)
        .send()
        .await
        .map_err(map_reqwest)?;
    ensure_success(response).await
}

pub async fn send_get(client: &Client, url: &str, headers: HeaderMap) -> AppResult<Response> {
    let response = client
        .get(url)
        .headers(headers)
        .send()
        .await
        .map_err(map_reqwest)?;
    ensure_success(response).await
}

pub async fn send_get_json(client: &Client, url: &str, headers: HeaderMap) -> AppResult<Value> {
    let response = send_get(client, url, headers).await?;
    let text = response.text().await.map_err(map_reqwest)?;
    serde_json::from_str(&text)
        .map_err(|_| AppError::msg(format!("接口返回的不是有效 JSON：{}", truncate(&text, 300))))
}

pub async fn ensure_success(response: Response) -> AppResult<Response> {
    if response.status().is_success() {
        return Ok(response);
    }
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    let message = extract_error_message(&text).unwrap_or_else(|| {
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            "API Key 无效或没有权限".to_string()
        } else if status == StatusCode::NOT_FOUND {
            "接口地址不存在，请检查 API URL".to_string()
        } else if status == StatusCode::TOO_MANY_REQUESTS {
            "请求过于频繁，已被限流".to_string()
        } else {
            truncate(&text, 500)
        }
    });
    let retryable = status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error();
    Err(AppError::upstream(
        format!("模型接口返回 {}：{message}", status.as_u16()),
        retryable,
        Some(status.as_u16()),
    ))
}

pub fn map_reqwest(error: reqwest::Error) -> AppError {
    let retryable = error.is_timeout() || error.is_connect();
    let detail = if error.is_timeout() {
        "连接模型服务超时".to_string()
    } else if error.is_connect() {
        "无法连接模型服务，请检查网络与 API 地址".to_string()
    } else {
        format!("网络请求失败：{error}")
    };
    AppError::upstream(detail, retryable, None)
}

pub fn extract_error_message(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    let candidates = [
        value.pointer("/error/message"),
        value.pointer("/error/msg"),
        value.pointer("/error"),
        value.pointer("/message"),
        value.pointer("/detail"),
        value.pointer("/msg"),
    ];
    for candidate in candidates.into_iter().flatten() {
        if let Some(text) = candidate.as_str() {
            if !text.trim().is_empty() {
                return Some(truncate(text.trim(), 500));
            }
        }
        if candidate.is_object() {
            if let Some(text) = candidate.get("message").and_then(Value::as_str) {
                return Some(truncate(text.trim(), 500));
            }
        }
    }
    None
}

pub async fn stream_sse(
    response: Response,
    cancel: &CancellationToken,
    mut handler: impl FnMut(&str, &str) -> AppResult<()>,
) -> AppResult<()> {
    let mut stream = response.bytes_stream();
    let mut buffer: Vec<u8> = Vec::new();
    let mut received = false;
    loop {
        let read_timeout = if received {
            Duration::from_secs(120)
        } else {
            Duration::from_secs(240)
        };
        let next = tokio::select! {
            _ = cancel.cancelled() => return Err(AppError::Cancelled),
            result = tokio::time::timeout(read_timeout, stream.next()) => {
                match result {
                    Ok(value) => value,
                    Err(_) => return Err(AppError::upstream("等待模型响应超时，请检查网络或稍后重试", true, None)),
                }
            }
        };
        let Some(chunk) = next else {
            break;
        };
        let chunk = chunk.map_err(map_reqwest)?;
        received = true;
        buffer.extend_from_slice(&chunk);
        while let Some(block) = take_sse_block(&mut buffer) {
            process_sse_block(&block, &mut handler)?;
        }
    }
    if !buffer.is_empty() {
        let block = String::from_utf8_lossy(&buffer).to_string();
        process_sse_block(&block, &mut handler)?;
    }
    Ok(())
}

pub async fn stream_ndjson(
    response: Response,
    cancel: &CancellationToken,
    mut handler: impl FnMut(&str) -> AppResult<()>,
) -> AppResult<()> {
    let mut stream = response.bytes_stream();
    let mut buffer: Vec<u8> = Vec::new();
    let mut received = false;
    loop {
        let read_timeout = if received {
            Duration::from_secs(120)
        } else {
            Duration::from_secs(240)
        };
        let next = tokio::select! {
            _ = cancel.cancelled() => return Err(AppError::Cancelled),
            result = tokio::time::timeout(read_timeout, stream.next()) => {
                match result {
                    Ok(value) => value,
                    Err(_) => return Err(AppError::upstream("等待模型响应超时，请检查网络或稍后重试", true, None)),
                }
            }
        };
        let Some(chunk) = next else {
            break;
        };
        let chunk = chunk.map_err(map_reqwest)?;
        received = true;
        buffer.extend_from_slice(&chunk);
        while let Some(index) = buffer.iter().position(|value| *value == b'\n') {
            let line: Vec<u8> = buffer.drain(..=index).collect();
            let text = String::from_utf8_lossy(&line);
            let text = text.trim();
            if !text.is_empty() {
                handler(text)?;
            }
        }
    }
    let tail = String::from_utf8_lossy(&buffer);
    let tail = tail.trim();
    if !tail.is_empty() {
        handler(tail)?;
    }
    Ok(())
}

fn take_sse_block(buffer: &mut Vec<u8>) -> Option<String> {
    let mut index = None;
    let mut separator = 2;
    for i in 0..buffer.len() {
        if buffer[i] == b'\n' && i + 1 < buffer.len() && buffer[i + 1] == b'\n' {
            index = Some(i);
            separator = 2;
            break;
        }
        if i + 2 < buffer.len()
            && buffer[i] == b'\r'
            && buffer[i + 1] == b'\n'
            && buffer[i + 2] == b'\r'
        {
            index = Some(i);
            separator = 3;
            break;
        }
        if i + 2 < buffer.len()
            && buffer[i] == b'\r'
            && buffer[i + 1] == b'\n'
            && buffer[i + 2] == b'\n'
        {
            index = Some(i);
            separator = 4;
            break;
        }
    }
    let index = index?;
    let block: Vec<u8> = buffer.drain(..index + separator).collect();
    let text = String::from_utf8_lossy(&block);
    Some(text.trim_end_matches(['\r', '\n']).to_string())
}

fn process_sse_block(
    block: &str,
    handler: &mut impl FnMut(&str, &str) -> AppResult<()>,
) -> AppResult<()> {
    let mut event = String::new();
    let mut data = Vec::new();
    for raw in block.split('\n') {
        let line = raw.trim_end_matches('\r');
        if line.is_empty() || line.starts_with(':') {
            continue;
        }
        if let Some(value) = line.strip_prefix("event:") {
            event = value.trim().to_string();
            continue;
        }
        if let Some(value) = line.strip_prefix("data:") {
            data.push(value.trim_start().to_string());
        }
    }
    let payload = data.join("\n");
    if !payload.is_empty() || !event.is_empty() {
        handler(&event, &payload)?;
    }
    Ok(())
}

pub fn truncate(value: &str, limit: usize) -> String {
    let text: String = value.chars().take(limit).collect();
    if value.chars().count() > limit {
        format!("{text}…")
    } else {
        text
    }
}

pub fn content_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Array(items) => {
            let mut result = String::new();
            for item in items {
                if let Some(text) = item
                    .get("text")
                    .and_then(Value::as_str)
                    .or_else(|| item.get("content").and_then(Value::as_str))
                {
                    result.push_str(text);
                }
            }
            if result.is_empty() {
                None
            } else {
                Some(result)
            }
        }
        Value::Object(map) => map
            .get("text")
            .and_then(Value::as_str)
            .or_else(|| map.get("content").and_then(Value::as_str))
            .map(str::to_string),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_lane_endpoints_are_mapped() {
        assert_eq!(
            chat_url("kilo", "https://api.kilo.ai/api/gateway").unwrap(),
            "https://api.kilo.ai/api/gateway/chat/completions"
        );
        assert_eq!(
            models_url("kilo", "https://api.kilo.ai/api/gateway").unwrap(),
            "https://api.kilo.ai/api/gateway/models"
        );
        assert_eq!(
            chat_url("pollinations", "https://text.pollinations.ai").unwrap(),
            "https://text.pollinations.ai/openai"
        );
        assert_eq!(
            models_url("pollinations", "https://text.pollinations.ai").unwrap(),
            "https://text.pollinations.ai/models"
        );
        assert_eq!(
            chat_url("openai_chat", "https://api.example.com/v1").unwrap(),
            "https://api.example.com/v1/chat/completions"
        );
    }
}
