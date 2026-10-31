import { useEffect } from "react";
import { useProjectStore } from "@/stores/projectStore";
import type { AppView } from "@/stores/uiStore";
import type { Conversation } from "@/types";
import { SidebarConversationRow } from "./SidebarConversationRow";

export function SidebarConversationList({
  conversations,
  currentId,
  view,
  onSelect,
}: {
  conversations: Conversation[];
  currentId: string | null;
  view: AppView;
  onSelect: (id: string) => void;
}) {
  const projects = useProjectStore((state) => state.projects);
  const initialized = useProjectStore((state) => state.initialized);
  const refresh = useProjectStore((state) => state.refresh);

  useEffect(() => {
    if (!initialized) void refresh().catch(() => {});
  }, [initialized, refresh]);

  const projectIds = new Set(projects.map((project) => project.id));
  const ungrouped = conversations.filter(
    (conversation) =>
      !conversation.projectId || !projectIds.has(conversation.projectId),
  );

  return (
    <div className="mt-3 flex min-h-0 flex-1 flex-col">
      <div className="min-h-0 flex-1 overflow-y-auto px-1.5 pb-2">
        <div className="mt-1 flex h-7 items-center px-2 text-[11px] text-muted-foreground">
          未分组对话
        </div>
        {ungrouped.length === 0 ? (
          <p className="px-2 py-1.5 text-[11px] leading-relaxed text-muted-foreground">
            {conversations.length ? "没有未分组对话" : "还没有对话"}
          </p>
        ) : (
          <div className="mt-0.5 space-y-px">
            {ungrouped.map((conversation) => (
              <SidebarConversationRow
                key={conversation.id}
                conversation={conversation}
                active={view === "chat" && conversation.id === currentId}
                onSelect={() => onSelect(conversation.id)}
              />
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
