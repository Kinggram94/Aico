//! 本地 LLM 启动及管理（移植自 Crvesoft/CookLLM，MIT）。
//! 推理框架选择、模型仓库、运行预设、一键启停、性能监控与日志。

pub mod engines;
pub mod gguf;
pub mod idle;
pub mod launch;
pub mod metrics;
pub mod process;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

pub const RUNTIME_PRESET_ID: &str = "llm-runtime";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmEngine {
    pub id: String,
    pub name: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backend: Option<String>,
    /// 引擎架构类型：llamacpp（默认）| ninfer | ninfer_kvmem
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmModel {
    pub id: String,
    pub name: String,
    /// 自定义显示名；空则回退到 name。
    #[serde(default)]
    pub display_name: Option<String>,
    pub path: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub architecture: String,
    #[serde(default)]
    pub parameters: String,
    #[serde(default)]
    pub quantization: String,
    /// 架构/参数量/量化来源（gguf / ninfer / filename）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata_source: Option<String>,
    /// 该模型的默认启动预设 id。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_profile_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmProfile {
    pub id: String,
    /// 该预设所属的模型 id；空 = 旧版共享预设（读取时迁移为每模型独立副本）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// 实验模式：只传预设信息与自定义注入，性能/高级参数交给 extra_args。
    #[serde(default)]
    pub experimental: bool,
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub gpu_layers: i32,
    #[serde(default = "default_context_size")]
    pub context_size: u32,
    #[serde(default = "default_threads")]
    pub threads: u16,
    #[serde(default = "default_parallel")]
    pub parallel: u32,
    #[serde(default = "default_batch_size")]
    pub batch_size: u32,
    #[serde(default = "default_ubatch_size")]
    pub ubatch_size: u32,
    #[serde(default = "default_flash_attention")]
    pub flash_attention: bool,
    #[serde(default)]
    pub ncmoe_layers: i32,
    #[serde(default)]
    pub mtp: bool,
    #[serde(default)]
    pub mtp_draft_path: Option<String>,
    #[serde(default = "default_spec_draft_n_max")]
    pub spec_draft_n_max: u32,
    #[serde(default = "default_cache_type")]
    pub cache_type_k: String,
    #[serde(default = "default_cache_type")]
    pub cache_type_v: String,
    #[serde(default)]
    pub jinja: bool,
    #[serde(default = "default_reasoning")]
    pub reasoning: String,
    #[serde(default = "default_reasoning")]
    pub reasoning_effort: String,
    #[serde(default)]
    pub reasoning_budget: Option<i32>,
    #[serde(default = "default_load_mode")]
    pub load_mode: String,
    #[serde(default = "default_temperature")]
    pub temperature: f64,
    #[serde(default = "default_top_p")]
    pub top_p: f64,
    #[serde(default = "default_min_p")]
    pub min_p: f64,
    #[serde(default = "default_repeat_penalty")]
    pub repeat_penalty: f64,
    #[serde(default)]
    pub extra_args: String,
    /// 该预设挂载的图像识别视觉模型（mmproj）；非空时以 --mmproj 附加启动。
    #[serde(default)]
    pub mmproj_path: Option<String>,
    /// 是否禁止将视觉模型卸载到显存（--no-mmproj-offload）。
    #[serde(default)]
    pub no_mmproj_offload: bool,
    /// 该预设关联的引擎 ID；未指定或为空则跟随全局默认引擎。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_id: Option<String>,
    /// ninfer / ninfer-kvmem 专属：KV 缓存量化格式。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kv_dtype: Option<String>,
    /// ninfer 专属：预填充分块 Token 数（128 的倍数）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefill_chunk: Option<u32>,
    /// ninfer 专属：快速预热内核开关。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fast_prefill_kernel: Option<bool>,
    /// ninfer 专属：显存分配策略（strict / mixed / default）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cuda_memory_policy: Option<String>,
    /// ninfer 专属：CUDA 显卡序号。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_index: Option<u32>,
    /// ninfer 专属：硬件调优 Profile（off / auto / calibrate）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_profile: Option<String>,
    /// ninfer 专属：自定义 Jinja 对话模板路径。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_template_path: Option<String>,
    /// ninfer 专属：硬件路线 profile 配置文件路径。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_profile_path: Option<String>,
    /// ninfer 专属：自适应 MTP 投机采样开关。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spec_mtp: Option<bool>,
    /// ninfer 专属：MTP 草稿 Token 步数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft_tokens: Option<u32>,
    /// ninfer 专属：自适应草稿衰减。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adaptive_mtp: Option<bool>,
    /// ninfer 专属：N-gram 匹配步数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ngram_draft_tokens: Option<u32>,
    /// ninfer 专属：系统内存借用大小（MiB）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_cache_mib: Option<u32>,
    /// ninfer 专属：KV 缓存总上限（tokens）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kv_capacity: Option<u32>,
    /// ninfer-kvmem 专属：GPU 历史 KV 预算（tokens）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kvmem_budget: Option<u32>,
    /// ninfer-kvmem 专属：GPU 生成预留显存（tokens）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kvmem_gen_reserve: Option<u32>,
    /// ninfer-kvmem 专属：主机内存预算配额（MiB）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kvmem_host_mib: Option<u32>,
    /// ninfer-kvmem 专属：历史会话保持数量（1..16）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kvmem_sessions: Option<u32>,
    /// ninfer 专属：默认输出 Token 上限（0 = 不限制）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_max_tokens: Option<u32>,
    /// ninfer 专属：top-k 采样。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_k: Option<u32>,
    /// ninfer 专属：采样随机种子。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
    /// ninfer 专属：CUDA Graph 驱动状态预留显存（MiB）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cuda_graph_allowance_mib: Option<u32>,
    /// ninfer 专属：启用图片与视频输入。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vision: Option<bool>,
    /// ninfer 专属：快捷开启 CPU 视觉。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vision_cpu: Option<bool>,
    /// ninfer 专属：视觉组件放置位置。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vision_residency: Option<String>,
    /// ninfer 专属：每项媒体的视觉 token 上限。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vision_max_merged: Option<u32>,
    /// ninfer 专属：已处理媒体缓存 MiB。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_cache_mib: Option<u32>,
    /// ninfer 专属：活跃媒体总预算 MiB。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_live_mib: Option<u32>,
    /// ninfer 专属：媒体预处理线程数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_preprocess_threads: Option<u32>,
    /// ninfer 专属：GDN 循环状态采用 FP16。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gdn_state_fp16: Option<bool>,
    /// ninfer 专属：混合前缀缓存优化。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_alt_prefix_caching: Option<bool>,
    /// ninfer 专属：GPU 状态快照槽位。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_snapshot_slots: Option<u32>,
    /// ninfer 专属：保留历史思考。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preserve_thinking: Option<bool>,
}

fn default_host() -> String {
    "0.0.0.0".into()
}
fn default_port() -> u16 {
    9931
}
fn default_context_size() -> u32 {
    8192
}
fn default_threads() -> u16 {
    8
}
fn default_batch_size() -> u32 {
    512
}
fn default_flash_attention() -> bool {
    true
}
fn default_temperature() -> f64 {
    0.7
}
fn default_top_p() -> f64 {
    0.9
}
fn default_min_p() -> f64 {
    0.05
}
fn default_repeat_penalty() -> f64 {
    1.1
}
fn default_parallel() -> u32 {
    1
}
fn default_ubatch_size() -> u32 {
    256
}
fn default_cache_type() -> String {
    "f32".into()
}
fn default_reasoning() -> String {
    "auto".into()
}
fn default_load_mode() -> String {
    "mmap".into()
}
fn default_spec_draft_n_max() -> u32 {
    3
}

impl LlmProfile {
    fn legacy_default() -> Self {
        Self {
            id: String::new(),
            model_id: None,
            name: String::new(),
            description: String::new(),
            experimental: false,
            host: default_host(),
            port: default_port(),
            gpu_layers: 35,
            context_size: default_context_size(),
            threads: default_threads(),
            parallel: default_parallel(),
            batch_size: default_batch_size(),
            ubatch_size: default_ubatch_size(),
            flash_attention: default_flash_attention(),
            ncmoe_layers: 0,
            mtp: false,
            mtp_draft_path: None,
            spec_draft_n_max: default_spec_draft_n_max(),
            cache_type_k: default_cache_type(),
            cache_type_v: default_cache_type(),
            jinja: true,
            reasoning: default_reasoning(),
            reasoning_effort: default_reasoning(),
            reasoning_budget: None,
            load_mode: default_load_mode(),
            temperature: default_temperature(),
            top_p: default_top_p(),
            min_p: default_min_p(),
            repeat_penalty: default_repeat_penalty(),
            extra_args: String::new(),
            mmproj_path: None,
            no_mmproj_offload: false,
            engine_id: None,
            kv_dtype: None,
            prefill_chunk: None,
            fast_prefill_kernel: None,
            cuda_memory_policy: None,
            device_index: None,
            device_profile: None,
            chat_template_path: None,
            device_profile_path: None,
            spec_mtp: None,
            draft_tokens: None,
            adaptive_mtp: None,
            ngram_draft_tokens: None,
            host_cache_mib: None,
            kv_capacity: None,
            kvmem_budget: None,
            kvmem_gen_reserve: None,
            kvmem_host_mib: None,
            kvmem_sessions: None,
            default_max_tokens: None,
            top_k: None,
            seed: None,
            cuda_graph_allowance_mib: None,
            vision: None,
            vision_cpu: None,
            vision_residency: None,
            vision_max_merged: None,
            media_cache_mib: None,
            media_live_mib: None,
            media_preprocess_threads: None,
            gdn_state_fp16: None,
            use_alt_prefix_caching: None,
            device_snapshot_slots: None,
            preserve_thinking: None,
        }
    }
}

pub fn default_profile(id: &str, name: &str, description: &str) -> LlmProfile {
    let mut profile = LlmProfile::legacy_default();
    profile.id = id.into();
    profile.name = name.into();
    profile.description = description.into();
    profile
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmConfig {
    #[serde(default)]
    pub engines: Vec<LlmEngine>,
    #[serde(default)]
    pub models: Vec<LlmModel>,
    #[serde(default = "default_profiles")]
    pub profiles: Vec<LlmProfile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_engine_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_model_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_profile_id: Option<String>,
}

fn default_profiles() -> Vec<LlmProfile> {
    vec![default_profile(
        "balanced",
        "默认模板",
        "统一默认参数；需要更多控制时打开实验模式",
    )]
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            engines: Vec::new(),
            models: Vec::new(),
            profiles: default_profiles(),
            active_engine_id: None,
            preferred_model_id: None,
            preferred_profile_id: None,
        }
    }
}

