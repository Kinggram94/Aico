import { useRef, useState } from "react";
import { ImageUp, Loader2, RotateCcw } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { notify } from "@/lib/toast";
import {
  STARTUP_ANIMATION_DEFAULTS,
  loadStartupAnimationConfig,
  resetStartupAnimationConfig,
  saveStartupAnimationConfig,
  type StartupAnimationConfig,
} from "./animation-config";
import { processAvatarFile } from "./process-images";

export function StartupSettingsDialog({
  onClose,
}: {
  onClose: () => void;
}) {
  const [config, setConfig] = useState<StartupAnimationConfig>(
    loadStartupAnimationConfig,
  );
  const [busy, setBusy] = useState(false);
  const avatarRef = useRef<HTMLInputElement>(null);

  const pickAvatar = async (file: File | undefined) => {
    if (!file || busy) return;
    setBusy(true);
    try {
      const avatar = await processAvatarFile(file);
      setConfig((current) => ({ ...current, avatar }));
    } catch (error) {
      notify.error("头像处理失败", error);
    } finally {
      setBusy(false);
    }
  };

  const save = () => {
    try {
      saveStartupAnimationConfig(config);
      notify.success("启动动画设置已保存");
      onClose();
    } catch (error) {
      notify.error("保存启动动画设置失败", error);
    }
  };

  const reset = () => {
    setConfig(resetStartupAnimationConfig());
    notify.info("已恢复默认启动动画");
  };

  return (
    <Dialog open onOpenChange={(value) => !value && !busy && onClose()}>
      <DialogContent className="max-w-[520px]">
        <DialogHeader>
          <DialogTitle>启动动画</DialogTitle>
          <DialogDescription>
            设置启动头像、标题和副标题，留空可隐藏对应文字。
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          <div className="flex items-center gap-4">
            <img
              src={config.avatar || STARTUP_ANIMATION_DEFAULTS.avatar}
              alt="启动头像"
              className="size-[88px] shrink-0 rounded-xl border border-border/70 object-cover"
            />
            <div className="min-w-0 space-y-2">
              <div className="text-[11px] text-muted-foreground">启动头像</div>
              <input
                ref={avatarRef}
                type="file"
                accept="image/png,image/jpeg,image/webp"
                className="hidden"
                onChange={(event) => {
                  void pickAvatar(event.target.files?.[0]);
                  event.target.value = "";
                }}
              />
              <Button
                variant="outline"
                size="sm"
                className="h-8 text-[11px]"
                disabled={busy}
                onClick={() => avatarRef.current?.click()}
              >
                {busy ? <Loader2 className="animate-spin" /> : <ImageUp />}
                更换头像
              </Button>
            </div>
          </div>

          <div className="grid gap-3 sm:grid-cols-2">
            <label className="space-y-1.5">
              <span className="text-[11px] text-muted-foreground">标题</span>
              <Input
                value={config.title}
                maxLength={16}
                onChange={(event) =>
                  setConfig((current) => ({
                    ...current,
                    title: event.target.value,
                  }))
                }
                className="h-8 text-[12px]"
              />
            </label>
            <label className="space-y-1.5">
              <span className="text-[11px] text-muted-foreground">副标题</span>
              <Input
                value={config.caption}
                maxLength={48}
                onChange={(event) =>
                  setConfig((current) => ({
                    ...current,
                    caption: event.target.value,
                  }))
                }
                className="h-8 text-[12px]"
              />
            </label>
          </div>
        </div>

        <div className="mt-1 flex items-center gap-2">
          <Button
            size="sm"
            variant="ghost"
            className="h-7 px-2 text-[11px]"
            disabled={busy}
            onClick={reset}
          >
            <RotateCcw className="size-3.5" /> 恢复默认
          </Button>
          <Button
            size="sm"
            className="ml-auto"
            disabled={busy}
            onClick={save}
          >
            {busy ? <Loader2 className="size-3.5 animate-spin" /> : null}
            保存
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
