use std::fs;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::secrets;
use crate::models::{
    built_in_roles, is_local_format, now_ms, validate_effort, validate_format,
    AgentSettings, AppearanceSettings, AudioLocalSettings, ComfyLocalSettings, PromptPreset, PromptPresetDraft,
    ProviderConfig, ProviderDraft, ProviderPublic, PublicSettings, Role, RoleDraft,
    SearchSettings, SearchSettingsDraft, SearchSettingsPublic, SettingsFile, APP_VERSION,
};

pub struct SettingsStore {
    path: PathBuf,
    data: RwLock<SettingsFile>,
}

impl SettingsStore {
    pub fn load(path: PathBuf) -> AppResult<Self> {
        let mut needs_save = false;
        let mut data = if path.exists() {
            match fs::read_to_string(&path) {
                Ok(raw) => match serde_json::from_str::<SettingsFile>(&raw) {
                    Ok(value) => value,
                    Err(error) => {
                        let broken = path.with_extension(format!(
                            "broken-{}",
                            chrono::Utc::now().format("%Y%m%d%H%M%S")
                        ));
                        let _ = fs::rename(&path, &broken);
                        eprintln!(
                            "config.json 解析失败，已备份到 {:?}：{error}",
                            broken
                        );
                        needs_save = true;
                        SettingsFile::default()
                    }
                },
                Err(error) => {
                    eprintln!("读取配置失败：{error}");
                    SettingsFile::default()
                }
            }
        } else {
            needs_save = true;
            SettingsFile::default()
        };

        normalize(&mut data, &mut needs_save);
        let secrets_migrated = migrate_secrets(&mut data, &mut needs_save);
        let store = Self {
            path: path.clone(),
            data: RwLock::new(data),
        };
        if needs_save {
            store.save()?;
            if secrets_migrated {
                let _ = fs::remove_file(path.with_extension("json.bak"));
            }
        }
        Ok(store)
    }

    pub fn public(&self) -> PublicSettings {
        self.data.read().expect("settings lock").public()
    }

    pub fn providers(&self) -> Vec<ProviderPublic> {
        self.data
            .read()
            .expect("settings lock")
            .providers
            .iter()
            .map(ProviderConfig::to_public)
            .collect()
    }

    pub fn provider(&self, id: &str) -> Option<ProviderConfig> {
        self.data
            .read()
            .expect("settings lock")
            .providers
            .iter()
            .find(|item| item.id == id)
            .cloned()
            .map(decrypt_provider)
    }

    /// 独立视觉工具使用的供应商：第一个显式标记「支持图片」的模型。
    pub fn vision_provider(&self) -> Option<ProviderConfig> {
        self.data
            .read()
            .expect("settings lock")
            .providers
            .iter()
            .find(|item| item.supports_images == Some(true))
            .cloned()
            .map(decrypt_provider)
    }

    pub fn resolve_provider(&self, id: Option<&str>) -> Option<ProviderConfig> {
        let data = self.data.read().expect("settings lock");
        if let Some(id) = id.filter(|value| !value.trim().is_empty()) {
            if let Some(provider) = data.providers.iter().find(|item| item.id == id) {
                return Some(decrypt_provider(provider.clone()));
            }
        }
        if !data.chat.default_provider_id.is_empty() {
            if let Some(provider) = data
                .providers
                .iter()
                .find(|item| item.id == data.chat.default_provider_id)
            {
                return Some(decrypt_provider(provider.clone()));
            }
        }
        data.providers.first().cloned().map(decrypt_provider)
    }

    pub fn roles(&self) -> Vec<Role> {
        self.data.read().expect("settings lock").roles.clone()
    }

    pub fn resolve_role(&self, id: Option<&str>) -> Option<Role> {
        let data = self.data.read().expect("settings lock");
        if let Some(id) = id.filter(|value| !value.trim().is_empty()) {
            if let Some(role) = data.roles.iter().find(|item| item.id == id) {
                return Some(role.clone());
            }
        }
        if let Some(role) = data
            .roles
            .iter()
            .find(|item| item.id == data.chat.default_role_id)
        {
            return Some(role.clone());
        }
        data.roles.first().cloned()
    }

    pub fn prompt_presets(&self) -> Vec<PromptPreset> {
        self.data
            .read()
            .expect("settings lock")
            .prompt_presets
            .clone()
    }

    pub fn search_settings(&self) -> SearchSettings {
        let mut value = self.data.read().expect("settings lock").search.clone();
        if !value.api_key.is_empty() {
            match secrets::decrypt_secret(&value.api_key) {
                Ok(plain) => value.api_key = plain,
                Err(error) => {
                    eprintln!("搜索 API Key 解密失败：{error}");
                    value.api_key.clear();
                }
            }
        }
        value
    }

    pub fn search_settings_public(&self) -> SearchSettingsPublic {
        self.data.read().expect("settings lock").search.public()
    }

    pub fn update_search_settings(
        &self,
        draft: SearchSettingsDraft,
    ) -> AppResult<SearchSettingsPublic> {
        let provider = draft.provider.trim().to_lowercase();
        if !matches!(
            provider.as_str(),
            "tavily" | "bocha" | "searxng" | "custom"
        ) {
            return Err(AppError::msg("不支持的搜索服务"));
        }
        let endpoint = draft.endpoint.trim().trim_end_matches('/').to_string();
        if !endpoint.is_empty()
            && !(endpoint.starts_with("http://") || endpoint.starts_with("https://"))
        {
            return Err(AppError::msg("搜索接口地址必须以 http:// 或 https:// 开头"));
        }
        let mut data = self.data.write().expect("settings lock");
        let api_key = if draft.clear_key {
            String::new()
        } else {
            match draft.api_key {
                Some(value) if !value.trim().is_empty() => {
                    secrets::encrypt_secret(value.trim())?
                }
                _ => data.search.api_key.clone(),
            }
        };
        let max_results = draft
            .max_results
            .unwrap_or(data.search.max_results)
            .clamp(1, 20);
        data.search = SearchSettings {
            enabled: draft.enabled,
            provider,
            endpoint,
            api_key,
            max_results,
        };
        persist(&self.path, &data)?;
        Ok(data.search.public())
    }

