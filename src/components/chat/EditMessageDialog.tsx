import { useEffect, useState } from "react";
import { FileText } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Textarea } from "@/components/ui/textarea";
import { useChatStore } from "@/stores/chatStore";
import { notify } from "@/lib/toast";
import type { Message } from "@/types";

interface EditMessageDialogProps {
  message: Message | null;
  onClose: () => void;
}

export function EditMessageDialog({ message, onClose }: EditMessageDialogProps) {
  const [text, setText] = useState("");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    setText(message?.content ?? "");
  }, [message]);

  const save = async () => {
    if (!message) return;
    if (!text.trim() && !(message.metadata.attachments?.length ?? 0)) {
      notify.warning("消息不能为空");
      return;
    }
    setSaving(true);
    try {
      await useChatStore
        .getState()
        .resend(message.id, text, message.metadata.attachments ?? []);
      onClose();
    } catch {
      /* error is already surfaced by the store */
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={Boolean(message)} onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="max-w-2xl">
        <DialogHeader>
          <DialogTitle>编辑提问</DialogTitle>
          <DialogDescription>
            保存后会从这条消息重新发送，它之后的所有回复会被删除。
          </DialogDescription>
        </DialogHeader>
        <Textarea
          value={text}
          onChange={(event) => setText(event.target.value)}
          className="min-h-[160px] bg-background"
          autoFocus
          onKeyDown={(event) => {
            if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
              event.preventDefault();
              void save();
            }
          }}
        />
        {message?.metadata.attachments?.length ? (
          <div className="flex flex-wrap gap-2">
            {message.metadata.attachments.map((item) => (
              <span
                key={item.id}
                className="inline-flex items-center gap-1.5 rounded-md bg-muted px-2 py-1 text-[11px] text-muted-foreground"
              >
                <FileText className="size-3" />
                {item.name}
              </span>
            ))}
          </div>
        ) : null}
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            取消
          </Button>
          <Button variant="gradient" disabled={saving} onClick={() => void save()}>
            {saving ? "正在重新发送…" : "保存并重新发送"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
