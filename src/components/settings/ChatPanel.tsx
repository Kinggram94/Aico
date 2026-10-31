import { useState } from "react";
import { Pencil, Plus, Trash2 } from "lucide-react";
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
import { Textarea } from "@/components/ui/textarea";
import { notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import type { PromptPreset } from "@/types";
import { PromptPresetDialog } from "./PromptPresetDialog";

export function ChatPanel() {
  const settings = useConfigStore((state) => state.settings);
  const presets = useConfigStore((state) => state.promptPresets);
  const update = useConfigStore((state) => state.updateSettings);
  const removePreset = useConfigStore((state) => state.deletePromptPreset);
  const [editor, setEditor] = useState<{ open: boolean; preset: PromptPreset | null }>({
    open: false,
    preset: null,
  });
  const [deleteTarget, setDeleteTarget] = useState<PromptPreset | null>(null);

  return (
    <div className="settings-group">
      <h3 className="settings-group-title">聊天与提示词</h3>

      <div className="settings-card p-5">
        <div className="flex items-center justify-between gap-3">
          <span className="text-[14px] leading-snug text-foreground">全局附加要求</span>
          <span className="text-[11px] text-muted-foreground">自动保存</span>
        </div>
        <Textarea
          value={settings.chat.defaultSystemPrompt}
          onChange={(event) =>
            update({ chat: { defaultSystemPrompt: event.target.value } })
          }
          placeholder="例如：默认使用简体中文；代码块标注语言；不确定时明确说明。"
          className="mt-3 min-h-[120px]"
        />
      </div>

      <div className="mt-6 flex items-center justify-between gap-3">
        <h3 className="text-[13px] font-medium text-muted-foreground">快捷提示词</h3>
        <Button
          variant="outline"
          size="sm"
          onClick={() => setEditor({ open: true, preset: null })}
        >
          <Plus /> 新建
        </Button>
      </div>

      <div className="mt-2.5 space-y-2">
        {presets.length === 0 ? (
          <div className="rounded-lg border border-dashed border-border px-4 py-8 text-center text-[12px] text-muted-foreground">
            还没有快捷提示词
          </div>
        ) : (
          presets.map((preset) => (
            <div
              key={preset.id}
              className="group flex items-start gap-3 rounded-lg border border-border bg-card px-4 py-3 transition-colors duration-[180ms] hover:bg-rowhover"
            >
              <div className="min-w-0 flex-1">
                <div className="text-[13px] font-medium leading-snug">{preset.title}</div>
                <div className="mt-1 line-clamp-2 text-[12px] leading-relaxed text-muted-foreground">
                  {preset.content}
                </div>
              </div>
              <button
                type="button"
                title="编辑"
                onClick={() => setEditor({ open: true, preset })}
                className="rounded-md p-1.5 text-muted-foreground opacity-0 transition-all duration-[180ms] hover:bg-rowactive hover:text-foreground group-hover:opacity-100"
              >
                <Pencil className="size-3.5" />
              </button>
              <button
                type="button"
                title="删除"
                onClick={() => setDeleteTarget(preset)}
                className="rounded-md p-1.5 text-muted-foreground opacity-0 transition-all duration-[180ms] hover:bg-destructive/10 hover:text-destructive group-hover:opacity-100"
              >
                <Trash2 className="size-3.5" />
              </button>
            </div>
          ))
        )}
      </div>

      <PromptPresetDialog
        preset={editor.preset}
        open={editor.open}
        onClose={() => setEditor({ open: false, preset: null })}
      />
      <AlertDialog
        open={Boolean(deleteTarget)}
        onOpenChange={(open) => !open && setDeleteTarget(null)}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>删除快捷提示词？</AlertDialogTitle>
            <AlertDialogDescription>
              「{deleteTarget?.title}」会从本机删除。
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction
              destructive
              onClick={() => {
                if (deleteTarget) {
                  void removePreset(deleteTarget.id).catch((error) =>
                    notify.error("删除失败", error),
                  );
                }
                setDeleteTarget(null);
              }}
            >
              删除
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
