import { create } from "zustand";
import { api, type BootstrapPayload } from "@/lib/api";
import { BUILT_IN_ROLES, DEFAULT_ROLE_ID } from "@/lib/roles";
import { notify } from "@/lib/toast";
import { mirrorStartupAnimationEnabled } from "@/startup/animation-config";
import type {
  PromptPreset,
  Provider,
  ProviderDraft,
  ProviderTestResult,
  PublicSettings,
  Role,
} from "@/types";

type DeepPartial<T> = {
  [K in keyof T]?: T[K] extends object ? DeepPartial<T[K]> : T[K];
};

export const DEFAULT_SETTINGS: PublicSettings = {
  appearance: {
    theme: "dark",
    accent: "violet",
    chatFontSize: 15,
    chatFontFamily: "sans",
    wallpaperHomeOnly: true,
    reduceMotion: false,
    startupAnimation: true,
  },
  chat: {
    defaultProviderId: "",
    defaultRoleId: DEFAULT_ROLE_ID,
    sendShortcut: "enter",
    stream: true,
    autoScroll: true,
    autoTitle: true,
    showReasoning: true,
    contextWarningPercent: 80,
    defaultSystemPrompt: "",
  },
  network: {
    proxyMode: "direct",
    proxyUrl: "",
  },
  agent: {
    enabled: false,
    connectorId: "comfyui-mcp",
    connectorTools: [],
    approvalMode: "plan",
    maxSteps: 20,
    activeSkillIds: [],
  },
  gallery: {
    outputDir: "",
  },
  comfyui: {
    portablePath: "",
    launchArgs: "",
    kernelChannel: "stable",
    stopOnExit: true,
    autoStart: false,
    defaultImageWorkflow: "",
    defaultVideoWorkflow: "",
    defaultUpscaleWorkflow: "",
    defaultEditWorkflow: "",
  },
  audio: {
    engineDir: "",
    port: 8630,
    autoStart: false,
    idleUnloadMinutes: 15,
    defaultVoiceId: "",
    autoReadReplies: false,
    launchArgs: "",
  },
  llm: {
    idleUnloadMinutes: 15,
  },
  vram: {
    enabled: false,
    imageBudgetMb: 6000,
    videoBudgetMb: 14000,
    audioBudgetMb: 5000,
    safetyMarginMb: 1024,
  },
  remote: {
    enabled: false,
    lanEnabled: true,
    bindHost: "",
    port: 4318,
    accessToken: "",
    cloudflaredPath: "",
    publicTunnel: false,
    tunnelMode: "quick",
    cloudflareToken: "",
    cloudflareHostname: "",
  },
};

function mergeDeep<T>(base: T, patch: DeepPartial<T>): T {
  if (Array.isArray(base) || Array.isArray(patch)) return (patch ?? base) as T;
  if (typeof base !== "object" || base === null) return (patch ?? base) as T;
  const result: Record<string, unknown> = { ...(base as Record<string, unknown>) };
  for (const [key, value] of Object.entries(patch as Record<string, unknown>)) {
    if (value === undefined) continue;
    const current = result[key];
    if (
      current &&
      typeof current === "object" &&
      !Array.isArray(current) &&
      value &&
      typeof value === "object" &&
      !Array.isArray(value)
    ) {
      result[key] = mergeDeep(current, value as Record<string, unknown>);
    } else {
      result[key] = value;
    }
  }
  return result as T;
}

function normalizeSettings(settings?: Partial<PublicSettings> | null): PublicSettings {
  if (!settings) return DEFAULT_SETTINGS;
  return mergeDeep(DEFAULT_SETTINGS, settings as DeepPartial<PublicSettings>);
}

let saveTimer: ReturnType<typeof setTimeout> | undefined;
let saveInFlight = false;
let savePending = false;

interface ConfigState {
  loaded: boolean;
  loading: boolean;
  loadError: string | null;
  settings: PublicSettings;
  providers: Provider[];
  roles: Role[];
  promptPresets: PromptPreset[];
  dataDir: string;
  dbPath: string;
  version: string;
  load: () => Promise<void>;
  applyBootstrap: (payload: BootstrapPayload) => void;
  updateSettings: (patch: DeepPartial<PublicSettings>) => void;
  flushSettings: () => Promise<void>;
  upsertProvider: (draft: ProviderDraft) => Promise<Provider>;
  deleteProvider: (id: string) => Promise<void>;
  setDefaultProvider: (id: string) => Promise<void>;
  testProvider: (draft: ProviderDraft) => Promise<ProviderTestResult>;
  fetchProviderModels: (draft: ProviderDraft) => Promise<string[]>;
  upsertRole: (role: Partial<Role> & { name: string; systemPrompt: string; emoji: string }) => Promise<Role>;
  deleteRole: (id: string) => Promise<void>;
  setDefaultRole: (id: string) => Promise<void>;
  upsertPromptPreset: (preset: { id?: string; title: string; content: string }) => Promise<PromptPreset>;
  deletePromptPreset: (id: string) => Promise<void>;
}

