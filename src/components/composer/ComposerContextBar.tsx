import { useState } from "react";
import { Check, ChevronDown, Folder, Plus } from "lucide-react";
import { RolePicker } from "@/components/chat/RolePicker";
import { ProjectEditorDialog } from "@/components/projects/ProjectEditorDialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useChatStore } from "@/stores/chatStore";
import { useProjectStore } from "@/stores/projectStore";

const triggerClass =
  "composer-chip inline-flex h-6 max-w-[140px] items-center gap-1 px-1.5 text-[11.5px] disabled:opacity-50";

export function ComposerContextBar() {
  const currentId = useChatStore((state) => state.currentId);
  const conversation = useChatStore(
    (state) =>
      state.conversations.find((item) => item.id === state.currentId) ?? null,
  );
  const projects = useProjectStore((state) => state.projects);
  const [assigning, setAssigning] = useState(false);
  const [editorOpen, setEditorOpen] = useState(false);
  const currentProject = projects.find(
    (project) => project.id === conversation?.projectId,
  );

  const assignProject = async (projectId: string | null) => {
    if (assigning) return;
    if (!projectId && !currentId) return;
    setAssigning(true);
    try {
      let conversationId = currentId;
      if (!conversationId) {
        const created = await useChatStore.getState().openNewConversation();
        conversationId = created.id;
      }
      await api.setConversationProject(conversationId, projectId);
      await useChatStore.getState().loadConversations();
      void useProjectStore.getState().refresh().catch(() => {});
      if (projectId) {
        const project = useProjectStore
          .getState()
          .projects.find((item) => item.id === projectId);
        notify.success(`已归入项目「${project?.name ?? "项目"}」`);
      } else {
        notify.success("已移出项目");
      }
    } catch (error) {
      notify.error("更新项目归属失败", error);
    } finally {
      setAssigning(false);
    }
  };

  return (
    <div className="flex min-w-0 flex-1 items-center gap-1">
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button type="button" className={triggerClass} disabled={assigning}>
            <Folder className="size-3.5 shrink-0" strokeWidth={1.7} />
            <span className="truncate">{currentProject?.name ?? "未分组"}</span>
            <ChevronDown className="size-3 shrink-0 opacity-55" />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" className="w-56">
          <DropdownMenuItem onSelect={() => void assignProject(null)}>
            <span className="flex-1">未分组</span>
            {!conversation?.projectId ? <Check className="size-3.5" /> : null}
          </DropdownMenuItem>
          {projects.map((project) => (
            <DropdownMenuItem
              key={project.id}
              onSelect={() => void assignProject(project.id)}
            >
              <span className="min-w-0 flex-1 truncate">{project.name}</span>
              {conversation?.projectId === project.id ? (
                <Check className="size-3.5" />
              ) : null}
            </DropdownMenuItem>
          ))}
          <DropdownMenuSeparator />
          <DropdownMenuItem onSelect={() => setEditorOpen(true)}>
            <Plus className="size-3.5" /> 新建项目…
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>

      <span className="h-3.5 w-px shrink-0 bg-foreground/8" />
      <RolePicker variant="composer" />

      <ProjectEditorDialog
        open={editorOpen}
        project={null}
        onClose={() => setEditorOpen(false)}
        onSaved={(project) => {
          void assignProject(project.id);
        }}
      />
    </div>
  );
}
