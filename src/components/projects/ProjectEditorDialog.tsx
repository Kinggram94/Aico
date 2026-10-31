import { useEffect, useState } from "react";
import { Loader2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { notify } from "@/lib/toast";
import { useProjectStore } from "@/stores/projectStore";
import type { Project } from "@/types";

interface ProjectEditorDialogProps {
  open: boolean;
  project: Project | null;
  onClose: () => void;
  onSaved?: (project: Project) => void;
}

export function ProjectEditorDialog({
  open,
  project,
  onClose,
  onSaved,
}: ProjectEditorDialogProps) {
  const createProject = useProjectStore((state) => state.create);
  const updateProject = useProjectStore((state) => state.update);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!open) return;
    setName(project?.name ?? "");
    setDescription(project?.description ?? "");
  }, [open, project]);

  const save = async () => {
    if (!name.trim() || saving) return;
    setSaving(true);
    try {
      const draft = { name: name.trim(), description: description.trim() };
      const saved = project
        ? await updateProject(project.id, draft)
        : await createProject(draft);
      notify.success(project ? "项目已更新" : "项目已创建");
      onSaved?.(saved);
      onClose();
    } catch (error) {
      notify.error(project ? "更新项目失败" : "创建项目失败", error);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={(value) => !value && onClose()}>
      <DialogContent className="max-w-md">
        <DialogHeader>
          <DialogTitle className="text-[15px]">
            {project ? "编辑项目" : "新建项目"}
          </DialogTitle>
        </DialogHeader>
        <div className="space-y-3">
          <div className="space-y-1">
            <Label>项目名称</Label>
            <Input
              autoFocus
              value={name}
              maxLength={80}
              placeholder="例如：霓虹雨夜 · 短剧第一季"
              onChange={(event) => setName(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  void save();
                }
              }}
            />
          </div>
          <div className="space-y-1">
            <Label>描述（可选）</Label>
            <Textarea
              rows={3}
              value={description}
              placeholder="这部剧的世界观、视觉方向或交付目标…"
              onChange={(event) => setDescription(event.target.value)}
            />
          </div>
        </div>
        <div className="flex justify-end gap-2">
          <Button variant="ghost" onClick={onClose}>
            取消
          </Button>
          <Button disabled={saving || !name.trim()} onClick={() => void save()}>
            {saving ? <Loader2 className="size-3.5 animate-spin" /> : null}
            保存
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
