//! 独立的显存预算/任务分类策略，不依赖 Tauri，便于单测。

const BUDGET_IMAGE_MB: f64 = 6000.0;
const BUDGET_VIDEO_MB: f64 = 14000.0;
const BUDGET_AUDIO_MB: f64 = 5000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VramBudgets {
    pub image_mb: f64,
    pub video_mb: f64,
    pub audio_mb: f64,
    pub safety_margin_mb: f64,
}

impl Default for VramBudgets {
    fn default() -> Self {
        Self {
            image_mb: BUDGET_IMAGE_MB,
            video_mb: BUDGET_VIDEO_MB,
            audio_mb: BUDGET_AUDIO_MB,
            safety_margin_mb: 1024.0,
        }
    }
}

impl VramBudgets {
    pub fn budget_mb(self, class: TaskClass) -> f64 {
        match class {
            TaskClass::NoneTask => 0.0,
            TaskClass::ComfyImage => self.image_mb,
            TaskClass::ComfyVideo => self.video_mb,
            TaskClass::AudioTts => self.audio_mb,
        }
    }

    pub fn need_mb(self, class: TaskClass) -> f64 {
        self.budget_mb(class) + self.safety_margin_mb
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TaskClass {
    NoneTask,
    ComfyImage,
    ComfyVideo,
    AudioTts,
}

impl TaskClass {
    pub(crate) fn for_workflow(kind: &str, outputs: &[String]) -> Self {
        let video = kind.eq_ignore_ascii_case("video")
            || outputs.iter().any(|output| output.to_lowercase().contains("video"));
        if video {
            TaskClass::ComfyVideo
        } else {
            TaskClass::ComfyImage
        }
    }
}

/// 启动本地大模型所需的显存估算：模型体积 + 安全余量 + 运行时开销。
pub fn llm_vram_need_mb(model_bytes: u64, safety_margin_mb: f64) -> f64 {
    let model_mb = model_bytes as f64 / (1024.0 * 1024.0);
    model_mb + safety_margin_mb.max(512.0) + 512.0
}

/// ComfyUI 生成期间不允许启动本地大模型（ComfyUI 优先级最高）。
pub fn comfy_blocks_llm_start(comfy_queue_busy: Option<bool>) -> bool {
    comfy_queue_busy != Some(false)
}

/// 音坊最低优先级：不抢占，也不与 ComfyUI 生成并发；显存不足时直接拒绝。
pub fn audio_task_allowed(
    comfy_task_running: bool,
    free_mb: Option<f64>,
    need_mb: f64,
) -> bool {
    !comfy_task_running && free_mb.map_or(true, |free| free >= need_mb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_local_workflows_by_kind_and_outputs() {
        assert_eq!(
            TaskClass::for_workflow("image", &["SaveImage".to_string()]),
            TaskClass::ComfyImage
        );
        assert_eq!(
            TaskClass::for_workflow("video", &["SaveVideo".to_string()]),
            TaskClass::ComfyVideo
        );
        assert_eq!(
            TaskClass::for_workflow("edit", &["VHS_VideoCombine".to_string()]),
            TaskClass::ComfyVideo
        );
        assert_eq!(
            TaskClass::for_workflow("edit", &["SaveImage".to_string()]),
            TaskClass::ComfyImage
        );
    }

    #[test]
    fn audio_has_a_vram_budget() {
        assert!(VramBudgets::default().budget_mb(TaskClass::AudioTts) >= 4096.0);
    }

    #[test]
    fn custom_budgets_drive_need() {
        let budgets = VramBudgets {
            image_mb: 7000.0,
            video_mb: 16000.0,
            audio_mb: 5200.0,
            safety_margin_mb: 1500.0,
        };
        assert_eq!(budgets.need_mb(TaskClass::ComfyImage), 8500.0);
        assert_eq!(budgets.need_mb(TaskClass::ComfyVideo), 17500.0);
        assert_eq!(budgets.need_mb(TaskClass::AudioTts), 6700.0);
        assert_eq!(budgets.need_mb(TaskClass::NoneTask), 1500.0);
    }

    #[test]
    fn llm_need_covers_model_and_margin() {
        let need = llm_vram_need_mb(13 * 1024 * 1024 * 1024, 1024.0);
        assert!((need - 14848.0).abs() < 1.0, "need={need}");
        assert!(llm_vram_need_mb(2 * 1024 * 1024 * 1024, 512.0) < 4096.0);
    }

    #[test]
    fn comfy_generation_blocks_llm_start() {
        assert!(comfy_blocks_llm_start(Some(true)));
        assert!(comfy_blocks_llm_start(None));
        assert!(!comfy_blocks_llm_start(Some(false)));
    }

    #[test]
    fn audio_yields_to_comfy_and_requires_vram() {
        assert!(!audio_task_allowed(true, Some(32000.0), 6000.0));
        assert!(audio_task_allowed(false, Some(8000.0), 6000.0));
        assert!(!audio_task_allowed(false, Some(5000.0), 6000.0));
        assert!(audio_task_allowed(false, None, 6000.0));
    }
}
