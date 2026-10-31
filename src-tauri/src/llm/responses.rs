use reqwest::header::CONTENT_TYPE;
use reqwest::Client;
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::error::{AppError, AppResult};
use crate::llm::http;
use crate::llm::types::{ChatRequest, StreamChunk};
use crate::models::{ProviderConfig, Usage};

pub async fn stream_chat(
    client: &Client,
    provider: &ProviderConfig,
    request: &ChatRequest,
    cancel: &CancellationToken,
    sink: &mut (dyn FnMut(StreamChunk) + Send),
) -> AppResult<()> {
    let url = http::endpoint(&provider.base_url, "/v1/responses")?;
    let headers = http::auth_headers(provider)?;
    let mut payload = build_payload(request);
    let response = match http::send_json(client, &url, headers.clone(), &payload).await {
        Ok(response) => response,
        Err(error) => {
            let mut retried = false;
            if payload.get("temperature").is_some() && error.to_string().contains("temperature") {
                if let Some(map) = payload.as_object_mut() {
                    map.remove("temperature");
                }
                retried = true;
            }
            if payload.get("reasoning").is_some() && error.to_string().contains("reasoning") {
                if let Some(map) = payload.as_object_mut() {
                    map.remove("reasoning");
                }
                retried = true;
            }
            if !retried {
                return Err(error);
            }
            http::send_json(client, &url, headers, &payload).await?
        }
    };

    if is_json(&response) {
        let value: Value = response.json().await.map_err(http::map_reqwest)?;
        return handle_full_response(&value, sink);
    }

    let mut finish: Option<String> = None;
    let mut emitted = false;
    let mut fallback_text = String::new();
    http::stream_sse(response, cancel, |event, data| {
        if data.trim().is_empty() {
            return Ok(());
        }
        let value: Value = serde_json::from_str(data)
            .map_err(|_| AppError::upstream("Responses 接口返回了无法解析的数据", false, None))?;
        let kind = value
            .get("type")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .or(Some(event))
            .unwrap_or("");
        match kind {
            "error" | "response.failed" => {
                let message = http::extract_error_message(&value.to_string())
                    .or_else(|| value.pointer("/response/error/message").and_then(Value::as_str).map(str::to_string))
                    .unwrap_or_else(|| "Responses 接口返回错误".into());
                return Err(AppError::upstream(message, false, None));
            }
            "response.output_text.delta" => {
                if let Some(text) = value.get("delta").and_then(Value::as_str) {
                    if !text.is_empty() {
                        emitted = true;
                        fallback_text.push_str(text);
                        sink(StreamChunk::Content(text.to_string()));
                    }
                }
            }
            "response.reasoning_summary_text.delta" | "response.reasoning_text.delta" => {
                if let Some(text) = value.get("delta").and_then(Value::as_str) {
                    if !text.is_empty() {
                        sink(StreamChunk::Reasoning(text.to_string()));
                    }
                }
            }
            "response.completed" | "response.incomplete" => {
                if let Some(usage) = value.pointer("/response/usage") {
                    let prompt = usage.get("input_tokens").and_then(Value::as_u64).unwrap_or(0) as u32;
                    let completion = usage.get("output_tokens").and_then(Value::as_u64).unwrap_or(0) as u32;
                    let total = usage
                        .get("total_tokens")
                        .and_then(Value::as_u64)
                        .unwrap_or(u64::from(prompt + completion)) as u32;
                    if total > 0 {
                        sink(StreamChunk::Usage(Usage {
                            prompt_tokens: prompt,
                            context_tokens: prompt,
                            completion_tokens: completion,
                            total_tokens: total,
                            cached_tokens: usage
                                .pointer("/input_tokens_details/cached_tokens")
                                .and_then(Value::as_u64)
                                .unwrap_or(0) as u32,
                        }));
                    }
                }
                if !emitted {
                    if let Some(text) = extract_output_text(&value) {
                        if !text.is_empty() {
                            emitted = true;
                            sink(StreamChunk::Content(text));
                        }
                    }
                }
                let reason = value
                    .pointer("/response/incomplete_details/reason")
                    .and_then(Value::as_str);
                finish = Some(if reason.is_some_and(|value| value.contains("max")) {
                    "length".into()
                } else {
                    "stop".into()
                });
            }
            _ => {}
        }
        Ok(())
    })
    .await?;
    if let Some(reason) = finish {
        sink(StreamChunk::Finish(reason));
    }
    Ok(())
}

