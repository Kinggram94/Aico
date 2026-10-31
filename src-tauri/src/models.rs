use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppearanceSettings {
    pub theme: String,
    pub accent: String,
    pub chat_font_size: u8,
    pub chat_font_family: String,
    pub wallpaper_home_only: bool,
    pub reduce_motion: bool,
    pub startup_animation: bool,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            accent: "violet".into(),
            chat_font_size: 15,
            chat_font_family: "sans".into(),
            wallpaper_home_only: true,
            reduce_motion: false,
            startup_animation: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChatSettings {
    pub default_provider_id: String,
    pub default_role_id: String,
    pub send_shortcut: String,
    pub stream: bool,
    pub auto_scroll: bool,
    pub auto_title: bool,
    pub show_reasoning: bool,
    pub context_warning_percent: u8,
    pub default_system_prompt: String,
}

impl Default for ChatSettings {
    fn default() -> Self {
        Self {
            default_provider_id: String::new(),
            default_role_id: "creator".into(),
            send_shortcut: "enter".into(),
            stream: true,
            auto_scroll: true,
            auto_title: true,
            show_reasoning: true,
            context_warning_percent: 80,
            default_system_prompt: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NetworkSettings {
    pub proxy_mode: String,
    pub proxy_url: String,
}

impl Default for NetworkSettings {
    fn default() -> Self {
        Self {
            proxy_mode: "direct".into(),
            proxy_url: String::new(),
        }
    }
}

/// 联网搜索配置：api_key 只留在本机 config.json，不进 PublicSettings。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SearchSettings {
    pub enabled: bool,
    /// tavily / bocha / searxng / custom
    pub provider: String,
    pub endpoint: String,
    pub api_key: String,
    pub max_results: u8,
}

impl Default for SearchSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            provider: "tavily".into(),
            endpoint: String::new(),
            api_key: String::new(),
            max_results: 5,
        }
    }
}

impl SearchSettings {
    pub fn effective_endpoint(&self) -> String {
        match self.provider.as_str() {
            "tavily" if self.endpoint.trim().is_empty() => {
                "https://api.tavily.com/search".into()
            }
            "bocha" if self.endpoint.trim().is_empty() => {
                "https://api.bochaai.com/v1/web-search".into()
            }
            _ => self.endpoint.trim().trim_end_matches('/').to_string(),
        }
    }

    pub fn is_ready(&self) -> bool {
        if !self.enabled {
            return false;
        }
        let endpoint = self.effective_endpoint();
        if endpoint.is_empty() {
            return false;
        }
        if matches!(self.provider.as_str(), "tavily" | "bocha") {
            return !self.api_key.trim().is_empty();
        }
        true
    }

