//! 按本机显存/模型体积生成调度建议；纯逻辑，不联网、不依赖 Tauri。

use crate::models::{PublicSettings, VramSettings};

#[derive(Debug, Clone, Default)]
pub struct HardwareProfile {
    pub vram_total_mb: Option<f64>,
    pub system_ram_mb: Option<f64>,
    pub llm_model_mb: Option<f64>,
    pub audio_model_mb: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduleRecommendation {
    pub vram: VramSettings,
    pub llm_idle_minutes: u32,
    pub audio_idle_minutes: u32,
    pub comfy_launch_args: String,
    pub audio_auto_start: bool,
    pub notes: Vec<String>,
}

pub fn recommend(
    profile: &HardwareProfile,
    current: &PublicSettings,
) -> ScheduleRecommendation {
    let mut notes = Vec::new();
    let Some(total) = profile.vram_total_mb.filter(|value| *value >= 1024.0) else {
        notes.push("未检测到 NVIDIA 显存，保持现有调度设置".into());
        return ScheduleRecommendation {
            vram: current.vram.clone(),
            llm_idle_minutes: current.llm.idle_unload_minutes,
            audio_idle_minutes: current.audio.idle_unload_minutes,
            comfy_launch_args: current.comfyui.launch_args.clone(),
            audio_auto_start: current.audio.auto_start,
            notes,
        };
    };

    let safety = (total * 0.06).round().clamp(1024.0, 2048.0) as u32;
    let usable = (total - f64::from(safety) - 512.0).max(2048.0);
    let image = (total * 0.38).round().clamp(4500.0, 12000.0).min(usable) as u32;
    let video = (total * 0.78).round().max(14000.0).min(usable) as u32;
    let audio_floor = profile
        .audio_model_mb
        .map(|model_mb| (model_mb * 1.15 + 1024.0).round())
        .unwrap_or(5000.0)
        .max(3500.0);
    let audio = (total * 0.30)
        .round()
        .max(5000.0)
        .max(audio_floor)
        .min(8000.0)
        .min(usable) as u32;

    let base_idle = if total >= 30000.0 {
        45
    } else if total >= 22000.0 {
        30
    } else if total >= 15000.0 {
        15
    } else if total >= 11000.0 {
        10
    } else {
        5
    };
    let llm_idle_minutes = if current.llm.idle_unload_minutes == 0 {
        0
    } else {
        base_idle
    };
    let audio_idle_minutes = if current.audio.idle_unload_minutes == 0 {
        0
    } else {
        base_idle
    };
    if current.llm.idle_unload_minutes == 0 || current.audio.idle_unload_minutes == 0 {
        notes.push("空闲自动卸载已关闭（0 分钟），保持不动".into());
    }

    let audio_auto_start = current.audio.auto_start && total >= 22000.0;
    if current.audio.auto_start && !audio_auto_start {
        notes.push("显存小于 24 GB，已关闭音坊随应用启动，改由使用时拉起".into());
    }
    if video < 14000 {
        notes.push(format!(
            "显存 {:.0} GB：视频生成预算收敛到 {:.1} GB，长视频仍可能显存不足",
            total / 1024.0,
            f64::from(video) / 1024.0
        ));
    }
    if let Some(model_mb) = profile.llm_model_mb.filter(|value| *value > 0.0) {
        if model_mb > total * 0.85 {
            notes.push("当前大模型接近显存上限，空闲卸载后重新加载会更慢".into());
        }
    }

    let launch_args = ensure_flag(
        &ensure_flag(
            &current.comfyui.launch_args,
            "--cuda-device",
            "all",
        ),
        "--listen",
        "0.0.0.0",
    );

    ScheduleRecommendation {
        vram: VramSettings {
            enabled: current.vram.enabled,
            image_budget_mb: image,
            video_budget_mb: video,
            audio_budget_mb: audio,
            safety_margin_mb: safety,
        },
        llm_idle_minutes,
        audio_idle_minutes,
        comfy_launch_args: launch_args,
        audio_auto_start,
        notes,
    }
}

fn ensure_flag(args: &str, flag: &str, value: &str) -> String {
    let tokens: Vec<&str> = args.split_whitespace().collect();
    let present = tokens
        .iter()
        .any(|token| *token == flag || token.starts_with(&format!("{flag}=")));
    if present {
        return tokens.join(" ");
    }
    let mut next = tokens;
    next.push(flag);
    next.push(value);
    next.join(" ")
}

#[cfg(test)]
mod tests {
    use super::{recommend, HardwareProfile};
    use crate::models::SettingsFile;

    fn baseline() -> crate::models::PublicSettings {
        SettingsFile::default().public()
    }