fn build_payload(request: &ChatRequest) -> Value {
    let mut input = Vec::new();
    for message in &request.messages {
        let role = if message.role == "assistant" {
            "assistant"
        } else {
            "user"
        };
        if message.images.is_empty() && role == "assistant" {
            input.push(json!({"role": role, "content": message.content}));
            continue;
        }
        let mut content = Vec::new();
        if !message.content.is_empty() {
            content.push(json!({
                "type": if role == "assistant" { "output_text" } else { "input_text" },
                "text": message.content
            }));
        }
        if role == "user" {
            for image in &message.images {
                content.push(json!({
                    "type": "input_image",
                    "image_url": format!("data:{};base64,{}", image.mime, image.base64)
                }));
            }
        }
        if content.is_empty() {
            content.push(json!({
                "type": if role == "assistant" { "output_text" } else { "input_text" },
                "text": " "
            }));
        }
        input.push(json!({"role": role, "content": content}));
    }
    let mut payload = json!({
        "model": request.model,
        "input": input,
        "stream": true,
    });
    if !request.system.trim().is_empty() {
        payload["instructions"] = json!(request.system);
    }
    if request.max_tokens > 0 {
        payload["max_output_tokens"] = json!(request.max_tokens);
    }
    if let Some(temperature) = request.temperature {
        payload["temperature"] = json!(temperature);
    }
    if request.reasoning_effort != "auto" && request.reasoning_effort != "off" {
        payload["reasoning"] = json!({"effort": request.reasoning_effort});
    }
    payload
}

fn handle_full_response(value: &Value, sink: &mut (dyn FnMut(StreamChunk) + Send)) -> AppResult<()> {
    if value.get("error").is_some() || value.get("status").and_then(Value::as_str) == Some("failed") {
        let message = http::extract_error_message(&value.to_string())
            .or_else(|| value.pointer("/error/message").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_else(|| "Responses 接口返回错误".into());
        return Err(AppError::upstream(message, false, None));
    }
    if let Some(usage) = value.get("usage") {
        let prompt = usage.get("input_tokens").and_then(Value::as_u64).unwrap_or(0) as u32;
        let completion = usage.get("output_tokens").and_then(Value::as_u64).unwrap_or(0) as u32;
        sink(StreamChunk::Usage(Usage {
            prompt_tokens: prompt,
            context_tokens: prompt,
            completion_tokens: completion,
            total_tokens: prompt + completion,
            cached_tokens: usage
                .pointer("/input_tokens_details/cached_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0) as u32,
        }));
    }
    if let Some(text) = extract_output_text(value) {
        if !text.is_empty() {
            sink(StreamChunk::Content(text));
        }
    }
    sink(StreamChunk::Finish("stop".into()));
    Ok(())
}

fn extract_output_text(value: &Value) -> Option<String> {
    let output = value
        .pointer("/response/output")
        .and_then(Value::as_array)
        .or_else(|| value.get("output").and_then(Value::as_array))?;
    let mut text = String::new();
    for item in output {
        if item.get("type").and_then(Value::as_str) != Some("message") {
            continue;
        }
        if let Some(parts) = item.get("content").and_then(Value::as_array) {
            for part in parts {
                if part.get("type").and_then(Value::as_str) == Some("output_text") {
                    if let Some(value) = part.get("text").and_then(Value::as_str) {
                        text.push_str(value);
                    }
                }
            }
        }
    }
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn is_json(response: &reqwest::Response) -> bool {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("application/json"))
}
