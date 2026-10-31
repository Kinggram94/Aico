//! 启动命令行构建（移植自 CookLLM server_args.rs）。
//! 参数构建与进程生命周期解耦：输出完整的 ServerLaunchPlan 交给 process 模块执行。

use std::path::{Path, PathBuf};
use std::process::Command;

use super::engines::detect_engine_type;
use super::LlmConfig;

/// NInfer 结构化请求日志的增量读取游标：offset 指向下一次读取起点
pub struct RequestLogTail {
    pub path: PathBuf,
    pub offset: u64,
}

/// 一次服务启动所需的完整命令行计划。
pub struct ServerLaunchPlan {
    pub command: Command,
    pub engine_type: String,
    pub engine_name: String,
    pub model_id: String,
    pub model_name: String,
    pub profile_id: String,
    pub profile_name: String,
    pub port: u16,
    pub request_log: Option<RequestLogTail>,
    /// 启动器预设的上下文长度与输出上限：注册 Provider 时只读透传，不允许前端改
    pub context_size: u32,
    pub default_max_tokens: u32,
}

/// 确保 device-profiles.json 符合引擎所需的 schema_version 规范（标准 ninfer 为 1，ninfer_kvmem 为 2）。
/// 避免不同引擎版本间 schema 不兼容导致引擎报错并触发持续满载重复标定。
pub fn ensure_device_profile_schema(path: &Path, expected_version: i64) {
    if let Ok(content) = std::fs::read_to_string(path) {
        if let Ok(mut json) = serde_json::from_str::<serde_json::Value>(&content) {
            let is_device_route = json
                .get("schema")
                .and_then(|v| v.as_str())
                .map(|s| s == "ninfer.device-route-profiles")
                .unwrap_or(false);
            let version = json.get("schema_version").and_then(|v| v.as_i64()).unwrap_or(0);
            if is_device_route && version != expected_version {
                json["schema_version"] = serde_json::json!(expected_version);
                if let Ok(serialized) = serde_json::to_string_pretty(&json) {
                    let _ = std::fs::write(path, serialized);
                }
            }
        }
    }
}

/// 自动发现官方 device-profiles.json 并智能同步/补全硬件优化路由到隔离缓存中。
fn sync_official_device_profile_routes(engine_path: &str, isolated_path: &Path, target_schema: i64) {
    let engine_dir = match Path::new(engine_path).parent() {
        Some(d) => d,
        None => return,
    };

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(parent) = engine_dir.parent() {
        candidates.push(parent.join("config").join("device-profiles.json"));
        candidates.push(parent.join("device-profiles.json"));
    }
    candidates.push(engine_dir.join("config").join("device-profiles.json"));
    candidates.push(engine_dir.join("device-profiles.json"));

    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let base = Path::new(&local_app_data).join("NInferManager");
        if let Ok(entries) = std::fs::read_dir(&base) {
            for entry in entries.flatten() {
                let sub = entry.path().join("config").join("device-profiles.json");
                if sub.is_file() {
                    candidates.push(sub);
                }
            }
        }
    }

    let official_path = match candidates.into_iter().find(|p| p.is_file()) {
        Some(p) => p,
        None => {
            if isolated_path.is_file() {
                ensure_device_profile_schema(isolated_path, target_schema);
            }
            return;
        }
    };

    if !isolated_path.is_file() {
        let _ = std::fs::copy(&official_path, isolated_path);
        ensure_device_profile_schema(isolated_path, target_schema);
        return;
    }

    let official_content = match std::fs::read_to_string(&official_path) {
        Ok(c) => c,
        Err(_) => {
            ensure_device_profile_schema(isolated_path, target_schema);
            return;
        }
    };
    let official_json: serde_json::Value = match serde_json::from_str(&official_content) {
        Ok(j) => j,
        Err(_) => {
            ensure_device_profile_schema(isolated_path, target_schema);
            return;
        }
    };

    let isolated_content = match std::fs::read_to_string(isolated_path) {
        Ok(c) => c,
        Err(_) => {
            ensure_device_profile_schema(isolated_path, target_schema);
            return;
        }
    };
    let mut isolated_json: serde_json::Value = match serde_json::from_str(&isolated_content) {
        Ok(j) => j,
        Err(_) => {
            ensure_device_profile_schema(isolated_path, target_schema);
            return;
        }
    };

    let mut changed = false;
    if let (Some(off_devices), Some(iso_devices)) = (
        official_json.get("devices").and_then(|v| v.as_array()),
        isolated_json.get_mut("devices").and_then(|v| v.as_array_mut()),
    ) {
        for off_dev in off_devices {
            let hw_class = off_dev.get("hardware_class").and_then(|v| v.as_str()).unwrap_or("");
            if hw_class.is_empty() {
                continue;
            }
            let off_routes = match off_dev.get("routes").and_then(|v| v.as_object()) {
                Some(r) => r,
                None => continue,
            };

            let iso_dev = iso_devices
                .iter_mut()
                .find(|d| d.get("hardware_class").and_then(|v| v.as_str()) == Some(hw_class));

            if let Some(target_dev) = iso_dev {
                if let Some(iso_routes) = target_dev.get_mut("routes").and_then(|v| v.as_object_mut()) {
                    for (route_key, route_val) in off_routes {
                        let need_update = match iso_routes.get(route_key) {
                            None => true,
                            Some(val) => val != route_val,
                        };
                        if need_update {
                            iso_routes.insert(route_key.clone(), route_val.clone());
                            changed = true;
                        }
                    }
                }
            } else {
                iso_devices.push(off_dev.clone());
                changed = true;
            }
        }
    }

    if changed {
        if let Ok(serialized) = serde_json::to_string_pretty(&isolated_json) {
            let _ = std::fs::write(isolated_path, serialized);
        }
    }
    ensure_device_profile_schema(isolated_path, target_schema);
}

