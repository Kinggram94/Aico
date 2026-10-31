import { useEffect, useState } from "react";
import { Loader2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import type { SkillMeta } from "@/types";

/** 内置技能改名：只写侧车覆盖层，不改内置内容。 */
export function SkillRenameDialog({
  skill,
  onClose,
  onSaved,
}: {
  skill: SkillMeta | null;
  onClose: () => void;
  onSaved: () => void;
}) {
  const [value, setValue] = useState("");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    setValue(skill?.alias || skill?.baseName || "");
    setSaving(false);
  }, [skill?.id, skill?.alias, skill?.baseName]);

  const save = async () => {
    if (!skill || saving) return;
    const next = value.trim();
    setSaving(true);
    try {
      await api.skillRename(skill.id, next === skill.baseName ? "" : next);
      notify.success(next && next !== skill.baseName ? "显示名称已更新" : "已恢复原名");
      onSaved();
      onClose();
    } catch (error) {
      notify.error("重命名失败", error);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={Boolean(skill)} onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="max-w-md">
        <DialogHeader>
          <DialogTitle className="text-[15px]">重命名技能</DialogTitle>
          <DialogDescription className="text-[11.5px]">
            只改显示名称，技能页和 `/` 命令都会使用它；留空恢复原名。
          </DialogDescription>
        </DialogHeader>
        <div className="space-y-2">
          <Input
            value={value}
            maxLength={40}
            autoFocus
            placeholder="输入新的显示名称"
            onChange={(event) => setValue(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") void save();
            }}
          />
          <p className="text-[10.5px] text-muted-foreground/70">
            原名：{skill?.baseName}
            {skill?.alias ? ` · 当前别名：${skill.alias}` : ""}
          </p>
        </div>
        <div className="flex justify-end gap-2">
          <Button variant="ghost" onClick={onClose}>
            取消
          </Button>
          <Button disabled={saving} onClick={() => void save()}>
            {saving ? <Loader2 className="size-3.5 animate-spin" /> : null}
            保存
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
