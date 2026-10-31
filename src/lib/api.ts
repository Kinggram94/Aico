import { Channel, invoke } from "@tauri-apps/api/core";
import type {
  Asset,
  ChatEvent,
  Conversation,
  ConversationDetail,
  ConversationFilter,
  CreateConversationInput,
  LocalWorkflow,
  Message,
  PromptAssetDraft,
  PromptPreset,
  Provider,
  ProviderDraft,
  ProviderTestResult,
  PublicSettings,
  Role,
  RunStart,
  SearchHit,
  SendMessageInput,
  SkillMeta,
  StorageStats,
  UpdateConversationInput,
  WorkflowRunInput,
} from "@/types";

export interface BootstrapPayload {
  settings: PublicSettings;
  providers: Provider[];
  roles: Role[];
  promptPresets: PromptPreset[];
  dataDir: string;
  dbPath: string;
  version: string;
}

export const api = {
  bootstrap: () => invoke<BootstrapPayload>("bootstrap"),
  saveSettings: (settings: PublicSettings) =>
    invoke<PublicSettings>("save_settings", { settings }),
  optimizeLocalSchedule: () =>
    invoke<import("@/types").ScheduleOptimization>("optimize_local_schedule"),

  upsertProvider: (draft: ProviderDraft) =>
    invoke<Provider>("upsert_provider", { draft }),
  deleteProvider: (id: string) =>
    invoke<void>("delete_provider", { id }),
  setDefaultProvider: (id: string) =>
    invoke<PublicSettings>("set_default_provider", { id }),
  testProvider: (draft: ProviderDraft) =>
    invoke<ProviderTestResult>("test_provider", { draft }),
  fetchProviderModels: (draft: ProviderDraft) =>
    invoke<string[]>("fetch_provider_models", { draft }),

  upsertRole: (role: Omit<Role, "createdAt" | "updatedAt" | "builtIn"> & { builtIn?: boolean }) =>
    invoke<Role>("upsert_role", { role }),
  deleteRole: (id: string) => invoke<Role[]>("delete_role", { id }),
  setDefaultRole: (id: string) =>
    invoke<PublicSettings>("set_default_role", { id }),

  upsertPromptPreset: (preset: { id?: string; title: string; content: string }) =>
    invoke<PromptPreset>("upsert_prompt_preset", { preset }),
  deletePromptPreset: (id: string) =>
    invoke<void>("delete_prompt_preset", { id }),

  searchSettings: () =>
    invoke<import("@/types").SearchSettingsPublic>("search_settings"),
  saveSearchSettings: (draft: import("@/types").SearchSettingsDraft) =>
    invoke<import("@/types").SearchSettingsPublic>("save_search_settings", { draft }),
  searchTest: (query?: string) =>
    invoke<string>("test_search", { query: query ?? null }),

  skillsList: () => invoke<SkillMeta[]>("skills_list"),
  skillsAdminList: () => invoke<SkillMeta[]>("skills_admin_list"),
  skillRename: (id: string, name: string) =>
    invoke<SkillMeta>("skill_rename", { id, name }),
  toolCatalog: () =>
    invoke<import("@/types").ToolCatalogEntry[]>("tool_catalog"),
  usageStats: (days = 30) =>
    invoke<import("@/types/usage").UsageStats>("usage_stats", { days }),
  skillRead: (id: string) => invoke<string>("skill_read", { id }),
  skillReadFile: (id: string, path: string) =>
    invoke<string>("skill_read_file", { id, path }),
  skillSave: (draft: import("@/types").SkillDraft) =>
    invoke<SkillMeta>("skill_save", { draft }),
  skillImport: (path: string) => invoke<SkillMeta>("skill_import", { path }),
  skillImportFolder: (path: string) =>
    invoke<SkillMeta>("skill_import_folder", { path }),
  skillImportLibrary: (path: string) =>
    invoke<import("@/types").LibraryImportResult>("skill_import_library", {
      path,
    }),
  skillUpdateFolderMeta: (
    id: string,
    draft: import("@/types").SkillFolderDraft,
  ) => invoke<SkillMeta>("skill_update_folder_meta", { id, draft }),
  skillDelete: (id: string) => invoke<void>("skill_delete", { id }),
  skillReset: (id: string) => invoke<SkillMeta>("skill_reset", { id }),

  listAssetsPage: (
    kind: string,
    subtype?: string | null,
    projectId?: string | null,
    unassigned?: boolean,
    query?: string,
    sort?: string,
    limit?: number,
    offset?: number,
  ) =>
    invoke<import("@/types").AssetPage>("list_assets_page", {
      kind,
      subtype: subtype ?? null,
      projectId: projectId ?? null,
      unassigned: unassigned ?? false,
      query: query ?? "",
      sort: sort ?? "newest",
      limit: limit ?? 80,
      offset: offset ?? 0,
    }),
  listAssets: (
    kind: string,
    subtype?: string | null,
    projectId?: string | null,
    unassigned = false,
  ) =>
    invoke<Asset[]>("list_assets", {
      kind,
      subtype: subtype ?? null,
      projectId: projectId ?? null,
      unassigned,
    }),
  createPromptAsset: (draft: PromptAssetDraft) =>
    invoke<Asset>("create_prompt_asset", { draft }),
  createTextAsset: (
    kind: string,
    draft: PromptAssetDraft,
    projectId?: string | null,
  ) =>
    invoke<Asset>("create_text_asset", {
      kind,
      draft,
      projectId: projectId ?? null,
    }),
  generateStoryboard: (input: import("@/types").StoryboardGenerateInput) =>
    invoke<Asset>("generate_storyboard", { input }),
  saveAttachmentAsset: (
    attachmentId: string,
    projectId?: string | null,
    name?: string | null,
    subtype?: string | null,
  ) =>
    invoke<Asset>("save_attachment_asset", {
      attachmentId,
      projectId: projectId ?? null,
      name: name ?? null,
      subtype: subtype ?? null,
    }),
  assetLineage: (id: string) =>
    invoke<import("@/types").AssetLineage | null>("asset_lineage", { id }),
  importAsset: (
    path: string,
    kind: string,
    subtype: string,
    projectId?: string | null,
    name?: string | null,
  ) =>
    invoke<Asset>("import_asset", {
      path,
      kind,
      subtype,
      projectId: projectId ?? null,
      name: name ?? null,
    }),
  updateAssetSubtype: (id: string, subtype: string) =>
    invoke<Asset>("update_asset_subtype", { id, subtype }),
  updateAsset: (id: string, input: import("@/types").UpdateAssetInput) =>
    invoke<Asset>("update_asset", { id, input }),
  deleteAsset: (id: string) => invoke<void>("delete_asset", { id }),
  getAssetProject: (assetId: string) =>
    invoke<string | null>("get_asset_project", { assetId }),

  listProjects: () => invoke<import("@/types").Project[]>("list_projects"),
  createProject: (draft: import("@/types").ProjectDraft) =>
    invoke<import("@/types").Project>("create_project", { draft }),
  updateProject: (id: string, draft: import("@/types").ProjectDraft) =>
    invoke<import("@/types").Project>("update_project", { id, draft }),
  deleteProject: (id: string) => invoke<void>("delete_project", { id }),
  getProjectDetail: (id: string) =>
    invoke<import("@/types").ProjectDetail>("get_project_detail", { id }),
  setConversationProject: (conversationId: string, projectId: string | null) =>
    invoke<void>("set_conversation_project", { conversationId, projectId }),
  setAssetProject: (assetId: string, projectId: string | null) =>
    invoke<void>("set_asset_project", { assetId, projectId }),

  galleryScan: (limit?: number, offset?: number) =>
    invoke<import("@/types").GalleryScan>("gallery_scan", {
      limit: limit ?? null,
      offset: offset ?? 0,
    }),
  galleryImport: (path: string, projectId?: string | null) =>
    invoke<Asset>("gallery_import", {
      path,
      projectId: projectId ?? null,
    }),
  galleryImportMany: (paths: string[], projectId?: string | null) =>
    invoke<import("@/types").GalleryImportReport>("gallery_import_many", {
      paths,
      projectId: projectId ?? null,
    }),
  galleryDeleteFiles: (paths: string[]) =>
    invoke<import("@/types").GalleryDeleteReport>("gallery_delete_files", {
      paths,
    }),

  remoteStatus: () =>
    invoke<import("@/types").RemoteStatus>("remote_status"),
  remoteStart: () =>
    invoke<import("@/types").RemoteStatus>("remote_start"),
  remoteStop: () =>
    invoke<import("@/types").RemoteStatus>("remote_stop"),
  remoteRotateToken: () =>
    invoke<import("@/types").RemoteStatus>("remote_rotate_token"),
  remoteRefreshPairCode: () =>
    invoke<import("@/types").RemoteStatus>("remote_refresh_pair_code"),
  remoteRevokePairs: () =>
    invoke<import("@/types").RemoteStatus>("remote_revoke_pairs"),
  remoteDownloadCloudflared: () =>
    invoke<string>("remote_download_cloudflared"),
  workflowPresets: () =>
    invoke<import("@/types").WorkflowPresetInfo[]>("workflow_presets"),
  syncLocalWorkflows: () =>
    invoke<import("@/types").WorkflowSyncReport>("sync_local_workflows"),
  listLocalWorkflows: () => invoke<LocalWorkflow[]>("list_local_workflows"),
  preflightLocalWorkflow: (filename: string) =>
    invoke<import("@/types").WorkflowPreflight>("preflight_local_workflow", {
      filename,
    }),
  runWorkflowFromCard: (
    input: WorkflowRunInput,
    onEvent: (event: ChatEvent) => void,
  ) => {
    const channel = new Channel<ChatEvent>();
    channel.onmessage = onEvent;
    return invoke<RunStart>("run_workflow_from_card", { input, channel });
  },
  retryWorkflowRun: (
    input: { assistantMessageId: string },
    onEvent: (event: ChatEvent) => void,
  ) => {
    const channel = new Channel<ChatEvent>();
    channel.onmessage = onEvent;
    return invoke<RunStart>("retry_workflow_run", {
      assistantMessageId: input.assistantMessageId,
      channel,
    });
  },
  resumeWorkflowRun: (
    input: { assistantMessageId: string },
    onEvent: (event: ChatEvent) => void,
  ) => {
    const channel = new Channel<ChatEvent>();
    channel.onmessage = onEvent;
    return invoke<RunStart>("resume_workflow_run", {
      assistantMessageId: input.assistantMessageId,
      channel,
    });
  },
  retryGeneration: (
    input: { assistantMessageId: string },
    onEvent: (event: ChatEvent) => void,
  ) => {
    const channel = new Channel<ChatEvent>();
    channel.onmessage = onEvent;
    return invoke<RunStart>("retry_generation", {
      assistantMessageId: input.assistantMessageId,
      channel,
    });
  },

  listConversations: (filter: ConversationFilter = {}) =>
    invoke<Conversation[]>("list_conversations", { filter }),
  getConversation: (id: string) =>
    invoke<ConversationDetail>("get_conversation", { id }),
  createConversation: (input: CreateConversationInput = {}) =>
    invoke<Conversation>("create_conversation", { input }),
  updateConversation: (id: string, input: UpdateConversationInput) =>
    invoke<Conversation>("update_conversation", { id, input }),
  deleteConversation: (id: string) =>
    invoke<void>("delete_conversation", { id }),
  branchConversation: (id: string, messageId: string) =>
    invoke<{ conversation: Conversation; prefill: string }>("branch_conversation", {
      id,
      messageId,
    }),
  searchMessages: (query: string) =>
    invoke<SearchHit[]>("search_messages", { query }),

  deleteMessage: (conversationId: string, messageId: string, withAdjacent: boolean) =>
    invoke<Message[]>("delete_message", { conversationId, messageId, withAdjacent }),
  restoreMessages: (conversationId: string, messages: Message[]) =>
    invoke<Message[]>("restore_messages", { conversationId, messages }),

  saveAttachment: (path: string) =>
    invoke<import("@/types").Attachment>("save_attachment", { path }),
  savePastedImage: (name: string, mime: string, dataBase64: string) =>
    invoke<import("@/types").Attachment>("save_pasted_image", {
      name,
      mime,
      dataBase64,
    }),
  deleteAttachment: (id: string) =>
    invoke<void>("delete_attachment", { id }),

  exportConversation: (id: string, format: "markdown" | "json", path: string) =>
    invoke<void>("export_conversation", { id, format, path }),

  getStorageStats: () => invoke<StorageStats>("get_storage_stats"),
  cleanupUnusedMedia: () =>
    invoke<import("@/types").MediaCleanupReport>("cleanup_unused_media"),
  createBackup: () => invoke<import("@/types").BackupInfo>("create_backup"),
  listBackups: () => invoke<import("@/types").BackupInfo[]>("list_backups"),
  prepareRestore: (path: string) => invoke<void>("prepare_restore", { path }),
  takeRestoreResult: () =>
    invoke<import("@/types").RestoreResult | null>("take_restore_result"),
  restartApp: () => invoke<void>("restart_app"),
  clearAllData: () => invoke<void>("clear_all_data"),

  cancelRun: (runId: string) => invoke<void>("cancel_run", { runId }),
  agentHealthCheck: () => invoke<import("@/types/health").HealthItem[]>("agent_health_check"),
  agentHealthFix: (action: string) => invoke<string>("agent_health_fix", { action }),
  comfyCancelGeneration: (promptId: string) =>
    invoke<string>("comfy_cancel_generation", { promptId }),
  chatInterject: (conversationId: string, content: string) =>
    invoke<import("@/types").Message>("chat_interject", { conversationId, content }),
  respondApproval: (id: string, approved: boolean) =>
    invoke<void>("respond_approval", { id, approved }),

  freeModelsPins: () =>
    invoke<import("@/types").FreePin[]>("free_models_pins"),
  freeModelsCatalog: (refresh: boolean) =>
    invoke<import("@/types").FreeCatalog>("free_models_catalog", { refresh }),
  freeModelsSetPin: (source: string, model: string, pinned: boolean) =>
    invoke<import("@/types").FreePin[]>("free_models_set_pin", {
      source,
      model,
      pinned,
    }),
  freeModelsTest: (source: string, model: string) =>
    invoke<import("@/types").ProviderTestResult>("free_models_test", {
      source,
      model,
    }),

  connectorsList: () =>
    invoke<import("@/types").ConnectorView[]>("connectors_list"),
  connectorSave: (draft: import("@/types").ConnectorDraft) =>
    invoke<import("@/types").ConnectorView>("connector_save", { draft }),
  connectorDelete: (id: string) =>
    invoke<void>("connector_delete", { id }),
  connectorSetDefault: (id: string) =>
    invoke<import("@/types").ConnectorView[]>("connector_set_default", { id }),
  connectorStart: (id: string) =>
    invoke<import("@/types").ConnectorView>("connector_start", { id }),
  connectorStop: (id: string) =>
    invoke<import("@/types").ConnectorView>("connector_stop", { id }),
  connectorProbe: (id: string) =>
    invoke<import("@/types").ConnectorView>("connector_probe", { id }),
  connectorLogs: (id: string, limit = 200) =>
    invoke<string[]>("connector_logs", { id, limit }),
  openComfyCanvas: (connectorId = "comfyui-mcp") =>
    invoke<void>("open_comfy_canvas", { connectorId }),
  comfyLocalStatus: () =>
    invoke<import("@/types").ComfyLocalStatus>("comfy_local_status"),
  audioEngineProbe: (engineDir: string) =>
    invoke<import("@/types").AudioEngineProbe>("audio_engine_probe", { engineDir }),
  audioEngineStatus: () =>
    invoke<import("@/types").AudioLocalStatus>("audio_engine_status"),
  audioEngineStart: () =>
    invoke<import("@/types").AudioLocalStatus>("audio_engine_start"),
  audioEngineStop: () =>
    invoke<import("@/types").AudioLocalStatus>("audio_engine_stop"),
  audioImportReference: (sourcePath: string) =>
    invoke<import("@/types").AudioImportedReference>("audio_import_reference", {
      sourcePath,
    }),
  audioAllowMedia: (path: string) =>
    invoke<void>("audio_allow_media", { path }),
  audioExtractReference: (
    sourcePath: string,
    startSec: number,
    endSec: number,
    name?: string | null,
  ) =>
    invoke<import("@/types").AudioImportedReference>("audio_extract_reference", {
      sourcePath,
      startSec,
      endSec,
      name: name ?? null,
    }),
  audioGenerate: (params: import("@/types").AudioGenerateParams) =>
    invoke<import("@/types").AudioGenerationResult>("audio_generate", { params }),
  audioCancelGeneration: () =>
    invoke<boolean>("audio_cancel_generation"),
  audioSaveVoice: (
    name: string,
    refAudio: string,
    refText: string,
    description?: string,
  ) =>
    invoke<import("@/types").AudioVoice>("audio_save_voice", {
      name,
      refAudio,
      refText,
      description,
    }),
  audioListVoices: () =>
    invoke<import("@/types").AudioVoice[]>("audio_list_voices"),
  audioExportVoice: (id: string, destDir: string) =>
    invoke<{ breezePath: string; wavPath: string | null }>("audio_export_voice", {
      id,
      destDir,
    }),
  audioImportVoice: (path: string) =>
    invoke<{ id: string; wav: boolean; requiresRestart: boolean }>(
      "audio_import_voice",
      { path },
    ),
  audioConvert: (params: import("@/types").AudioConvertParams) =>
    invoke<import("@/types").AudioGenerationResult>("audio_convert", { params }),
  audioUpdateVoice: (
    id: string,
    description: string,
    metadata?: Record<string, string | null> | null,
  ) =>
    invoke<import("@/types").AudioVoice>("audio_update_voice", {
      id,
      description,
      metadata: metadata ?? null,
    }),
  audioDeleteVoice: (id: string, purge = true) =>
    invoke<void>("audio_delete_voice", { id, purge }),
  audioListOutputs: () =>
    invoke<import("@/types").AudioOutputFile[]>("audio_list_outputs"),
  audioDeleteOutput: (path: string) =>
    invoke<void>("audio_delete_output", { path }),
  audioRenameOutput: (path: string, title: string) =>
    invoke<void>("audio_rename_output", { path, title }),
  audioCacheInfo: () =>
    invoke<{
      importsBytes: number;
      importsCount: number;
      outputsBytes: number;
      outputsCount: number;
      voicesBytes: number;
      voicesCount: number;
      logsBytes: number;
      logsCount: number;
    }>("audio_cache_info"),
  audioCleanImports: (keep: string[]) =>
    invoke<{ removed: number; freedBytes: number }>("audio_clean_imports", {
      keep,
    }),
  audioCleanLogs: () =>
    invoke<{ removed: number; freedBytes: number }>("audio_clean_logs"),
  audioKillPortOwner: () =>
    invoke<string>("audio_kill_port_owner"),
  comfyLanUrl: () => invoke<string | null>("comfy_lan_url"),
  comfyLocalStart: () =>
    invoke<import("@/types").ComfyLocalStatus>("comfy_local_start"),
  comfyLocalStop: () =>
    invoke<import("@/types").ComfyLocalStatus>("comfy_local_stop"),
  comfyLocalRestart: () =>
    invoke<import("@/types").ComfyLocalStatus>("comfy_local_restart"),
  comfyMaintenanceStatus: () =>
    invoke<import("@/types").ComfyMaintenanceStatus>("comfy_maintenance_status"),
  comfyMaintenanceCancel: () =>
    invoke<import("@/types").ComfyMaintenanceStatus>("comfy_maintenance_cancel"),
  comfyMaintenanceUpdate: (kind: import("@/types").ComfyUpdateKind) =>
    invoke<import("@/types").ComfyMaintenanceStatus>("comfy_maintenance_update", {
      kind,
    }),
  comfyInstallNode: (gitUrl: string) =>
    invoke<import("@/types").ComfyMaintenanceStatus>("comfy_install_node", {
      gitUrl,
    }),
  comfyNodesList: () =>
    invoke<import("@/types").ComfyNodeView[]>("comfy_nodes_list"),
  comfyNodesCheckUpdates: () =>
    invoke<import("@/types").ComfyNodeUpdateView[]>("comfy_nodes_check_updates"),
  comfyNodeSetEnabled: (id: string, enabled: boolean) =>
    invoke<import("@/types").ComfyNodeView[]>("comfy_node_set_enabled", {
      id,
      enabled,
    }),
  comfyNodeUninstall: (id: string) =>
    invoke<import("@/types").ComfyNodeView[]>("comfy_node_uninstall", { id }),
  comfyNodeUpdate: (id: string) =>
    invoke<import("@/types").ComfyMaintenanceStatus>("comfy_node_update", {
      id,
    }),
  comfyKernelUpdate: (channel: "stable" | "dev") =>
    invoke<import("@/types").ComfyMaintenanceStatus>("comfy_kernel_update", {
      channel,
    }),
  comfyEmbeddedPlace: (bounds: {
    x: number;
    y: number;
    width: number;
    height: number;
    visible: boolean;
  }) => invoke<void>("comfy_embedded_place", bounds),
  comfyEmbeddedHide: () => invoke<void>("comfy_embedded_hide"),
  comfyEmbeddedReload: () => invoke<void>("comfy_embedded_reload"),
  comfyEmbeddedReady: () => invoke<boolean>("comfy_embedded_ready"),

  llmConfigLoad: () => invoke<import("@/types").LlmConfig>("llm_config_load"),
  llmConfigSave: (config: import("@/types").LlmConfig) =>
    invoke<import("@/types").LlmConfig>("llm_config_save", { config }),
  llmPickFiles: (filters: string[]) =>
    invoke<import("@/types").LlmPickedFile[]>("llm_pick_files", { filters }),
  llmExpandPaths: (paths: string[]) =>
    invoke<import("@/types").LlmPickedFile[]>("llm_expand_paths", { paths }),
  llmInspectModel: (path: string) =>
    invoke<import("@/types").LlmGgufMeta>("llm_inspect_model", { path }),
  llmPickServerDir: () =>
    invoke<import("@/types").LlmPickServerResult>("llm_pick_server_dir"),
  llmPickServerFile: () => invoke<string>("llm_pick_server_file"),
  llmStartServer: (modelId: string, profileId: string) =>
    invoke<import("@/types").LlmServerStatus>("llm_start_server", {
      modelId,
      profileId,
    }),
  llmStopServer: () =>
    invoke<import("@/types").LlmServerStatus>("llm_stop_server"),
  llmServerStatus: () =>
    invoke<import("@/types").LlmServerStatus>("llm_server_status"),
  llmCheckOrphanServer: () =>
    invoke<import("@/types").LlmOrphanInfo>("llm_check_orphan_server"),
  llmKillOrphanServer: (pids?: number[]) =>
    invoke<number>("llm_kill_orphan_server", { pids: pids ?? null }),
  llmReadRequestLog: () =>
    invoke<unknown[]>("llm_read_request_log"),
  llmGpuInfo: () => invoke<import("@/types").LlmGpuInfo>("llm_gpu_info"),
  llmFreeMemory: () => invoke<string>("llm_free_memory"),
  releaseAllResources: () => invoke<string>("release_all_resources"),
  llmGpuStats: () =>
    invoke<import("@/types").LlmGpuStats | null>("llm_gpu_stats"),

};

type ChatRunner = (
  input: SendMessageInput,
  onEvent: (event: ChatEvent) => void,
) => Promise<RunStart>;

function withChannel(
  command: string,
  input: SendMessageInput,
  onEvent: (event: ChatEvent) => void,
) {
  const channel = new Channel<ChatEvent>();
  channel.onmessage = onEvent;
  return invoke<RunStart>(command, { input, channel });
}

export const sendMessage: ChatRunner = (input, onEvent) =>
  withChannel("send_message", input, onEvent);

export const regenerateMessage = (
  input: SendMessageInput & { assistantMessageId: string },
  onEvent: (event: ChatEvent) => void,
) => withChannel("regenerate_message", input, onEvent);

export const resendUserMessage = (
  input: SendMessageInput & { messageId: string },
  onEvent: (event: ChatEvent) => void,
) => {
  const channel = new Channel<ChatEvent>();
  channel.onmessage = onEvent;
  return invoke<RunStart>("resend_user_message", { input, channel });
};
