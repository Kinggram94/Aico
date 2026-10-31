import { useEffect, useRef, useState } from "react";
import { ImageUp, Loader2, RotateCcw, Settings2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import { processWallpaperFile } from "@/wallpaper/process-wallpaper";
import {
  DEFAULT_WALLPAPER_CONFIG,
  loadWallpaperConfig,
  onWallpaperChange,
  saveWallpaperConfig,
  type WallpaperConfig,
} from "@/wallpaper/wallpaper-config";

export function HomeWallpaperSetting() {
  const [config, setConfig] = useState(loadWallpaperConfig);
  const [open, setOpen] = useState(false);

  useEffect(() => onWallpaperChange(() => setConfig(loadWallpaperConfig())), []);

  const setEnabled = (enabled: boolean) => {
    try {
      setConfig(saveWallpaperConfig({ enabled }));
    } catch (error) {
      setConfig(loadWallpaperConfig());
      notify.error("首页背景保存失败", error);
    }
  };

  return (
    <div className="flex items-center gap-2">
      <Button
        variant="outline"
        size="sm"
        className="h-8 px-2.5 text-xs"
        onClick={() => setOpen(true)}
      >
        <Settings2 className="size-3.5" /> 自定义
      </Button>
      <Switch
        checked={config.enabled}
        disabled={!config.image}
        onCheckedChange={setEnabled}
      />
      {open ? (
        <HomeWallpaperDialog
          initial={config}
          onClose={() => setOpen(false)}
        />
      ) : null}
    </div>
  );
}

function HomeWallpaperDialog({
  initial,
  onClose,
}: {
  initial: WallpaperConfig;
  onClose: () => void;
}) {
  const wallpaperHomeOnly = useConfigStore(
    (state) => state.settings.appearance.wallpaperHomeOnly,
  );
  const update = useConfigStore((state) => state.updateSettings);
  const [config, setConfig] = useState(initial);
  const [homeOnly, setHomeOnly] = useState(wallpaperHomeOnly);
  const [busy, setBusy] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);

  const pickImage = async (file: File | undefined) => {
    if (!file || busy) return;
    setBusy(true);
    try {
      const image = await processWallpaperFile(file);
      setConfig((current) => ({ ...current, image }));
    } catch (error) {
      notify.error("背景图处理失败", error);
    } finally {
      setBusy(false);
    }
  };

  const save = () => {
    try {
      saveWallpaperConfig(config);
      update({ appearance: { wallpaperHomeOnly: homeOnly } });
      notify.success("首页背景设置已保存");
      onClose();
    } catch (error) {
      notify.error("首页背景保存失败", error);
    }
  };

  const reset = () => {
    setConfig({ ...DEFAULT_WALLPAPER_CONFIG });
    setHomeOnly(true);
    notify.info("已恢复默认，保存后生效");
  };

  return (
    <Dialog open onOpenChange={(value) => !value && !busy && onClose()}>
      <DialogContent className="max-w-[520px]">
        <DialogHeader>
          <DialogTitle>首页背景</DialogTitle>
          <DialogDescription>
            设置首页背景图片、可见度和显示范围。
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          <div className="relative overflow-hidden rounded-lg border border-border bg-muted">
            {config.image ? (
              <img
                src={config.image}
                alt="首页背景"
                className="aspect-video w-full object-cover"
              />
            ) : (
              <div className="flex aspect-video w-full items-center justify-center gap-2 text-[12px] text-muted-foreground">
                <ImageUp className="size-4" />
                尚未添加背景图
              </div>
            )}
            <div className="absolute inset-x-0 bottom-0 flex justify-end bg-gradient-to-t from-black/55 to-transparent p-2.5">
              <input
                ref={fileRef}
                type="file"
                accept="image/png,image/jpeg,image/webp"
                className="hidden"
                onChange={(event) => {
                  void pickImage(event.target.files?.[0]);
                  event.target.value = "";
                }}
              />
              <Button
                size="sm"
                variant="secondary"
                className="h-8 text-[11px]"
                disabled={busy}
                onClick={() => fileRef.current?.click()}
              >
                {busy ? <Loader2 className="animate-spin" /> : <ImageUp />}
                {config.image ? "更换图片" : "添加图片"}
              </Button>
            </div>
          </div>

          <div className="space-y-2">
            <div className="flex items-center justify-between text-[12px]">
              <span className="text-muted-foreground">可见度</span>
              <span className="font-mono text-muted-foreground">
                {config.opacity}%
              </span>
            </div>
            <Slider
              value={[config.opacity]}
              min={0}
              max={100}
              step={1}
              onValueChange={(value) =>
                setConfig((current) => ({
                  ...current,
                  opacity: value[0] ?? 0,
                }))
              }
            />
          </div>

          <div className="flex items-center justify-between rounded-lg border border-border bg-muted/40 px-3 py-2.5">
            <div>
              <div className="text-[13px]">仅首页显示</div>
              <p className="mt-0.5 text-[11px] text-muted-foreground">
                打开后壁纸只在首页、新会话页和未启动的画布/音坊显示；关闭后其他页面也显示。
              </p>
            </div>
            <Switch checked={homeOnly} onCheckedChange={setHomeOnly} />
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
          <span className="text-[11px] text-muted-foreground">
            来自@是古手梨花sama
          </span>
          <Button size="sm" className="ml-auto" disabled={busy} onClick={save}>
            {busy ? <Loader2 className="size-3.5 animate-spin" /> : null}
            保存
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