/// 旧版预设由所有模型共享；读取时给每个模型克隆一份独立副本，
/// 避免编辑一个模型的参数把其它模型（甚至其它推理框架）一起改掉。
pub fn migrate_model_profiles(config: &mut LlmConfig) -> bool {
    if config.models.is_empty() {
        return false;
    }
    let has_legacy = config
        .profiles
        .iter()
        .any(|profile| profile.model_id.is_none());
    let needs = has_legacy
        || config.models.iter().any(|model| {
            let own: Vec<&LlmProfile> = config
                .profiles
                .iter()
                .filter(|profile| profile.model_id.as_deref() == Some(model.id.as_str()))
                .collect();
            if own.is_empty() {
                return true;
            }
            model
                .default_profile_id
                .as_deref()
                .map_or(true, |id| !own.iter().any(|profile| profile.id == id))
        });
    if !needs {
        return false;
    }
    let legacy: Vec<LlmProfile> = config
        .profiles
        .iter()
        .filter(|profile| profile.model_id.is_none())
        .cloned()
        .collect();
    let mut additions: Vec<LlmProfile> = Vec::new();
    for model in &mut config.models {
        let own: Vec<LlmProfile> = config
            .profiles
            .iter()
            .filter(|profile| profile.model_id.as_deref() == Some(model.id.as_str()))
            .cloned()
            .collect();
        if !own.is_empty() {
            if model
                .default_profile_id
                .as_deref()
                .map_or(true, |id| !own.iter().any(|profile| profile.id == id))
            {
                model.default_profile_id = Some(own[0].id.clone());
            }
            continue;
        }
        let sources: Vec<LlmProfile> = if !legacy.is_empty() {
            legacy.clone()
        } else if let Some(profile) = config.profiles.first() {
            vec![profile.clone()]
        } else {
            vec![LlmProfile::legacy_default()]
        };
        let old_default = model.default_profile_id.clone();
        let mut new_default = String::new();
        for source in sources {
            let source_id = source.id.clone();
            let mut clone = source;
            clone.id = uuid::Uuid::new_v4().to_string();
            clone.model_id = Some(model.id.clone());
            if new_default.is_empty()
                && (old_default.is_none() || old_default.as_deref() == Some(source_id.as_str()))
            {
                new_default = clone.id.clone();
            }
            additions.push(clone);
        }
        if new_default.is_empty() {
            new_default = additions
                .iter()
                .rev()
                .find(|profile| profile.model_id.as_deref() == Some(model.id.as_str()))
                .map(|profile| profile.id.clone())
                .unwrap_or_default();
        }
        model.default_profile_id = if new_default.is_empty() {
            None
        } else {
            Some(new_default)
        };
    }
    let model_ids: HashSet<String> = config.models.iter().map(|model| model.id.clone()).collect();
    config
        .profiles
        .retain(|profile| profile.model_id.as_deref().is_some_and(|id| model_ids.contains(id)));
    config.profiles.extend(additions);
    let preferred_model_id = config.preferred_model_id.clone();
    let preferred_valid = config
        .preferred_profile_id
        .as_deref()
        .is_some_and(|id| config.profiles.iter().any(|profile| profile.id == id));
    if !preferred_valid {
        let next_preferred = config
            .models
            .iter()
            .find(|model| Some(&model.id) == preferred_model_id.as_ref())
            .and_then(|model| model.default_profile_id.clone())
            .or_else(|| {
                config
                    .models
                    .first()
                    .and_then(|model| model.default_profile_id.clone())
            });
        config.preferred_profile_id = next_preferred;
    }
    true
}

fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join("llm-runtime.json")
}

struct ConfigCacheEntry {
    path: PathBuf,
    modified: Option<SystemTime>,
    config: LlmConfig,
}

static CONFIG_CACHE: OnceLock<Mutex<Option<ConfigCacheEntry>>> = OnceLock::new();

fn file_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|meta| meta.modified()).ok()
}

pub fn read_config(data_dir: &Path) -> AppResult<LlmConfig> {
    let path = config_path(data_dir);
    if !path.exists() {
        return Ok(LlmConfig::default());
    }
    let modified = file_mtime(&path);
    if let Ok(guard) = CONFIG_CACHE.get_or_init(|| Mutex::new(None)).lock() {
        if let Some(entry) = guard.as_ref() {
            if entry.path == path && entry.modified == modified {
                return Ok(entry.config.clone());
            }
        }
    }
    let contents = fs::read_to_string(&path)
        .map_err(|error| AppError::msg(format!("读取 LLM 配置失败：{error}")))?;
    let mut config: LlmConfig = serde_json::from_str(&contents)
        .map_err(|error| AppError::msg(format!("LLM 配置无法解析：{error}")))?;
    if migrate_model_profiles(&mut config) {
        save_config(data_dir, &config)?;
        return Ok(config);
    }
    if let Ok(mut guard) = CONFIG_CACHE.get_or_init(|| Mutex::new(None)).lock() {
        *guard = Some(ConfigCacheEntry {
            path: path.clone(),
            modified,
            config: config.clone(),
        });
    }
    Ok(config)
}

