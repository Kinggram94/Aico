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
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import type { PromptPreset } from "@/types";

interface PromptPresetDialogProps {
  preset: PromptPreset | null;
  open: boolean;
  onClose: () => void;
}

export function PromptPresetDialog({ preset, open, onClose }: PromptPresetDialogProps) {
  const [title, setTitle] = useState("");
  const [content, setContent] = useState("");
  const [saving, setSaving] = useState(false);
  const upsert = useConfigStore((state) => state.upsertPromptPreset);

  useEffect(() => {
    if (!open) return;
    setTitle(preset?.title ?? "");
    setContent(preset?.content ?? "");
  }, [open, preset]);

  const save = async () => {
    if (!title.trim() || !content.trim()) return;
    setSaving(true);
    try {
      await upsert({ id: preset?.id, title: title.trim(), content: content.trim() });
      notify.success(preset ? "提示词已更新" : "提示词已添加");
      onClose();
    } catch (error) {
      notify.error("保存提示词失败", error);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={(value) => !value && onClose()}>
      <DialogContent className="max-w-xl">
        <DialogHeader>
          <DialogTitle>{preset ? "编辑快捷提示词" : "新建快捷提示词"}</DialogTitle>
        </DialogHeader>
        <div className="space-y-3">
          <div className="space-y-1.5">
            <Label>标题</Label>
            <Input
              value={title}
              onChange={(event) => setTitle(event.target.value)}
              placeholder="例如：代码审查"
              maxLength={80}
            />
          </div>
          <div className="space-y-1.5">
            <Label>内容</Label>
            <Textarea
              value={content}
              onChange={(event) => setContent(event.target.value)}
              placeholder="点击快捷提示词后插入到输入框的内容…"
              className="min-h-[160px]"
            />
          </div>
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            取消
          </Button>
          <Button
            variant="gradient"
            disabled={saving || !title.trim() || !content.trim()}
            onClick={() => void save()}
          >
            保存
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