    pub fn replace_settings(&self, value: PublicSettings) -> AppResult<PublicSettings> {
        let mut data = self.data.write().expect("settings lock");
        let mut appearance = value.appearance;
        normalize_appearance(&mut appearance);
        let mut chat = value.chat;
        normalize_chat(&mut chat, &data.providers);
        let mut network = value.network;
        normalize_network(&mut network);
        let mut agent = value.agent;
        normalize_agent(&mut agent);
        let mut gallery = value.gallery;
        gallery.output_dir = gallery.output_dir.trim().to_string();
        let mut comfyui = value.comfyui;
        normalize_comfyui(&mut comfyui);
        let mut audio = value.audio;
        normalize_audio(&mut audio);
        let mut llm = value.llm;
        normalize_llm(&mut llm);
        let mut vram = value.vram;
        normalize_vram(&mut vram);
        let mut remote = value.remote;
        normalize_remote(&mut remote);
        data.appearance = appearance;
        data.chat = chat;
        data.network = network;
        data.agent = agent;
        data.gallery = gallery;
        data.comfyui = comfyui;
        data.audio = audio;
        data.llm = llm;
        data.vram = vram;
        data.remote = remote;
        persist(&self.path, &data)?;
        Ok(data.public())
    }

    pub fn update_remote(
        &self,
        remote: crate::models::RemoteSettings,
    ) -> AppResult<crate::models::RemoteSettings> {
        let mut data = self.data.write().expect("settings lock");
        let mut remote = remote;
        normalize_remote(&mut remote);
        data.remote = remote;
        persist(&self.path, &data)?;
        Ok(data.remote.clone())
    }

    pub fn upsert_provider(&self, draft: ProviderDraft) -> AppResult<ProviderPublic> {
        let mut data = self.data.write().expect("settings lock");
        let format = draft.request_format.trim().to_lowercase();
        if !validate_format(&format) {
            return Err(AppError::msg("不支持的请求格式"));
        }
        let base_url = draft.base_url.trim().trim_end_matches('/').to_string();
        if base_url.is_empty() {
            return Err(AppError::msg("请填写 API URL"));
        }
        if !(base_url.starts_with("http://") || base_url.starts_with("https://")) {
            return Err(AppError::msg("API URL 必须以 http:// 或 https:// 开头"));
        }
        let model = draft.model.trim().to_string();
        if model.is_empty() {
            return Err(AppError::msg("请填写模型名称"));
        }
        if model.chars().count() > 256 {
            return Err(AppError::msg("模型名称不能超过 256 个字符"));
        }
        let name = if draft.name.trim().is_empty() {
            if is_local_format(&format) {
                "本地模型".to_string()
            } else {
                "在线模型".to_string()
            }
        } else {
            draft.name.trim().chars().take(80).collect()
        };
        let reasoning_effort = draft
            .reasoning_effort
            .as_deref()
            .unwrap_or("auto")
            .trim()
            .to_lowercase();
        if !validate_effort(&reasoning_effort) {
            return Err(AppError::msg("思维强度必须是 auto/off/low/medium/high"));
        }
        let kind = if is_local_format(&format) {
            "local"
        } else {
            "online"
        }
        .to_string();
        let now = now_ms();
        let id = draft
            .id
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let existing_index = data.providers.iter().position(|item| item.id == id);
        let existing_key = existing_index
            .map(|index| data.providers[index].api_key.clone())
            .unwrap_or_default();
        let now_created = existing_index
            .map(|index| data.providers[index].created_at)
            .unwrap_or(now);
        let api_key = if draft.clear_api_key.unwrap_or(false) {
            String::new()
        } else {
            match draft.api_key {
                Some(value) if !value.trim().is_empty() => {
                    secrets::encrypt_secret(value.trim())?
                }
                _ => existing_key,
            }
        };
        let pricing = match draft.pricing {
            Some(value) => value,
            None => existing_index
                .map(|index| data.providers[index].pricing.clone())
                .unwrap_or_default(),
        };
        let provider = ProviderConfig {
            id: id.clone(),
            name,
            kind,
            base_url,
            request_format: format,
            model,
            api_key,
            context_window: clamp_tokens(draft.context_window, "上下文窗口")?,
            max_output_tokens: clamp_tokens(draft.max_output_tokens, "最大输出")?,
            temperature: normalize_temperature(draft.temperature)?,
            reasoning_effort,
            supports_images: draft.supports_images,
            preset_id: draft.preset_id.filter(|value| !value.trim().is_empty()),
            pricing,
            created_at: now_created,
            updated_at: now,
        };
        if let Some(index) = existing_index {
            data.providers[index] = provider.clone();
        } else {
            data.providers.push(provider.clone());
        }
        if data.chat.default_provider_id.is_empty() {
            data.chat.default_provider_id = id;
        }
        persist(&self.path, &data)?;
        Ok(provider.to_public())
    }

    pub fn delete_provider(&self, id: &str) -> AppResult<()> {
        let mut data = self.data.write().expect("settings lock");
        data.providers.retain(|item| item.id != id);
        if data.chat.default_provider_id == id {
            data.chat.default_provider_id = data
                .providers
                .first()
                .map(|item| item.id.clone())
                .unwrap_or_default();
        }
        persist(&self.path, &data)
    }

