//! 资源调度器：优先级 ComfyUI 生成 > 本地大模型 > 音坊。
//!
//! 1. ComfyUI 任务串行；开始前强制卸载音坊、全卸聊天模型，任务后 `/free` 并尽快复位聊天模型；
//! 2. 音坊最低优先级：不与 ComfyUI 并发生成，不抢占其他模型，显存不足直接拒绝，卸载后不自动拉起；
//! 3. 启动本地大模型时由 llm_runtime 负责清理音坊与 ComfyUI 显存；
//! 4. 总开关关闭时完全手动，不做任何自动让位或清理；
//! 5. 调度策略不直接依赖 Tauri，宿主能力由 lib.rs 注入，便于单测。

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};

use tokio::sync::Semaphore;

use crate::llm_runtime::metrics;
pub use crate::vram_policy::{TaskClass, VramBudgets};

#[derive(Debug, Clone)]
pub struct RunningLlm {
    pub model_id: String,
    pub profile_id: String,
    pub model_name: String,
}

pub trait SchedulerHost: Send + Sync {
    fn scheduling_enabled(&self) -> bool;
    fn vram_budgets(&self) -> VramBudgets;
    fn current_llm(&self) -> Option<RunningLlm>;
    fn llm_exiting(&self) -> bool;
    fn stop_llm(&self) -> Result<(), String>;
    fn start_llm(&self, model_id: String, profile_id: String) -> Result<(), String>;
    fn stop_audio(&self) -> Result<bool, String>;
    fn comfy_busy(&self) -> Option<bool>;
    fn log(&self, line: String);
    fn free_comfy(&self) -> Pin<Box<dyn Future<Output = ()> + Send>>;
}

static HOST: OnceLock<Arc<dyn SchedulerHost>> = OnceLock::new();
static TASK_PERMIT: OnceLock<Arc<Semaphore>> = OnceLock::new();

pub fn set_host(host: Arc<dyn SchedulerHost>) {
    let _ = HOST.set(host);
    let _ = TASK_PERMIT.set(Arc::new(Semaphore::new(1)));
}

fn host() -> Option<Arc<dyn SchedulerHost>> {
    HOST.get().cloned()
}

fn permit() -> Option<Arc<Semaphore>> {
    TASK_PERMIT.get().cloned()
}

/// 是否有 Aico 发起的 ComfyUI 任务正在运行（含任务后清理阶段）。
pub fn comfy_task_active() -> bool {
    permit().is_some_and(|sem| sem.available_permits() == 0)
}

