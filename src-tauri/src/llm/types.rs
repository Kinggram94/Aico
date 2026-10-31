use crate::models::Usage;

#[derive(Debug, Clone)]
pub struct ImagePart {
    pub mime: String,
    pub base64: String,
}

#[derive(Debug, Clone)]
pub struct ToolDef {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

#[derive(Debug, Clone, Default)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    pub images: Vec<ImagePart>,
    pub reasoning: Option<String>,
    pub tool_calls: Vec<ToolCall>,
    pub tool_call_id: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ChatRequest {
    pub model: String,
    pub system: String,
    pub messages: Vec<ChatMessage>,
    pub temperature: Option<f32>,
    pub max_tokens: u32,
    pub reasoning_effort: String,
    pub tools: Vec<ToolDef>,
}

#[derive(Debug, Clone)]
pub enum StreamChunk {
    Content(String),
    Reasoning(String),
    ToolCalls(Vec<ToolCall>),
    Usage(Usage),
    Finish(String),
}

pub fn estimate_text_tokens(text: &str) -> u32 {
    if text.is_empty() {
        return 0;
    }
    let mut cjk = 0u32;
    let mut other = 0u32;
    for ch in text.chars() {
        if ('\u{3400}'..='\u{9fff}').contains(&ch) || ('\u{f900}'..='\u{faff}').contains(&ch) {
            cjk += 1;
        } else {
            other += 1;
        }
    }
    (cjk as f32 * 1.1 + other as f32 / 3.6).ceil() as u32
}

pub fn estimate_request_tokens(request: &ChatRequest) -> u32 {
    let mut total = estimate_text_tokens(&request.system);
    for tool in &request.tools {
        total += estimate_text_tokens(&tool.name) + estimate_text_tokens(&tool.description) + 30;
        if let Ok(raw) = serde_json::to_string(&tool.parameters) {
            total += estimate_text_tokens(&raw);
        }
    }
    for message in &request.messages {
        total += estimate_text_tokens(&message.content) + 4;
        for call in &message.tool_calls {
            total += estimate_text_tokens(&call.name) + estimate_text_tokens(&call.arguments) + 8;
        }
        for _ in &message.images {
            total += 800;
        }
    }
    total
}

pub fn estimate_usage(request: &ChatRequest, completion: &str) -> Usage {
    let prompt = estimate_request_tokens(request);
    let completion_tokens = estimate_text_tokens(completion);
    Usage {
        prompt_tokens: prompt,
        completion_tokens,
        total_tokens: prompt + completion_tokens,
        cached_tokens: 0,
        context_tokens: prompt,
    }
}
