import { create } from "zustand";
import { listen } from "@tauri-apps/api/event";
import { api } from "@/lib/api";
import { useConfigStore } from "@/stores/configStore";
import type { LlmConfig, LlmLifecyclePayload, LlmLogPayload } from "@/types";

const MAX_LOG_LINES = 800;

interface LlmStoreState {
  config: LlmConfig | null;
  loadConfig: () => Promise<void>;
  /** 对最新配置顺序化变更并落盘，避免多处编辑器互相覆盖丢失更新。 */
  saveConfig: (mutate: (draft: LlmConfig) => LlmConfig) => Promise<void>;
  logs: LlmLogPayload[];
  clearLogs: () => void;
}

let saveChain: Promise<unknown> = Promise.resolve();
let loadPromise: Promise<void> | null = null;

export const useLlmStore = create<LlmStoreState>((set, get) => ({
  config: null,
  logs: [],

  loadConfig: async () => {
    if (!loadPromise) {
      loadPromise = api
        .llmConfigLoad()
        .then((config) => set({ config }))
        .catch((error) => {
          loadPromise = null;
          throw error;
        });
    }
    await loadPromise;
  },

  saveConfig: (mutate) => {
    const run = async () => {
      const current = get().config;
      if (!current) return;
      const draft = mutate(current);
      set({ config: draft });
      const saved = await api.llmConfigSave(draft);
      set({ config: saved });
    };
    // 串行链：并发保存按发起顺序依次基于最新状态执行
    saveChain = saveChain.then(run, run);
    return saveChain as Promise<void>;
  },

  clearLogs: () => set({ logs: [] }),
}));

// 日志全局缓冲：无论哪个界面挂载都持续收集，切换视图/开合抽屉不丢行。
listen<LlmLogPayload>("llm-runtime-log", (event) => {
  const store = useLlmStore.getState();
  const next = [...store.logs, event.payload];
  useLlmStore.setState({
    logs: next.length > MAX_LOG_LINES ? next.slice(next.length - MAX_LOG_LINES) : next,
  });
}).catch(() => undefined);

// 本地模型生命周期全局监听：服务就绪/停止时刷新 Provider 列表，
// 会话框与设置里的模型列表无需重启即可见（LlmView 之外的界面也生效）。
listen<LlmLifecyclePayload>("llm-runtime-lifecycle", (event) => {
  if (event.payload.phase === "ready" || event.payload.phase === "stopped") {
    void useConfigStore.getState().load().catch(() => {});
  }
}).catch(() => undefined);