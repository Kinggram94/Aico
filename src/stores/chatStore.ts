import { create } from "zustand";
import { toast } from "sonner";
import {
  api,
  regenerateMessage as apiRegenerate,
  resendUserMessage as apiResend,
  sendMessage as apiSend,
} from "@/lib/api";
import { preferredProvider } from "@/lib/providers";
import { notify } from "@/lib/toast";
import { useConfigStore } from "./configStore";
import { useUIStore } from "./uiStore";
import type {
  Attachment,
  ChatEvent,
  Conversation,
  ConversationFilter,
  CreateConversationInput,
  Message,
  ReasoningEffort,
  RunState,
  SearchHit,
  SendMessageInput,
  UpdateConversationInput,
  WorkflowRunInput,
} from "@/types";

interface SendOverrides {
  providerId?: string | null;
  model?: string | null;
  roleId?: string | null;
  reasoningEffort?: ReasoningEffort | null;
  agentMode?: boolean;
  skillIds?: string[];
}

interface ChatState {
  conversations: Conversation[];
  currentId: string | null;
  messages: Record<string, Message[]>;
  runs: Record<string, RunState>;
  sending: Record<string, boolean>;
  loadingList: boolean;
  loadingConversation: boolean;
  filter: ConversationFilter;
  searchHits: SearchHit[] | null;
  searchLoading: boolean;
  initialized: boolean;

  loadConversations: (filter?: ConversationFilter) => Promise<void>;
  setFilter: (patch: Partial<ConversationFilter>) => Promise<void>;
  selectConversation: (id: string) => Promise<void>;
  loadConversation: (id: string) => Promise<void>;
  createConversation: (input?: CreateConversationInput) => Promise<Conversation>;
  openNewConversation: () => Promise<Conversation>;
  renameConversation: (id: string, title: string) => Promise<void>;
  updateConversation: (id: string, input: UpdateConversationInput) => Promise<void>;
  deleteConversation: (id: string) => Promise<void>;
  toggleFavorite: (id: string) => Promise<void>;
  toggleArchive: (id: string) => Promise<void>;
  branchConversation: (id: string, messageId: string) => Promise<void>;
  search: (query: string) => Promise<void>;
  clearSearch: () => void;

  send: (content: string, attachments: Attachment[], overrides?: SendOverrides) => Promise<boolean>;
  runWorkflow: (input: WorkflowRunInput) => Promise<void>;
  retryWorkflow: (assistantMessageId: string) => Promise<void>;
  resumeWorkflow: (assistantMessageId: string) => Promise<void>;
  retryGeneration: (assistantMessageId: string) => Promise<void>;
  regenerate: (assistantMessageId: string, overrides?: SendOverrides) => Promise<void>;
  resend: (messageId: string, content: string, attachments: Attachment[], overrides?: SendOverrides) => Promise<void>;
  cancel: (conversationId?: string) => Promise<void>;
  respondApproval: (approved: boolean) => Promise<void>;
  deleteMessage: (messageId: string, withAdjacent: boolean) => Promise<void>;
}

const sortConversations = (items: Conversation[]) =>
  [...items].sort((a, b) => {
    if (a.favorite !== b.favorite) return a.favorite ? -1 : 1;
    return b.updatedAt - a.updatedAt;
  });

const upsertConversation = (items: Conversation[], conversation: Conversation) => {
  const next = items.filter((item) => item.id !== conversation.id);
  next.push(conversation);
  return sortConversations(next);
};

const summaryFromMessage = (conversation: Conversation, message: Message): Conversation => ({
  ...conversation,
  lastMessage: message.content.slice(0, 180),
  lastMessageAt: message.createdAt,
  messageCount: conversation.messageCount + 1,
  updatedAt: message.createdAt,
});

