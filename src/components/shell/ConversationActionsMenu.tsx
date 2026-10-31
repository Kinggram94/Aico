import { useState } from "react";
import {
  Check,
  Folder,
  MoreHorizontal,
  Pencil,
  Pin,
  PinOff,
  Trash2,
} from "lucide-react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { RenameDialog } from "@/components/chat/RenameDialog";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useChatStore } from "@/stores/chatStore";
import { useProjectStore } from "@/stores/projectStore";
import type { Conversation } from "@/types";

interface ConversationActionsMenuProps {
  conversation: Conversation;
}

export function ConversationActionsMenu({
  conversation,
}: ConversationActionsMenuProps) {
  const projects = useProjectStore((state) => state.projects);
  const [renameOpen, setRenameOpen] = useState(false);
  const [deleteOpen, setDeleteOpen] = useState(false);

  const moveTo = async (projectId: string | null) => {
    if (conversation.projectId === projectId) return;
    try {
      await api.setConversationProject(conversation.id, projectId);
      await Promise.all([
        useChatStore.getState().loadConversations(),
        useProjectStore.getState().refresh(),
      ]);
      notify.success(projectId ? "已移动到项目" : "已移到未分组");
    } catch (error) {
      notify.error("移动分组失败", error);
    }
  };

  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            title="对话操作"
            className="flex size-5 shrink-0 items-center justify-center rounded text-muted-foreground/50 opacity-0 transition-opacity hover:bg-muted/60 hover:text-foreground group-hover:opacity-100 focus-visible:opacity-100 data-[state=open]:opacity-100"
          >
            <MoreHorizontal className="size-3.5" />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" className="w-48">
          <DropdownMenuSub>
            <DropdownMenuSubTrigger>
              <Folder /> 移动到分组
            </DropdownMenuSubTrigger>
            <DropdownMenuSubContent className="w-44">
              <DropdownMenuItem onSelect={() => void moveTo(null)}>
                <Folder />
                <span className="min-w-0 flex-1 truncate">未分组</span>
                {!conversation.projectId ? (
                  <Check className="ml-auto size-3.5" />
                ) : null}
              </DropdownMenuItem>
              {projects.length === 0 ? (
                <DropdownMenuItem disabled>还没有项目</DropdownMenuItem>
              ) : (
                projects.map((project) => (
                  <DropdownMenuItem
                    key={project.id}
                    onSelect={() => void moveTo(project.id)}
                  >
                    <Folder />
                    <span className="min-w-0 flex-1 truncate">{project.name}</span>
                    {conversation.projectId === project.id ? (
                      <Check className="ml-auto size-3.5" />
                    ) : null}
                  </DropdownMenuItem>
                ))
              )}
            </DropdownMenuSubContent>
          </DropdownMenuSub>
          <DropdownMenuItem
            onSelect={() =>
              void useChatStore.getState().toggleFavorite(conversation.id)
            }
          >
            {conversation.favorite ? <PinOff /> : <Pin />}
            {conversation.favorite ? "取消置顶" : "置顶对话"}
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => setRenameOpen(true)}>
            <Pencil /> 重命名
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem destructive onSelect={() => setDeleteOpen(true)}>
            <Trash2 /> 删除对话
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>

      <RenameDialog
        conversationId={conversation.id}
        open={renameOpen}
        initialTitle={conversation.title}
        onClose={() => setRenameOpen(false)}
      />
      <AlertDialog open={deleteOpen} onOpenChange={setDeleteOpen}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>删除这个对话？</AlertDialogTitle>
            <AlertDialogDescription>
              「{conversation.title}」及其全部消息会从本机删除，这个操作无法撤销。
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction
              destructive
              onClick={() => {
                void useChatStore.getState().deleteConversation(conversation.id);
              }}
            >
              删除
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}