export const useConfigStore = create<ConfigState>((set, get) => {
  const applyBootstrap = (payload: BootstrapPayload) => {
    const roles = payload.roles ?? BUILT_IN_ROLES;
    const settings = normalizeSettings(payload.settings);
    mirrorStartupAnimationEnabled(settings.appearance.startupAnimation);
    set({
      loaded: true,
      loading: false,
      loadError: null,
      settings,
      providers: payload.providers ?? [],
      roles,
      promptPresets: payload.promptPresets ?? [],
      dataDir: payload.dataDir,
      dbPath: payload.dbPath,
      version: payload.version,
    });
  };

  const flush = async () => {
    if (saveInFlight) {
      savePending = true;
      return;
    }
    saveInFlight = true;
    const snapshot = get().settings;
    try {
      const saved = await api.saveSettings(snapshot);
      set({ settings: normalizeSettings(saved) });
    } catch (error) {
      notify.error("设置保存失败", error);
      try {
        applyBootstrap(await api.bootstrap());
      } catch {
        /* keep optimistic state */
      }
    } finally {
      saveInFlight = false;
      if (savePending) {
        savePending = false;
        await flush();
      }
    }
  };

  return {
    loaded: false,
    loading: false,
    loadError: null,
    settings: DEFAULT_SETTINGS,
    providers: [],
    roles: BUILT_IN_ROLES,
    promptPresets: [],
    dataDir: "",
    dbPath: "",
    version: "",

    load: async () => {
      set({ loading: true, loadError: null });
      try {
        applyBootstrap(await api.bootstrap());
      } catch (error) {
        set({ loading: false, loadError: String(error) });
        throw error;
      }
    },

    applyBootstrap,

    updateSettings: (patch) => {
      const next = mergeDeep(get().settings, patch);
      mirrorStartupAnimationEnabled(next.appearance.startupAnimation);
      set({ settings: next });
      if (saveTimer) clearTimeout(saveTimer);
      saveTimer = setTimeout(() => void flush(), 320);
    },

    flushSettings: async () => {
      if (saveTimer) clearTimeout(saveTimer);
      await flush();
    },

    upsertProvider: async (draft) => {
      const provider = await api.upsertProvider(draft);
      const providers = [...get().providers];
      const index = providers.findIndex((item) => item.id === provider.id);
      if (index >= 0) providers[index] = provider;
      else providers.push(provider);
      set({ providers });
      if (!get().settings.chat.defaultProviderId) {
        set({
          settings: mergeDeep(get().settings, {
            chat: { defaultProviderId: provider.id },
          }),
        });
        void flush();
      }
      return provider;
    },

    deleteProvider: async (id) => {
      await api.deleteProvider(id);
      const payload = await api.bootstrap();
      applyBootstrap(payload);
    },

    setDefaultProvider: async (id) => {
      const settings = await api.setDefaultProvider(id);
      set({ settings: normalizeSettings(settings) });
    },

    testProvider: (draft) => api.testProvider(draft),
    fetchProviderModels: (draft) => api.fetchProviderModels(draft),

    upsertRole: async (role) => {
      const saved = await api.upsertRole({
        id: role.id ?? "",
        name: role.name,
        emoji: role.emoji,
        systemPrompt: role.systemPrompt,
        builtIn: role.builtIn ?? false,
        skillIds: role.skillIds ?? [],
        toolIds: role.toolIds === undefined ? null : role.toolIds,
      });
      const roles = [...get().roles];
      const index = roles.findIndex((item) => item.id === saved.id);
      if (index >= 0) roles[index] = saved;
      else roles.push(saved);
      set({ roles });
      return saved;
    },

    deleteRole: async (id) => {
      const roles = await api.deleteRole(id);
      set({ roles });
      if (get().settings.chat.defaultRoleId === id) {
        set({
          settings: mergeDeep(get().settings, {
            chat: { defaultRoleId: roles[0]?.id ?? "" },
          }),
        });
      }
    },

    setDefaultRole: async (id) => {
      const settings = await api.setDefaultRole(id);
      set({ settings: normalizeSettings(settings) });
    },

    upsertPromptPreset: async (preset) => {
      const saved = await api.upsertPromptPreset(preset);
      const list = [...get().promptPresets];
      const index = list.findIndex((item) => item.id === saved.id);
      if (index >= 0) list[index] = saved;
      else list.push(saved);
      set({ promptPresets: list });
      return saved;
    },

    deletePromptPreset: async (id) => {
      await api.deletePromptPreset(id);
      set({ promptPresets: get().promptPresets.filter((item) => item.id !== id) });
    },
  };
});
