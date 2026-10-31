import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { useChatStore } from "@/stores/chatStore";
import { useConfigStore } from "@/stores/configStore";
import { notify } from "@/lib/toast";
import type { Conversation, ReasoningEffort } from "@/types";

interface ConversationSettingsDialogProps {
  conversation: Conversation | null;
  open: boolean;
  onClose: () => void;
}

export function ConversationSettingsDialog({
  conversation,
  open,
  onClose,
}: ConversationSettingsDialogProps) {
  const roles = useConfigStore((state) => state.roles);
  const [roleId, setRoleId] = useState("");
  const [prompt, setPrompt] = useState("");
  const [effort, setEffort] = useState<ReasoningEffort>("auto");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!open) return;
    setRoleId(conversation?.roleId ?? "");
    setPrompt(conversation?.systemPrompt ?? "");
    setEffort(conversation?.reasoningEffort ?? "auto");
  }, [open, conversation]);

  const save = async () => {
    if (!conversation) return;
    setSaving(true);
    try {
      await useChatStore.getState().updateConversation(conversation.id, {
        roleId: roleId || null,
        systemPrompt: prompt,
        reasoningEffort: effort,
      });
      notify.success("对话设置已更新");
      onClose();
    } catch (error) {
      notify.error("保存失败", error);
    } finally {
      setSaving(false);
    }
  };

  const activeRole = roles.find((role) => role.id === roleId);

  return (
    <Dialog open={open} onOpenChange={(value) => !value && onClose()}>
      <DialogContent className="max-w-xl">
        <DialogHeader>
          <DialogTitle>对话设置</DialogTitle>
          <DialogDescription>
            这里的设置只影响当前对话；Agent 提示词与附加要求会一起发送给模型。
          </DialogDescription>
        </DialogHeader>
        <div className="space-y-4">
          <div className="space-y-1.5">
            <Label>Agent</Label>
            <select
              value={roleId}
              onChange={(event) => setRoleId(event.target.value)}
              className="h-9 w-full rounded-lg border border-input bg-background px-3 text-sm outline-none focus:border-accent/50"
            >
              <option value="">跟随默认 Agent</option>
              {roles.map((role) => (
                <option key={role.id} value={role.id}>
                  {role.name}
                </option>
              ))}
            </select>
            {activeRole ? (
              <p className="line-clamp-2 rounded-md bg-muted/50 px-2.5 py-1.5 text-[11px] leading-relaxed text-muted-foreground">
                {activeRole.systemPrompt}
              </p>
            ) : null}
          </div>
          <div className="space-y-1.5">
            <Label>附加要求（系统提示词）</Label>
            <Textarea
              value={prompt}
              onChange={(event) => setPrompt(event.target.value)}
              placeholder="例如：回答时先给一句话结论，再给步骤；不要使用表格。"
              className="min-h-[120px]"
            />
          </div>
          <div className="space-y-1.5">
            <Label>思考强度</Label>
            <select
              value={effort}
              onChange={(event) => setEffort(event.target.value as ReasoningEffort)}
              className="h-9 w-full rounded-lg border border-input bg-background px-3 text-sm outline-none focus:border-accent/50"
            >
              <option value="auto">跟随模型 / 供应商</option>
              <option value="off">关闭</option>
              <option value="low">低</option>
              <option value="medium">中</option>
              <option value="high">高</option>
            </select>
          </div>
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            取消
          </Button>
          <Button variant="gradient" disabled={saving} onClick={() => void save()}>
            保存
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