    fn profile(vram: f64) -> HardwareProfile {
        HardwareProfile {
            vram_total_mb: Some(vram),
            system_ram_mb: Some(32768.0),
            llm_model_mb: Some(13312.0),
            audio_model_mb: Some(2600.0),
        }
    }

    #[test]
    fn sixteen_gb_keeps_video_baseline_and_relaxes_nothing() {
        let rec = recommend(&profile(16384.0), &baseline());
        assert_eq!(rec.vram.safety_margin_mb, 1024);
        assert_eq!(rec.vram.image_budget_mb, 6226);
        assert_eq!(rec.vram.video_budget_mb, 14000);
        assert_eq!(rec.vram.audio_budget_mb, 5000);
        assert_eq!(rec.llm_idle_minutes, 15);
        assert_eq!(rec.audio_idle_minutes, 15);
        assert!(!rec.audio_auto_start);
        assert!(rec.notes.is_empty());
    }

    #[test]
    fn recommendation_preserves_scheduling_switch() {
        let rec = recommend(&profile(16384.0), &baseline());
        assert!(!rec.vram.enabled);

        let mut current = baseline();
        current.vram.enabled = true;
        let rec = recommend(&profile(16384.0), &current);
        assert!(rec.vram.enabled);
    }

    #[test]
    fn old_vram_settings_default_to_disabled() {
        let settings: crate::models::VramSettings =
            serde_json::from_str(r#"{"imageBudgetMb":7000}"#).unwrap();
        assert!(!settings.enabled);
        assert_eq!(settings.image_budget_mb, 7000);
        assert_eq!(settings.video_budget_mb, 14000);
    }

    #[test]
    fn eight_gb_caps_video_and_warns() {
        let rec = recommend(&profile(8192.0), &baseline());
        assert_eq!(rec.vram.video_budget_mb, 6656);
        assert_eq!(rec.vram.image_budget_mb, 4500);
        assert_eq!(rec.llm_idle_minutes, 5);
        assert!(rec.notes.iter().any(|note| note.contains("视频生成")));
    }

    #[test]
    fn twenty_four_gb_scales_budgets_and_idle() {
        let mut current = baseline();
        current.audio.auto_start = true;
        let rec = recommend(&profile(24576.0), &current);
        assert_eq!(rec.vram.image_budget_mb, 9339);
        assert_eq!(rec.vram.video_budget_mb, 19169);
        assert_eq!(rec.vram.audio_budget_mb, 7373);
        assert_eq!(rec.llm_idle_minutes, 30);
        assert_eq!(rec.audio_idle_minutes, 30);
        assert!(rec.audio_auto_start);
    }

    #[test]
    fn near_sixteen_gb_uses_sixteen_gb_tier() {
        let rec = recommend(&profile(16256.0), &baseline());
        assert_eq!(rec.llm_idle_minutes, 15);
        assert_eq!(rec.audio_idle_minutes, 15);
    }

    #[test]
    fn explicit_zero_idle_is_preserved() {
        let mut current = baseline();
        current.llm.idle_unload_minutes = 0;
        current.audio.idle_unload_minutes = 0;
        let rec = recommend(&profile(8192.0), &current);
        assert_eq!(rec.llm_idle_minutes, 0);
        assert_eq!(rec.audio_idle_minutes, 0);
        assert!(rec.notes.iter().any(|note| note.contains("已关闭")));
    }

    #[test]
    fn no_nvidia_keeps_settings_untouched() {
        let current = baseline();
        let rec = recommend(&HardwareProfile::default(), &current);
        assert_eq!(rec.vram, current.vram);
        assert_eq!(rec.llm_idle_minutes, current.llm.idle_unload_minutes);
        assert_eq!(rec.audio_idle_minutes, current.audio.idle_unload_minutes);
        assert_eq!(rec.comfy_launch_args, current.comfyui.launch_args);
        assert!(!rec.audio_auto_start);
        assert!(rec.notes.iter().any(|note| note.contains("未检测到")));
    }

    #[test]
    fn launch_args_only_fill_missing_safe_flags() {
        let mut current = baseline();
        current.comfyui.launch_args = "--cuda-device 0 --use-ck-attention".into();
        let rec = recommend(&profile(16384.0), &current);
        assert_eq!(
            rec.comfy_launch_args,
            "--cuda-device 0 --use-ck-attention --listen 0.0.0.0"
        );

        current.comfyui.launch_args = "--listen 127.0.0.1".into();
        let rec = recommend(&profile(16384.0), &current);
        assert_eq!(
            rec.comfy_launch_args,
            "--listen 127.0.0.1 --cuda-device all"
        );

        current.comfyui.launch_args = String::new();
        let rec = recommend(&profile(16384.0), &current);
        assert_eq!(
            rec.comfy_launch_args,
            "--cuda-device all --listen 0.0.0.0"
        );
    }
}
