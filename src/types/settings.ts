export type ThemeMode = "dark" | "light" | "system";
export type Accent = "violet" | "ocean" | "rose" | "forest";
export type SendShortcut = "ctrl_enter" | "enter";
export type ProviderKind = "online" | "local";
export type ReasoningEffort = "auto" | "off" | "low" | "medium" | "high";
export type ProxyMode = "direct" | "system" | "manual";

export type RequestFormat =
  | "openai_chat"
  | "codex_responses"
  | "gemini"
  | "claude"
  | "kilo"
  | "pollinations"
  | "ollama"
  | "lm_studio"
  | "llama_cpp"
  | "unsloth";

export interface AppearanceSettings {
  theme: ThemeMode;
  accent: Accent;
  chatFontSize: number;
  chatFontFamily: string;
  wallpaperHomeOnly: boolean;
  reduceMotion: boolean;
  startupAnimation: boolean;
}

export interface ChatSettings {
  defaultProviderId: string;
  defaultRoleId: string;
  sendShortcut: SendShortcut;
  stream: boolean;
  autoScroll: boolean;
  autoTitle: boolean;
  showReasoning: boolean;
  contextWarningPercent: number;
  defaultSystemPrompt: string;
}

export interface NetworkSettings {
  proxyMode: ProxyMode;
  proxyUrl: string;
}

export type AgentApprovalMode = "plan" | "auto" | "step";

export interface AgentSettings {
  enabled: boolean;
  connectorId: string;
  connectorTools: string[];
  approvalMode: AgentApprovalMode;
  maxSteps: number;
  activeSkillIds: string[];
}

export interface PublicSettings {
  appearance: AppearanceSettings;
  chat: ChatSettings;
  network: NetworkSettings;
  agent: AgentSettings;
  gallery: GallerySettings;
  comfyui: ComfyLocalSettings;
  audio: AudioLocalSettings;
  llm: LlmLocalSettings;
  vram: VramSettings;
  remote: RemoteSettings;
}

export interface RemoteSettings {
  enabled: boolean;
  lanEnabled: boolean;
  bindHost: string;
  port: number;
  accessToken: string;
  cloudflaredPath: string;
  publicTunnel: boolean;
  tunnelMode: "quick" | "named";
  cloudflareToken: string;
  cloudflareHostname: string;
}

export interface RemoteStatus {
  enabled: boolean;
  running: boolean;
  lanEnabled: boolean;
  bindHost: string;
  port: number;
  localUrl: string;
  lanUrl: string | null;
  publicUrl: string | null;
  accessToken: string;
  pairCode: string;
  pairCodeExpiresAt: number;
  pairedCount: number;
  tunnelState: string;
  tunnelMode: "quick" | "named";
  cloudflareHostname: string;
  cloudflareTokenSet: boolean;
  error: string | null;
  deviceName: string;
}

export interface GallerySettings {
  outputDir: string;
}

export interface ComfyLocalSettings {
  portablePath: string;
  launchArgs: string;
  /** 内核更新通道：stable / dev。 */
  kernelChannel: "stable" | "dev";
  /** 关闭 Aico 时同步停 ComfyUI 并释放端口。 */
  stopOnExit: boolean;
  /** 启动 Aico 时自动拉起 ComfyUI 并连接 ComfyUI MCP。 */
  autoStart: boolean;
  /** Agent 默认工作流；空串表示按提示词自动匹配。 */
  defaultImageWorkflow: string;
  defaultVideoWorkflow: string;
  defaultUpscaleWorkflow: string;
  defaultEditWorkflow: string;
}

export interface AudioLocalSettings {
  /** Breeze-TTS 部署目录（breeze-server.exe / libbreeze.dll / .gguf）。 */
  engineDir: string;
  port: number;
  /** 启动 Aico 时自动加载声音引擎。 */
  autoStart: boolean;
  /** 连续空闲多少分钟后自动停止声音引擎；0 = 不自动卸载。 */
  idleUnloadMinutes: number;
  /** Aico 聊天朗读使用的默认音色 id。 */
  defaultVoiceId: string;
  /** 新回复完成后自动用默认音色朗读。 */
  autoReadReplies: boolean;
  launchArgs: string;
}