pub fn save_config(data_dir: &Path, config: &LlmConfig) -> AppResult<()> {
    let path = config_path(data_dir);
    let temporary = path.with_extension("json.tmp");
    let backup = path.with_extension("json.bak");
    let contents = serde_json::to_vec_pretty(config)
        .map_err(|error| AppError::msg(format!("序列化 LLM 配置失败：{error}")))?;
    fs::write(&temporary, &contents)
        .map_err(|error| AppError::msg(format!("写入 LLM 配置失败：{error}")))?;
    if path.exists() {
        fs::rename(&path, &backup)
            .map_err(|error| AppError::msg(format!("备份 LLM 配置失败：{error}")))?;
    }
    if let Err(error) = fs::rename(&temporary, &path) {
        let _ = fs::rename(&backup, &path);
        return Err(AppError::msg(format!("写入 LLM 配置失败：{error}")));
    }
    let _ = fs::remove_file(&backup);
    if let Ok(mut guard) = CONFIG_CACHE.get_or_init(|| Mutex::new(None)).lock() {
        *guard = None;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aico-llm-config-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_carry_balanced_profile() {
        let dir = temp_dir();
        let config = read_config(&dir).unwrap();
        assert_eq!(config.profiles.len(), 1);
        assert_eq!(config.profiles[0].id, "balanced");
        assert_eq!(config.profiles[0].port, 9931);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn save_and_read_roundtrip() {
        let dir = temp_dir();
        let mut config = LlmConfig::default();
        config.profiles.push(default_profile("p2", "长上下文", "测试"));
        config.profiles[0].context_size = 16384;
        save_config(&dir, &config).unwrap();
        let reread = read_config(&dir).unwrap();
        assert_eq!(reread.profiles.len(), 2);
        assert_eq!(reread.profiles[1].id, "p2");
        assert_eq!(reread.profiles[0].context_size, 16384);
        assert!(
            !dir.join("llm-runtime.json.tmp").exists(),
            "temp file must be renamed away"
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn profile_defaults_fill_missing_fields() {
        let profile: LlmProfile = serde_json::from_str(r#"{"id":"x","name":"最小"}"#).unwrap();
        assert_eq!(profile.port, 9931);
        assert_eq!(profile.context_size, 8192);
        assert!(profile.flash_attention);
        assert_eq!(profile.reasoning, "auto");
        assert!(profile.model_id.is_none());
    }

    fn sample_model(id: &str) -> LlmModel {
        LlmModel {
            id: id.into(),
            name: id.into(),
            display_name: None,
            path: format!("{id}.gguf"),
            size_bytes: 1,
            architecture: String::new(),
            parameters: String::new(),
            quantization: String::new(),
            metadata_source: None,
            default_profile_id: None,
        }
    }

    #[test]
    fn migrates_shared_profiles_to_independent_model_copies() {
        let mut config = LlmConfig::default();
        config.models = vec![sample_model("m1"), sample_model("m2")];
        let mut shared = default_profile("shared", "共享预设", "");
        shared.context_size = 32768;
        config.profiles = vec![shared];
        config.models[0].default_profile_id = Some("shared".into());
        config.models[1].default_profile_id = Some("shared".into());

        assert!(migrate_model_profiles(&mut config));
        assert!(!migrate_model_profiles(&mut config));

        let m1 = config.models[0].default_profile_id.clone().unwrap();
        let m2 = config.models[1].default_profile_id.clone().unwrap();
        assert_ne!(m1, m2);
        assert_ne!(m1, "shared");
        assert_eq!(config.profiles.len(), 2);
        assert_eq!(
            config
                .profiles
                .iter()
                .filter(|profile| profile.model_id.as_deref() == Some("m1"))
                .count(),
            1
        );
        assert_eq!(
            config
                .profiles
                .iter()
                .filter(|profile| profile.model_id.as_deref() == Some("m2"))
                .count(),
            1
        );
        assert_eq!(
            config
                .profiles
                .iter()
                .find(|profile| profile.id == m1)
                .unwrap()
                .context_size,
            32768
        );
        assert!(config.profiles.iter().all(|profile| profile.model_id.is_some()));
    }

    #[test]
    fn migration_keeps_existing_model_specific_profiles() {
        let mut config = LlmConfig::default();
        config.models = vec![sample_model("m1")];
        let mut own = default_profile("own", "自有预设", "");
        own.model_id = Some("m1".into());
        config.profiles = vec![own];
        config.models[0].default_profile_id = Some("own".into());

        assert!(!migrate_model_profiles(&mut config));
        assert_eq!(config.profiles.len(), 1);
        assert_eq!(
            config.models[0].default_profile_id.as_deref(),
            Some("own")
        );
    }
}
