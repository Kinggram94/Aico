use reqwest::header::CONTENT_TYPE;
use reqwest::Client;
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::error::{AppError, AppResult};
use crate::llm::http::{self, content_text};
use crate::llm::types::{ChatRequest, StreamChunk, ToolCall};
use crate::models::{ProviderConfig, Usage};

pub async fn stream_chat(
    client: &Client,
    provider: &ProviderConfig,
    request: &ChatRequest,
    cancel: &CancellationToken,
    sink: &mut (dyn FnMut(StreamChunk) + Send),
) -> AppResult<()> {
    let url = http::chat_url(&provider.request_format, &provider.base_url)?;
    let headers = http::auth_headers(provider)?;
    let mut payload = build_payload(provider, request);
    let response = match http::send_json(client, &url, headers.clone(), &payload).await {
        Ok(response) => response,
        Err(error) => {
            let mut retried = false;
            if payload.get("stream_options").is_some() && error.to_string().contains("stream_options") {
                if let Some(map) = payload.as_object_mut() {
                    map.remove("stream_options");
                }
                retried = true;
            }
            if payload.get("reasoning_effort").is_some() && error.to_string().contains("reasoning_effort") {
                if let Some(map) = payload.as_object_mut() {
                    map.remove("reasoning_effort");
                }
                retried = true;
            }
            if payload.get("max_tokens").is_some() && error.to_string().contains("max_completion_tokens") {
                if let Some(map) = payload.as_object_mut() {
                    if let Some(value) = map.remove("max_tokens") {
                        map.insert("max_completion_tokens".into(), value);
                    }
                }
                retried = true;
            }
            if payload.get("temperature").is_some() && error.to_string().contains("temperature") {
                if let Some(map) = payload.as_object_mut() {
                    map.remove("temperature");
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
        handle_full_response(&value, sink)?;
        return Ok(());
    }

    let mut usage_sent = false;
    let mut finish: Option<String> = None;
    let mut emitted_content = false;
    let mut tool_calls: Vec<ToolCall> = Vec::new();
    http::stream_sse(response, cancel, |_event, data| {
        if data.trim() == "[DONE]" {
            return Ok(());
        }
        if data.trim().is_empty() {
            return Ok(());
        }
        let value: Value = serde_json::from_str(data)
            .map_err(|_| AppError::upstream("模型返回了无法解析的数据", false, None))?;
        if let Some(error) = value.get("error") {
            let message = http::extract_error_message(&value.to_string())
                .or_else(|| error.as_str().map(str::to_string))
                .unwrap_or_else(|| "模型返回错误".into());
            return Err(AppError::upstream(message, false, None));
        }
        if let Some(usage) = parse_usage(&value) {
            if usage.total_tokens > 0 {
                sink(StreamChunk::Usage(usage));
                usage_sent = true;
            }
        }
        let Some(choice) = value.get("choices").and_then(Value::as_array).and_then(|items| items.first()) else {
            return Ok(());
        };
        if let Some(delta) = choice.get("delta") {
            if let Some(reasoning) = delta
                .get("reasoning_content")
                .or_else(|| delta.get("reasoning"))
                .and_then(Value::as_str)
            {
                if !reasoning.is_empty() {
                    sink(StreamChunk::Reasoning(reasoning.to_string()));
                }
            }
            if let Some(content) = delta.get("content") {
                if let Some(text) = content_text(content) {
                    if !text.is_empty() {
                        emitted_content = true;
                        sink(StreamChunk::Content(text));
                    }
                }
            }
            if let Some(calls) = delta.get("tool_calls").and_then(Value::as_array) {
                for call in calls {
                    let index = call.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                    while tool_calls.len() <= index {
                        tool_calls.push(ToolCall::default());
                    }
                    let slot = &mut tool_calls[index];
                    if let Some(id) = call.get("id").and_then(Value::as_str) {
                        if !id.is_empty() {
                            slot.id = id.to_string();
                        }
                    }
                    if let Some(name) = call.pointer("/function/name").and_then(Value::as_str) {
                        if !name.is_empty() {
                            slot.name.push_str(name);
                        }
                    }
                    if let Some(args) = call.pointer("/function/arguments").and_then(Value::as_str) {
                        slot.arguments.push_str(args);
                    }
                }
            }
        }
        if let Some(message) = choice.get("message") {
            if let Some(content) = message.get("content").and_then(Value::as_str) {
                if !content.is_empty() {
                    emitted_content = true;
                    sink(StreamChunk::Content(content.to_string()));
                }
            }
            collect_tool_calls(message, &mut tool_calls);
        }
        if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str) {
            finish = Some(reason.to_string());
        }
        Ok(())
    })
    .await?;

    if !tool_calls.is_empty() {
        sink(StreamChunk::ToolCalls(tool_calls));
    }
    if let Some(reason) = finish {
        sink(StreamChunk::Finish(reason));
    }
    let _ = usage_sent;
    let _ = emitted_content;
    Ok(())
}

fn build_payload(provider: &ProviderConfig, request: &ChatRequest) -> Value {
    let mut messages = Vec::new();
    if !request.system.trim().is_empty() {
        messages.push(json!({"role": "system", "content": request.system}));
    }
    for message in &request.messages {
        if message.role == "tool" {
            messages.push(json!({
                "role": "tool",
                "tool_call_id": message.tool_call_id.clone().unwrap_or_default(),
                "content": message.content
            }));
            continue;
        }
        if message.role == "assistant" {
            let has_calls = !message.tool_calls.is_empty();
            let mut item = json!({
                "role": "assistant",
                "content": if message.content.is_empty() && has_calls {
                    Value::Null
                } else {
                    json!(message.content)
                }
            });
            if provider.base_url.to_lowercase().contains("deepseek") {
                if let Some(reasoning) = &message.reasoning {
                    if !reasoning.trim().is_empty() {
                        item["reasoning_content"] = json!(reasoning);
                    }
                }
            }
            if has_calls {
                let calls: Vec<Value> = message
                    .tool_calls
                    .iter()
                    .map(|call| {
                        json!({
                            "id": call.id,
                            "type": "function",
                            "function": {
                                "name": call.name,
                                "arguments": call.arguments
                            }
                        })
                    })
                    .collect();
                item["tool_calls"] = json!(calls);
            }
            messages.push(item);
        } else if message.images.is_empty() {
            messages.push(json!({"role": "user", "content": message.content}));
        } else {
            let text = if message.content.is_empty() {
                " ".to_string()
            } else {
                message.content.clone()
            };
            let mut parts = vec![json!({"type": "text", "text": text})];
            for image in &message.images {
                parts.push(json!({
                    "type": "image_url",
                    "image_url": {"url": format!("data:{};base64,{}", image.mime, image.base64)}
                }));
            }
            messages.push(json!({"role": "user", "content": parts}));
        }
    }
    let mut payload = json!({
        "model": request.model,
        "messages": messages,
        "stream": true,
        "stream_options": {"include_usage": true},
    });
    if !request.tools.is_empty() {
        let tools: Vec<Value> = request
            .tools
            .iter()
            .map(|tool| {
                json!({
                    "type": "function",
                    "function": {
                        "name": tool.name,
                        "description": tool.description,
                        "parameters": tool.parameters
                    }
                })
            })
            .collect();
        payload["tools"] = json!(tools);
        payload["tool_choice"] = json!("auto");
    }
    if let Some(temperature) = request.temperature {
        payload["temperature"] = json!(temperature);
    }
    if request.max_tokens > 0 {
        payload["max_tokens"] = json!(request.max_tokens);
    }
    if request.reasoning_effort != "auto" && request.reasoning_effort != "off" {
        payload["reasoning_effort"] = json!(request.reasoning_effort);
    }
    payload
}

fn handle_full_response(value: &Value, sink: &mut (dyn FnMut(StreamChunk) + Send)) -> AppResult<()> {
    if let Some(error) = value.get("error") {
        let message = http::extract_error_message(&value.to_string())
            .or_else(|| error.as_str().map(str::to_string))
            .unwrap_or_else(|| "模型返回错误".into());
        return Err(AppError::upstream(message, false, None));
    }
    if let Some(usage) = parse_usage(value) {
        sink(StreamChunk::Usage(usage));
    }
    let Some(choice) = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
    else {
        return Ok(());
    };
    if let Some(content) = choice.pointer("/message/content").and_then(Value::as_str) {
        if !content.is_empty() {
            sink(StreamChunk::Content(content.to_string()));
        }
    }
    if let Some(message) = choice.get("message") {
        let mut tool_calls = Vec::new();
        collect_tool_calls(message, &mut tool_calls);
        if !tool_calls.is_empty() {
            sink(StreamChunk::ToolCalls(tool_calls));
        }
    }
    if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str) {
        sink(StreamChunk::Finish(reason.to_string()));
    }
    Ok(())
}

fn collect_tool_calls(value: &Value, calls: &mut Vec<ToolCall>) {
    let Some(items) = value.get("tool_calls").and_then(Value::as_array) else {
        return;
    };
    for call in items {
        let id = call
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let name = call
            .pointer("/function/name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let arguments = call
            .pointer("/function/arguments")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if name.is_empty() && arguments.is_empty() {
            continue;
        }
        if let Some(existing) = calls
            .iter_mut()
            .find(|item| !id.is_empty() && item.id == id)
        {
            if !name.is_empty() {
                existing.name = name;
            }
            existing.arguments.push_str(&arguments);
        } else {
            calls.push(ToolCall {
                id,
                name,
                arguments,
            });
        }
    }
}

pub fn parse_usage(value: &Value) -> Option<Usage> {
    let usage = value.get("usage")?;
    if !usage.is_object() {
        return None;
    }
    let prompt = usage
        .get("prompt_tokens")
        .or_else(|| usage.get("input_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;
    let completion = usage
        .get("completion_tokens")
        .or_else(|| usage.get("output_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;
    let total = usage
        .get("total_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(u64::from(prompt + completion)) as u32;
    let cached = usage
        .pointer("/prompt_tokens_details/cached_tokens")
        .or_else(|| usage.get("prompt_cache_hit_tokens"))
        .or_else(|| usage.get("cache_read_input_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;
    Some(Usage {
        prompt_tokens: prompt,
        context_tokens: prompt,
        completion_tokens: completion,
        total_tokens: total,
        cached_tokens: cached,
    })
}

fn is_json(response: &reqwest::Response) -> bool {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("application/json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_usage_reads_cached_tokens() {
        let usage = parse_usage(&json!({
            "usage": {
                "prompt_tokens": 1200,
                "completion_tokens": 80,
                "total_tokens": 1280,
                "prompt_tokens_details": { "cached_tokens": 900 }
            }
        }))
        .unwrap();
        assert_eq!(usage.prompt_tokens, 1200);
        assert_eq!(usage.cached_tokens, 900);
    }

    #[test]
    fn parse_usage_reads_deepseek_cache_hit_tokens() {
        let usage = parse_usage(&json!({
            "usage": {
                "prompt_tokens": 400,
                "completion_tokens": 20,
                "total_tokens": 420,
                "prompt_cache_hit_tokens": 320
            }
        }))
        .unwrap();
        assert_eq!(usage.cached_tokens, 320);
    }

    #[test]
    fn parse_usage_defaults_cache_to_zero() {
        let usage = parse_usage(&json!({
            "usage": { "prompt_tokens": 10, "completion_tokens": 2, "total_tokens": 12 }
        }))
        .unwrap();
        assert_eq!(usage.cached_tokens, 0);
    }
}
