import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { useChatStore } from "@/stores/chatStore";
import { notify } from "@/lib/toast";

interface RenameDialogProps {
  conversationId: string | null;
  open: boolean;
  initialTitle: string;
  onClose: () => void;
}

export function RenameDialog({
  conversationId,
  open,
  initialTitle,
  onClose,
}: RenameDialogProps) {
  const [title, setTitle] = useState(initialTitle);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (open) setTitle(initialTitle);
  }, [open, initialTitle]);

  const save = async () => {
    if (!conversationId || !title.trim()) return;
    setSaving(true);
    try {
      await useChatStore.getState().renameConversation(conversationId, title.trim());
      onClose();
    } catch (error) {
      notify.error("重命名失败", error);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={(value) => !value && onClose()}>
      <DialogContent className="max-w-md">
        <DialogHeader>
          <DialogTitle>重命名对话</DialogTitle>
        </DialogHeader>
        <Input
          value={title}
          onChange={(event) => setTitle(event.target.value)}
          maxLength={120}
          autoFocus
          onKeyDown={(event) => {
            if (event.key === "Enter") void save();
          }}
        />
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            取消
          </Button>
          <Button variant="gradient" disabled={saving || !title.trim()} onClick={() => void save()}>
            保存
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
