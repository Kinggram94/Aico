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
    let model = request.model.trim().trim_start_matches("models/");
    let url = http::gemini_endpoint(&provider.base_url, model, true)?;
    let headers = http::auth_headers(provider)?;
    let payload = build_payload(request);
    let response = http::send_json(client, &url, headers, &payload).await?;

    if is_json(&response) {
        let value: Value = response.json().await.map_err(http::map_reqwest)?;
        return handle_json_value(&value, sink);
    }

    let mut finish: Option<String> = None;
    http::stream_sse(response, cancel, |_event, data| {
        if data.trim().is_empty() {
            return Ok(());
        }
        let value: Value = serde_json::from_str(data)
            .map_err(|_| AppError::upstream("Gemini 返回了无法解析的数据", false, None))?;
        handle_chunk(&value, sink, &mut finish)?;
        Ok(())
    })
    .await?;
    if let Some(reason) = finish {
        sink(StreamChunk::Finish(reason));
    }
    Ok(())
}

fn build_payload(request: &ChatRequest) -> Value {
    let mut contents = Vec::new();
    for message in &request.messages {
        if message.role == "tool" {
            contents.push(json!({
                "role": "user",
                "parts": [{
                    "functionResponse": {
                        "name": message.name.clone().unwrap_or_default(),
                        "response": {"result": message.content}
                    }
                }]
            }));
            continue;
        }
        let role = if message.role == "assistant" { "model" } else { "user" };
        let mut parts = Vec::new();
        if !message.content.is_empty() {
            parts.push(json!({"text": message.content}));
        }
        for call in &message.tool_calls {
            let args: Value =
                serde_json::from_str(&call.arguments).unwrap_or_else(|_| json!({}));
            parts.push(json!({
                "functionCall": {"name": call.name, "args": args}
            }));
        }
        for image in &message.images {
            parts.push(json!({"inlineData": {"mimeType": image.mime, "data": image.base64}}));
        }
        if parts.is_empty() {
            parts.push(json!({"text": " "}));
        }
        contents.push(json!({"role": role, "parts": parts}));
    }
    let mut generation = json!({"maxOutputTokens": request.max_tokens.max(256)});
    if let Some(temperature) = request.temperature {
        generation["temperature"] = json!(temperature);
    }
    if request.reasoning_effort != "auto" {
        let include = request.reasoning_effort != "off";
        let mut thinking = json!({"includeThoughts": include});
        if include {
            let budget = match request.reasoning_effort.as_str() {
                "low" => 1024,
                "medium" => 4096,
                "high" => 8192,
                _ => 0,
            };
            if budget > 0 {
                thinking["thinkingBudget"] = json!(budget);
            }
        }
        generation["thinkingConfig"] = thinking;
    }
    let mut payload = json!({
        "contents": contents,
        "generationConfig": generation,
    });
    if !request.system.trim().is_empty() {
        payload["systemInstruction"] = json!({"parts": [{"text": request.system}]});
    }
    if !request.tools.is_empty() {
        let declarations: Vec<Value> = request
            .tools
            .iter()
            .map(|tool| {
                json!({
                    "name": tool.name,
                    "description": tool.description,
                    "parameters": sanitize_schema(&tool.parameters)
                })
            })
            .collect();
        payload["tools"] = json!([{"functionDeclarations": declarations}]);
    }
    payload
}

fn sanitize_schema(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, item) in map {
                if matches!(
                    key.as_str(),
                    "additionalProperties"
                        | "$schema"
                        | "$defs"
                        | "default"
                        | "examples"
                        | "oneOf"
                        | "anyOf"
                        | "allOf"
                ) {
                    continue;
                }
                out.insert(key.clone(), sanitize_schema(item));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(sanitize_schema).collect()),
        other => other.clone(),
    }
}

fn handle_chunk(
    value: &Value,
    sink: &mut (dyn FnMut(StreamChunk) + Send),
    finish: &mut Option<String>,
) -> AppResult<()> {
    if let Some(error) = value.get("error") {
        let message = http::extract_error_message(&value.to_string())
            .or_else(|| error.get("message").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_else(|| "Gemini 返回错误".into());
        return Err(AppError::upstream(message, false, None));
    }
    if let Some(reason) = value.pointer("/promptFeedback/blockReason").and_then(Value::as_str) {
        return Err(AppError::upstream(
            format!("Gemini 拒绝了这次请求：{reason}"),
            false,
            None,
        ));
    }
    if let Some(usage) = value.get("usageMetadata") {
        let prompt = usage.get("promptTokenCount").and_then(Value::as_u64).unwrap_or(0) as u32;
        let completion = usage
            .get("candidatesTokenCount")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32;
        let total = usage
            .get("totalTokenCount")
            .and_then(Value::as_u64)
            .unwrap_or(u64::from(prompt + completion)) as u32;
        if total > 0 {
            sink(StreamChunk::Usage(Usage {
                prompt_tokens: prompt,
                context_tokens: prompt,
                completion_tokens: completion,
                total_tokens: total,
                cached_tokens: usage
                    .get("cachedContentTokenCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as u32,
            }));
        }
    }
    let Some(candidate) = value
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
    else {
        return Ok(());
    };
    if let Some(parts) = candidate.pointer("/content/parts").and_then(Value::as_array) {
        for part in parts {
            if let Some(call) = part.get("functionCall") {
                let name = call
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                if !name.is_empty() {
                    let args = call.get("args").cloned().unwrap_or_else(|| json!({}));
                    sink(StreamChunk::ToolCalls(vec![ToolCall {
                        id: String::new(),
                        name,
                        arguments: args.to_string(),
                    }]));
                }
            }
            let thought = part.get("thought").and_then(Value::as_bool).unwrap_or(false);
            if let Some(text) = part.get("text").and_then(Value::as_str) {
                if text.is_empty() {
                    continue;
                }
                if thought {
                    sink(StreamChunk::Reasoning(text.to_string()));
                } else {
                    sink(StreamChunk::Content(text.to_string()));
                }
            }
        }
    }
    if let Some(reason) = candidate.get("finishReason").and_then(Value::as_str) {
        *finish = Some(map_finish(reason));
    }
    Ok(())
}

fn handle_json_value(value: &Value, sink: &mut (dyn FnMut(StreamChunk) + Send)) -> AppResult<()> {
    if let Some(items) = value.as_array() {
        for item in items {
            let mut finish = None;
            handle_chunk(item, sink, &mut finish)?;
            if let Some(reason) = finish {
                sink(StreamChunk::Finish(reason));
            }
        }
    } else {
        let mut finish = None;
        handle_chunk(value, sink, &mut finish)?;
        if let Some(reason) = finish {
            sink(StreamChunk::Finish(reason));
        }
    }
    Ok(())
}

fn map_finish(reason: &str) -> String {
    match reason {
        "STOP" => "stop".into(),
        "MAX_TOKENS" => "length".into(),
        "SAFETY" | "RECITATION" | "BLOCKLIST" | "PROHIBITED_CONTENT" => "content_filter".into(),
        other => other.to_lowercase(),
    }
}

fn is_json(response: &reqwest::Response) -> bool {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("application/json"))
}
