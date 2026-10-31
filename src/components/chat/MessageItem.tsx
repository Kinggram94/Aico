import type { Conversation, Message, RunState } from "@/types";
import { AssistantMessage } from "./AssistantMessage";
import { UserMessage } from "./UserMessage";

interface MessageItemProps {
  message: Message;
  conversation: Conversation | null;
  run?: RunState;
  showReasoning: boolean;
  onEdit: (message: Message) => void;
  onRegenerate: (messageId: string) => void;
  onRetryWorkflow: (messageId: string) => void;
  onResumeWorkflow: (messageId: string) => void;
  onRetryGeneration: (messageId: string) => void;
  onBranch: (messageId: string) => void;
  onDelete: (messageId: string, withAdjacent: boolean) => void;
  autoRead?: boolean;
}

export function MessageItem({
  message,
  conversation,
  run,
  showReasoning,
  onEdit,
  onRegenerate,
  onRetryWorkflow,
  onResumeWorkflow,
  onRetryGeneration,
  onBranch,
  onDelete,
  autoRead = false,
}: MessageItemProps) {
  if (message.role === "user") {
    return (
      <UserMessage
        message={message}
        onEdit={() => onEdit(message)}
        onBranch={() => onBranch(message.id)}
        onDelete={(withAdjacent) => onDelete(message.id, withAdjacent)}
      />
    );
  }
  return (
    <AssistantMessage
      message={message}
      conversation={conversation}
      run={run}
      showReasoning={showReasoning}
      onRegenerate={
        message.role === "assistant"
          ? () => onRegenerate(message.id)
          : undefined
      }
      onRetryWorkflow={() => onRetryWorkflow(message.id)}
      onResumeWorkflow={() => onResumeWorkflow(message.id)}
      onRetryGeneration={() => onRetryGeneration(message.id)}
      onBranch={() => onBranch(message.id)}
      onDelete={(withAdjacent) => onDelete(message.id, withAdjacent)}
      autoRead={autoRead}
    />
  );
}