    pub fn set_default_provider(&self, id: &str) -> AppResult<PublicSettings> {
        let mut data = self.data.write().expect("settings lock");
        if !data.providers.iter().any(|item| item.id == id) {
            return Err(AppError::msg("供应商不存在"));
        }
        data.chat.default_provider_id = id.to_string();
        persist(&self.path, &data)?;
        Ok(data.public())
    }

    pub fn upsert_role(&self, draft: RoleDraft) -> AppResult<Role> {
        let name = draft.name.trim();
        if name.is_empty() {
            return Err(AppError::msg("角色名称不能为空"));
        }
        let prompt = draft.system_prompt.trim().to_string();
        if prompt.is_empty() {
            return Err(AppError::msg("系统提示词不能为空"));
        }
        let now = now_ms();
        let id = draft
            .id
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let mut data = self.data.write().expect("settings lock");
        let existing_index = data.roles.iter().position(|item| item.id == id);
        let built_in = existing_index
            .map(|index| data.roles[index].built_in)
            .unwrap_or(draft.built_in);
        let created_at = existing_index
            .map(|index| data.roles[index].created_at)
            .unwrap_or(now);
        let role = Role {
            id: id.clone(),
            name: name.chars().take(40).collect(),
            emoji: if draft.emoji.trim().is_empty() {
                "🙂".into()
            } else {
                draft.emoji.trim().chars().take(8).collect()
            },
            system_prompt: prompt,
            built_in,
            skill_ids: {
                let mut seen = std::collections::HashSet::new();
                draft
                    .skill_ids
                    .into_iter()
                    .filter(|value| !value.trim().is_empty())
                    .filter(|value| seen.insert(value.clone()))
                    .take(4)
                    .collect()
            },
            tool_ids: normalize_role_tool_ids(draft.tool_ids),
            created_at,
            updated_at: now,
        };
        if let Some(index) = existing_index {
            data.roles[index] = role.clone();
        } else {
            data.roles.push(role.clone());
        }
        if data.chat.default_role_id.is_empty() {
            data.chat.default_role_id = id;
        }
        persist(&self.path, &data)?;
        Ok(role)
    }

    pub fn delete_role(&self, id: &str) -> AppResult<Vec<Role>> {
        let mut data = self.data.write().expect("settings lock");
        if data.roles.len() <= 1 {
            return Err(AppError::msg("至少保留一个 Agent"));
        }
        let Some(role) = data.roles.iter().find(|item| item.id == id).cloned() else {
            return Err(AppError::msg("Agent 不存在"));
        };
        if role.built_in && !data.deleted_builtin_role_ids.iter().any(|item| item == id) {
            data.deleted_builtin_role_ids.push(id.to_string());
        }
        data.roles.retain(|item| item.id != id);
        if data.chat.default_role_id == id {
            data.chat.default_role_id = data
                .roles
                .first()
                .map(|item| item.id.clone())
                .unwrap_or_default();
        }
        persist(&self.path, &data)?;
        Ok(data.roles.clone())
    }

    pub fn set_default_role(&self, id: &str) -> AppResult<PublicSettings> {
        let mut data = self.data.write().expect("settings lock");
        if !data.roles.iter().any(|item| item.id == id) {
            return Err(AppError::msg("角色不存在"));
        }
        data.chat.default_role_id = id.to_string();
        persist(&self.path, &data)?;
        Ok(data.public())
    }

    /// 把技能 id 补进可用性白名单（内置技能播种后默认开启；幂等）。
    pub fn enable_skills(&self, ids: &[String]) -> AppResult<()> {
        let mut data = self.data.write().expect("settings lock");
        let mut changed = false;
        for id in ids {
            if !id.is_empty() && !data.agent.active_skill_ids.contains(id) {
                data.agent.active_skill_ids.push(id.clone());
                changed = true;
            }
        }
        if changed {
            persist(&self.path, &data)?;
        }
        Ok(())
    }

    pub fn forget_skills(&self, ids: &[String]) -> AppResult<()> {
        let mut data = self.data.write().expect("settings lock");
        let before = data.agent.active_skill_ids.len();
        data.agent
            .active_skill_ids
            .retain(|id| !ids.iter().any(|removed| removed == id));
        if data.agent.active_skill_ids.len() != before {
            persist(&self.path, &data)?;
        }
        Ok(())
    }

    pub fn upsert_preset(&self, draft: PromptPresetDraft) -> AppResult<PromptPreset> {
        let title = draft.title.trim();
        if title.is_empty() {
            return Err(AppError::msg("提示词标题不能为空"));
        }
        let content = draft.content.trim();
        if content.is_empty() {
            return Err(AppError::msg("提示词内容不能为空"));
        }
        let now = now_ms();
        let id = draft
            .id
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let mut data = self.data.write().expect("settings lock");
        let existing = data
            .prompt_presets
            .iter()
            .position(|item| item.id == id);
        let created_at = existing
            .map(|index| data.prompt_presets[index].created_at)
            .unwrap_or(now);
        let preset = PromptPreset {
            id,
            title: title.chars().take(80).collect(),
            content: content.to_string(),
            created_at,
            updated_at: now,
        };
        if let Some(index) = existing {
            data.prompt_presets[index] = preset.clone();
        } else {
            data.prompt_presets.push(preset.clone());
        }
        persist(&self.path, &data)?;
        Ok(preset)
    }

    pub fn delete_preset(&self, id: &str) -> AppResult<()> {
        let mut data = self.data.write().expect("settings lock");
        data.prompt_presets.retain(|item| item.id != id);
        persist(&self.path, &data)
    }

    pub fn save(&self) -> AppResult<()> {
        let data = self.data.read().expect("settings lock");
        persist(&self.path, &data)
    }

    /// 会话 provider/model 绑定的一次性迁移是否已执行过。
    pub fn conversation_pins_cleared(&self) -> bool {
        self.data
            .read()
            .expect("settings lock")
            .conversation_model_pins_cleared
    }