export const useChatStore = create<ChatState>((set, get) => {
  const replaceMessage = (conversationId: string, message: Message) => {
    set((state) => {
      const list = state.messages[conversationId] ?? [];
      const index = list.findIndex((item) => item.id === message.id);
      const next = [...list];
      if (index >= 0) next[index] = message;
      else next.push(message);
      return { messages: { ...state.messages, [conversationId]: next } };
    });
  };

  const clearRun = (conversationId: string, runId: string) => {
    set((state) => {
      if (state.runs[conversationId]?.runId !== runId) return state;
      const runs = { ...state.runs };
      delete runs[conversationId];
      return { runs };
    });
  };

  const handleDone = (
    conversationId: string,
    event: Extract<ChatEvent, { type: "done" }>,
  ) => {
    replaceMessage(conversationId, event.assistantMessage);
    set((state) => ({
      conversations: upsertConversation(state.conversations, event.conversation),
    }));
  };

  const handleCancelled = (
    conversationId: string,
    event: Extract<ChatEvent, { type: "cancelled" }>,
  ) => {
    replaceMessage(conversationId, event.assistantMessage);
    set((state) => ({
      conversations: upsertConversation(state.conversations, event.conversation),
    }));
    notify.info("已停止生成");
  };

  const handleError = (
    conversationId: string,
    event: Extract<ChatEvent, { type: "error" }>,
  ) => {
    if (event.conversation) {
      set((state) => ({
        conversations: upsertConversation(state.conversations, event.conversation),
      }));
    }
    if (event.assistantMessage) {
      replaceMessage(conversationId, event.assistantMessage);
    } else {
      const run = get().runs[conversationId];
      if (run) {
        set((state) => ({
          messages: {
            ...state.messages,
            [conversationId]: (state.messages[conversationId] ?? []).filter(
              (item) => item.id !== run.assistantMessageId,
            ),
          },
        }));
      }
    }
    notify.error("生成失败", event.message);
  };

  const createEventHandler = (conversationId: string) => {
    let terminal = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let buffer = "";
    let reasoningBuffer = "";

    const flush = () => {
      timer = undefined;
      if (!buffer && !reasoningBuffer) return;
      const content = buffer;
      const reasoning = reasoningBuffer;
      buffer = "";
      reasoningBuffer = "";
      set((state) => {
        const run = state.runs[conversationId];
        if (!run) return state;
        return {
          runs: {
            ...state.runs,
            [conversationId]: {
              ...run,
              content: run.content + content,
              reasoning: run.reasoning + reasoning,
              status: content ? "streaming" : run.status,
              firstTokenAt: run.firstTokenAt ?? (content ? Date.now() : null),
            },
          },
        };
      });
    };

    const scheduleFlush = () => {
      if (timer) return;
      timer = setTimeout(flush, 36);
    };

    const clearTimer = () => {
      if (timer) {
        clearTimeout(timer);
        timer = undefined;
      }
    };

    const onEvent = (event: ChatEvent) => {
      if (terminal) return;
      switch (event.type) {
        case "started": {
          set((state) => {
            const list = state.messages[conversationId] ?? [];
            const cleaned = list.filter(
              (item) =>
                item.id !== event.userMessage.id &&
                item.id !== event.assistantMessage.id,
            );
            const run: RunState = {
              runId: event.runId,
              conversationId,
              assistantMessageId: event.assistantMessage.id,
              content: "",
              reasoning: "",
              status: "connecting",
              startedAt: Date.now(),
              firstTokenAt: null,
              usage: null,
              statusText: "正在连接模型…",
              error: null,
              toolRuns: [],
              attachments: [],
              generation: null,
              approval: null,
              todos: [],
            };
            const conversations = state.conversations.map((item) =>
              item.id === conversationId
                ? summaryFromMessage(item, event.userMessage)
                : item,
            );
            return {
              messages: {
                ...state.messages,
                [conversationId]: [...cleaned, event.userMessage, event.assistantMessage],
              },
              sending: { ...state.sending, [conversationId]: false },
              runs: { ...state.runs, [conversationId]: run },
              conversations,
            };
          });
          break;
        }
        case "delta":
          buffer += event.content;
          scheduleFlush();
          break;
        case "reasoningDelta":
          reasoningBuffer += event.content;
          scheduleFlush();
          break;
        case "status":
          set((state) => {
            const run = state.runs[conversationId];
            if (!run) return state;
            return {
              runs: {
                ...state.runs,
                [conversationId]: { ...run, statusText: event.message },
              },
            };
          });
          break;
        case "generation":
          set((state) => {
            const run = state.runs[conversationId];
            if (!run) return state;
            const now = Date.now();
            const startedAt =
              run.generation?.startedAt ??
              (event.elapsedMs != null ? now - event.elapsedMs : now);
            return {
              runs: {
                ...state.runs,
                [conversationId]: {
                  ...run,
                  generation: {
                    phase: event.phase as import("@/types").GenerationPhase,
                    promptId: event.promptId ?? null,
                    elapsedMs: event.elapsedMs ?? null,
                    queuePosition: event.queuePosition ?? null,
                    startedAt,
                  },
                },
              },
            };
          });
          break;
        case "approvalRequested":
          set((state) => {
            const run = state.runs[conversationId];
            if (!run) return state;
            return {
              runs: {
                ...state.runs,
                [conversationId]: {
                  ...run,
                  statusText: "等待你确认一项操作",
                  approval: {
                    id: event.id,
                    tool: event.tool,
                    detail: event.detail,
                    status: "pending",
                  },
                },
              },
            };
          });
          break;
        case "approvalResolved":
          set((state) => {
            const run = state.runs[conversationId];
            if (!run || run.approval?.id !== event.id) return state;
            return {
              runs: {
                ...state.runs,
                [conversationId]: {
                  ...run,
                  approval: null,
                  statusText: event.approved ? "已允许，正在执行…" : "已拒绝该操作",
                },
              },
            };
          });
          break;
        case "toolStarted":
          set((state) => {
            const run = state.runs[conversationId];
            if (!run) return state;
            return {
              runs: {
                ...state.runs,
                [conversationId]: {
                  ...run,
                  toolRuns: [
                    ...run.toolRuns,
                    {
                      id: event.id,
                      name: event.name,
                      label: event.label,
                      detail: event.detail,
                      status: "running",
                    },
                  ],
                },
              },
            };
          });
          break;
        case "toolFinished":
          set((state) => {
            const run = state.runs[conversationId];
            if (!run) return state;
            return {
              runs: {
                ...state.runs,
                [conversationId]: {
                  ...run,
                  toolRuns: run.toolRuns.map((item) =>
                    item.id === event.id
                      ? {
                          ...item,
                          status: event.ok ? "done" : "error",
                          detail: event.detail || item.detail,
                          durationMs: event.durationMs,
                        }
                      : item,
                  ),
                },
              },
            };
          });
          break;
        case "artifact":
          set((state) => {
            const run = state.runs[conversationId];
            if (!run) return state;
            return {
              runs: {
                ...state.runs,
                [conversationId]: {
                  ...run,
                  attachments: [...run.attachments, ...event.attachments],
                },
              },
            };
          });
          break;
        case "usage":
          set((state) => {
            const run = state.runs[conversationId];
            if (!run) return state;
            return {
              runs: {
                ...state.runs,
                [conversationId]: { ...run, usage: event.usage },
              },
            };
          });
          break;
        case "todoUpdated":
          set((state) => {
            const run = state.runs[conversationId];
            if (!run) return state;
            return {
              runs: {
                ...state.runs,
                [conversationId]: { ...run, todos: event.todos },
              },
            };
          });
          break;
        case "titleUpdated":
          set((state) => ({
            conversations: state.conversations.map((item) =>
              item.id === conversationId ? { ...item, title: event.title } : item,
            ),
          }));
          break;
        case "done": {
          terminal = true;
          flush();
          clearTimer();
          const run = get().runs[conversationId];
          handleDone(conversationId, event);
          if (run) clearRun(conversationId, run.runId);
          break;
        }
        case "cancelled": {
          terminal = true;
          flush();
          clearTimer();
          const run = get().runs[conversationId];
          handleCancelled(conversationId, event);
          if (run) clearRun(conversationId, run.runId);
          break;
        }
        case "error": {
          terminal = true;
          flush();
          clearTimer();
          const run = get().runs[conversationId];
          handleError(conversationId, event);
          if (run) clearRun(conversationId, run.runId);
          break;
        }
      }
    };

    const cleanup = () => {
      clearTimer();
    };

    return { onEvent, cleanup };
  };

  const resolveContext = (
    conversation: Conversation,
    overrides?: SendOverrides,
  ) => {
    const { providers, settings } = useConfigStore.getState();
    // 显式选择优先；未选择时运行中的本地模型优先于全局默认。
    const provider = preferredProvider(
      providers,
      overrides?.providerId || conversation.providerId,
      settings.chat.defaultProviderId,
    );
    if (!provider) return null;
    const model = overrides?.model || conversation.model || provider.model;
    return {
      providerId: provider.id,
      model,
      roleId: overrides?.roleId ?? conversation.roleId,
      reasoningEffort:
        overrides?.reasoningEffort ?? conversation.reasoningEffort ?? "auto",
    };
  };

  const ensureConversation = async (): Promise<Conversation> => {
    const current = get().conversations.find((item) => item.id === get().currentId);
    if (current) return current;
    return get().createConversation({});
  };

  const startRun = async <T>(
    conversationId: string,
    invoke: (input: T, onEvent: (event: ChatEvent) => void) => Promise<unknown>,
    input: T,
    errorTitle = "发送失败",
  ) => {
    const handler = createEventHandler(conversationId);
    set((state) => ({ sending: { ...state.sending, [conversationId]: true } }));
    try {
      await invoke(input, handler.onEvent);
    } catch (error) {
      handler.cleanup();
      set((state) => {
        const runs = { ...state.runs };
        delete runs[conversationId];
        return {
          sending: { ...state.sending, [conversationId]: false },
          runs,
        };
      });
      notify.error(errorTitle, error);
      throw error;
    }
  };

  return {
    conversations: [],
    currentId: null,
    messages: {},
    runs: {},
    sending: {},
    loadingList: false,
    loadingConversation: false,
    filter: { archived: "hide", sort: "updated" },
    searchHits: null,
    searchLoading: false,
    initialized: false,

    loadConversations: async (filter) => {
      const nextFilter = filter ?? get().filter;
      set({ loadingList: true, filter: nextFilter });
      try {
        const conversations = await api.listConversations(nextFilter);
        set((state) => ({
          conversations: sortConversations(conversations),
          loadingList: false,
          initialized: true,
          currentId:
            state.currentId && conversations.some((item) => item.id === state.currentId)
              ? state.currentId
              : conversations[0]?.id ?? null,
        }));
      } catch (error) {
        set({ loadingList: false, initialized: true });
        notify.error("加载会话失败", error);
      }
    },

    setFilter: async (patch) => {
      const filter = { ...get().filter, ...patch };
      await get().loadConversations(filter);
    },

    selectConversation: async (id) => {
      set({ currentId: id, searchHits: null });
      if (!get().messages[id]) await get().loadConversation(id);
    },

    loadConversation: async (id) => {
      set({ loadingConversation: true });
      try {
        const detail = await api.getConversation(id);
        set((state) => ({
          messages: { ...state.messages, [id]: detail.messages },
          conversations: upsertConversation(state.conversations, detail.conversation),
          loadingConversation: false,
        }));
      } catch (error) {
        set({ loadingConversation: false });
        notify.error("打开会话失败", error);
      }
    },

    createConversation: async (input = {}) => {
      const { settings, roles } = useConfigStore.getState();
      const role = roles.find((item) => item.id === settings.chat.defaultRoleId) ?? roles[0];
      // provider/model 不写死：会话未显式选择时跟随全局默认（设置里改了就生效）。
      const conversation = await api.createConversation({
        roleId: role?.id ?? null,
        providerId: null,
        model: "",
        reasoningEffort: "auto",
        ...input,
      });
      set((state) => ({
        conversations: sortConversations([conversation, ...state.conversations]),
        currentId: conversation.id,
        messages: { ...state.messages, [conversation.id]: [] },
        searchHits: null,
      }));
      useUIStore.getState().setMobileSidebarOpen(false);
      return conversation;
    },

    openNewConversation: async () => {
      const state = get();
      const current = state.conversations.find((item) => item.id === state.currentId);
      const reusable =
        current && !current.archived && !current.projectId && current.messageCount === 0
          ? current
          : [...state.conversations]
              .filter(
                (item) =>
                  !item.archived && !item.projectId && item.messageCount === 0,
              )
              .sort((a, b) => b.createdAt - a.createdAt)[0];
      if (reusable) {
        if (state.currentId !== reusable.id) {
          set({ currentId: reusable.id, searchHits: null });
          if (!state.messages[reusable.id]) await get().loadConversation(reusable.id);
        }
        useUIStore.getState().setMobileSidebarOpen(false);
        return reusable;
      }
      return get().createConversation();
    },

    renameConversation: async (id, title) => {
      const updated = await api.updateConversation(id, { title });
      set((state) => ({
        conversations: upsertConversation(state.conversations, updated),
      }));
    },

    updateConversation: async (id, input) => {
      const updated = await api.updateConversation(id, input);
      set((state) => ({
        conversations: upsertConversation(state.conversations, updated),
      }));
    },

    deleteConversation: async (id) => {
      await api.deleteConversation(id);
      const { currentId } = get();
      set((state) => {
        const conversations = state.conversations.filter((item) => item.id !== id);
        const messages = { ...state.messages };
        delete messages[id];
        const runs = { ...state.runs };
        delete runs[id];
        return {
          conversations,
          messages,
          runs,
          currentId:
            currentId === id ? conversations[0]?.id ?? null : currentId,
        };
      });
      notify.success("对话已删除");
    },

    toggleFavorite: async (id) => {
      const current = get().conversations.find((item) => item.id === id);
      if (!current) return;
      set((state) => ({
        conversations: upsertConversation(
          state.conversations,
          { ...current, favorite: !current.favorite },
        ),
      }));
      try {
        const updated = await api.updateConversation(id, { favorite: !current.favorite });
        set((state) => ({
          conversations: upsertConversation(state.conversations, updated),
        }));
      } catch (error) {
        set((state) => ({
          conversations: upsertConversation(state.conversations, current),
        }));
        notify.error("操作失败", error);
      }
    },

    toggleArchive: async (id) => {
      const current = get().conversations.find((item) => item.id === id);
      if (!current) return;
      try {
        const updated = await api.updateConversation(id, { archived: !current.archived });
        set((state) => ({
          conversations:
            state.filter.archived === "hide" && updated.archived
              ? state.conversations.filter((item) => item.id !== id)
              : upsertConversation(state.conversations, updated),
        }));
      } catch (error) {
        notify.error("归档失败", error);
      }
    },

    branchConversation: async (id, messageId) => {
      const result = await api.branchConversation(id, messageId);
      set((state) => ({
        conversations: sortConversations([result.conversation, ...state.conversations]),
        currentId: result.conversation.id,
        searchHits: null,
      }));
      useUIStore.getState().setPendingDraft(result.prefill);
      await get().loadConversation(result.conversation.id);
    },

    search: async (query) => {
      if (!query.trim()) {
        set({ searchHits: null, searchLoading: false });
        return;
      }
      set({ searchLoading: true });
      try {
        const hits = await api.searchMessages(query.trim());
        set({ searchHits: hits, searchLoading: false });
      } catch (error) {
        set({ searchLoading: false });
        notify.error("搜索失败", error);
      }
    },

    clearSearch: () => set({ searchHits: null, searchLoading: false }),

    send: async (content, attachments, overrides) => {
      const conversation = await ensureConversation();
      const context = resolveContext(conversation, overrides);
      if (!context) {
        notify.error("还没有可用的模型", "请先在设置中添加 API 供应商。");
        useUIStore.getState().openSettings("models");
        return false;
      }
      if (get().runs[conversation.id]) {
        // Agent 运行中：作为插话注入，下一个工具步边界生效。
        if (attachments.length) {
          notify.warning("运行中的任务暂不支持带附件插话", "请等当前任务完成后再发送附件。");
          return false;
        }
        try {
          const message = await api.chatInterject(conversation.id, content);
          set((state) => ({
            messages: {
              ...state.messages,
              [conversation.id]: [...(state.messages[conversation.id] ?? []), message],
            },
          }));
          notify.info("已插入当前任务", "Agent 会在当前步骤完成后读到这条补充。");
          return true;
        } catch (error) {
          notify.error("插入失败", error);
          return false;
        }
      }
      const input: SendMessageInput = {
        conversationId: conversation.id,
        content,
        attachmentIds: attachments.map((item) => item.id),
        providerId: context.providerId,
        model: context.model,
        roleId: context.roleId,
        reasoningEffort: context.reasoningEffort,
        stream: useConfigStore.getState().settings.chat.stream,
        agentMode: overrides?.agentMode,
        skillIds: overrides?.skillIds,
      };
      await startRun(conversation.id, apiSend, input);
      return true;
    },

    runWorkflow: async (input) => {
      if (get().runs[input.conversationId]) {
        notify.warning("当前对话正在生成", "请先停止后再运行工作流。");
        return;
      }
      await startRun(input.conversationId, api.runWorkflowFromCard, input);
    },

    retryWorkflow: async (assistantMessageId) => {
      const conversationId = get().currentId;
      if (!conversationId) return;
      if (get().runs[conversationId]) {
        notify.warning("当前对话正在生成", "请先停止后再重试工作流。");
        return;
      }
      await startRun(conversationId, api.retryWorkflowRun, { assistantMessageId });
    },

    resumeWorkflow: async (assistantMessageId) => {
      const conversationId = get().currentId;
      if (!conversationId) return;
      if (get().runs[conversationId]) {
        notify.warning("当前对话正在生成", "请先停止后再收取结果。");
        return;
      }
      await startRun(
        conversationId,
        api.resumeWorkflowRun,
        { assistantMessageId },
        "收取结果失败",
      );
    },

    retryGeneration: async (assistantMessageId) => {
      const conversationId = get().currentId;
      if (!conversationId) return;
      if (get().runs[conversationId]) {
        notify.warning("当前对话正在生成", "请先停止后再重试生成。");
        return;
      }
      await startRun(conversationId, api.retryGeneration, { assistantMessageId });
    },

    regenerate: async (assistantMessageId, overrides) => {
      const conversationId = get().currentId;
      if (!conversationId) return;
      const conversation = get().conversations.find((item) => item.id === conversationId);
      if (!conversation) return;
      const context = resolveContext(conversation, overrides);
      if (!context) {
        notify.error("还没有可用的模型");
        return;
      }
      const messages = get().messages[conversationId] ?? [];
      const index = messages.findIndex((item) => item.id === assistantMessageId);
      if (index >= 0) {
        set((state) => ({
          messages: {
            ...state.messages,
            [conversationId]: messages.slice(0, index),
          },
        }));
      }
      const input = {
        conversationId,
        content: "",
        attachmentIds: [],
        providerId: context.providerId,
        model: context.model,
        roleId: context.roleId,
        reasoningEffort: context.reasoningEffort,
        stream: useConfigStore.getState().settings.chat.stream,
        assistantMessageId,
        skillIds: overrides?.skillIds,
      };
      try {
        await startRun(
          conversationId,
          (value, onEvent) =>
            apiRegenerate({ ...value, assistantMessageId }, onEvent),
          input,
        );
      } catch (error) {
        await get().loadConversation(conversationId);
        throw error;
      }
    },

    resend: async (messageId, content, attachments, overrides) => {
      const conversationId = get().currentId;
      if (!conversationId) return;
      const conversation = get().conversations.find((item) => item.id === conversationId);
      if (!conversation) return;
      const context = resolveContext(conversation, overrides);
      if (!context) {
        notify.error("还没有可用的模型");
        return;
      }
      const messages = get().messages[conversationId] ?? [];
      const index = messages.findIndex((item) => item.id === messageId);
      if (index >= 0) {
        const updated = {
          ...messages[index],
          content,
          metadata: {
            ...messages[index].metadata,
            attachments,
          },
        };
        set((state) => ({
          messages: {
            ...state.messages,
            [conversationId]: [...messages.slice(0, index), updated],
          },
        }));
      }
      const input = {
        conversationId,
        content,
        attachmentIds: attachments.map((item) => item.id),
        providerId: context.providerId,
        model: context.model,
        roleId: context.roleId,
        reasoningEffort: context.reasoningEffort,
        stream: useConfigStore.getState().settings.chat.stream,
        messageId,
        skillIds: overrides?.skillIds,
      };
      try {
        await startRun<SendMessageInput & { messageId: string }>(
          conversationId,
          (value, onEvent) => apiResend(value, onEvent),
          input,
        );
      } catch (error) {
        await get().loadConversation(conversationId);
        throw error;
      }
    },

    cancel: async (conversationId) => {
      const id = conversationId ?? get().currentId;
      if (!id) return;
      const run = get().runs[id];
      if (!run) return;
      set((state) => ({
        runs: {
          ...state.runs,
          [id]: { ...state.runs[id], status: "cancelling", statusText: "正在停止…" },
        },
      }));
      try {
        await api.cancelRun(run.runId);
      } catch (error) {
        notify.error("停止失败", error);
      }
    },

    respondApproval: async (approved) => {
      const id = get().currentId;
      if (!id) return;
      const run = get().runs[id];
      const approval = run?.approval;
      if (!approval || approval.status !== "pending") return;
      set((state) => ({
        runs: {
          ...state.runs,
          [id]: {
            ...state.runs[id],
            approval: { ...approval, status: "responding" },
          },
        },
      }));
      try {
        await api.respondApproval(approval.id, approved);
        set((state) => {
          const current = state.runs[id];
          if (!current) return state;
          return {
            runs: {
              ...state.runs,
              [id]: {
                ...current,
                approval: null,
                statusText: approved
                  ? "已允许，正在执行…"
                  : "已拒绝该操作",
              },
            },
          };
        });
      } catch (error) {
        notify.error("确认失败", error);
        set((state) => {
          const current = state.runs[id];
          if (!current) return state;
          return {
            runs: {
              ...state.runs,
              [id]: {
                ...current,
                approval: null,
                statusText: "确认请求已失效",
              },
            },
          };
        });
      }
    },

    deleteMessage: async (messageId, withAdjacent) => {
      const conversationId = get().currentId;
      if (!conversationId) return;
      try {
        const removed = await api.deleteMessage(conversationId, messageId, withAdjacent);
        const removedIds = new Set(removed.map((item) => item.id));
        set((state) => ({
          messages: {
            ...state.messages,
            [conversationId]: (state.messages[conversationId] ?? []).filter(
              (item) => !removedIds.has(item.id),
            ),
          },
        }));
        toast.success("已删除消息", {
          description: "10 秒内可以撤销",
          duration: 10_000,
          action: {
            label: "撤销",
            onClick: async () => {
              try {
                const restored = await api.restoreMessages(conversationId, removed);
                set((state) => {
                  const list = [...(state.messages[conversationId] ?? [])];
                  for (const item of restored) {
                    if (!list.some((entry) => entry.id === item.id)) list.push(item);
                  }
                  list.sort((a, b) => a.createdAt - b.createdAt);
                  return {
                    messages: { ...state.messages, [conversationId]: list },
                  };
                });
                notify.success("已恢复消息");
              } catch (error) {
                notify.error("恢复失败", error);
              }
            },
          },
        });
      } catch (error) {
        notify.error("删除消息失败", error);
      }
    },
  };
});
