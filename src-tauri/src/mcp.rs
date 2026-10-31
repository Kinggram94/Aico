use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use reqwest::header::CONTENT_TYPE;
use reqwest::Client;
use serde_json::{json, Value};

use crate::error::{AppError, AppResult};
use crate::models::APP_VERSION;

pub struct McpClient {
    http: Client,
    mcp_url: String,
    session: Mutex<Option<String>>,
    next_id: AtomicU64,
    label: String,
}

impl McpClient {
    pub fn from_endpoint(raw: &str) -> AppResult<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(AppError::msg("请填写 MCP 地址"));
        }
        if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
            return Err(AppError::msg("MCP 地址必须以 http:// 或 https:// 开头"));
        }
        url::Url::parse(trimmed).map_err(|_| AppError::msg("MCP 地址格式无效"))?;
        let http = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self {
            http,
            mcp_url: trimmed.to_string(),
            session: Mutex::new(None),
            next_id: AtomicU64::new(1),
            label: "MCP".into(),
        })
    }

    pub async fn initialize(&self) -> AppResult<Value> {
        let value = self
            .rpc(
                "initialize",
                json!({
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": { "name": "Aico", "version": APP_VERSION }
                }),
                Duration::from_secs(15),
            )
            .await?;
        // Streamable HTTP 规范要求在 initialize 后发送 initialized 通知；旧服务不支持时忽略。
        let _ = self.notify("notifications/initialized").await;
        Ok(value)
    }

    pub async fn tools_list(&self) -> AppResult<Vec<Value>> {
        let mut tools = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let params = cursor
                .as_deref()
                .map(|value| json!({ "cursor": value }))
                .unwrap_or_else(|| json!({}));
            let result = self.rpc("tools/list", params, Duration::from_secs(20)).await?;
            if let Some(items) = result.get("tools").and_then(Value::as_array) {
                tools.extend(items.iter().cloned());
            }
            cursor = result
                .get("nextCursor")
                .and_then(Value::as_str)
                .map(str::to_string);
            if cursor.is_none() || tools.len() > 2000 {
                break;
            }
        }
        Ok(tools)
    }

    async fn notify(&self, method: &str) -> AppResult<()> {
        let mut request = self
            .http
            .post(&self.mcp_url)
            .timeout(Duration::from_secs(5))
            .header(CONTENT_TYPE, "application/json")
            .header("Accept", "application/json, text/event-stream")
            .json(&json!({ "jsonrpc": "2.0", "method": method }));
        if let Some(session) = self.session.lock().ok().and_then(|value| value.clone()) {
            request = request.header("Mcp-Session-Id", session);
        }
        let response = request
            .send()
            .await
            .map_err(|error| AppError::msg(format!("无法连接 {}：{error}", self.label)))?;
        let status = response.status();
        if !status.is_success() {
            return Err(AppError::msg(format!(
                "{} 通知返回 HTTP {}",
                self.label,
                status.as_u16()
            )));
        }
        Ok(())
    }

    pub async fn call_tool(
        &self,
        name: &str,
        arguments: Value,
        timeout: Duration,
    ) -> AppResult<Value> {
        self.rpc(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
            timeout,
        )
        .await
    }

    async fn rpc(&self, method: &str, params: Value, timeout: Duration) -> AppResult<Value> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut request = self
            .http
            .post(&self.mcp_url)
            .timeout(timeout)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json, text/event-stream")
            .json(&json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": method,
                "params": params
            }));
        if let Some(session) = self.session.lock().ok().and_then(|value| value.clone()) {
            request = request.header("Mcp-Session-Id", session);
        }
        let response = request
            .send()
            .await
            .map_err(|error| AppError::msg(format!("无法连接 {}：{error}", self.label)))?;
        let status = response.status();
        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_string();
        if let Some(session) = response
            .headers()
            .get("mcp-session-id")
            .and_then(|value| value.to_str().ok())
        {
            if let Ok(mut current) = self.session.lock() {
                *current = Some(session.to_string());
            }
        }
        let text = response
            .text()
            .await
            .map_err(|error| AppError::msg(format!("{} 返回读取失败（HTTP {status}）：{error}", self.label)))?;
        let body = parse_response_body(&text, &content_type, id)?;
        if let Some(error) = body.get("error") {
            let message = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("MCP 调用失败");
            return Err(AppError::msg(message.to_string()));
        }
        if !status.is_success() {
            return Err(AppError::msg(format!("{} 返回 HTTP {status}", self.label)));
        }
        body.get("result")
            .cloned()
            .ok_or_else(|| AppError::msg("MCP 响应缺少 result"))
    }

}

fn parse_response_body(text: &str, content_type: &str, request_id: u64) -> AppResult<Value> {
    let trimmed = text.trim();
    let is_sse = content_type
        .to_ascii_lowercase()
        .contains("text/event-stream")
        || trimmed.starts_with("event:")
        || trimmed.starts_with("data:");
    if !is_sse {
        return serde_json::from_str(trimmed)
            .map_err(|error| AppError::msg(format!("MCP 返回格式错误：{error}")));
    }

    let normalized = text.replace('\r', "");
    let mut fallback: Option<Value> = None;
    for block in normalized.split("\n\n") {
        let mut data_lines = Vec::new();
        for line in block.lines() {
            if let Some(value) = line.strip_prefix("data:") {
                data_lines.push(value.trim_start().to_string());
            }
        }
        if data_lines.is_empty() {
            continue;
        }
        let payload = data_lines.join("\n");
        let Ok(value) = serde_json::from_str::<Value>(&payload) else {
            continue;
        };
        let matched = value.get("id").and_then(Value::as_u64) == Some(request_id);
        let has_outcome = value.get("result").is_some() || value.get("error").is_some();
        if matched && has_outcome {
            return Ok(value);
        }
        if fallback.is_none() && has_outcome {
            fallback = Some(value);
        }
    }
    fallback.ok_or_else(|| AppError::msg("MCP 的 SSE 响应中没有找到 JSON-RPC 结果"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_json_response() {
        let body = r#"{"jsonrpc":"2.0","id":7,"result":{"ok":true}}"#;
        let value = parse_response_body(body, "application/json", 7).unwrap();
        assert_eq!(value.pointer("/result/ok").and_then(Value::as_bool), Some(true));
    }

    #[test]
    fn parses_sse_response_with_matching_id() {
        let body = "event: message\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\n\n\
                    event: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":8,\n\
                    data: \"result\":{\"tools\":[{\"name\":\"generate_image\"}]}}\n\n";
        let value = parse_response_body(body, "text/event-stream", 8).unwrap();
        assert_eq!(
            value.pointer("/result/tools/0/name").and_then(Value::as_str),
            Some("generate_image")
        );
    }
}