    /// 整体替换 Agent 设置（健康检查修复等内部调用），落盘前归一化。
    pub fn update_agent(&self, agent: crate::models::AgentSettings) -> AppResult<()> {
        let mut agent = agent;
        normalize_agent(&mut agent);
        let mut data = self.data.write().expect("settings lock");
        data.agent = agent;
        persist(&self.path, &data)
    }

    /// 标记会话绑定迁移已完成并落盘。
    pub fn mark_conversation_pins_cleared(&self) -> AppResult<()> {
        let mut data = self.data.write().expect("settings lock");
        data.conversation_model_pins_cleared = true;
        persist(&self.path, &data)
    }
}

fn decrypt_provider(mut provider: ProviderConfig) -> ProviderConfig {
    if provider.api_key.is_empty() {
        return provider;
    }
    match secrets::decrypt_secret(&provider.api_key) {
        Ok(plain) => provider.api_key = plain,
        Err(error) => {
            eprintln!("供应商 {} 的 API Key 解密失败：{error}", provider.id);
            provider.api_key.clear();
        }
    }
    provider
}

fn migrate_secrets(data: &mut SettingsFile, needs_save: &mut bool) -> bool {
    let mut migrated = false;
    for provider in &mut data.providers {
        if provider.api_key.is_empty() || secrets::is_encrypted(&provider.api_key) {
            continue;
        }
        match secrets::encrypt_secret(&provider.api_key) {
            Ok(value) => {
                provider.api_key = value;
                migrated = true;
            }
            Err(error) => eprintln!("供应商 {} 的 API Key 加密失败：{error}", provider.id),
        }
    }
    if !data.search.api_key.is_empty() && !secrets::is_encrypted(&data.search.api_key) {
        match secrets::encrypt_secret(&data.search.api_key) {
            Ok(value) => {
                data.search.api_key = value;
                migrated = true;
            }
            Err(error) => eprintln!("搜索 API Key 加密失败：{error}"),
        }
    }
    if migrated {
        *needs_save = true;
    }
    migrated
}