export interface LlmLocalSettings {
  /** 本地模型连续空闲多少分钟后自动卸载；0 = 不自动卸载。 */
  idleUnloadMinutes: number;
}

export interface VramSettings {
  /** 资源调度优化总开关；默认关闭，关闭时不做自动卸载/回收/让位。 */
  enabled: boolean;
  imageBudgetMb: number;
  videoBudgetMb: number;
  audioBudgetMb: number;
  safetyMarginMb: number;
}

export interface ScheduleChange {
  label: string;
  before: string;
  after: string;
}

export interface ScheduleOptimization {
  gpuName: string | null;
  vramTotalMb: number | null;
  systemRamMb: number | null;
  llmModelMb: number | null;
  audioModelMb: number | null;
  changes: ScheduleChange[];
  notes: string[];
}

/** 每百万 token 单价（三档）；全 0 视为未定价。费用按当前单价即时重算。 */
export interface ProviderPricing {
  inputPerMillion: number;
  cachedInputPerMillion: number;
  outputPerMillion: number;
  /** 币种符号，如 "¥" / "$"；空串按 "¥" 显示。 */
  currency: string;
}

export const EMPTY_PRICING: ProviderPricing = {
  inputPerMillion: 0,
  cachedInputPerMillion: 0,
  outputPerMillion: 0,
  currency: "",
};

export interface Provider {
  id: string;
  name: string;
  kind: ProviderKind;
  baseUrl: string;
  requestFormat: RequestFormat;
  model: string;
  hasApiKey: boolean;
  contextWindow: number | null;
  maxOutputTokens: number | null;
  temperature: number | null;
  reasoningEffort: ReasoningEffort;
  supportsImages: boolean | null;
  presetId: string | null;
  pricing?: ProviderPricing;
  createdAt: number;
  updatedAt: number;
}

export interface ProviderDraft {
  id?: string;
  name: string;
  kind: ProviderKind;
  baseUrl: string;
  requestFormat: RequestFormat;
  model: string;
  apiKey?: string;
  clearApiKey?: boolean;
  contextWindow?: number | null;
  maxOutputTokens?: number | null;
  temperature?: number | null;
  reasoningEffort: ReasoningEffort;
  supportsImages: boolean | null;
  presetId?: string | null;
  /** 不传 = 保留原有定价。 */
  pricing?: ProviderPricing;
}

export interface Role {
  id: string;
  name: string;
  emoji: string;
  systemPrompt: string;
  builtIn: boolean;
  skillIds: string[];
  /** ComfyUI MCP 工具白名单：null=跟随全局，[]=不使用 ComfyUI 工具，[...]=仅列出的工具 */
  toolIds: string[] | null;
  createdAt: number;
  updatedAt: number;
}

export interface PromptPreset {
  id: string;
  title: string;
  content: string;
  createdAt: number;
  updatedAt: number;
}

export interface ProviderPreset {
  id: string;
  name: string;
  abbr: string;
  kind: ProviderKind;
  baseUrl: string;
  requestFormat: RequestFormat;
  model: string;
  keyRequired: boolean;
  keyUrl?: string;
  hint: string;
}

export interface ProviderTestResult {
  ok: boolean;
  message: string;
  latencyMs: number;
  models?: string[];
}

export interface MediaCleanupReport {
  files: number;
  thumbnails: number;
  bytes: number;
}

export interface StorageStats {
  dataDir: string;
  backupDir: string;
  dbBytes: number;
  attachmentBytes: number;
  assetBytes: number;
  audioBytes: number;
  cacheBytes: number;
  backupBytes: number;
  conversationCount: number;
  messageCount: number;
  backupCount: number;
  lastBackupAt: number | null;
}

export interface BackupInfo {
  name: string;
  path: string;
  createdAt: number;
}

export interface RestoreResult {
  ok: boolean;
  message: string;
  appliedAt: number;
  safetyBackup: string | null;
}
