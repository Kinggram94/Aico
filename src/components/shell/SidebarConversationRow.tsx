import { cn } from "@/lib/utils";
import type { Conversation } from "@/types";
import { ConversationActionsMenu } from "./ConversationActionsMenu";

function relativeTime(timestamp: number) {
  const minutes = Math.floor((Date.now() - timestamp) / 60_000);
  if (minutes < 1) return "刚刚";
  if (minutes < 60) return `${minutes} 分钟前`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} 小时前`;
  return `${Math.floor(hours / 24)} 天前`;
}

interface SidebarConversationRowProps {
  conversation: Conversation;
  active: boolean;
  dense?: boolean;
  onSelect: () => void;
}

export function SidebarConversationRow({
  conversation,
  active,
  dense = false,
  onSelect,
}: SidebarConversationRowProps) {
  return (
    <div
      className={cn(
        "group flex items-center gap-0.5 rounded-md pr-0.5 transition-colors duration-[180ms]",
        dense ? "h-7" : "h-8",
        active ? "bg-rowactive" : "hover:bg-rowhover",
      )}
    >
      <button
        type="button"
        title={conversation.title}
        onClick={onSelect}
        className="flex h-full min-w-0 flex-1 items-center justify-between gap-2 rounded-md pl-2 pr-1 text-left"
      >
        <span
          className={cn(
            "min-w-0 truncate",
            active ? "text-foreground" : "text-foreground/80",
            dense ? "text-[12px]" : "text-[12.5px]",
          )}
        >
          {conversation.title}
        </span>
        <span
          className={cn(
            "shrink-0 text-muted-foreground",
            dense ? "text-[9.5px]" : "text-[10.5px]",
          )}
        >
          {relativeTime(conversation.updatedAt)}
        </span>
      </button>
      <ConversationActionsMenu conversation={conversation} />
    </div>
  );
}