/// 自动发现引擎目录自带或 NInferManager 配置的官方 chat_template.jinja 对话模板绝对路径。
fn find_official_chat_template(engine_path: &str) -> Option<PathBuf> {
    let engine_dir = Path::new(engine_path).parent()?;

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(parent) = engine_dir.parent() {
        candidates.push(parent.join("config").join("chat_template.jinja"));
        candidates.push(parent.join("chat_template.jinja"));
    }
    candidates.push(engine_dir.join("config").join("chat_template.jinja"));
    candidates.push(engine_dir.join("chat_template.jinja"));

    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let base = Path::new(&local_app_data).join("NInferManager");
        if let Ok(entries) = std::fs::read_dir(&base) {
            for entry in entries.flatten() {
                let sub = entry.path().join("config").join("chat_template.jinja");
                if sub.is_file() {
                    candidates.push(sub);
                }
            }
        }
    }

    candidates.into_iter().find(|p| p.is_file())
}

/// 自动发现引擎目录自带或 NInferManager 配置的官方 device-profiles.json 硬件标定文件绝对路径。
fn find_official_device_profile(engine_path: &str, is_kvmem: bool) -> Option<PathBuf> {
    let engine_dir = Path::new(engine_path).parent()?;

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(parent) = engine_dir.parent() {
        candidates.push(parent.join("config").join("device-profiles.json"));
        candidates.push(parent.join("device-profiles.json"));
    }
    candidates.push(engine_dir.join("config").join("device-profiles.json"));
    candidates.push(engine_dir.join("device-profiles.json"));

    // LOCALAPPDATA/NInferManager 是标准 Ninfer 管理器的配置目录（schema_version: 1），
    // 仅在标准 ninfer 引擎下作为候选；ninfer_kvmem 不读取，避免 schema 冲突。
    if !is_kvmem {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            let base = Path::new(&local_app_data).join("NInferManager");
            if let Ok(entries) = std::fs::read_dir(&base) {
                for entry in entries.flatten() {
                    let sub = entry.path().join("config").join("device-profiles.json");
                    if sub.is_file() {
                        candidates.push(sub);
                    }
                }
            }
        }
    }

    let found = candidates.into_iter().find(|p| p.is_file());
    if let Some(ref p) = found {
        let expected_schema = if is_kvmem { 2 } else { 1 };
        ensure_device_profile_schema(p, expected_schema);
    }
    found
}

/// 解析自定义命令行参数：按空白分词，支持单引号/双引号包裹含空格的参数。
fn split_extra_args(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut has_token = false;
    for ch in input.chars() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                current.push(ch);
            }
        } else if ch == '\'' || ch == '"' {
            quote = Some(ch);
            has_token = true;
        } else if ch.is_whitespace() {
            if has_token {
                tokens.push(std::mem::take(&mut current));
                has_token = false;
            }
        } else {
            current.push(ch);
            has_token = true;
        }
    }
    if has_token {
        tokens.push(current);
    }
    tokens
}

