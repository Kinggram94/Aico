use serde::Serialize;
use tauri::State;

use crate::schedule_tuner::{self, HardwareProfile};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleChange {
    pub label: String,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleOptimization {
    pub gpu_name: Option<String>,
    pub vram_total_mb: Option<f64>,
    pub system_ram_mb: Option<f64>,
    pub llm_model_mb: Option<f64>,
    pub audio_model_mb: Option<f64>,
    pub changes: Vec<ScheduleChange>,
    pub notes: Vec<String>,
}

fn gb(mb: u32) -> String {
    format!("{:.1} GB", f64::from(mb) / 1024.0)
}

fn minutes(value: u32) -> String {
    if value == 0 {
        "不自动卸载".into()
    } else {
        format!("{value} 分钟")
    }
}

fn on_off(value: bool) -> String {
    if value { "开启".into() } else { "关闭".into() }
}

fn push_change(
    changes: &mut Vec<ScheduleChange>,
    label: &str,
    before: String,
    after: String,
) {
    if before != after {
        changes.push(ScheduleChange {
            label: label.into(),
            before,
            after,
        });
    }
}

#[tauri::command]
pub fn optimize_local_schedule(
    state: State<'_, AppState>,
) -> Result<ScheduleOptimization, String> {
    let current = state.inner.settings.public();
    if !current.vram.enabled {
        return Err("请先开启资源调度优化".into());
    }
    let gpu = crate::llm_runtime::metrics::detect_gpu();
    let llm_model_mb = crate::llm_runtime::read_config(&state.inner.data_dir)
        .ok()
        .and_then(|config| {
            let model_id = config.preferred_model_id?;
            config
                .models
                .iter()
                .find(|model| model.id == model_id)
                .map(|model| model.size_bytes as f64 / (1024.0 * 1024.0))
        });
    let probe = crate::audio_runtime::probe::probe(&current.audio.engine_dir);
    let audio_model_mb = (probe.valid && probe.model_size_bytes > 0)
        .then(|| probe.model_size_bytes as f64 / (1024.0 * 1024.0));

    let profile = HardwareProfile {
        vram_total_mb: gpu.as_ref().map(|item| item.memory_total_mb),
        system_ram_mb: system_ram_mb(),
        llm_model_mb,
        audio_model_mb,
    };
    let recommendation = schedule_tuner::recommend(&profile, &current);

    let mut changes = Vec::new();
    push_change(
        &mut changes,
        "生图显存预算",
        gb(current.vram.image_budget_mb),
        gb(recommendation.vram.image_budget_mb),
    );
    push_change(
        &mut changes,
        "视频显存预算",
        gb(current.vram.video_budget_mb),
        gb(recommendation.vram.video_budget_mb),
    );
    push_change(
        &mut changes,
        "音坊显存预算",
        gb(current.vram.audio_budget_mb),
        gb(recommendation.vram.audio_budget_mb),
    );
    push_change(
        &mut changes,
        "安全余量",
        gb(current.vram.safety_margin_mb),
        gb(recommendation.vram.safety_margin_mb),
    );
    push_change(
        &mut changes,
        "本地模型空闲卸载",
        minutes(current.llm.idle_unload_minutes),
        minutes(recommendation.llm_idle_minutes),
    );
    push_change(
        &mut changes,
        "音坊空闲卸载",
        minutes(current.audio.idle_unload_minutes),
        minutes(recommendation.audio_idle_minutes),
    );
    push_change(
        &mut changes,
        "音坊随应用启动",
        on_off(current.audio.auto_start),
        on_off(recommendation.audio_auto_start),
    );
    push_change(
        &mut changes,
        "ComfyUI 启动参数",
        current.comfyui.launch_args.clone(),
        recommendation.comfy_launch_args.clone(),
    );

    let mut next = current;
    next.vram = recommendation.vram;
    next.llm.idle_unload_minutes = recommendation.llm_idle_minutes;
    next.audio.idle_unload_minutes = recommendation.audio_idle_minutes;
    next.audio.auto_start = recommendation.audio_auto_start;
    next.comfyui.launch_args = recommendation.comfy_launch_args;
    state
        .inner
        .settings
        .replace_settings(next)
        .map_err(|error| error.to_string())?;

    Ok(ScheduleOptimization {
        gpu_name: gpu.map(|item| item.name),
        vram_total_mb: profile.vram_total_mb,
        system_ram_mb: profile.system_ram_mb,
        llm_model_mb,
        audio_model_mb,
        changes,
        notes: recommendation.notes,
    })
}

#[cfg(windows)]
fn system_ram_mb() -> Option<f64> {
    use windows_sys::Win32::System::SystemInformation::{
        GlobalMemoryStatusEx, MEMORYSTATUSEX,
    };
    let mut status = MEMORYSTATUSEX::default();
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return None;
    }
    Some(status.ullTotalPhys as f64 / (1024.0 * 1024.0))
}

#[cfg(not(windows))]
fn system_ram_mb() -> Option<f64> {
    None
}
