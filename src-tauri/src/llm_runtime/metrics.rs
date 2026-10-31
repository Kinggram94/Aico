//! GPU 实时指标（移植自 CookLLM system.rs）：调用 nvidia-smi 读取显存/负载/功耗。

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde::Serialize;

/// GPU 实时指标：显存 MiB / 核心负载 % / 功耗 W；驱动不支持的字段为 None。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuStats {
    pub memory_used_mb: Option<f64>,
    pub memory_total_mb: Option<f64>,
    pub util_percent: Option<f64>,
    pub power_watts: Option<f64>,
}

/// nvidia-smi 路径缓存（None = 本会话未找到，避免每轮重复拉起 cmd 搜索 PATH）。
static SMI_PATH_CACHE: Mutex<Option<PathBuf>> = Mutex::new(None);
/// 防止 GPU 查询堆积：上一轮还没返回时直接跳过本轮。
static GPU_QUERY_BUSY: AtomicBool = AtomicBool::new(false);

fn find_nvidia_smi() -> Option<PathBuf> {
    let mut cache = SMI_PATH_CACHE.lock().ok()?;
    if let Some(path) = cache.as_ref() {
        return Some(path.clone());
    }
    // NVIDIA 驱动把 nvidia-smi 随 System32 安装，优先直取，再兜底 PATH 搜索
    let found = std::env::var("SystemRoot")
        .ok()
        .map(|root| PathBuf::from(root).join(r"system32\nvidia-smi.exe"))
        .filter(|path| path.exists())
        .or_else(|| {
            let mut command = std::process::Command::new("cmd");
            command.args(["/C", "where", "nvidia-smi"]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                command.creation_flags(0x08000000);
            }
            let output = command.output().ok()?;
            if !output.status.success() {
                return None;
            }
            String::from_utf8(output.stdout)
                .ok()?
                .lines()
                .map(|line| line.trim())
                .find(|line| !line.is_empty())
                .map(PathBuf::from)
        });
    *cache = found.clone();
    found
}

/// 查询一次 GPU 指标（MiB / % / W）；多卡取第一行即 GPU0。无 NVIDIA 驱动时返回 None。
pub(crate) fn query_gpu_stats() -> Option<GpuStats> {
    let path = find_nvidia_smi()?;
    let mut command = std::process::Command::new(&path);
    command
        .args([
            "--query-gpu=memory.total,memory.used,utilization.gpu,power.draw",
            "--format=csv,noheader,nounits",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let line = text.lines().find(|line| !line.trim().is_empty())?;
    let fields: Vec<&str> = line.split(',').map(|field| field.trim()).collect();
    Some(GpuStats {
        memory_total_mb: fields.first().and_then(|value| value.parse::<f64>().ok()),
        memory_used_mb: fields.get(1).and_then(|value| value.parse::<f64>().ok()),
        util_percent: fields.get(2).and_then(|value| value.parse::<f64>().ok()),
        power_watts: fields.get(3).and_then(|value| value.parse::<f64>().ok()),
    })
}

#[derive(Debug, Clone)]
pub struct DetectedGpu {
    pub name: String,
    pub memory_total_mb: f64,
}

/// nvidia-smi 首行：`GPU 名称, 总显存 MiB`。
fn parse_gpu_line(line: &str) -> Option<DetectedGpu> {
    let (name, total) = line.rsplit_once(',')?;
    let name = name.trim();
    let total = total.trim().parse::<f64>().ok()?;
    if name.is_empty() || !total.is_finite() || total <= 0.0 {
        return None;
    }
    Some(DetectedGpu {
        name: name.to_string(),
        memory_total_mb: total,
    })
}

/// 读取显卡名与总显存，供一键优化使用（不影响实时轮询）。
pub(crate) fn detect_gpu() -> Option<DetectedGpu> {
    let path = find_nvidia_smi()?;
    let mut command = std::process::Command::new(&path);
    command
        .args([
            "--query-gpu=name,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    text.lines().find(|line| !line.trim().is_empty()).and_then(parse_gpu_line)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub vendor: String,
    pub supported: bool,
    /// GPU 总显存（MiB；无独显 / 非 NVIDIA 驱动时为空）
    pub vram_total_mb: Option<f64>,
}

/// 探测显卡厂商 / 显存：NVIDIA 通过 nvidia-smi.exe，AMD 通过 atiadlxx.dll 存在性判断。
#[tauri::command]
pub fn llm_gpu_info() -> GpuInfo {
    let (vendor, supported, vram_total_mb) = if find_nvidia_smi().is_some() {
        (
            "nvidia".to_string(),
            true,
            query_gpu_stats().and_then(|stats| stats.memory_total_mb),
        )
    } else if std::env::var("SystemRoot")
        .ok()
        .map(|root| PathBuf::from(root).join(r"system32\atiadlxx.dll"))
        .filter(|p| p.exists())
        .is_some()
    {
        ("amd".to_string(), false, None)
    } else {
        ("unknown".to_string(), false, None)
    };
    GpuInfo {
        vendor,
        supported,
        vram_total_mb,
    }
}

#[tauri::command]
pub async fn llm_gpu_stats() -> Result<Option<GpuStats>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if GPU_QUERY_BUSY
            .compare_exchange(false, true, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
        {
            return None;
        }
        let stats = query_gpu_stats();
        GPU_QUERY_BUSY.store(false, Ordering::Relaxed);
        stats
    })
    .await
    .map_err(|_| "GPU 查询任务已中断".into())
}

#[cfg(test)]
mod tests {
    use super::parse_gpu_line;

    #[test]
    fn parses_gpu_name_and_memory() {
        let gpu = parse_gpu_line("NVIDIA GeForce RTX 4070 Ti, 12282").unwrap();
        assert_eq!(gpu.name, "NVIDIA GeForce RTX 4070 Ti");
        assert_eq!(gpu.memory_total_mb, 12282.0);
        assert!(parse_gpu_line("NVIDIA GeForce RTX 4070 Ti, [N/A]").is_none());
        assert!(parse_gpu_line("broken").is_none());
    }
}