pub fn build_server_launch(
    config: &LlmConfig,
    data_dir: &Path,
    model_id: &str,
    profile_id: &str,
) -> Result<ServerLaunchPlan, String> {
    let model = config
        .models
        .iter()
        .find(|item| item.id == model_id)
        .cloned()
        .ok_or("未找到模型配置")?;
    let profile = config
        .profiles
        .iter()
        .find(|item| item.id == profile_id)
        .cloned()
        .ok_or("未找到运行预设")?;

    // 对外模型名：重命名（displayName）优先，无重命名时回退默认名
    let model_display_name = model
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&model.name)
        .to_string();

    let (chosen_path, engine_display_name) = if let Some(ref eid) = profile.engine_id.filter(|s| !s.trim().is_empty()) {
        let engine = config
            .engines
            .iter()
            .find(|e| &e.id == eid)
            .ok_or_else(|| format!("未找到预设关联的引擎分支（ID: {eid}），请在预设中重新选择引擎"))?;
        (engine.path.clone(), engine.name.clone())
    } else {
        let active_eng = config
            .active_engine_id
            .as_ref()
            .and_then(|aid| config.engines.iter().find(|e| &e.id == aid));
        let name = active_eng
            .map(|e| e.name.clone())
            .unwrap_or_else(|| "默认引擎".to_string());
        match active_eng {
            Some(eng) => (eng.path.clone(), name),
            None => return Err("请先在引擎管理中添加推理引擎".into()),
        }
    };

    if chosen_path.trim().is_empty() {
        return Err("请先指定引擎可执行文件（如 llama-server.exe 或 ninfer-serve.exe）".into());
    }
    if !PathBuf::from(&chosen_path).exists() {
        return Err(format!("引擎文件不存在：{chosen_path}"));
    }
    if !PathBuf::from(&model.path).exists() {
        return Err(format!("模型文件不存在：{}", model.path));
    }
    // 实验模式不消费这些预设字段，避免用户删掉旧文件后连实验预设都无法启动。
    let mmproj_path = if profile.experimental {
        None
    } else {
        profile.mmproj_path.as_deref().filter(|p| !p.trim().is_empty())
    };
    if let Some(mmproj) = mmproj_path {
        if !PathBuf::from(mmproj).exists() {
            return Err(format!("图像识别模型（mmproj）不存在：{mmproj}"));
        }
    }
    let mtp_draft_path = if profile.experimental {
        None
    } else {
        profile.mtp_draft_path.as_deref().filter(|p| !p.trim().is_empty())
    };
    if let Some(draft) = mtp_draft_path {
        if !PathBuf::from(draft).exists() {
            return Err(format!("Draft/MTP 模型不存在：{draft}"));
        }
    }

    // 解析 extra_args 用于防冲突去重检测与后续参数拼接
    let extra_tokens = split_extra_args(&profile.extra_args);
    let has_extra_arg = |flag: &str| -> bool {
        extra_tokens
            .iter()
            .any(|arg| arg == flag || arg.starts_with(&format!("{flag}=")))
    };

    let engine_type = detect_engine_type(&chosen_path);
    let mut command = Command::new(&chosen_path);
    // 子进程工作目录切换到引擎根目录，确保相对路径（如 config/...）平滑加载
    if let Some(engine_dir) = Path::new(&chosen_path).parent() {
        let working_dir = if (engine_type == "ninfer" || engine_type == "ninfer_kvmem")
            && engine_dir
                .parent()
                .map(|p| p.join("config").is_dir())
                .unwrap_or(false)
        {
            engine_dir.parent().unwrap()
        } else {
            engine_dir
        };
        command.current_dir(working_dir);
    }
    let mut ninfer_request_log_tail: Option<RequestLogTail> = None;

    // 实验模式：只传启动必需的预设信息 + 自定义注入。性能/高级参数全部由
    // extra_args 接管，避免模板默认值与用户注入重复。
    if profile.experimental {
        let ninfer = engine_type == "ninfer" || engine_type == "ninfer_kvmem";
        if ninfer {
            command.env("NINFER_PREFILL_ALIGN", "0");
            command.arg(&model.path);
            if !has_extra_arg("--model-id") {
                command.arg("--model-id").arg(&model_display_name);
            }
            command
                .arg("--host").arg(&profile.host)
                .arg("--port").arg(profile.port.to_string())
                .arg("--cors");
        } else {
            command.arg("-m").arg(&model.path);
            if !has_extra_arg("--alias") && !has_extra_arg("-a") {
                command.arg("--alias").arg(&model_display_name);
            }
            command
                .arg("--host").arg(&profile.host)
                .arg("--port").arg(profile.port.to_string());
        }
        if !extra_tokens.is_empty() {
            command.args(&extra_tokens);
        }
        return Ok(ServerLaunchPlan {
            command,
            engine_type: engine_type.to_string(),
            engine_name: engine_display_name,
            model_id: model.id,
            model_name: model_display_name,
            profile_id: profile.id,
            profile_name: profile.name,
            port: profile.port,
            request_log: None,
            context_size: profile.context_size,
            default_max_tokens: profile.default_max_tokens.unwrap_or(0),
        });
    }

    if engine_type == "ninfer" || engine_type == "ninfer_kvmem" {
        // 注入官方关键环境变量：跳过 Qwen 非必需的 Prefill 网格强制重排
        command.env("NINFER_PREFILL_ALIGN", "0");

        // 模型路径必须作为首个位置参数，绝对不能加 -m
        command.arg(&model.path);

        // 对外 API 模型名：重命名优先；用户 extra_args 显式传 --model-id 时不覆盖
        if !has_extra_arg("--model-id") {
            command.arg("--model-id").arg(&model_display_name);
        }

        command
            .arg("--host").arg(&profile.host)
            .arg("--port").arg(profile.port.to_string())
            .arg("--cors");

        command
            .arg("--max-context").arg(profile.context_size.to_string())
            .arg("--max-concurrency").arg(profile.parallel.clamp(1, 8).to_string());

        // 默认输出上限：标准 NInfer 传 0 表示不限制；KVMem 要求正数，0 时不传
        if !has_extra_arg("--default-max-tokens") {
            let tokens = profile.default_max_tokens.unwrap_or(0);
            if engine_type == "ninfer" {
                command.arg("--default-max-tokens").arg(tokens.to_string());
            } else if tokens > 0 {
                command.arg("--default-max-tokens").arg(tokens.to_string());
            }
        }

        // 预填充分块
        let prefill_chunk = profile.prefill_chunk.unwrap_or_else(|| {
            let b = profile.batch_size;
            if b > 0 && b % 128 == 0 { b } else { 256 }
        });
        command.arg("--prefill-chunk").arg(prefill_chunk.to_string());

        // 快速预填充核函数（默认关闭）
        if profile.fast_prefill_kernel.unwrap_or(false) && !has_extra_arg("--fast-prefill-kernel") {
            command.arg("--fast-prefill-kernel");
        }

        // GDN 循环状态 FP16（GDN 架构模型默认开启，降低 Decode 显存读写带宽）
        if profile.gdn_state_fp16.unwrap_or(true) && !has_extra_arg("--gdn-state-fp16") {
            command.arg("--gdn-state-fp16");
        }

        // 混合前缀缓存优化与快照槽位：KVMem 独占接管会话历史缓存，
        // 传 --use-alt-prefix-caching 会与其分层调度器冲突导致拒启，仅在标准 ninfer 下传递。
        if engine_type == "ninfer" {
            if profile.use_alt_prefix_caching.unwrap_or(true) && !has_extra_arg("--use-alt-prefix-caching") {
                command.arg("--use-alt-prefix-caching");
            }
            if let Some(slots) = profile.device_snapshot_slots {
                if slots > 0 && !has_extra_arg("--device-snapshot-slots") {
                    command.arg("--device-snapshot-slots").arg(slots.to_string());
                }
            }
        }

        // KV 数据类型量化
        if !has_extra_arg("--kv-dtype") {
            let kv_dtype = profile.kv_dtype.as_deref().unwrap_or("k8v4").trim();
            if !kv_dtype.is_empty() {
                command.arg("--kv-dtype").arg(kv_dtype.to_lowercase());
            }
        }

        // GPU 设备索引与硬件调优
        let device = profile.device_index.unwrap_or(0);
        command.arg("--device").arg(device.to_string());

        let device_profile = profile.device_profile.as_deref().unwrap_or("off");
        if !has_extra_arg("--device-profile") {
            command.arg("--device-profile").arg(device_profile);
        }

        // 设备 profile 文件路径：防踩踏隔离策略 + 官方标定自动同步
        let is_kvmem = engine_type == "ninfer_kvmem";
        let target_schema: i64 = if is_kvmem { 2 } else { 1 };

        if let Some(ref path) = profile.device_profile_path {
            let p = path.trim();
            if !p.is_empty() && !has_extra_arg("--device-profile-path") {
                ensure_device_profile_schema(Path::new(p), target_schema);
                command.arg("--device-profile-path").arg(p);
            }
        } else if device_profile != "off" && !has_extra_arg("--device-profile-path") {
            if let Some(official_device_profile) = find_official_device_profile(&chosen_path, is_kvmem) {
                command.arg("--device-profile-path").arg(official_device_profile);
            } else {
                use std::hash::{Hash, Hasher};
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                chosen_path.to_lowercase().hash(&mut hasher);
                let hash_hex = format!("{:016x}", hasher.finish());
                let profiles_dir = data_dir.join("device_profiles");
                let _ = std::fs::create_dir_all(&profiles_dir);
                let isolated_path = profiles_dir.join(format!("profile_{hash_hex}.json"));
                sync_official_device_profile_routes(&chosen_path, &isolated_path, target_schema);
                command.arg("--device-profile-path").arg(isolated_path);
            }
        }

        // 对话模板路径
        if let Some(ref path) = profile.chat_template_path {
            let p = path.trim();
            if !p.is_empty() && !has_extra_arg("--chat-template") {
                command.arg("--chat-template").arg(p);
            }
        } else if !has_extra_arg("--chat-template") {
            if let Some(official_template) = find_official_chat_template(&chosen_path) {
                command.arg("--chat-template").arg(official_template);
            }
        }

        // CUDA Graph 驱动状态预留显存
        if let Some(allowance) = profile.cuda_graph_allowance_mib {
            if !has_extra_arg("--cuda-graph-allowance-mib") {
                command.arg("--cuda-graph-allowance-mib").arg(allowance.to_string());
            }
        }

        // 显存策略：KVMem 有自身严格的显存分层，传 --cuda-memory-policy 会导致拒启
        if engine_type == "ninfer" {
            if let Some(ref policy) = profile.cuda_memory_policy {
                if !policy.is_empty() && !has_extra_arg("--cuda-memory-policy") {
                    command.arg("--cuda-memory-policy").arg(policy);
                }
            }
        }

        // 投机采样 (MTP / Draft)：KVMem 强制要求 MTP
        let need_spec = if engine_type == "ninfer_kvmem" {
            true
        } else {
            profile.spec_mtp.unwrap_or(profile.mtp)
        };

        if need_spec && !has_extra_arg("--spec") {
            command.arg("--spec").arg("mtp");
            let draft_tokens = profile
                .draft_tokens
                .unwrap_or_else(|| {
                    if profile.spec_draft_n_max > 0 {
                        profile.spec_draft_n_max
                    } else {
                        4
                    }
                })
                .clamp(1, 15);
            command.arg("--draft-tokens").arg(draft_tokens.to_string());

            let need_adaptive = if engine_type == "ninfer_kvmem" {
                true
            } else {
                profile.adaptive_mtp.unwrap_or(true)
            };
            if need_adaptive && !has_extra_arg("--adaptive-mtp") {
                command.arg("--adaptive-mtp");
            }

            let mut ngram = profile.ngram_draft_tokens.unwrap_or(31);
            if profile.parallel > 1 && ngram > 15 {
                ngram = 15;
            }
            command.arg("--ngram-draft-tokens").arg(ngram.clamp(1, 63).to_string());
            if !has_extra_arg("--ngram-min-match") {
                command.arg("--ngram-min-match").arg("12");
            }
        }

        // 深度思考
        let reasoning_mode = profile.reasoning.trim().to_lowercase();
        if reasoning_mode == "off" || reasoning_mode == "force-off" || reasoning_mode == "none" {
            if !has_extra_arg("--no-thinking") {
                command.arg("--no-thinking");
            }
        } else {
            if profile.preserve_thinking.unwrap_or(true) && !has_extra_arg("--preserve-thinking") {
                command.arg("--preserve-thinking");
            }
            let effort = profile.reasoning_effort.trim().to_lowercase();
            let valid_effort = match effort.as_str() {
                "xhigh" | "high" | "medium" | "low" | "minimal" | "none" => effort.as_str(),
                _ => "xhigh",
            };
            if !has_extra_arg("--default-reasoning-effort") {
                command.arg("--default-reasoning-effort").arg(valid_effort);
            }
        }

        // 采样超参
        command
            .arg("--temperature").arg(profile.temperature.to_string())
            .arg("--top-p").arg(profile.top_p.to_string())
            .arg("--min-p").arg(profile.min_p.to_string());
        if let Some(topk) = profile.top_k {
            if topk > 0 && !has_extra_arg("--top-k") {
                command.arg("--top-k").arg(topk.to_string());
            }
        }
        if let Some(seed) = profile.seed {
            if seed >= 0 && !has_extra_arg("--seed") {
                command.arg("--seed").arg(seed.to_string());
            }
        }

        // 引擎特有显存/KVMem 分层管理
        if engine_type == "ninfer_kvmem" {
            let budget = profile.kvmem_budget.unwrap_or(36864);
            let budget_aligned = (budget / 64) * 64;
            let gen_reserve = profile.kvmem_gen_reserve.unwrap_or(16384);
            let gen_reserve_aligned = (gen_reserve / 64) * 64;
            let host_mib = profile.kvmem_host_mib.unwrap_or(12288);
            let sessions = profile.kvmem_sessions.unwrap_or(1).clamp(1, 16);
            command
                .arg("--kvmem-budget").arg(budget_aligned.to_string())
                .arg("--kvmem-gen-reserve").arg(gen_reserve_aligned.to_string())
                .arg("--kvmem-host-mib").arg(host_mib.to_string())
                .arg("--kvmem-sessions").arg(sessions.to_string());

            // sink_tokens 与 recent_tokens 必须对齐 64，且 sink + recent <= budget
            let half_budget = (budget_aligned / 128) * 64;
            let default_keep = half_budget.min(5120).max(64);
            if !has_extra_arg("--kvmem-sink-tokens") {
                command.arg("--kvmem-sink-tokens").arg(default_keep.to_string());
            }
            if !has_extra_arg("--kvmem-recent-tokens") {
                command.arg("--kvmem-recent-tokens").arg(default_keep.to_string());
            }
        } else {
            let host_mib = profile.host_cache_mib.unwrap_or(6144);
            command.arg("--host-cache-mib").arg(host_mib.to_string());
            if let Some(cap) = profile.kv_capacity {
                if cap > 0 {
                    command.arg("--kv-capacity").arg(cap.to_string());
                }
            }
        }

        // 视觉多模态（NInfer 原生视觉组件）
        let is_vision_cpu = profile.vision_cpu.unwrap_or(false)
            || profile
                .vision_residency
                .as_deref()
                .map(|s| s.trim() == "cpu")
                .unwrap_or(false)
            || has_extra_arg("--vision-cpu");

        let is_vision_enabled = profile.vision.unwrap_or(false) || is_vision_cpu || has_extra_arg("--vision");

        if is_vision_enabled && !has_extra_arg("--vision") {
            command.arg("--vision");
        }

        if is_vision_enabled {
            if is_vision_cpu {
                if !has_extra_arg("--vision-cpu") && !has_extra_arg("--vision-residency") {
                    command.arg("--vision-cpu");
                }
            } else if let Some(ref residency) = profile.vision_residency {
                let r = residency.trim();
                if !r.is_empty() && !has_extra_arg("--vision-residency") {
                    command.arg("--vision-residency").arg(r);
                }
            }

            if let Some(max_merged) = profile.vision_max_merged {
                if max_merged > 0 && !has_extra_arg("--vision-max-merged") {
                    command.arg("--vision-max-merged").arg(max_merged.to_string());
                }
            } else if is_vision_cpu && !has_extra_arg("--vision-max-merged") {
                command.arg("--vision-max-merged").arg("256");
            }

            if let Some(cache_mib) = profile.media_cache_mib {
                if !has_extra_arg("--media-cache-mib") {
                    command.arg("--media-cache-mib").arg(cache_mib.to_string());
                }
            }

            if let Some(live_mib) = profile.media_live_mib {
                if live_mib > 0 && !has_extra_arg("--media-live-mib") {
                    command.arg("--media-live-mib").arg(live_mib.to_string());
                }
            }

            if let Some(threads) = profile.media_preprocess_threads {
                if threads > 0 && !has_extra_arg("--media-preprocess-threads") {
                    command.arg("--media-preprocess-threads").arg(threads.to_string());
                }
            }
        }

        // 用户自定义参数
        if !extra_tokens.is_empty() {
            command.args(&extra_tokens);
        }

        // 结构化请求日志：文件按引擎可执行路径哈希隔离，追加模式 + 64MiB 轮转（保留 4 份）。
        if !has_extra_arg("--request-log-jsonl") {
            let logs_dir = data_dir.join("engine_logs");
            if std::fs::create_dir_all(&logs_dir).is_ok() {
                use std::hash::{Hash, Hasher};
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                chosen_path.to_lowercase().hash(&mut hasher);
                let log_path = logs_dir.join(format!("requests_{:016x}.jsonl", hasher.finish()));
                command.arg("--request-log-jsonl").arg(&log_path);
                if !has_extra_arg("--request-log-max-mib") {
                    command.arg("--request-log-max-mib").arg("64");
                }
                if !has_extra_arg("--request-log-keep") {
                    command.arg("--request-log-keep").arg("4");
                }
                // 追加模式：游标锚定到现有文件末尾，只增量读取本次引擎运行新写入的记录
                let offset = std::fs::metadata(&log_path).map(|meta| meta.len()).unwrap_or(0);
                ninfer_request_log_tail = Some(RequestLogTail {
                    path: log_path,
                    offset,
                });
            }
        }
    } else {
        // llama.cpp 分支
        command.arg("-m").arg(&model.path);
        // 对外 API 模型名（--alias）：重命名优先；用户 extra_args 显式传 -a/--alias 时不覆盖
        if !has_extra_arg("--alias") && !has_extra_arg("-a") {
            command.arg("--alias").arg(&model_display_name);
        }
        if let Some(mmproj) = mmproj_path {
            command.arg("--mmproj").arg(mmproj);
            if profile.no_mmproj_offload && !has_extra_arg("--no-mmproj-offload") {
                command.arg("--no-mmproj-offload");
            }
        }
        if let Some(draft) = mtp_draft_path {
            command.arg("-md").arg(draft);
        }
        command
            .arg("--host").arg(&profile.host)
            .arg("--port").arg(profile.port.to_string())
            .arg("-ngl").arg(profile.gpu_layers.to_string())
            .arg("-c").arg(profile.context_size.to_string())
            .arg("-t").arg(profile.threads.to_string())
            .arg("-np").arg(profile.parallel.to_string())
            .arg("-b").arg(profile.batch_size.to_string())
            .arg("-ub").arg(profile.ubatch_size.to_string())
            .arg("--cache-type-k").arg(&profile.cache_type_k)
            .arg("--cache-type-v").arg(&profile.cache_type_v)
            .arg("--load-mode").arg(&profile.load_mode)
            .arg("--temp").arg(profile.temperature.to_string())
            .arg("--top-p").arg(profile.top_p.to_string())
            .arg("--min-p").arg(profile.min_p.to_string())
            .arg("--repeat-penalty").arg(profile.repeat_penalty.to_string());

        if !has_extra_arg("--reasoning") {
            match profile.reasoning.trim().to_lowercase().as_str() {
                "on" => {
                    command.arg("--reasoning").arg("on");
                }
                "auto" => {
                    command.arg("--reasoning").arg("auto");
                }
                "force-off" => {
                    command.arg("--reasoning").arg("off");
                }
                _ => {}
            }
        }

        let reasoning_mode = profile.reasoning.trim().to_lowercase();
        if reasoning_mode != "off" && reasoning_mode != "none" && reasoning_mode != "force-off" {
            let effort = profile.reasoning_effort.trim().to_lowercase();
            if !effort.is_empty() && effort != "auto" && effort != "none" && !has_extra_arg("--reasoning-effort") {
                command.arg("--reasoning-effort").arg(&profile.reasoning_effort);
            }
            if let Some(budget) = profile.reasoning_budget {
                if budget >= 0 && !has_extra_arg("--reasoning-budget") {
                    command.arg("--reasoning-budget").arg(budget.to_string());
                }
            }
        }
        if profile.flash_attention {
            command.arg("--flash-attn").arg("on");
        }
        if profile.ncmoe_layers > 0 {
            command.arg("-ncmoe").arg(profile.ncmoe_layers.to_string());
        }
        if profile.mtp && mtp_draft_path.is_none() {
            command.arg("--spec-type").arg("draft-mtp");
        }
        if profile.mtp || mtp_draft_path.is_some() {
            command.arg("--spec-draft-n-max").arg(profile.spec_draft_n_max.to_string());
        }
        if profile.jinja {
            command.arg("--jinja");
        }
        if !extra_tokens.is_empty() {
            command.args(&extra_tokens);
        }
    }
    Ok(ServerLaunchPlan {
        command,
        engine_type: engine_type.to_string(),
        engine_name: engine_display_name,
        model_id: model.id,
        model_name: model_display_name,
        profile_id: profile.id,
        profile_name: profile.name,
        port: profile.port,
        request_log: ninfer_request_log_tail,
        context_size: profile.context_size,
        default_max_tokens: profile.default_max_tokens.unwrap_or(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm_runtime::{default_profile, LlmEngine, LlmModel};

    #[test]
    fn extra_args_tokenizer_respects_quotes() {
        assert_eq!(
            split_extra_args(r#"--verbose "--chat-template-file my file.jinja""#),
            vec!["--verbose", "--chat-template-file my file.jinja"]
        );
        assert_eq!(split_extra_args("  a   b  "), vec!["a", "b"]);
        assert_eq!(split_extra_args("'x y' z"), vec!["x y", "z"]);
        assert_eq!(split_extra_args(""), Vec::<String>::new());
    }

    fn fixture() -> LlmConfig {
        let mut config = LlmConfig::default();
        config.engines.push(LlmEngine {
            id: "eng1".into(),
            name: "llama.cpp".into(),
            path: "C:/fake/llama-server.exe".into(),
            backend: Some("cuda".into()),
            engine_type: Some("llamacpp".into()),
            created_at: None,
        });
        config.active_engine_id = Some("eng1".into());
        config.models.push(LlmModel {
            id: "m1".into(),
            name: "qwen3-8b".into(),
            display_name: Some("Qwen3 8B".into()),
            path: "C:/fake/model.gguf".into(),
            size_bytes: 1,
            architecture: "qwen2".into(),
            parameters: "8B".into(),
            quantization: "Q8_0".into(),
            metadata_source: None,
            default_profile_id: None,
        });
        config
    }

    fn write_stub(path: &str) {
        if let Some(parent) = Path::new(path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if !Path::new(path).exists() {
            std::fs::write(path, b"stub").unwrap();
        }
    }

    #[test]
    fn experimental_profile_only_passes_core_flags_and_injection() {
        write_stub("C:/fake/llama-server.exe");
        write_stub("C:/fake/model.gguf");
        let mut config = fixture();
        config.profiles[0].experimental = true;
        config.profiles[0].host = "127.0.0.1".into();
        config.profiles[0].port = 18081;
        config.profiles[0].extra_args = "--max-context 32768 --custom-flag".into();
        let plan = build_server_launch(
            &config,
            &std::env::temp_dir(),
            "m1",
            &config.profiles[0].id.clone(),
        )
        .unwrap();
        let args: Vec<String> = plan
            .command
            .get_args()
            .map(|arg| arg.to_string_lossy().to_string())
            .collect();
        assert!(args.iter().any(|arg| arg == "-m"));
        assert!(args.iter().any(|arg| arg == "127.0.0.1"));
        assert!(args.iter().any(|arg| arg == "18081"));
        assert!(args.iter().any(|arg| arg == "--max-context"));
        assert!(args.iter().any(|arg| arg == "32768"));
        assert!(args.iter().any(|arg| arg == "--custom-flag"));
        assert!(!args.iter().any(|arg| arg == "-ngl"));
        assert!(!args.iter().any(|arg| arg == "--temp"));
    }

    #[test]
    fn experimental_ninfer_ignores_hidden_template_params() {
        write_stub("C:/fake/ninfer-kvmem-server.exe");
        write_stub("C:/fake/experimental.ninfer");
        let mut config = LlmConfig::default();
        config.engines.push(LlmEngine {
            id: "ninfer".into(),
            name: "KVMem".into(),
            path: "C:/fake/ninfer-kvmem-server.exe".into(),
            backend: None,
            engine_type: Some("ninfer_kvmem".into()),
            created_at: None,
        });
        config.active_engine_id = Some("ninfer".into());
        config.models.push(LlmModel {
            id: "m-exp".into(),
            name: "experimental.ninfer".into(),
            display_name: Some("Experimental".into()),
            path: "C:/fake/experimental.ninfer".into(),
            size_bytes: 1,
            architecture: "qwen3".into(),
            parameters: "27B".into(),
            quantization: "int4".into(),
            metadata_source: None,
            default_profile_id: None,
        });
        let mut profile = default_profile("exp", "实验", "");
        profile.experimental = true;
        profile.host = "127.0.0.1".into();
        profile.port = 18081;
        profile.context_size = 65536;
        profile.parallel = 8;
        profile.gpu_layers = 99;
        profile.temperature = 1.0;
        profile.kvmem_budget = Some(36864);
        profile.extra_args = "--foo bar".into();
        config.profiles = vec![profile];
        let plan = build_server_launch(&config, &std::env::temp_dir(), "m-exp", "exp").unwrap();
        let args: Vec<String> = plan
            .command
            .get_args()
            .map(|arg| arg.to_string_lossy().to_string())
            .collect();
        assert!(args.iter().any(|arg| arg == "--host"));
        assert!(args.iter().any(|arg| arg == "127.0.0.1"));
        assert!(args.iter().any(|arg| arg == "18081"));
        assert!(args.iter().any(|arg| arg == "--cors"));
        assert!(args.iter().any(|arg| arg == "--foo"));
        assert!(!args.iter().any(|arg| arg == "--max-context"));
        assert!(!args.iter().any(|arg| arg == "--max-concurrency"));
        assert!(!args.iter().any(|arg| arg == "--kvmem-budget"));
        assert!(!args.iter().any(|arg| arg == "--temperature"));
        assert!(!args.iter().any(|arg| arg == "--spec"));
        assert!(!args.iter().any(|arg| arg == "-ngl"));
    }

    #[test]
    fn missing_engine_returns_error() {
        let config = LlmConfig::default();
        let dir = std::env::temp_dir();
        assert!(build_server_launch(&config, &dir, "m1", "balanced").is_err());
    }

    #[test]
    fn missing_model_file_is_reported() {
        let mut config = fixture();
        config.models[0].path = "C:/fake/definitely-missing.gguf".into();
        write_stub("C:/fake/llama-server.exe");
        let dir = std::env::temp_dir();
        let error = match build_server_launch(&config, &dir, "m1", "balanced") {
        Err(error) => error,
        Ok(_) => panic!("expected error for missing model file"),
    };
    assert!(error.contains("模型文件不存在"), "{error}");
    }

    #[test]
    fn llamacpp_plan_carries_names_and_port() {
        let config = fixture();
        write_stub("C:/fake/llama-server.exe");
        write_stub("C:/fake/model.gguf");
        let dir = std::env::temp_dir();
        let plan = build_server_launch(&config, &dir, "m1", "balanced").unwrap();
        assert_eq!(plan.engine_type, "llamacpp");
        assert_eq!(plan.model_name, "Qwen3 8B");
        assert_eq!(plan.port, 9931);
        assert!(plan.request_log.is_none());
    }

    #[test]
    fn default_profile_has_expected_port() {
        let profile = default_profile("x", "y", "z");
        assert_eq!(profile.port, 9931);
    }
}