fn persist(path: &Path, data: &SettingsFile) -> AppResult<()> {    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let raw = serde_json::to_string_pretty(data)?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, raw)?;
    if path.exists() {
        let backup = path.with_extension("json.bak");
        let _ = fs::copy(path, &backup);
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

fn normalize(data: &mut SettingsFile, needs_save: &mut bool) {
    if data.version == 0 {
        data.version = 1;
        *needs_save = true;
    }
    if !data.send_shortcut_enter_seeded {
        data.chat.send_shortcut = "enter".into();
        data.send_shortcut_enter_seeded = true;
        *needs_save = true;
    }
    if !data.comfy_launch_args_seeded {
        if data.comfyui.launch_args.trim().is_empty() {
            data.comfyui.launch_args = crate::models::DEFAULT_COMFY_LAUNCH_ARGS.into();
        }
        data.comfy_launch_args_seeded = true;
        *needs_save = true;
    }
    if !data.comfy_launch_args_listen_seeded {
        if data.comfyui.launch_args.trim()
            == crate::models::LEGACY_DEFAULT_COMFY_LAUNCH_ARGS
        {
            data.comfyui.launch_args = crate::models::DEFAULT_COMFY_LAUNCH_ARGS.into();
        }
        data.comfy_launch_args_listen_seeded = true;
        *needs_save = true;
    }
    let mut appearance = data.appearance.clone();
    normalize_appearance(&mut appearance);
    if appearance.theme != data.appearance.theme
        || appearance.accent != data.appearance.accent
        || appearance.chat_font_size != data.appearance.chat_font_size
        || appearance.chat_font_family != data.appearance.chat_font_family
        || appearance.reduce_motion != data.appearance.reduce_motion
        || appearance.startup_animation != data.appearance.startup_animation
    {
        *needs_save = true;
    }
    data.appearance = appearance;

    let mut network = data.network.clone();
    normalize_network(&mut network);
    data.network = network;

    let mut search = data.search.clone();
    if normalize_search(&mut search) {
        data.search = search;
        *needs_save = true;
    }

    let mut remote = data.remote.clone();
    normalize_remote(&mut remote);
    if remote != data.remote {
        data.remote = remote;
        *needs_save = true;
    }

    let mut agent = data.agent.clone();
    normalize_agent(&mut agent);
    if agent != data.agent {
        *needs_save = true;
    }
    data.agent = agent;

    let trimmed_gallery = data.gallery.output_dir.trim().to_string();
    if trimmed_gallery != data.gallery.output_dir {
        data.gallery.output_dir = trimmed_gallery;
        *needs_save = true;
    }

    let mut comfyui = data.comfyui.clone();
    normalize_comfyui(&mut comfyui);
    if comfyui != data.comfyui {
        *needs_save = true;
    }
    data.comfyui = comfyui;

    let mut audio = data.audio.clone();
    normalize_audio(&mut audio);
    if audio != data.audio {
        *needs_save = true;
    }
    data.audio = audio;

    let mut llm = data.llm.clone();
    normalize_llm(&mut llm);
    if llm != data.llm {
        *needs_save = true;
    }
    data.llm = llm;

    let mut vram = data.vram.clone();
    normalize_vram(&mut vram);
    if vram != data.vram {
        *needs_save = true;
    }
    data.vram = vram;

    let mut chat = data.chat.clone();
    normalize_chat(&mut chat, &data.providers);
    if chat.default_provider_id != data.chat.default_provider_id
        || chat.default_role_id != data.chat.default_role_id
        || chat.send_shortcut != data.chat.send_shortcut
    {
        *needs_save = true;
    }
    data.chat = chat;

    let builtins = built_in_roles();
    let builtin_ids: std::collections::HashSet<String> =
        builtins.iter().map(|role| role.id.clone()).collect();
    let deleted_roles = data.deleted_builtin_role_ids.clone();
    let before = data.roles.len();
    data.roles.retain(|role| {
        !role.built_in
            || (builtin_ids.contains(&role.id) && !deleted_roles.contains(&role.id))
    });
    if data.roles.len() != before {
        *needs_save = true;
    }
    for role in builtins {
        if deleted_roles.contains(&role.id) {
            continue;
        }
        if let Some(existing) = data.roles.iter_mut().find(|item| item.id == role.id) {
            // 工具白名单是用户偏好：只在全球未下发过时填充一次出厂默认，
            // 之后（包括用户改回“跟随全局”）不再覆盖。
            if existing.built_in
                && !data.role_tool_defaults_seeded
                && existing.tool_ids.is_none()
                && role.tool_ids.is_some()
            {
                existing.tool_ids = role.tool_ids.clone();
                *needs_save = true;
            }
            if existing.built_in
                && (existing.name != role.name
                    || existing.emoji != role.emoji
                    || existing.system_prompt != role.system_prompt)
            {
                existing.name = role.name;
                existing.emoji = role.emoji;
                existing.system_prompt = role.system_prompt;
                *needs_save = true;
            }
        } else {
            data.roles.push(role);
            *needs_save = true;
        }
    }
    if !data.role_tool_defaults_seeded {
        data.role_tool_defaults_seeded = true;
        *needs_save = true;
    }
    if data.roles.is_empty() {
        data.roles = built_in_roles();
        *needs_save = true;
    }
    for role in &mut data.roles {
        let before_skills = role.skill_ids.clone();
        let mut seen_skills = std::collections::HashSet::new();
        role.skill_ids
            .retain(|id| !id.trim().is_empty() && seen_skills.insert(id.clone()));
        let normalized_tools = normalize_role_tool_ids(role.tool_ids.take());
        if role.skill_ids != before_skills || role.tool_ids != normalized_tools {
            *needs_save = true;
        }
        role.tool_ids = normalized_tools;
    }
    // 一次性迁移：角色收敛——分镜并入导演、提示词并入创作，移除存量内置条目
    if !data.role_consolidation_seeded {
        data.role_consolidation_seeded = true;
        data.roles.retain(|role| {
            !(role.built_in && matches!(role.id.as_str(), "prompt" | "storyboard"))
        });
        *needs_save = true;
    }
    // 一次性迁移：「无 Agent」取代助理 Agent；编程 Agent 改为不连 ComfyUI MCP
    if !data.pure_model_role_seeded {
        data.pure_model_role_seeded = true;
        data.roles
            .retain(|role| !(role.built_in && role.id == "assistant"));
        if let Some(coder) = data
            .roles
            .iter_mut()
            .find(|role| role.built_in && role.id == "coder")
        {
            coder.tool_ids = Some(Vec::new());
        }
        if data.chat.default_role_id == "assistant"
            || data.chat.default_role_id == "creator"
        {
            data.chat.default_role_id = "none".into();
        }
        *needs_save = true;
    }
    // 一次性迁移（1.1.0）：创作/导演默认开放全部 ComfyUI 工具，编程/Skill 默认不连 MCP；
    // “无 Agent”入口移除后，默认 Agent 改为创作。
    if !data.role_tool_scope_v2_seeded {
        data.role_tool_scope_v2_seeded = true;
        for role in data.roles.iter_mut().filter(|role| role.built_in) {
            match role.id.as_str() {
                "creator" | "director" => {
                    role.tool_ids = Some(vec!["*".to_string()]);
                }
                "coder" | "skill" => {
                    role.tool_ids = Some(Vec::new());
                }
                _ => {}
            }
        }
        if data.chat.default_role_id == "none" || data.chat.default_role_id.is_empty() {
            data.chat.default_role_id = "creator".into();
        }
        *needs_save = true;
    }
    if data.chat.default_role_id.is_empty()
        || (data.chat.default_role_id != "none"
            && !data
                .roles
                .iter()
                .any(|item| item.id == data.chat.default_role_id))
    {
        data.chat.default_role_id = data.roles[0].id.clone();
        *needs_save = true;
    }

    let mut seen = std::collections::HashSet::new();
    for provider in &mut data.providers {
        if provider.id.trim().is_empty() || !seen.insert(provider.id.clone()) {
            provider.id = Uuid::new_v4().to_string();
            seen.insert(provider.id.clone());
            *needs_save = true;
        }
        if !validate_format(&provider.request_format) {
            provider.request_format = "openai_chat".into();
            *needs_save = true;
        }
        if provider.kind != "local" && provider.kind != "online" {
            provider.kind = if is_local_format(&provider.request_format) {
                "local"
            } else {
                "online"
            }
            .into();
            *needs_save = true;
        }
        if !validate_effort(&provider.reasoning_effort) {
            provider.reasoning_effort = "auto".into();
            *needs_save = true;
        }
        provider.base_url = provider.base_url.trim().trim_end_matches('/').to_string();
    }
    if data.chat.default_provider_id.is_empty() {
        if let Some(first) = data.providers.first() {
            data.chat.default_provider_id = first.id.clone();
            *needs_save = true;
        }
    } else if !data
        .providers
        .iter()
        .any(|item| item.id == data.chat.default_provider_id)
    {
        data.chat.default_provider_id = data
            .providers
            .first()
            .map(|item| item.id.clone())
            .unwrap_or_default();
        *needs_save = true;
    }
    let _ = APP_VERSION;
}

fn normalize_role_tool_ids(value: Option<Vec<String>>) -> Option<Vec<String>> {
    value.map(|list| {
        let mut seen = std::collections::HashSet::new();
        list.into_iter()
            .map(|item| {
                let item = item.trim();
                if let Some(rest) = item.strip_prefix("auteur_") {
                    format!("aico_{rest}")
                } else {
                    item.to_string()
                }
            })
            .filter(|item| !item.is_empty() && seen.insert(item.clone()))
            .collect()
    })
}

fn normalize_appearance(value: &mut AppearanceSettings) {
    if !matches!(value.theme.as_str(), "dark" | "light" | "system") {
        value.theme = "dark".into();
    }
    value.accent = "violet".into();
    value.chat_font_size = value.chat_font_size.clamp(13, 18);
    if !matches!(value.chat_font_family.as_str(), "sans" | "serif" | "rounded") {
        value.chat_font_family = "sans".into();
    }
}

fn normalize_chat(value: &mut crate::models::ChatSettings, providers: &[ProviderConfig]) {
    if !matches!(value.send_shortcut.as_str(), "ctrl_enter" | "enter") {
        value.send_shortcut = "enter".into();
    }
    value.context_warning_percent = value.context_warning_percent.min(100);
    if !value.default_provider_id.is_empty()
        && !providers.iter().any(|item| item.id == value.default_provider_id)
    {
        value.default_provider_id.clear();
    }
}

fn normalize_remote(value: &mut crate::models::RemoteSettings) {
    if !(1024..=65535).contains(&value.port) {
        value.port = 4318;
    }
    value.access_token = value
        .access_token
        .trim()
        .chars()
        .take(256)
        .collect();
    value.bind_host = value.bind_host.trim().to_string();
    if !value.bind_host.is_empty() && value.bind_host.parse::<std::net::IpAddr>().is_err() {
        value.bind_host.clear();
    }
    value.cloudflared_path = value
        .cloudflared_path
        .trim()
        .trim_matches('"')
        .chars()
        .take(1024)
        .collect();
    if !matches!(value.tunnel_mode.as_str(), "quick" | "named") {
        value.tunnel_mode = "quick".into();
    }
    value.cloudflare_token = value
        .cloudflare_token
        .trim()
        .chars()
        .take(4096)
        .collect();
    value.cloudflare_hostname = value
        .cloudflare_hostname
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .trim()
        .chars()
        .take(255)
        .collect();
}

fn normalize_audio(value: &mut AudioLocalSettings) {
    value.engine_dir = value
        .engine_dir
        .trim()
        .trim_matches('"')
        .to_string();
    if value.port < 1024 {
        value.port = crate::models::DEFAULT_AUDIO_PORT;
    }
    value.idle_unload_minutes = value.idle_unload_minutes.min(240);
    value.default_voice_id = value
        .default_voice_id
        .trim()
        .chars()
        .take(64)
        .collect();
    let cleaned: String = value
        .launch_args
        .chars()
        .filter(|ch| *ch == '\n' || *ch == '\t' || !ch.is_control())
        .collect();
    value.launch_args = cleaned.trim().chars().take(2000).collect();
}

fn normalize_llm(value: &mut crate::models::LlmLocalSettings) {
    value.idle_unload_minutes = value.idle_unload_minutes.min(240);
}

fn normalize_vram(value: &mut crate::models::VramSettings) {
    value.image_budget_mb = value.image_budget_mb.clamp(1024, 65536);
    value.video_budget_mb = value.video_budget_mb.clamp(1024, 65536);
    value.audio_budget_mb = value.audio_budget_mb.clamp(1024, 65536);
    value.safety_margin_mb = value.safety_margin_mb.clamp(512, 4096);
}

fn normalize_comfyui(value: &mut ComfyLocalSettings) {    value.stop_on_exit = true;
    if !matches!(value.kernel_channel.as_str(), "stable" | "dev") {
        value.kernel_channel = "stable".into();
    }
    value.portable_path = value
        .portable_path
        .trim()
        .trim_matches('"')
        .to_string();
    let cleaned: String = value
        .launch_args
        .chars()
        .filter(|ch| *ch == '\n' || *ch == '\t' || !ch.is_control())
        .collect();
    value.launch_args = cleaned.trim().chars().take(2000).collect();
    for field in [
        &mut value.default_image_workflow,
        &mut value.default_video_workflow,
        &mut value.default_upscale_workflow,
        &mut value.default_edit_workflow,
    ] {
        *field = field.trim().chars().take(512).collect();
    }
}

fn normalize_network(value: &mut crate::models::NetworkSettings) {
    if !matches!(value.proxy_mode.as_str(), "direct" | "system" | "manual") {
        value.proxy_mode = "direct".into();
    }
    if value.proxy_mode == "manual" && !value.proxy_url.starts_with("http") {
        value.proxy_mode = "direct".into();
        value.proxy_url.clear();
    }
}

fn normalize_search(value: &mut SearchSettings) -> bool {
    let mut changed = false;
    let provider = value.provider.trim().to_lowercase();
    let provider = if matches!(
        provider.as_str(),
        "tavily" | "bocha" | "searxng" | "custom"
    ) {
        provider
    } else {
        "tavily".into()
    };
    if provider != value.provider {
        value.provider = provider;
        changed = true;
    }
    let endpoint = value.endpoint.trim().trim_end_matches('/').to_string();
    if endpoint != value.endpoint {
        value.endpoint = endpoint;
        changed = true;
    }
    let api_key = value.api_key.trim().to_string();
    if api_key != value.api_key {
        value.api_key = api_key;
        changed = true;
    }
    let max_results = value.max_results.clamp(1, 20);
    if max_results != value.max_results {
        value.max_results = max_results;
        changed = true;
    }
    changed
}

fn normalize_agent(value: &mut AgentSettings) {
    value.enabled = true;
    value.connector_id = value.connector_id.trim().to_string();
    if value.connector_id.is_empty() || value.connector_id == "comfytv" {
        value.connector_id = "comfyui-mcp".into();
        value.connector_tools.clear();
    }
    let mut seen_tools = std::collections::HashSet::new();
    value.connector_tools = value
        .connector_tools
        .drain(..)
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty() && seen_tools.insert(id.clone()))
        .take(64)
        .collect();
    if !matches!(value.approval_mode.as_str(), "plan" | "auto" | "step") {
        value.approval_mode = "plan".into();
    }
    value.max_steps = value.max_steps.clamp(1, 50);
    let mut seen = std::collections::HashSet::new();
    value
        .active_skill_ids
        .retain(|id| !id.trim().is_empty() && seen.insert(id.clone()));
}