fn log_line(line: impl Into<String>) {
    if let Some(host) = host() {
        host.log(line.into());
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum YieldMode {
    Noop,
    Stop,
}

/// 让位凭据：记录被卸载前的聊天模型，任务结束后据此复位。
pub struct YieldTicket {
    mode: YieldMode,
    audio_stopped: bool,
    model_id: Option<String>,
    profile_id: Option<String>,
    /// 聊天模型停止后测得的空闲显存：复位前要等 ComfyUI 释放到这一水位。
    restore_free_mb: Option<f64>,
    _permit: Option<tokio::sync::OwnedSemaphorePermit>,
}

fn task_label(class: TaskClass) -> &'static str {
    match class {
        TaskClass::NoneTask => "任务",
        TaskClass::ComfyImage => "生图",
        TaskClass::ComfyVideo => "视频",
        TaskClass::AudioTts => "音坊",
    }
}

/// 生成任务入口：按优先级让位并持有 ComfyUI 串行许可。
pub fn yield_for_task(class: TaskClass) -> Result<VramGuard, String> {
    if class == TaskClass::NoneTask {
        return Ok(VramGuard { ticket: None });
    }
    let Some(host) = host() else {
        return Ok(VramGuard { ticket: None });
    };
    // 总开关关闭：不做任何自动让位、清理或并发限制，完全还原手动行为。
    if !host.scheduling_enabled() {
        return Ok(VramGuard { ticket: None });
    }

    // 音坊最低优先级：不占用 ComfyUI 许可、不抢占，显存不够就拒绝。
    if class == TaskClass::AudioTts {
        let comfy_running = comfy_task_active() || host.comfy_busy() == Some(true);
        let need_mb = host.vram_budgets().need_mb(class);
        let free_mb = free_vram_mb();
        if !crate::vram_policy::audio_task_allowed(comfy_running, free_mb, need_mb) {
            if comfy_running {
                return Err(
                    "ComfyUI 正在生成，请等当前任务完成后再使用音坊".to_string(),
                );
            }
            return Err(match free_mb {
                Some(free) => format!(
                    "显存不足（空闲 {free:.0}MiB < 音坊预算 {need_mb:.0}MiB），请先停止本地大模型或等待 ComfyUI 完成"
                ),
                None => "显存不足：无法读取显存，请先停止本地大模型".to_string(),
            });
        }
        log_line(match free_mb {
            Some(free) => format!(
                "显存调度：音坊任务开始（最低优先级，不抢占其他模型；空闲 {free:.0}MiB）"
            ),
            None => "显存调度：音坊任务开始（最低优先级，不抢占其他模型）".into(),
        });
        return Ok(VramGuard { ticket: None });
    }

    // ComfyUI 优先级最高：同一时刻只放行一个 Aico ComfyUI 任务。
    let Some(permit_arc) = permit() else {
        return Ok(VramGuard { ticket: None });
    };
    let permit = permit_arc
        .clone()
        .try_acquire_owned()
        .map_err(|_| "已有生成任务在运行，请等待完成后再提交".to_string())?;
    let budgets = host.vram_budgets();

    // 音坊直接卸载，任务结束也不自动拉起。
    let mut audio_stopped = false;
    match host.stop_audio() {
        Ok(true) => {
            audio_stopped = true;
            log_line("显存调度：ComfyUI 优先，音坊已卸载（不自动拉起）");
        }
        Ok(false) => {}
        Err(error) => log_line(format!(
            "显存调度：音坊停止失败：{error}（继续让 ComfyUI 优先）"
        )),
    }

    // 大模型全卸，任务结束后尽快复位。
    let mut mode = YieldMode::Noop;
    let mut model_id = None;
    let mut profile_id = None;
    let mut restore_free_mb = None;
    if let Some(running) = host.current_llm() {
        log_line(format!(
            "显存调度：ComfyUI 优先，全卸聊天模型（{}）",
            running.model_name
        ));
        match host.stop_llm() {
            Ok(()) => {
                mode = YieldMode::Stop;
                model_id = Some(running.model_id);
                profile_id = Some(running.profile_id);
                restore_free_mb = sample_free_vram_mb();
            }
            Err(error) => log_line(format!(
                "显存调度：停止聊天模型失败：{error}（生成可能显存不足）"
            )),
        }
    }

    match free_vram_mb() {
        Some(free) => {
            let budget = budgets.budget_mb(class);
            if free < budget {
                log_line(format!(
                    "显存调度：清理后空闲 {free:.0}MiB < {}参考预算 {budget:.0}MiB，生成可能变慢或失败",
                    task_label(class)
                ));
            } else {
                log_line(format!(
                    "显存调度：ComfyUI 优先，清理后空闲 {free:.0}MiB（参考预算 {budget:.0}MiB）"
                ));
            }
        }
        None => log_line("显存调度：无法读取显存，ComfyUI 直接生成"),
    }

    Ok(VramGuard {
        ticket: Some(YieldTicket {
            mode,
            audio_stopped,
            model_id,
            profile_id,
            restore_free_mb,
            _permit: Some(permit),
        }),
    })
}

fn free_vram_mb() -> Option<f64> {
    let stats = metrics::query_gpu_stats()?;
    Some(stats.memory_total_mb? - stats.memory_used_mb?)
}

/// 停模后采样几帧，取最高空闲值（避开驱动延迟释放造成的偏低读数）。
fn sample_free_vram_mb() -> Option<f64> {
    let mut best: Option<f64> = None;
    for _ in 0..3 {
        if let Some(free) = free_vram_mb() {
            best = Some(best.map_or(free, |value| value.max(free)));
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    best
}

/// 任务后清理：ComfyUI 任务 `/free` 后尽快复位聊天模型；音坊保持停止。
async fn cleanup_after_task(ticket: YieldTicket) {
    let Some(host) = host() else { return };
    // 应用已进入退出清理：不再复位聊天模型（避免退出后拉起孤儿引擎）
    if host.llm_exiting() {
        log_line("显存调度：应用正在退出，跳过聊天模型复位");
        return;
    }
    let restore_free_mb = ticket.restore_free_mb;
    // 刚完成的任务可能还没从 /queue 消失，稍等再判断是否有新的 ComfyUI 任务。
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    // 外部/手动 ComfyUI 任务仍在跑时，绝不 /free，也不复位聊天模型抢占显存。
    match host.comfy_busy() {
        Some(true) => {
            log_line("显存调度：ComfyUI 仍有任务，保持让位，跳过清理与聊天模型复位");
            return;
        }
        Some(false) => host.free_comfy().await,
        None => {
            log_line("显存调度：无法确认 ComfyUI 队列，保守跳过清理与聊天模型复位");
            return;
        }
    }
    if ticket.audio_stopped {
        log_line("显存调度：音坊保持停止，不自动拉起");
    }
    if ticket.mode == YieldMode::Stop {
        // 生成期间用户可能已经手动启动/切换了别的模型或推理架构：不要覆盖用户选择。
        if host.current_llm().is_some() {
            log_line("显存调度：检测到已有聊天模型在运行，跳过复位");
            return;
        }
        if let Some(target) = restore_free_mb {
            log_line(format!(
                "显存调度：等待 ComfyUI 释放显存（目标空闲 ≥ {:.0}MiB）…",
                target - 256.0
            ));
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            loop {
                if free_vram_mb().is_some_and(|free| free + 256.0 >= target) {
                    break;
                }
                if std::time::Instant::now() >= deadline {
                    log_line("显存调度：等待显存释放超时，直接复位聊天模型");
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
        }
        // 等待期间用户可能刚启动/切换了模型：再次确认，避免复位把新模型顶掉。
        if host.current_llm().is_some() {
            log_line("显存调度：等待期间已有聊天模型启动，跳过复位");
            return;
        }
        // 等待期间也可能有新 ComfyUI 任务进入队列：ComfyUI 优先，放弃本次复位。
        if host.comfy_busy() != Some(false) {
            log_line("显存调度：ComfyUI 又有任务，跳过聊天模型复位");
            return;
        }
        let (Some(model_id), Some(profile_id)) = (ticket.model_id, ticket.profile_id) else {
            return;
        };
        log_line("显存调度：ComfyUI 结束，尽快复位聊天模型…");
        let host_for_restore = host.clone();
        let _ = tokio::task::spawn_blocking(move || {
            if let Err(error) = host_for_restore.start_llm(model_id, profile_id) {
                host_for_restore.log(format!("显存调度：聊天模型复位失败：{error}"));
            }
        })
        .await;
    }
}

/// POST /free：卸载 ComfyUI 已加载模型并清空内存缓存（本机 8188 未运行时静默跳过）。
pub async fn comfy_free() {
    if let Some(host) = host() {
        host.free_comfy().await;
    }
}

/// RAII 守卫：任务函数任何返回路径（成功/失败/取消）都会触发清理与复位。
pub struct VramGuard {
    ticket: Option<YieldTicket>,
}

impl Drop for VramGuard {
    fn drop(&mut self) {
        if let Some(ticket) = self.ticket.take() {
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(cleanup_after_task(ticket));
            }
        }
    }
}
