//! 本地模型空闲判定与聊天前懒启动挂点。
//! 刻意不依赖 Tauri：测试二进制只链接这一层，避免把 UI DLL 拖进来。

use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::OnceLock;

use crate::error::AppResult;
use crate::models::{now_ms, ProviderConfig};

static LAST_ACTIVITY_MS: AtomicI64 = AtomicI64::new(0);
static ACTIVE_REQUESTS: AtomicUsize = AtomicUsize::new(0);
static ENSURE_HANDLER: OnceLock<EnsureHandler> = OnceLock::new();

type EnsureHandler = fn(ProviderConfig) -> AppResult<ProviderConfig>;

/// 由 lib.rs 注入：本地 Provider 未运行时按上次模型/预设拉起。
pub fn set_ensure_handler(handler: EnsureHandler) {
    let _ = ENSURE_HANDLER.set(handler);
}

pub fn ensure_provider_ready(provider: ProviderConfig) -> AppResult<ProviderConfig> {
    match ENSURE_HANDLER.get() {
        Some(handler) => handler(provider),
        None => Ok(provider),
    }
}

pub fn touch_activity() {
    LAST_ACTIVITY_MS.store(now_ms(), Ordering::SeqCst);
}

pub fn clear_activity() {
    LAST_ACTIVITY_MS.store(0, Ordering::SeqCst);
}

pub fn last_activity_ms() -> i64 {
    LAST_ACTIVITY_MS.load(Ordering::SeqCst)
}

pub fn active_requests() -> usize {
    ACTIVE_REQUESTS.load(Ordering::SeqCst)
}

/// 请求期间持有：既阻止空闲卸载，也让最后活动时间随请求结束刷新。
pub struct RequestActivity;

impl RequestActivity {
    pub fn start() -> Self {
        ACTIVE_REQUESTS.fetch_add(1, Ordering::SeqCst);
        touch_activity();
        Self
    }
}

impl Drop for RequestActivity {
    fn drop(&mut self) {
        ACTIVE_REQUESTS.fetch_sub(1, Ordering::SeqCst);
        touch_activity();
    }
}

/// 空闲判定：只有服务在运行、没有请求、且超过阈值才卸载。
pub fn should_idle_stop(
    running: bool,
    active: usize,
    idle_minutes: u32,
    last_activity_at: i64,
    now: i64,
) -> bool {
    if !running || active > 0 || idle_minutes == 0 || last_activity_at <= 0 {
        return false;
    }
    now.saturating_sub(last_activity_at) >= i64::from(idle_minutes) * 60_000
}

#[cfg(test)]
mod tests {
    use super::should_idle_stop;

    const MINUTE: i64 = 60_000;

    #[test]
    fn stops_only_after_threshold() {
        assert!(!should_idle_stop(true, 0, 15, 1_000, 1_000 + 14 * MINUTE));
        assert!(should_idle_stop(true, 0, 15, 1_000, 1_000 + 15 * MINUTE));
    }

    #[test]
    fn keeps_running_while_busy_or_disabled() {
        assert!(!should_idle_stop(true, 1, 15, 0, 99 * MINUTE));
        assert!(!should_idle_stop(false, 0, 15, 0, 99 * MINUTE));
        assert!(!should_idle_stop(true, 0, 0, 0, 99 * MINUTE));
        assert!(!should_idle_stop(true, 0, 15, 0, 99 * MINUTE));
    }
}
