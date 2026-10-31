import { useState } from "react";
import {
  Download,
  MoreHorizontal,
  Pencil,
  Pin,
  PinOff,
  Settings2,
  Trash2,
} from "lucide-react";
import { Button } from "@/components/ui/button";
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
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useConversationExport } from "@/hooks/useConversationExport";
import { useChatStore } from "@/stores/chatStore";
import type { Conversation } from "@/types";
import { ConversationSettingsDialog } from "./ConversationSettingsDialog";

interface ChatMoreMenuProps {
  conversation: Conversation | null;
  onRename: () => void;
}

export function ChatMoreMenu({ conversation, onRename }: ChatMoreMenuProps) {
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const exportConversation = useConversationExport();

  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="ghost" size="iconSm" title="更多">
            <MoreHorizontal />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-52">
          {conversation ? (
            <>
              <DropdownMenuItem onSelect={onRename}>
                <Pencil /> 重命名
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => setSettingsOpen(true)}>
                <Settings2 /> 对话设置
              </DropdownMenuItem>
              <DropdownMenuItem
                onSelect={() =>
                  void useChatStore.getState().toggleFavorite(conversation.id)
                }
              >
                {conversation.favorite ? <PinOff /> : <Pin />}
                {conversation.favorite ? "取消置顶" : "置顶对话"}
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem
                onSelect={() => void exportConversation(conversation, "markdown")}
              >
                <Download /> 导出 Markdown
              </DropdownMenuItem>
              <DropdownMenuItem
                onSelect={() => void exportConversation(conversation, "json")}
              >
                <Download /> 导出 JSON
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem destructive onSelect={() => setDeleteOpen(true)}>
                <Trash2 /> 删除对话
              </DropdownMenuItem>
            </>
          ) : (
            <DropdownMenuItem disabled>还没有对话</DropdownMenuItem>
          )}
        </DropdownMenuContent>
      </DropdownMenu>

      <ConversationSettingsDialog
        conversation={conversation}
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
      />
      <AlertDialog open={deleteOpen} onOpenChange={setDeleteOpen}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>删除这个对话？</AlertDialogTitle>
            <AlertDialogDescription>
              「{conversation?.title}」及其全部消息会从本机删除，这个操作无法撤销。
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction
              destructive
              onClick={() => {
                if (conversation) {
                  void useChatStore.getState().deleteConversation(conversation.id);
                }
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
