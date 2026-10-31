pub mod engine_http;
pub mod outputs;
pub mod probe;
pub mod process;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub use process::AudioState;

/// 生成互斥与取消信号：引擎一次只处理一条请求，Aico 也保持单路生成。
#[derive(Clone, Default)]
pub struct AudioGenerationState {
    pub busy: Arc<AtomicBool>,
    pub cancel: Arc<AtomicBool>,
}
