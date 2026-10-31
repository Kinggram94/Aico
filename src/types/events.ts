import type { Attachment, Conversation, Message, TodoItem, Usage } from "./chat";

export type ChatEvent =
  | {
      type: "started";
      runId: string;
      userMessage: Message;
      assistantMessage: Message;
    }
  | { type: "delta"; content: string }
  | { type: "reasoningDelta"; content: string }
  | { type: "status"; message: string }
  | {
      type: "generation";
      phase: string;
      promptId?: string | null;
      elapsedMs?: number | null;
      queuePosition?: number | null;
    }
  | {
      type: "approvalRequested";
      id: string;
      tool: string;
      detail: string;
    }
  | {
      type: "approvalResolved";
      id: string;
      approved: boolean;
    }
  | {
      type: "toolStarted";
      id: string;
      name: string;
      label: string;
      detail: string;
    }
  | {
      type: "toolFinished";
      id: string;
      ok: boolean;
      detail: string;
      durationMs: number;
    }
  | { type: "artifact"; attachments: Attachment[] }
  | { type: "usage"; usage: Usage }
  | { type: "todoUpdated"; todos: TodoItem[] }
  | { type: "titleUpdated"; title: string }
  | {
      type: "done";
      assistantMessage: Message;
      conversation: Conversation;
    }
  | {
      type: "cancelled";
      assistantMessage: Message;
      conversation: Conversation;
    }
  | {
      type: "error";
      message: string;
      assistantMessage: Message | null;
      conversation: Conversation;
    };
