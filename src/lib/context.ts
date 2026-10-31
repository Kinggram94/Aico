import type {
  Attachment,
  Conversation,
  Message,
  Provider,
  PublicSettings,
  Role,
  RunState,
  Usage,
} from "@/types";
import { costOf } from "@/types/usage";
import { estimateTokens } from "@/lib/utils";

export interface ContextSegment {
  key: string;
  label: string;
  tokens: number;
  className: string;
  detail?: string;
}

export interface ContextStats {
  providerName: string;
  model: string;
  contextWindow: number;
  maxOutputTokens: number;
  promptTokens: number;
  /** 当前真实上下文规模（Agent 多步循环取最后一步）；promptTokens 为累计计费值。 */
  contextTokens: number;
  completionTokens: number;
  totalTokens: number;
  cachedTokens: number;
  cacheRate: number | null;
  pressure: number;
  estimated: boolean;
  sourceLabel: string;
  draftTokens: number;
  firstTokenMs: number | null;
  elapsedMs: number | null;
  speed: number | null;
  steps: number;
  turns: number;
  totalCost: number | null;
  currency: string;
}

export interface ContextHistoryPoint {
  id: string;
  createdAt: number;
  promptTokens: number;
  completionTokens: number;
  totalTokens: number;
  cachedTokens: number;
  pressure: number;
  model: string;
  durationMs: number | null;
  cost: number | null;
}

export interface ContextMessageRow {
  id: string;
  role: string;
  label: string;
  tokens: number;
  createdAt: number;
  attachments: number;
  tools: number;
  reasoningTokens: number;
}

export interface ContextSnapshot {
  hasConversation: boolean;
  title: string;
  segments: ContextSegment[];
  stats: ContextStats;
  history: ContextHistoryPoint[];
  messages: ContextMessageRow[];
}

export interface ContextInput {
  conversation: Conversation | null;
  messages: Message[];
  run: RunState | null;
  provider: Provider | null;
  role: Role | null;
  settings: PublicSettings;
  draft: string;
  now: number;
}

const SEGMENT_CLASSES = {
  system: "bg-foreground/80",
  user: "bg-foreground/60",
  assistant: "bg-foreground/45",
  reasoning: "bg-foreground/30",
  tool: "bg-foreground/25",
  attachment: "bg-foreground/20",
  draft: "bg-foreground/70",
  other: "bg-muted-foreground/30",
} as const;

function attachmentTokens(attachments: Attachment[] | undefined): number {
  let total = 0;
  for (const item of attachments ?? []) {
    if (item.kind === "image") total += 800;
    else if (item.kind === "text") total += Math.ceil(item.size / 4);
  }
  return total;
}

function systemTokens(
  role: Role | null,
  conversation: Conversation | null,
  settings: PublicSettings,
): number {
  const parts = [
    role?.systemPrompt?.trim(),
    conversation?.systemPrompt?.trim(),
    settings.chat.defaultSystemPrompt?.trim(),
  ].filter((value): value is string => Boolean(value));
  return parts.reduce((total, text) => total + estimateTokens(text) + 4, 0);
}

function selectProvider(
  providers: Provider[],
  conversation: Conversation | null,
  defaultProviderId: string,
): Provider | null {
  return (
    providers.find((item) => item.id === conversation?.providerId) ??
    providers.find((item) => item.id === defaultProviderId) ??
    providers[0] ??
    null
  );
}

function selectRole(
  roles: Role[],
  conversation: Conversation | null,
  defaultRoleId: string,
): Role | null {
  if (!roles.length) return null;
  return (
    roles.find((item) => item.id === conversation?.roleId) ??
    roles.find((item) => item.id === defaultRoleId) ??
    roles[0]
  );
}

function latestUsage(messages: Message[]): Usage | null {
  for (let index = messages.length - 1; index >= 0; index -= 1) {
    const usage = messages[index].metadata.usage;
    if (usage && usage.totalTokens > 0) return usage;
  }
  return null;
}

function mapSegments(
  segments: ContextSegment[],
  target: number,
): ContextSegment[] {
  const total = segments.reduce((sum, item) => sum + item.tokens, 0);
  if (total <= 0 || target <= 0) return [];
  if (total === target) return segments;
  const factor = target / total;
  const scaled = segments.map((item) => ({
    ...item,
    tokens: Math.max(1, Math.floor(item.tokens * factor)),
  }));
  const diff = target - scaled.reduce((sum, item) => sum + item.tokens, 0);
  if (diff !== 0) {
    const largest = scaled.reduce((best, item) =>
      item.tokens > best.tokens ? item : best,
    );
    largest.tokens = Math.max(1, largest.tokens + diff);
  }
  return scaled;
}

