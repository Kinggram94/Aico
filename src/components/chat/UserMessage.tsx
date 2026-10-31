import { AttachmentGrid } from "./AttachmentGrid";
import { MessageActions } from "./MessageActions";
import type { Message } from "@/types";

interface UserMessageProps {
  message: Message;
  onEdit?: () => void;
  onBranch: () => void;
  onDelete: (withAdjacent: boolean) => void;
}

export function UserMessage({ message, onEdit, onBranch, onDelete }: UserMessageProps) {
  const attachments = message.metadata.attachments ?? [];
  return (
    <div className="group/message message-row flex flex-col items-end py-2.5">
      <div className="max-w-[78%]">
        {attachments.length > 0 && (
          <div className="mb-1.5 rounded-xl border border-border/50 bg-card/40 p-1.5">
            <AttachmentGrid attachments={attachments} compact />
          </div>
        )}
        {message.content.trim() ? (
          <div className="rounded-2xl bg-muted/60 px-3.5 py-2 text-[13.5px] leading-6 text-foreground">
            <div className="whitespace-pre-wrap break-words">{message.content}</div>
          </div>
        ) : null}
      </div>
      <MessageActions
        message={message}
        onEdit={onEdit}
        onBranch={onBranch}
        onDelete={onDelete}
      />
    </div>
  );
}
