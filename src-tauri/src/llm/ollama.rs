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
    let url = http::ollama_endpoint(&provider.base_url, "/api/chat")?;
    let headers = http::auth_headers(provider)?;
    let mut payload = build_payload(request);
    let response = match http::send_json(client, &url, headers.clone(), &payload).await {
        Ok(response) => response,
        Err(error) => {
            if payload.get("think").is_some()
                && (error.to_string().contains("think") || error.to_string().contains("unknown field"))
            {
                if let Some(map) = payload.as_object_mut() {
                    map.remove("think");
                }
                http::send_json(client, &url, headers, &payload).await?
            } else {
                return Err(error);
            }
        }
    };

    let mut finish: Option<String> = None;
    let mut usage: Option<Usage> = None;
    http::stream_ndjson(response, cancel, |line| {
        let value: Value = serde_json::from_str(line)
            .map_err(|_| AppError::upstream("Ollama 返回了无法解析的数据", false, None))?;
        if let Some(error) = value.get("error") {
            let message = error
                .as_str()
                .map(str::to_string)
                .or_else(|| http::extract_error_message(&value.to_string()))
                .unwrap_or_else(|| "Ollama 返回错误".into());
            return Err(AppError::upstream(message, false, None));
        }
        if let Some(message) = value.get("message") {
            if let Some(thinking) = message.get("thinking").and_then(Value::as_str) {
                if !thinking.is_empty() {
                    sink(StreamChunk::Reasoning(thinking.to_string()));
                }
            }
            if let Some(content) = message.get("content").and_then(Value::as_str) {
                if !content.is_empty() {
                    sink(StreamChunk::Content(content.to_string()));
                }
            }
            if let Some(calls) = message.get("tool_calls").and_then(Value::as_array) {
                let mut tool_calls = Vec::new();
                for call in calls {
                    let name = call
                        .pointer("/function/name")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    if name.is_empty() {
                        continue;
                    }
                    let args = call
                        .pointer("/function/arguments")
                        .cloned()
                        .unwrap_or_else(|| json!({}));
                    let arguments = if let Some(text) = args.as_str() {
                        text.to_string()
                    } else {
                        args.to_string()
                    };
                    tool_calls.push(ToolCall {
                        id: String::new(),
                        name,
                        arguments,
                    });
                }
                if !tool_calls.is_empty() {
                    sink(StreamChunk::ToolCalls(tool_calls));
                }
            }
        }
        if value.get("done").and_then(Value::as_bool).unwrap_or(false) {
            let prompt = value.get("prompt_eval_count").and_then(Value::as_u64).unwrap_or(0) as u32;
            let completion = value.get("eval_count").and_then(Value::as_u64).unwrap_or(0) as u32;
            if prompt + completion > 0 {
                usage = Some(Usage {
                    prompt_tokens: prompt,
                    context_tokens: prompt,
                    completion_tokens: completion,
                    total_tokens: prompt + completion,
                    cached_tokens: 0,
                });
                sink(StreamChunk::Usage(usage.clone().unwrap()));
            }
            finish = Some(match value.get("done_reason").and_then(Value::as_str) {
                Some("length") => "length".into(),
                _ => "stop".into(),
            });
        }
        Ok(())
    })
    .await?;
    if let Some(reason) = finish {
        sink(StreamChunk::Finish(reason));
    }
    let _ = usage;
    Ok(())
}

fn build_payload(request: &ChatRequest) -> Value {
    let mut messages = Vec::new();
    if !request.system.trim().is_empty() {
        messages.push(json!({"role": "system", "content": request.system}));
    }
    for message in &request.messages {
        if message.role == "tool" {
            messages.push(json!({
                "role": "tool",
                "content": message.content,
                "tool_name": message.name.clone().unwrap_or_default()
            }));
            continue;
        }
        if message.role == "assistant" && !message.tool_calls.is_empty() {
            let calls: Vec<Value> = message
                .tool_calls
                .iter()
                .map(|call| {
                    let args: Value =
                        serde_json::from_str(&call.arguments).unwrap_or_else(|_| json!({}));
                    json!({
                        "function": {
                            "name": call.name,
                            "arguments": args
                        }
                    })
                })
                .collect();
            messages.push(json!({
                "role": "assistant",
                "content": message.content,
                "tool_calls": calls
            }));
            continue;
        }
        let role = if message.role == "assistant" {
            "assistant"
        } else {
            "user"
        };
        let mut item = json!({"role": role, "content": message.content});
        if role == "user" && !message.images.is_empty() {
            item["images"] = json!(message
                .images
                .iter()
                .map(|image| image.base64.clone())
                .collect::<Vec<_>>());
        }
        messages.push(item);
    }
    let mut options = json!({"num_predict": request.max_tokens.max(256)});
    if let Some(temperature) = request.temperature {
        options["temperature"] = json!(temperature);
    }
    let mut payload = json!({
        "model": request.model,
        "messages": messages,
        "stream": true,
        "options": options,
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
    }
    if request.reasoning_effort != "auto" {
        payload["think"] = json!(request.reasoning_effort != "off");
    }
    payload
}