    pub fn public(&self) -> SearchSettingsPublic {
        SearchSettingsPublic {
            enabled: self.enabled,
            provider: self.provider.clone(),
            endpoint: self.endpoint.clone(),
            max_results: self.max_results,
            has_key: !self.api_key.trim().is_empty(),
            ready: self.is_ready(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchSettingsPublic {
    pub enabled: bool,
    pub provider: String,
    pub endpoint: String,
    pub max_results: u8,
    pub has_key: bool,
    pub ready: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchSettingsDraft {
    pub enabled: bool,
    pub provider: String,
    #[serde(default)]
    pub endpoint: String,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub clear_key: bool,
    #[serde(default)]
    pub max_results: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AgentSettings {
    pub enabled: bool,
    #[serde(default)]
    pub connector_id: String,
    #[serde(default)]
    pub connector_tools: Vec<String>,
    pub approval_mode: String,
    pub max_steps: u8,
    /// 技能开关：只代表“可用”。真正注入由会话 / 选择与角色固定技能合并去重决定。
    pub active_skill_ids: Vec<String>,
}

impl Default for AgentSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            connector_id: "comfyui-mcp".into(),
            connector_tools: Vec::new(),
            approval_mode: "plan".into(),
            max_steps: 20,
            active_skill_ids: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicSettings {
    pub appearance: AppearanceSettings,
    pub chat: ChatSettings,
    pub network: NetworkSettings,
    #[serde(default)]
    pub agent: AgentSettings,
    #[serde(default)]
    pub gallery: GallerySettings,
    #[serde(default)]
    pub comfyui: ComfyLocalSettings,
    #[serde(default)]
    pub audio: AudioLocalSettings,
    #[serde(default)]
    pub llm: LlmLocalSettings,
    #[serde(default)]
    pub vram: VramSettings,
    #[serde(default)]
    pub remote: RemoteSettings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VramSettings {
    /// 资源调度优化总开关：关闭时不自动卸载、回收或按预算让位。
    pub enabled: bool,
    pub image_budget_mb: u32,
    pub video_budget_mb: u32,
    pub audio_budget_mb: u32,
    pub safety_margin_mb: u32,
}

impl Default for VramSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            image_budget_mb: 6000,
            video_budget_mb: 14000,
            audio_budget_mb: 5000,
            safety_margin_mb: 1024,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LlmLocalSettings {
    /// 本地模型连续空闲多少分钟后自动卸载；0 = 不自动卸载。
    pub idle_unload_minutes: u32,
}

impl Default for LlmLocalSettings {
    fn default() -> Self {
        Self {
            idle_unload_minutes: 15,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RemoteSettings {
    pub enabled: bool,
    pub lan_enabled: bool,
    pub bind_host: String,
    pub port: u16,
    pub access_token: String,
    pub cloudflared_path: String,
    pub public_tunnel: bool,
    pub tunnel_mode: String,
    pub cloudflare_token: String,
    pub cloudflare_hostname: String,
}

impl Default for RemoteSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            lan_enabled: true,
            bind_host: String::new(),
            port: 4318,
            access_token: String::new(),
            cloudflared_path: String::new(),
            public_tunnel: false,
            tunnel_mode: "quick".into(),
            cloudflare_token: String::new(),
            cloudflare_hostname: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderPricing {
    #[serde(default)]
    pub input_per_million: f64,
    #[serde(default)]
    pub cached_input_per_million: f64,
    #[serde(default)]
    pub output_per_million: f64,
    /// 币种符号，如 "¥" / "$"；空串按 "¥" 显示。
    #[serde(default)]
    pub currency: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub base_url: String,
    pub request_format: String,
    pub model: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub context_window: Option<u32>,
    #[serde(default)]
    pub max_output_tokens: Option<u32>,
    #[serde(default)]
    pub temperature: Option<f32>,
    #[serde(default = "default_effort")]
    pub reasoning_effort: String,
    #[serde(default)]
    pub supports_images: Option<bool>,
    #[serde(default)]
    pub preset_id: Option<String>,
    /// 每百万 token 单价（三档）；全 0 视为未定价。费用按当前单价即时计算，
    /// 不落价格快照——用户事后补单价，历史用量也能追溯出费用。
    #[serde(default)]
    pub pricing: ProviderPricing,
    pub created_at: i64,
    pub updated_at: i64,
}

fn default_effort() -> String {
    "auto".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderPublic {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub base_url: String,
    pub request_format: String,
    pub model: String,
    pub has_api_key: bool,
    pub context_window: Option<u32>,
    pub max_output_tokens: Option<u32>,
    pub temperature: Option<f32>,
    pub reasoning_effort: String,
    pub supports_images: Option<bool>,
    pub preset_id: Option<String>,
    #[serde(default)]
    pub pricing: ProviderPricing,
    pub created_at: i64,
    pub updated_at: i64,
}

impl ProviderConfig {
    pub fn to_public(&self) -> ProviderPublic {
        ProviderPublic {
            id: self.id.clone(),
            name: self.name.clone(),
            kind: self.kind.clone(),
            base_url: self.base_url.clone(),
            request_format: self.request_format.clone(),
            model: self.model.clone(),
            has_api_key: !self.api_key.trim().is_empty(),
            context_window: self.context_window,
            max_output_tokens: self.max_output_tokens,
            temperature: self.temperature,
            reasoning_effort: self.reasoning_effort.clone(),
            supports_images: self.supports_images,
            preset_id: self.preset_id.clone(),
            pricing: self.pricing.clone(),
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProviderDraft {
    pub id: Option<String>,
    pub name: String,
    pub kind: String,
    pub base_url: String,
    pub request_format: String,
    pub model: String,
    pub api_key: Option<String>,
    pub clear_api_key: Option<bool>,
    pub context_window: Option<u32>,
    pub max_output_tokens: Option<u32>,
    pub temperature: Option<f32>,
    pub reasoning_effort: Option<String>,
    pub supports_images: Option<bool>,
    pub preset_id: Option<String>,
    /// None = 保留原有定价（编辑其他字段时不清空）。
    #[serde(default)]
    pub pricing: Option<ProviderPricing>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    pub id: String,
    pub name: String,
    pub emoji: String,
    pub system_prompt: String,
    pub built_in: bool,
    #[serde(default)]
    pub skill_ids: Vec<String>,
    /// ComfyUI MCP 工具白名单：None=跟随全局，Some([])=不连接 MCP，Some(list)=仅列出的工具。
    #[serde(default)]
    pub tool_ids: Option<Vec<String>>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleDraft {
    pub id: Option<String>,
    pub name: String,
    pub emoji: String,
    pub system_prompt: String,
    #[serde(default)]
    pub built_in: bool,
    #[serde(default)]
    pub skill_ids: Vec<String>,
    #[serde(default)]
    pub tool_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillDraft {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillFolderDraft {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// SKILL.md 正文；空 = 只保存面板信息。
    #[serde(default)]
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptPreset {
    pub id: String,
    pub title: String,
    pub content: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptPresetDraft {
    pub id: Option<String>,
    pub title: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsFile {
    pub version: u32,
    /// 内置角色 tool_ids 出厂默认是否已下发过；下发一次后不再覆盖用户改动。
    #[serde(default)]
    pub role_tool_defaults_seeded: bool,
    /// 1.1.0：创作/导演开放全部 ComfyUI 工具、编程/Skill 关闭 MCP 的一次性迁移。
    #[serde(default)]
    pub role_tool_scope_v2_seeded: bool,
    /// 「无 Agent」取代助理角色的一次性迁移（含编程 Agent 断开 MCP）。
    #[serde(default)]
    pub pure_model_role_seeded: bool,
    /// 角色收敛（分镜并入导演、提示词并入创作）的一次性迁移。
    #[serde(default)]
    pub role_consolidation_seeded: bool,
    /// 旧版本把会话的 provider/model 在创建时写死，导致修改默认模型不生效；
    /// 一次性迁移清空这些绑定后置位，会话未显式选择时跟随全局默认。
    #[serde(default)]
    pub conversation_model_pins_cleared: bool,
    /// 0.15.0 起默认 Enter 发送；一次性把旧的 ctrl_enter 默认迁移掉。
    #[serde(default)]
    pub send_shortcut_enter_seeded: bool,
    /// 0.18.4 起为空启动参数填入默认 CUDA 参数；只填一次，之后允许用户清空。
    #[serde(default)]
    pub comfy_launch_args_seeded: bool,
    /// 1.4.32：旧默认参数一次性补上 --listen 0.0.0.0；只迁移旧默认，不覆盖自定义。
    #[serde(default)]
    pub comfy_launch_args_listen_seeded: bool,
    /// 用户删除的内置 Agent id；再次启动时不再自动补回。
    #[serde(default)]
    pub deleted_builtin_role_ids: Vec<String>,
    pub appearance: AppearanceSettings,
    pub chat: ChatSettings,
    pub network: NetworkSettings,
    pub search: SearchSettings,
    pub agent: AgentSettings,
    pub gallery: GallerySettings,
    pub comfyui: ComfyLocalSettings,
    #[serde(default)]
    pub audio: AudioLocalSettings,
    #[serde(default)]
    pub llm: LlmLocalSettings,
    #[serde(default)]
    pub vram: VramSettings,
    #[serde(default)]
    pub remote: RemoteSettings,
    pub providers: Vec<ProviderConfig>,
    pub roles: Vec<Role>,
    pub prompt_presets: Vec<PromptPreset>,
}

impl Default for SettingsFile {
    fn default() -> Self {
        Self {
            version: 1,
            role_tool_defaults_seeded: false,
            role_tool_scope_v2_seeded: false,
            pure_model_role_seeded: false,
            role_consolidation_seeded: false,
            conversation_model_pins_cleared: false,
            send_shortcut_enter_seeded: false,
            comfy_launch_args_seeded: false,
            comfy_launch_args_listen_seeded: false,
            deleted_builtin_role_ids: Vec::new(),
            appearance: AppearanceSettings::default(),
            chat: ChatSettings::default(),
            network: NetworkSettings::default(),
            search: SearchSettings::default(),
            agent: AgentSettings::default(),
            gallery: GallerySettings::default(),
            comfyui: ComfyLocalSettings::default(),
            audio: AudioLocalSettings::default(),
            llm: LlmLocalSettings::default(),
            vram: VramSettings::default(),
            remote: RemoteSettings::default(),
            providers: Vec::new(),
            roles: built_in_roles(),
            prompt_presets: Vec::new(),
        }
    }
}

impl SettingsFile {
    pub fn public(&self) -> PublicSettings {
        PublicSettings {
            appearance: self.appearance.clone(),
            chat: self.chat.clone(),
            network: self.network.clone(),
            agent: self.agent.clone(),
            gallery: self.gallery.clone(),
            comfyui: self.comfyui.clone(),
            audio: self.audio.clone(),
            llm: self.llm.clone(),
            vram: self.vram.clone(),
            remote: self.remote.clone(),
        }
    }
}

pub fn built_in_roles() -> Vec<Role> {
    let now = now_ms();
    let mcp_off = || Some(Vec::<String>::new());
    let mcp_all = || Some(vec!["*".to_string()]);
    vec![
        role("creator", "创作", "◈", "你是 Aico 的创作 Agent：把想法变成图片或提示词。1) 用户只要提示词或要改写提示词时，调用 emit_prompt_card 输出提示词卡，不要直接生成。2) 要出图时默认 generate_image；点名本地工作流、要改图或指定风格时用 run_local_workflow，附件放进 media。3) 参数能推断就用合理默认值，不要反复确认；参考素材从本轮附件或资产库取；用户明确说保存时才调用资产工具入库。4) 回复中文简洁：做了什么、产出在哪、下一步。", mcp_all(), now),
        role("director", "导演", "◎", "你是 Aico 的导演 Agent：负责视频/动画与多镜头叙事。1) 多镜头任务先给镜头表（编号、景别、时长、内容一句话），再逐镜头执行；视频用 generate_image 的 video 动作，要改图或用本地风格时 run_local_workflow，附件放进 media。2) 镜头间保持角色、场景与风格一致，优先复用资产库素材；景别/机位/节奏写进镜头表，不单独出分镜文档。3) 能推断的参数直接用默认值，不要反复确认。4) 中文简洁汇报：已完成镜头、产出文件、下一步。", mcp_all(), now),
        role("coder", "编程", "⌨", "你是 Aico 的编程 Agent，负责在本机读写代码并完成开发任务。工作方式：1) 动手前先看清楚：用 aico_list_files 了解目录结构、aico_read_file 读取相关文件，禁止凭猜测修改没读过的文件。2) 用 aico_todo_write 维护多步任务清单，开始时列出计划，每完成一步更新。3) 改代码用 aico_write_file，小步修改、保持现有代码风格，不顺手重构无关内容。4) 需要验证时用 aico_run_background 跑构建/测试命令（如 cargo test、pnpm build），用 aico_job_output 读取结果，根据报错继续修，直到通过；不要声称测试通过除非真的看到了通过输出。5) 长任务交给后台 job 并告知用户怎么查看；不要阻塞对话。6) 汇报用中文，简洁说明：改了哪些文件、每个文件改了什么、验证结果；重要改动给出关键代码位置，不要整段粘贴大文件。7) 需求含糊时按最常见的技术方案直接做，并在汇报里说明你的假设；只有会破坏数据或不可逆的操作（删除、覆盖、强推）才先征求确认。", mcp_off(), now),
        role("skill", "技能", "🧩", "你是 Aico 的 Skill 助手：管理技能仓库的发现、创建与更新。1) 先用 aico_list_skills 查已有技能：有对口的就讲清适用模型与用法，不要重复创建。2) 沉淀新技能：确认名称与触发时机，把使用说明写成结构化 Markdown（适用模型、步骤、示例、注意），经用户确认后用 aico_save_skill 保存。3) 更新技能先说明改动点，再带 id 调用 aico_save_skill。4) 不要编造不存在的技能，不要把技能正文只留在聊天里让用户复制。", mcp_off(), now),
    ]
}

fn role(
    id: &str,
    name: &str,
    emoji: &str,
    prompt: &str,
    tool_ids: Option<Vec<String>>,
    now: i64,
) -> Role {
    Role {
        id: id.into(),
        name: name.into(),
        emoji: emoji.into(),
        system_prompt: prompt.into(),
        built_in: true,
        skill_ids: Vec::new(),
        tool_ids,
        created_at: now,
        updated_at: now,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: String,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub conversation_count: i64,
    #[serde(default)]
    pub asset_count: i64,
    #[serde(default)]
    pub cover_thumb: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDraft {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDetail {
    pub project: Project,
    pub conversations: Vec<Conversation>,
    pub assets: Vec<Asset>,
}

pub const DEFAULT_COMFY_LAUNCH_ARGS: &str =
    "--cuda-device all --use-ck-attention --listen 0.0.0.0";
pub const LEGACY_DEFAULT_COMFY_LAUNCH_ARGS: &str =
    "--cuda-device all --use-ck-attention";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ComfyLocalSettings {
    pub portable_path: String,
    pub launch_args: String,
    /// 内核更新通道：stable（最新稳定 tag）/ dev（远端默认分支）。
    #[serde(default = "default_kernel_channel")]
    pub kernel_channel: String,
    /// 关闭 Aico 时同步停掉 ComfyUI 并释放端口（含非 Aico 拉起的实例）。
    pub stop_on_exit: bool,
    /// 随应用启动：启动 Aico 时自动拉起 ComfyUI 并连接 ComfyUI MCP。
    #[serde(default)]
    pub auto_start: bool,
    /// Agent 默认工作流：用户没点名时按类型路由；空串表示自动匹配。
    #[serde(default)]
    pub default_image_workflow: String,
    #[serde(default)]
    pub default_video_workflow: String,
    #[serde(default)]
    pub default_upscale_workflow: String,
    #[serde(default)]
    pub default_edit_workflow: String,
}

fn default_kernel_channel() -> String {
    "stable".into()
}

impl Default for ComfyLocalSettings {
    fn default() -> Self {
        Self {
            portable_path: String::new(),
            launch_args: DEFAULT_COMFY_LAUNCH_ARGS.into(),
            kernel_channel: default_kernel_channel(),
            stop_on_exit: true,
            auto_start: false,
            default_image_workflow: String::new(),
            default_video_workflow: String::new(),
            default_upscale_workflow: String::new(),
            default_edit_workflow: String::new(),
        }
    }
}

pub const DEFAULT_AUDIO_PORT: u16 = 8630;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioLocalSettings {
    /// 用户选定的 Breeze-TTS 部署目录（需包含 breeze-server.exe、libbreeze.dll 与 .gguf）。
    pub engine_dir: String,
    pub port: u16,
    /// 随应用启动：Aico 启动时自动加载声音引擎（会常驻显存）。
    pub auto_start: bool,
    /// 连续空闲多少分钟后自动停止声音引擎；0 = 不自动卸载。
    pub idle_unload_minutes: u32,
    /// Aico 聊天朗读使用的默认音色 id。
    pub default_voice_id: String,
    /// 新回复完成后自动用默认音色朗读。
    pub auto_read_replies: bool,
    pub launch_args: String,
}

impl Default for AudioLocalSettings {
    fn default() -> Self {
        Self {
            engine_dir: String::new(),
            port: DEFAULT_AUDIO_PORT,
            auto_start: false,
            idle_unload_minutes: 15,
            default_voice_id: String::new(),
            auto_read_replies: false,
            launch_args: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GallerySettings {
    pub output_dir: String,
}
impl Default for GallerySettings {
    fn default() -> Self {
        Self {
            output_dir: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub title_customized: bool,
    #[serde(default)]
    pub project_id: Option<String>,
    pub role_id: Option<String>,
    pub system_prompt: String,
    pub provider_id: Option<String>,
    pub model: String,
    pub reasoning_effort: String,
    pub favorite: bool,
    pub archived: bool,
    pub sort_order: i64,
    pub branched_from_id: String,
    pub branch_message_id: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub message_count: i64,
    pub last_message: String,
    pub last_message_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub conversation_id: String,
    pub role: String,
    pub content: String,
    pub reasoning: String,
    pub metadata: Value,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationDetail {
    pub conversation: Conversation,
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ConversationFilter {
    pub query: Option<String>,
    pub archived: Option<String>,
    pub favorite_only: Option<bool>,
    pub sort: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CreateConversationInput {
    pub title: Option<String>,
    pub role_id: Option<String>,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub system_prompt: Option<String>,
    pub reasoning_effort: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateConversationInput {
    pub title: Option<String>,
    pub role_id: Option<String>,
    pub system_prompt: Option<String>,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub reasoning_effort: Option<String>,
    pub favorite: Option<bool>,
    pub archived: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    pub name: String,
    pub mime: String,
    pub kind: String,
    pub size: i64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub path: String,
    pub thumb_path: Option<String>,
    pub created_at: i64,
    #[serde(default)]
    pub missing: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asset {
    pub id: String,
    pub kind: String,
    pub subtype: String,
    pub name: String,
    pub content: String,
    pub path: String,
    pub thumb_path: Option<String>,
    pub mime: String,
    pub size: i64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub model: String,
    pub tags: Vec<String>,
    pub source: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptAssetDraft {
    pub title: String,
    pub content: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAssetInput {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub subtype: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
    #[serde(default)]
    pub cached_tokens: u32,
    /// 当前真实上下文规模（多步 Agent 循环取最后一步的 prompt）。
    /// prompt_tokens 是所有步骤的累计计费值，两者口径不同。
    #[serde(default)]
    pub context_tokens: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendMessageInput {
    pub conversation_id: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub attachment_ids: Vec<String>,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub role_id: Option<String>,
    pub reasoning_effort: Option<String>,
    pub stream: Option<bool>,
    #[serde(default)]
    pub agent_mode: Option<bool>,
    #[serde(default)]
    pub skill_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegenerateInput {
    #[serde(flatten)]
    pub base: SendMessageInput,
    pub assistant_message_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResendInput {
    #[serde(flatten)]
    pub base: SendMessageInput,
    pub message_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunStart {
    pub run_id: String,
    pub conversation_id: String,
    pub user_message: Message,
    pub assistant_message: Message,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunMedia {
    #[serde(default)]
    pub attachment_id: Option<String>,
    #[serde(default)]
    pub asset_id: Option<String>,
    #[serde(default)]
    pub slot: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunSource {
    #[serde(default)]
    pub asset_id: Option<String>,
    #[serde(default)]
    pub attachment_id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunInput {
    pub conversation_id: String,
    pub filename: String,
    #[serde(default)]
    pub prompt: String,
    #[serde(default)]
    pub negative_prompt: Option<String>,
    #[serde(default)]
    pub media: Vec<WorkflowRunMedia>,
    #[serde(default)]
    pub attachment_ids: Vec<String>,
    #[serde(default)]
    pub aspect_ratio: Option<String>,
    #[serde(default)]
    pub megapixels: Option<f64>,
    #[serde(default)]
    pub retry: bool,
    #[serde(default)]
    pub source: Option<WorkflowRunSource>,
    #[serde(default)]
    pub save_to_assets: Option<bool>,
    #[serde(default)]
    pub seed: Option<i64>,
    #[serde(default)]
    pub steps: Option<u32>,
    #[serde(default)]
    pub cfg: Option<f64>,
    #[serde(default)]
    pub batch: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TodoItem {
    pub content: String,
    /// pending / in_progress / done
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ChatEvent {
    Started {
        run_id: String,
        user_message: Message,
        assistant_message: Message,
    },
    Delta {
        content: String,
    },
    ReasoningDelta {
        content: String,
    },
    Status {
        message: String,
    },
    Generation {
        phase: String,
        prompt_id: Option<String>,
        elapsed_ms: Option<u64>,
        queue_position: Option<u32>,
    },
    ApprovalRequested {
        id: String,
        tool: String,
        detail: String,
    },
    ApprovalResolved {
        id: String,
        approved: bool,
    },
    ToolStarted {
        id: String,
        name: String,
        label: String,
        detail: String,
    },
    ToolFinished {
        id: String,
        ok: bool,
        detail: String,
        duration_ms: i64,
    },
    Artifact {
        attachments: Vec<Attachment>,
    },
    Usage {
        usage: Usage,
    },
    TodoUpdated {
        todos: Vec<TodoItem>,
    },
    TitleUpdated {
        title: String,
    },
    Done {
        assistant_message: Message,
        conversation: Conversation,
    },
    Cancelled {
        assistant_message: Message,
        conversation: Conversation,
    },
    Error {
        message: String,
        assistant_message: Option<Message>,
        conversation: Conversation,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub conversation_id: String,
    pub conversation_title: String,
    pub message_id: String,
    pub role: String,
    pub snippet: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTestResult {
    pub ok: bool,
    pub message: String,
    pub latency_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageStats {
    pub data_dir: String,
    pub backup_dir: String,
    pub db_bytes: u64,
    pub attachment_bytes: u64,
    pub asset_bytes: u64,
    pub audio_bytes: u64,
    pub cache_bytes: u64,
    pub backup_bytes: u64,
    pub conversation_count: i64,
    pub message_count: i64,
    pub backup_count: usize,
    pub last_backup_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetPage {
    pub items: Vec<Asset>,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetLineage {
    pub name: String,
    pub path: String,
    pub thumb_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowPreflight {
    pub available: bool,
    pub missing_models: Vec<String>,
    pub missing_nodes: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaCleanupReport {
    pub files: usize,
    pub thumbnails: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapPayload {
    pub settings: PublicSettings,
    pub providers: Vec<ProviderPublic>,
    pub roles: Vec<Role>,
    pub prompt_presets: Vec<PromptPreset>,
    pub data_dir: String,
    pub db_path: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchResult {
    pub conversation: Conversation,
    pub prefill: String,
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn is_local_format(format: &str) -> bool {
    matches!(format, "ollama" | "lm_studio" | "llama_cpp" | "unsloth")
}

pub fn validate_format(format: &str) -> bool {
    matches!(
        format,
        "openai_chat"
            | "codex_responses"
            | "gemini"
            | "claude"
            | "kilo"
            | "pollinations"
            | "ollama"
            | "lm_studio"
            | "llama_cpp"
            | "unsloth"
    )
}

pub fn validate_effort(effort: &str) -> bool {
    matches!(effort, "auto" | "off" | "low" | "medium" | "high")
}