export function buildContextSnapshot(input: ContextInput): ContextSnapshot {
  const { conversation, messages, run, provider, role, settings, draft, now } = input;
  const contextWindow = Math.max(1024, provider?.contextWindow ?? 8192);
  const maxOutputTokens = Math.max(256, provider?.maxOutputTokens ?? 4096);
  const model = provider?.model || conversation?.model || "";
  const providerName = provider?.name || "未选择供应商";

  const included: Message[] = [];
  for (const message of messages) {
    if (message.metadata.sessionStart) included.length = 0;
    if (message.metadata.status === "streaming") continue;
    if (run && message.id === run.assistantMessageId) continue;
    included.push(message);
  }

  const system = systemTokens(role, conversation, settings);
  const reasoningIncluded =
    (provider?.baseUrl ?? "").toLowerCase().includes("deepseek") ||
    (provider?.model ?? "").toLowerCase().includes("deepseek");

  let userTokens = 0;
  let assistantTokens = 0;
  let reasoningTokens = 0;
  let toolTokens = 0;
  let attachments = 0;

  for (const message of included) {
    const textTokens = estimateTokens(message.content) + 4;
    const imageTokens = attachmentTokens(message.metadata.attachments);
    attachments += imageTokens;
    if (message.role === "user") {
      userTokens += textTokens;
    } else if (message.role === "assistant") {
      assistantTokens += textTokens;
      if (reasoningIncluded) {
        reasoningTokens += estimateTokens(message.reasoning);
      }
    } else if (message.role === "tool") {
      toolTokens += textTokens;
    }
  }

  const draftTokens = draft.trim() ? estimateTokens(draft) + 4 : 0;
  const knownSegments: ContextSegment[] = [];
  const push = (key: keyof typeof SEGMENT_CLASSES, label: string, tokens: number) => {
    if (tokens > 0) {
      knownSegments.push({
        key,
        label,
        tokens,
        className: SEGMENT_CLASSES[key],
      });
    }
  };
  push("system", "系统 / 角色", system);
  push("user", "用户消息", userTokens);
  push("assistant", "助手回复", assistantTokens);
  push("reasoning", "历史推理", reasoningTokens);
  push("tool", "工具结果", toolTokens);
  push("attachment", "附件 / 图片", attachments);
  push("draft", "当前草稿", draftTokens);

  const liveUsage = run?.usage && run.usage.totalTokens > 0 ? run.usage : null;
  const fallbackUsage = latestUsage(included);
  const hasDraft = draft.trim().length > 0;
  let usage: Usage | null = null;
  let estimated = true;
  let sourceLabel = "本地估算";
  if (liveUsage) {
    usage = liveUsage;
    estimated = false;
    sourceLabel = "本轮实际用量";
  } else if (fallbackUsage && !hasDraft && !run) {
    usage = fallbackUsage;
    estimated = false;
    sourceLabel = "上一条回复实际用量";
  } else if (hasDraft) {
    sourceLabel = "下一轮本地估算";
  }

  const knownTotal = knownSegments.reduce((sum, item) => sum + item.tokens, 0);
  const promptTokens = usage?.promptTokens ?? knownTotal;
  // Agent 多步工具循环时 promptTokens 是各步累计（计费口径），当前上下文
  // 取最后一步的 prompt 才是窗口真实占用。
  const contextTokens =
    usage?.contextTokens && usage.contextTokens > 0
      ? usage.contextTokens
      : promptTokens;
  let segments = knownSegments;
  if (!estimated && contextTokens > 0) {
    if (knownTotal < contextTokens) {
      segments = [
        ...knownSegments,
        {
          key: "other",
          label: "工具 / 技能 / 其他",
          tokens: contextTokens - knownTotal,
          className: SEGMENT_CLASSES.other,
        },
      ];
    } else if (knownTotal > contextTokens) {
      segments = mapSegments(knownSegments, contextTokens);
    }
  }

  const cachedTokens = usage?.cachedTokens ?? 0;
  const completionTokens =
    usage?.completionTokens ??
    (run ? run.usage?.completionTokens || estimateTokens(run.content) : 0);
  const totalTokens = usage?.totalTokens ?? promptTokens + completionTokens;
  const pressure =
    contextWindow > 0 ? Math.min(100, (contextTokens / contextWindow) * 100) : 0;
  const cacheRate =
    cachedTokens > 0 && promptTokens > 0
      ? (cachedTokens / promptTokens) * 100
      : null;

  const firstTokenMs = run?.firstTokenAt
    ? Math.max(0, run.firstTokenAt - run.startedAt)
    : null;
  let elapsedMs: number | null = null;
  if (run) {
    elapsedMs = Math.max(0, now - run.startedAt);
  } else {
    const lastTimed = [...included]
      .reverse()
      .find((message) => typeof message.metadata.durationMs === "number");
    elapsedMs = lastTimed?.metadata.durationMs ?? null;
  }
  const liveCompletion = run
    ? run.usage?.completionTokens || estimateTokens(run.content)
    : 0;
  let speed: number | null = null;
  if (run && run.firstTokenAt && liveCompletion > 0) {
    const seconds = Math.max((now - run.firstTokenAt) / 1000, 0.001);
    speed = liveCompletion / seconds;
  } else if (!run && elapsedMs && completionTokens > 0) {
    speed = completionTokens / Math.max(elapsedMs / 1000, 0.001);
  }
  const lastToolRuns =
    [...included]
      .reverse()
      .find((message) => message.metadata.toolRuns?.length)?.metadata.toolRuns ??
    [];
  const steps = run ? run.toolRuns.length : lastToolRuns.length;

  const pricing = provider?.pricing ?? null;
  const currency = pricing?.currency?.trim() || "¥";
  const turns = included.filter((message) => message.role === "assistant").length;

  const history: ContextHistoryPoint[] = [];
  for (const message of included) {
    const messageUsage = message.metadata.usage;
    if (message.role !== "assistant" || !messageUsage || messageUsage.totalTokens <= 0) {
      continue;
    }
    history.push({
      id: message.id,
      createdAt: message.createdAt,
      promptTokens: messageUsage.promptTokens,
      completionTokens: messageUsage.completionTokens,
      totalTokens: messageUsage.totalTokens,
      cachedTokens: messageUsage.cachedTokens ?? 0,
      pressure: Math.min(
        100,
        ((messageUsage.contextTokens && messageUsage.contextTokens > 0
          ? messageUsage.contextTokens
          : messageUsage.promptTokens) /
          contextWindow) *
          100,
      ),
      model: message.metadata.model || model,
      durationMs: message.metadata.durationMs ?? null,
      cost: pricing
        ? costOf(
            messageUsage.promptTokens,
            messageUsage.cachedTokens ?? 0,
            messageUsage.completionTokens,
            pricing,
          )
        : null,
    });
  }
  if (run?.usage && run.usage.totalTokens > 0) {
    const runContext =
      run.usage.contextTokens && run.usage.contextTokens > 0
        ? run.usage.contextTokens
        : run.usage.promptTokens;
    history.push({
      id: run.assistantMessageId || run.runId,
      createdAt: now,
      promptTokens: run.usage.promptTokens,
      completionTokens: run.usage.completionTokens,
      totalTokens: run.usage.totalTokens,
      cachedTokens: run.usage.cachedTokens ?? 0,
      pressure: Math.min(100, (runContext / contextWindow) * 100),
      model,
      durationMs: elapsedMs,
      cost: pricing
        ? costOf(
            run.usage.promptTokens,
            run.usage.cachedTokens ?? 0,
            run.usage.completionTokens,
            pricing,
          )
        : null,
    });
  }

  const totalCost = history.reduce((sum, point) => sum + (point.cost ?? 0), 0);

  const rows: ContextMessageRow[] = included
    .slice(-12)
    .reverse()
    .map((message) => {
      const label =
        message.role === "user"
          ? "你"
          : message.role === "assistant"
            ? "助手"
            : message.role === "tool"
              ? "工具"
              : message.role;
      return {
        id: message.id,
        role: message.role,
        label,
        tokens:
          estimateTokens(message.content) +
          4 +
          attachmentTokens(message.metadata.attachments),
        createdAt: message.createdAt,
        attachments: message.metadata.attachments?.length ?? 0,
        tools: message.metadata.toolRuns?.length ?? 0,
        reasoningTokens: estimateTokens(message.reasoning),
      };
    });

  return {
    hasConversation: Boolean(conversation),
    title: conversation?.title ?? "未打开对话",
    segments,
    stats: {
      providerName,
      model,
      contextWindow,
      maxOutputTokens,
      promptTokens,
      contextTokens,
      completionTokens,
      totalTokens,
      cachedTokens,
      cacheRate,
      pressure,
      estimated,
      sourceLabel,
      draftTokens,
      firstTokenMs,
      elapsedMs,
      speed,
      steps,
      turns,
      totalCost: totalCost > 0 ? totalCost : null,
      currency,
    },
    history: history.slice(-20),
    messages: rows,
  };
}

export { selectProvider, selectRole };
