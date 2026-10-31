use reqwest::header::CONTENT_TYPE;
use reqwest::Client;
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::error::{AppError, AppResult};
use crate::llm::http;
use crate::llm::types::{ChatRequest, StreamChunk, ToolCall};
use crate::models::{ProviderConfig, Usage};

pub async fn stream_chat(
    client: &Client,
    provider: &ProviderConfig,
    request: &ChatRequest,
    cancel: &CancellationToken,
    sink: &mut (dyn FnMut(StreamChunk) + Send),
) -> AppResult<()> {
    let url = http::endpoint(&provider.base_url, "/v1/messages")?;
    let headers = http::auth_headers(provider)?;
    let mut payload = build_payload(request);
    let response = match http::send_json(client, &url, headers.clone(), &payload).await {
        Ok(response) => response,
        Err(error) => {
            let mut retried = false;
            if payload.get("thinking").is_some()
                && (error.to_string().contains("thinking") || error.to_string().contains("budget"))
            {
                if let Some(map) = payload.as_object_mut() {
                    map.remove("thinking");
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
        return handle_full_response(&value, sink);
    }

    let mut input_tokens = 0u32;
    let mut output_tokens = 0u32;
    let mut cached_tokens = 0u32;
    let mut finish: Option<String> = None;
    let mut tool_calls: Vec<(u64, ToolCall)> = Vec::new();
    http::stream_sse(response, cancel, |event, data| {
        if data.trim().is_empty() {
            return Ok(());
        }
        let value: Value = serde_json::from_str(data)
            .map_err(|_| AppError::upstream("Claude 返回了无法解析的数据", false, None))?;
        let kind = value
            .get("type")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .or(Some(event))
            .unwrap_or("");
        match kind {
            "error" => {
                let message = http::extract_error_message(&value.to_string())
                    .or_else(|| value.pointer("/error/message").and_then(Value::as_str).map(str::to_string))
                    .unwrap_or_else(|| "Claude 返回错误".into());
                return Err(AppError::upstream(message, false, None));
            }
            "message_start" => {
                input_tokens = value
                    .pointer("/message/usage/input_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as u32;
                cached_tokens = value
                    .pointer("/message/usage/cache_read_input_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as u32;
            }
            "content_block_start" => {
                let block_index = value.get("index").and_then(Value::as_u64).unwrap_or(0);
                if let Some(block) = value.get("content_block") {
                    if block.get("type").and_then(Value::as_str) == Some("tool_use") {
                        let input = block.get("input").cloned().unwrap_or(Value::Null);
                        let arguments = if input.is_null()
                            || input
                                .as_object()
                                .is_some_and(|object| object.is_empty())
                        {
                            String::new()
                        } else {
                            input.to_string()
                        };
                        tool_calls.push((
                            block_index,
                            ToolCall {
                                id: block
                                    .get("id")
                                    .and_then(Value::as_str)
                                    .unwrap_or("")
                                    .to_string(),
                                name: block
                                    .get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or("")
                                    .to_string(),
                                arguments,
                            },
                        ));
                    }
                }
            }
            "content_block_delta" => {
                let delta = value.get("delta").cloned().unwrap_or(Value::Null);
                let kind = delta.get("type").and_then(Value::as_str).unwrap_or("");
                if kind == "thinking_delta" {
                    if let Some(text) = delta.get("thinking").and_then(Value::as_str) {
                        if !text.is_empty() {
                            sink(StreamChunk::Reasoning(text.to_string()));
                        }
                    }
                } else if kind == "text_delta" {
                    if let Some(text) = delta.get("text").and_then(Value::as_str) {
                        if !text.is_empty() {
                            sink(StreamChunk::Content(text.to_string()));
                        }
                    }
                } else if kind == "input_json_delta" {
                    let block_index = value.get("index").and_then(Value::as_u64).unwrap_or(0);
                    if let Some(partial) = delta.get("partial_json").and_then(Value::as_str) {
                        if let Some((_, call)) = tool_calls
                            .iter_mut()
                            .find(|(index, _)| *index == block_index)
                        {
                            call.arguments.push_str(partial);
                        }
                    }
                }
            }
            "message_delta" => {
                output_tokens = value
                    .pointer("/usage/output_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(output_tokens as u64) as u32;
                if let Some(cached) = value
                    .pointer("/usage/cache_read_input_tokens")
                    .and_then(Value::as_u64)
                {
                    cached_tokens = cached as u32;
                }
                if input_tokens + output_tokens > 0 {
                    sink(StreamChunk::Usage(Usage {
                        prompt_tokens: input_tokens,
                        context_tokens: input_tokens,
                        completion_tokens: output_tokens,
                        total_tokens: input_tokens + output_tokens,
                        cached_tokens,
                    }));
                }
                if let Some(reason) = value.pointer("/delta/stop_reason").and_then(Value::as_str) {
                    finish = Some(map_finish(reason));
                }
            }
            "message_stop" => {
                if finish.is_none() {
                    finish = Some("stop".into());
                }
            }
            _ => {}
        }
        Ok(())
    })
    .await?;

    if !tool_calls.is_empty() {
        sink(StreamChunk::ToolCalls(
            tool_calls.into_iter().map(|(_, call)| call).collect(),
        ));
    }
    if let Some(reason) = finish {
        sink(StreamChunk::Finish(reason));
    }
    Ok(())
}

fn build_payload(request: &ChatRequest) -> Value {
    let mut messages = Vec::new();
    let mut pending_tool_results: Vec<Value> = Vec::new();
    for message in &request.messages {
        if message.role == "tool" {
            pending_tool_results.push(json!({
                "type": "tool_result",
                "tool_use_id": message.tool_call_id.clone().unwrap_or_default(),
                "content": message.content
            }));
            continue;
        }
        if !pending_tool_results.is_empty() {
            messages.push(json!({
                "role": "user",
                "content": std::mem::take(&mut pending_tool_results)
            }));
        }
        if message.role == "assistant" {
            let mut content = Vec::new();
            if !message.content.is_empty() {
                content.push(json!({"type": "text", "text": message.content}));
            }
            for call in &message.tool_calls {
                let input: Value =
                    serde_json::from_str(&call.arguments).unwrap_or_else(|_| json!({}));
                content.push(json!({
                    "type": "tool_use",
                    "id": call.id,
                    "name": call.name,
                    "input": input
                }));
            }
            if content.is_empty() {
                content.push(json!({"type": "text", "text": " "}));
            }
            messages.push(json!({"role": "assistant", "content": content}));
        } else {
            let mut content = Vec::new();
            if !message.content.is_empty() {
                content.push(json!({"type": "text", "text": message.content}));
            }
            for image in &message.images {
                content.push(json!({
                    "type": "image",
                    "source": {
                        "type": "base64",
                        "media_type": image.mime,
                        "data": image.base64
                    }
                }));
            }
            if content.is_empty() {
                content.push(json!({"type": "text", "text": " "}));
            }
            messages.push(json!({"role": "user", "content": content}));
        }
    }
    if !pending_tool_results.is_empty() {
        messages.push(json!({
            "role": "user",
            "content": pending_tool_results
        }));
    }
    let mut max_tokens = request.max_tokens.max(256);
    let mut payload = json!({
        "model": request.model,
        "messages": messages,
        "max_tokens": max_tokens,
        "stream": true,
    });
    if !request.system.trim().is_empty() {
        payload["system"] = json!(request.system);
    }
    if !request.tools.is_empty() {
        let tools: Vec<Value> = request
            .tools
            .iter()
            .map(|tool| {
                json!({
                    "name": tool.name,
                    "description": tool.description,
                    "input_schema": tool.parameters
                })
            })
            .collect();
        payload["tools"] = json!(tools);
    }
    if let Some(temperature) = request.temperature {
        payload["temperature"] = json!(temperature);
    }
    if let Some(budget) = thinking_budget(&request.reasoning_effort) {
        max_tokens = max_tokens.max(budget + 1024);
        payload["max_tokens"] = json!(max_tokens);
        payload["thinking"] = json!({"type": "enabled", "budget_tokens": budget});
    }
    payload
}

fn thinking_budget(effort: &str) -> Option<u32> {
    match effort {
        "low" => Some(1024),
        "medium" => Some(4096),
        "high" => Some(8192),
        _ => None,
    }
}

fn handle_full_response(value: &Value, sink: &mut (dyn FnMut(StreamChunk) + Send)) -> AppResult<()> {
    if let Some(error) = value.get("error") {
        let message = http::extract_error_message(&value.to_string())
            .or_else(|| error.get("message").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_else(|| "Claude 返回错误".into());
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
                .get("cache_read_input_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0) as u32,
        }));
    }
    let mut tool_calls = Vec::new();
    if let Some(content) = value.get("content").and_then(Value::as_array) {
        for block in content {
            match block.get("type").and_then(Value::as_str) {
                Some("text") => {
                    if let Some(text) = block.get("text").and_then(Value::as_str) {
                        sink(StreamChunk::Content(text.to_string()));
                    }
                }
                Some("thinking") => {
                    if let Some(text) = block.get("thinking").and_then(Value::as_str) {
                        sink(StreamChunk::Reasoning(text.to_string()));
                    }
                }
                Some("tool_use") => {
                    let input = block.get("input").cloned().unwrap_or(Value::Null);
                    tool_calls.push(ToolCall {
                        id: block
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        name: block
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        arguments: input.to_string(),
                    });
                }
                _ => {}
            }
        }
    }
    if !tool_calls.is_empty() {
        sink(StreamChunk::ToolCalls(tool_calls));
    }
    if let Some(reason) = value.get("stop_reason").and_then(Value::as_str) {
        sink(StreamChunk::Finish(map_finish(reason)));
    }
    Ok(())
}

fn map_finish(reason: &str) -> String {
    match reason {
        "end_turn" | "stop_sequence" => "stop".into(),
        "max_tokens" => "length".into(),
        "tool_use" => "tool_calls".into(),
        other => other.into(),
    }
}

fn is_json(response: &reqwest::Response) -> bool {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("application/json"))
}
