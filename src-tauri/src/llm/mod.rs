pub mod agent;
pub mod anthropic;
pub mod gemini;
pub mod http;
pub mod ollama;
pub mod openai;
pub mod providers;
pub mod responses;
pub mod run;
pub mod types;

use reqwest::Client;
use crate::llm::types::{ChatRequest, StreamChunk};
use tokio_util::sync::CancellationToken;

use crate::error::AppResult;
use crate::models::ProviderConfig;

/// 复位/冷启动后模型仍在加载：上游返回 503 "still loading"。
/// 这类错误值得长等待（模型加载 30-90s），与普通瞬时错误区分。
pub fn is_model_loading(error: &crate::error::AppError) -> bool {
    let text = error.to_string();
    let lower = text.to_lowercase();
    text.contains("503")
        && (lower.contains("loading") || lower.contains("加载") || lower.contains("启动"))
}

/// 本地托管模型正在复位/换架构：除了 503 加载中，还包括端口尚未监听的连接拒绝。
pub fn is_runtime_recovering(
    error: &crate::error::AppError,
    provider: &ProviderConfig,
) -> bool {
    is_model_loading(error)
        || (provider.preset_id.as_deref() == Some(crate::llm_runtime::RUNTIME_PRESET_ID)
            && error.is_connection())
}

pub fn supports_tools(format: &str) -> bool {
    format != "codex_responses"
}

pub async fn stream_chat(
    client: &Client,
    provider: &ProviderConfig,
    request: &ChatRequest,
    cancel: &CancellationToken,
    sink: &mut (dyn FnMut(StreamChunk) + Send),
) -> AppResult<()> {
    // 本地托管模型可能因空闲被卸载：每次请求前按需拉起，并在此期间禁止空闲回收。
    let provider = crate::llm_runtime::idle::ensure_provider_ready(provider.clone())?;
    let _activity = (provider.preset_id.as_deref()
        == Some(crate::llm_runtime::RUNTIME_PRESET_ID))
        .then(crate::llm_runtime::idle::RequestActivity::start);
    match provider.request_format.as_str() {
        "claude" => anthropic::stream_chat(client, &provider, request, cancel, sink).await,
        "gemini" => gemini::stream_chat(client, &provider, request, cancel, sink).await,
        "ollama" => ollama::stream_chat(client, &provider, request, cancel, sink).await,
        "codex_responses" => responses::stream_chat(client, &provider, request, cancel, sink).await,
        _ => openai::stream_chat(client, &provider, request, cancel, sink).await,
    }
}
