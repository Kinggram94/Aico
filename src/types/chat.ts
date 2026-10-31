import type { ReasoningEffort } from "./settings";
import type { PromptCard } from "./library";
import type { WorkflowRunMeta } from "./workflow";

export type MessageRole = "user" | "assistant" | "error" | "system" | string;

export interface Attachment {
  id: string;
  name: string;
  mime: string;
  kind: "image" | "text" | "video";
  size: number;
  width?: number | null;
  height?: number | null;
  path: string;
  thumbPath?: string | null;
  createdAt: number;
  missing?: boolean;
}

export interface Usage {
  promptTokens: number;
  completionTokens: number;
  totalTokens: number;
  cachedTokens?: number;
  /** 当前真实上下文规模（Agent 多步循环取最后一步）；promptTokens 是累计计费值。 */
  contextTokens?: number;
}

export type MessageStatus =
  | "streaming"
  | "done"
  | "error"
  | "cancelled"
  | "interrupted";

export type ToolRunStatus = "running" | "done" | "error";

export interface ToolRun {
  id: string;
  name: string;
  label: string;
  detail?: string;
  status: ToolRunStatus;
  result?: string;
  durationMs?: number;
}

/** MCP generate_image 的原始调用参数，用于失败后精确重试。 */
export interface GenerationRetryMeta {
  connectorId?: string;
  name: string;
  args: Record<string, unknown>;
  allowed?: string[];
  ok?: boolean;
}

export interface ComfyPromptMeta {
  promptId?: string;
  queuedAt?: number;
}

export interface MessageMetadata {
  attachments?: Attachment[];
  usage?: Usage;
  status?: MessageStatus;
  error?: string;
  finishReason?: string;
  model?: string;
  provider?: string;
  providerId?: string;
  durationMs?: number;
  reasoningMs?: number;
  reasoning?: string | string[];
  sessionStart?: { at: number; source?: string; note?: string };
  choices?: unknown;
  toolRuns?: ToolRun[];
  promptCards?: PromptCard[];
  workflowRun?: WorkflowRunMeta;
  comfyPrompt?: ComfyPromptMeta;
  generationRetry?: GenerationRetryMeta;
  imported?: boolean;
  [key: string]: unknown;
}

export interface Message {
  id: string;
  conversationId: string;
  role: MessageRole;
  content: string;
  reasoning: string;
  metadata: MessageMetadata;
  createdAt: number;
}

export interface Conversation {
  id: string;
  title: string;
  titleCustomized: boolean;
  projectId: string | null;
  roleId: string | null;
  systemPrompt: string;
  providerId: string | null;
  model: string;
  reasoningEffort: ReasoningEffort;
  favorite: boolean;
  archived: boolean;
  sortOrder: number;
  branchedFromId: string;
  branchMessageId: string;
  createdAt: number;
  updatedAt: number;
  messageCount: number;
  lastMessage: string;
  lastMessageAt: number | null;
}

export interface ConversationDetail {
  conversation: Conversation;
  messages: Message[];
}

export interface ConversationFilter {
  query?: string;
  archived?: "hide" | "all" | "only";
  favoriteOnly?: boolean;
  sort?: "updated" | "created" | "name";
}

export interface CreateConversationInput {
  title?: string;
  roleId?: string | null;
  providerId?: string | null;
  model?: string;
  systemPrompt?: string;
  reasoningEffort?: ReasoningEffort;
}

export interface UpdateConversationInput {
  title?: string;
  roleId?: string | null;
  systemPrompt?: string;
  providerId?: string | null;
  model?: string;
  reasoningEffort?: ReasoningEffort;
  favorite?: boolean;
  archived?: boolean;
}

export interface SendMessageInput {
  conversationId: string;
  content: string;
  attachmentIds: string[];
  providerId?: string | null;
  model?: string | null;
  roleId?: string | null;
  reasoningEffort?: ReasoningEffort | null;
  stream?: boolean;
  agentMode?: boolean | null;
  skillIds?: string[] | null;
}

export interface RunStart {
  runId: string;
  conversationId: string;
  userMessage: Message;
  assistantMessage: Message;
}

export type GenerationPhase =
  | "queued"
  | "running"
  | "done"
  | "cancelled"
  | "error";

export interface GenerationState {
  phase: GenerationPhase;
  promptId: string | null;
  elapsedMs: number | null;
  queuePosition: number | null;
  startedAt: number;
}

export interface ApprovalRequest {
  id: string;
  tool: string;
  detail: string;
  status: "pending" | "responding";
}

export interface TodoItem {
  content: string;
  status: "pending" | "in_progress" | "done";
}

export interface RunState {
  runId: string;
  conversationId: string;
  assistantMessageId: string;
  content: string;
  reasoning: string;
  status: "connecting" | "streaming" | "reasoning" | "cancelling";
  startedAt: number;
  firstTokenAt: number | null;
  usage: Usage | null;
  statusText: string;
  error: string | null;
  toolRuns: ToolRun[];
  attachments: Attachment[];
  generation: GenerationState | null;
  approval: ApprovalRequest | null;
  todos: TodoItem[];
}

export interface SearchHit {
  conversationId: string;
  conversationTitle: string;
  messageId: string;
  role: MessageRole;
  snippet: string;
  createdAt: number;
}