fn clamp_tokens(value: Option<u32>, label: &str) -> AppResult<Option<u32>> {
    match value {
        None | Some(0) => Ok(None),
        Some(value) if value > 1_048_576 => Err(AppError::msg(format!("{label}不能超过 1048576"))),
        Some(value) => Ok(Some(value)),
    }
}

fn normalize_temperature(value: Option<f32>) -> AppResult<Option<f32>> {
    match value {
        None => Ok(None),
        Some(value) if !(0.0..=2.0).contains(&value) => {
            Err(AppError::msg("温度必须在 0 到 2 之间"))
        }
        Some(value) => Ok(Some(value)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_more_than_four_enabled_skills() {
        let mut agent = AgentSettings::default();
        agent.active_skill_ids = (0..6).map(|index| format!("skill-{index}")).collect();
        normalize_agent(&mut agent);
        assert_eq!(agent.active_skill_ids.len(), 6);
    }

    #[test]
    fn deletes_builtin_role_without_reseeding() {
        let dir = std::env::temp_dir().join(format!("aico-role-delete-{}", now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        let store = SettingsStore::load(path.clone()).unwrap();
        let roles = store.roles();
        assert!(roles.len() > 1);
        let target = roles
            .iter()
            .find(|role| role.built_in)
            .map(|role| role.id.clone())
            .unwrap();
        store.delete_role(&target).unwrap();
        assert!(!store.roles().iter().any(|role| role.id == target));
        drop(store);

        let store = SettingsStore::load(path).unwrap();
        assert!(!store.roles().iter().any(|role| role.id == target));
        let mut remaining = store.roles();
        while remaining.len() > 1 {
            store.delete_role(&remaining[0].id).unwrap();
            remaining = store.roles();
        }
        assert!(store.delete_role(&remaining[0].id).is_err());
        drop(store);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_connector_tools_enabled() {
        let mut agent = AgentSettings::default();
        agent.enabled = false;
        normalize_agent(&mut agent);
        assert!(agent.enabled);
    }

    #[test]
    fn seeds_default_comfy_launch_args_once() {
        let mut data = SettingsFile::default();
        data.comfyui.launch_args.clear();
        data.comfy_launch_args_seeded = false;
        let mut needs_save = false;
        normalize(&mut data, &mut needs_save);
        assert_eq!(
            data.comfyui.launch_args,
            crate::models::DEFAULT_COMFY_LAUNCH_ARGS
        );
        assert!(data.comfy_launch_args_seeded);
        data.comfyui.launch_args.clear();
        let mut needs_save = false;
        normalize(&mut data, &mut needs_save);
        assert!(data.comfyui.launch_args.is_empty());
    }

    #[test]
    fn migrates_legacy_comfy_launch_args_to_lan_default() {
        let mut data = SettingsFile::default();
        data.comfy_launch_args_seeded = true;
        data.comfy_launch_args_listen_seeded = false;
        data.comfyui.launch_args = "--cuda-device all --use-ck-attention".into();
        let mut needs_save = false;
        normalize(&mut data, &mut needs_save);
        assert_eq!(
            data.comfyui.launch_args,
            crate::models::DEFAULT_COMFY_LAUNCH_ARGS
        );
        assert!(data.comfyui.launch_args.contains("--listen 0.0.0.0"));
        assert!(data.comfy_launch_args_listen_seeded);

        let mut custom = SettingsFile::default();
        custom.comfy_launch_args_seeded = true;
        custom.comfyui.launch_args = "--lowvram".into();
        let mut needs_save = false;
        normalize(&mut custom, &mut needs_save);
        assert_eq!(custom.comfyui.launch_args, "--lowvram");
        assert!(custom.comfy_launch_args_listen_seeded);
    }

    #[test]
    fn keeps_more_than_four_role_skills() {
        let mut data = SettingsFile::default();
        data.roles = vec![Role {
            id: "test-role".into(),
            name: "Test".into(),
            emoji: "🙂".into(),
            system_prompt: "test".into(),
            built_in: false,
            skill_ids: (0..6).map(|index| format!("skill-{index}")).collect(),
            tool_ids: None,
            created_at: 0,
            updated_at: 0,
        }];
        let mut needs_save = false;
        normalize(&mut data, &mut needs_save);
        let role = data
            .roles
            .iter()
            .find(|item| item.id == "test-role")
            .unwrap();
        assert_eq!(role.skill_ids.len(), 6);
    }

    #[test]
    fn built_in_roles_are_action_oriented() {
        let roles = crate::models::built_in_roles();
        let creator = roles.iter().find(|role| role.id == "creator").unwrap();
        assert!(creator.system_prompt.contains("资产库"));
        assert!(!creator.system_prompt.contains("默认先给方案"));
        assert!(roles.iter().all(|role| !role.system_prompt.contains("不确定就问")));
    }

    #[test]
    fn seeds_role_tool_scope_v2_once() {
        let mut data = SettingsFile::default();
        data.role_tool_defaults_seeded = true;
        data.role_tool_scope_v2_seeded = false;
        data.chat.default_role_id = "none".into();
        for role in &mut data.roles {
            role.tool_ids = Some(vec!["old-tool".into()]);
        }
        fn tool_ids(data: &SettingsFile, id: &str) -> Vec<String> {
            data.roles
                .iter()
                .find(|role| role.id == id)
                .and_then(|role| role.tool_ids.clone())
                .unwrap()
        }
        let mut needs_save = false;
        normalize(&mut data, &mut needs_save);
        assert!(needs_save);
        assert_eq!(data.chat.default_role_id, "creator");
        assert_eq!(tool_ids(&data, "creator"), vec!["*".to_string()]);
        assert_eq!(tool_ids(&data, "director"), vec!["*".to_string()]);
        assert!(tool_ids(&data, "coder").is_empty());
        assert!(tool_ids(&data, "skill").is_empty());

        // 迁移只跑一次，之后保留用户改过的范围。
        for role in &mut data.roles {
            if role.id == "creator" {
                role.tool_ids = Some(vec!["generate_image".into()]);
            }
        }
        let mut needs_save = false;
        normalize(&mut data, &mut needs_save);
        assert_eq!(tool_ids(&data, "creator"), vec!["generate_image".to_string()]);
    }

    #[test]
    fn migrates_legacy_comfytv_connector() {
        let mut agent = AgentSettings {
            connector_id: "comfytv".into(),
            connector_tools: vec!["set_stage".into()],
            ..AgentSettings::default()
        };
        normalize_agent(&mut agent);
        assert_eq!(agent.connector_id, "comfyui-mcp");
        assert!(agent.connector_tools.is_empty());
    }

    #[test]
    fn keeps_custom_connector_id() {
        let mut agent = AgentSettings {
            connector_id: "my-mcp".into(),
            ..AgentSettings::default()
        };
        normalize_agent(&mut agent);
        assert_eq!(agent.connector_id, "my-mcp");
    }

    #[test]
    fn trims_comfyui_portable_path() {
        let mut comfyui = ComfyLocalSettings {
            portable_path: "  \"E:\\\\ComfyUI\"  ".into(),
            launch_args: "  --lowvram --preview-method auto\n  ".into(),
            kernel_channel: "stable".into(),
            stop_on_exit: true,
            auto_start: false,
            ..ComfyLocalSettings::default()
        };
        normalize_comfyui(&mut comfyui);
        assert_eq!(comfyui.portable_path, "E:\\\\ComfyUI");
        assert_eq!(comfyui.launch_args, "--lowvram --preview-method auto");
    }

    #[test]
    fn reads_legacy_comfyui_settings_without_launch_args() {
        let comfyui: ComfyLocalSettings =
            serde_json::from_str(r#"{"portablePath":"E:\\ComfyUI"}"#).unwrap();
        assert_eq!(comfyui.portable_path, "E:\\ComfyUI");
        assert_eq!(
            comfyui.launch_args,
            crate::models::DEFAULT_COMFY_LAUNCH_ARGS
        );
    }

    #[test]
    fn legacy_settings_get_default_search_config() {
        let data: SettingsFile = serde_json::from_str(r#"{"version":1}"#).unwrap();
        assert_eq!(data.search.provider, "tavily");
        assert_eq!(data.search.max_results, 5);
        assert!(data.search.endpoint.is_empty());
    }

    #[test]
    fn search_settings_validate_and_preserve_key() {
        let dir = std::env::temp_dir().join(format!("aico-search-settings-{}", now_ms()));
        let store = SettingsStore::load(dir.join("config.json")).unwrap();
        let draft = |provider: &str, endpoint: &str, api_key: Option<&str>, clear: bool, max: u8| {
            SearchSettingsDraft {
                enabled: true,
                provider: provider.into(),
                endpoint: endpoint.into(),
                api_key: api_key.map(str::to_string),
                clear_key: clear,
                max_results: Some(max),
            }
        };
        let saved = store
            .update_search_settings(draft(
                "tavily",
                " https://api.tavily.com/search/ ",
                Some("secret"),
                false,
                99,
            ))
            .unwrap();
        assert_eq!(saved.endpoint, "https://api.tavily.com/search");
        assert_eq!(saved.max_results, 20);
        assert!(saved.has_key);
        assert!(saved.ready);

        let saved = store
            .update_search_settings(draft("tavily", "", Some(""), false, 5))
            .unwrap();
        assert!(saved.has_key, "空 key 应保留旧值");
        let saved = store
            .update_search_settings(draft("tavily", "", None, true, 5))
            .unwrap();
        assert!(!saved.has_key);
        assert!(!saved.ready);

        assert!(store
            .update_search_settings(draft("unknown", "", None, false, 5))
            .is_err());
        assert!(store
            .update_search_settings(draft("custom", "ftp://example.com", None, false, 5))
            .is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn migrates_default_send_shortcut_to_enter_once() {
        let dir = std::env::temp_dir().join(format!("aico-send-shortcut-{}", now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(
            &path,
            r#"{"version":1,"chat":{"sendShortcut":"ctrl_enter"}}"#,
        )
        .unwrap();
        let store = SettingsStore::load(path.clone()).unwrap();
        assert_eq!(store.public().chat.send_shortcut, "enter");
        let mut settings = store.public();
        settings.chat.send_shortcut = "ctrl_enter".into();
        store.replace_settings(settings).unwrap();
        drop(store);
        let store = SettingsStore::load(path).unwrap();
        assert_eq!(store.public().chat.send_shortcut, "ctrl_enter");
        drop(store);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod tool_name_tests {
    use super::normalize_role_tool_ids;

    #[test]
    fn maps_legacy_tool_prefix() {
        let value = normalize_role_tool_ids(Some(vec![
            "auteur_save_asset".into(),
            "auteur_save_asset".into(),
            "aico_web_search".into(),
        ]))
        .unwrap();
        assert_eq!(value, vec!["aico_save_asset", "aico_web_search"]);
    }
}
