import { useEffect, useState } from "react";
import { Clapperboard, Loader2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { api } from "@/lib/api";
import { errorText, notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import type { Asset, StoryboardMode } from "@/types";
import { cn } from "@/lib/utils";

const RATIOS = ["9:16", "16:9", "1:1", "3:4", "4:3"];
const SHOT_COUNTS = [
  { value: 0, label: "自动" },
  { value: 6, label: "6 镜" },
  { value: 9, label: "9 镜" },
  { value: 12, label: "12 镜" },
  { value: 15, label: "15 镜" },
];

interface StoryboardGenerateDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  script: Asset | null;
  onCreated: (asset: Asset) => void;
}

export function StoryboardGenerateDialog({
  open,
  onOpenChange,
  script,
  onCreated,
}: StoryboardGenerateDialogProps) {
  const settings = useConfigStore((state) => state.settings);
  const providers = useConfigStore((state) => state.providers);
  const provider =
    providers.find((item) => item.id === settings.chat.defaultProviderId) ??
    providers[0] ??
    null;
  const [style, setStyle] = useState("");
  const [ratio, setRatio] = useState("9:16");
  const [shotCount, setShotCount] = useState(0);
  const [mode, setMode] = useState<StoryboardMode>("image");
  const [notes, setNotes] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    setStyle("");
    setRatio("9:16");
    setShotCount(0);
    setMode("image");
    setNotes("");
    setBusy(false);
  }, [open, script?.id]);

  const submit = async () => {
    if (!script || busy || !provider) return;
    setBusy(true);
    try {
      const asset = await api.generateStoryboard({
        scriptId: script.id,
        style: style.trim(),
        aspectRatio: ratio,
        shotCount,
        mode,
        notes: notes.trim(),
      });
      notify.success("分镜已生成", "已保存到分镜资产");
      onCreated(asset);
      onOpenChange(false);
    } catch (error) {
      notify.error("生成分镜失败", errorText(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog
      open={open}
      onOpenChange={(value) => {
        if (!busy) onOpenChange(value);
      }}
    >
      <DialogContent className="max-w-lg">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2 text-[15px]">
            <Clapperboard className="size-4" /> 剧本转分镜
          </DialogTitle>
          <DialogDescription className="text-[11.5px]">
            {script ? `《${script.name}》会拆成可直接生成的镜头表，并保存到分镜资产。` : ""}
          </DialogDescription>
        </DialogHeader>
        <div className="space-y-4">
          <div>
            <div className="text-[10px] font-medium text-muted-foreground">生成方式</div>
            <div className="mt-1.5 flex gap-1 rounded-lg bg-muted/45 p-0.5">
              {(
                [
                  { value: "image" as const, label: "图片分镜" },
                  { value: "video" as const, label: "视频分镜" },
                ] as const
              ).map((item) => (
                <button
                  key={item.value}
                  type="button"
                  disabled={busy}
                  onClick={() => setMode(item.value)}
                  className={cn(
                    "flex-1 rounded-md px-2 py-1.5 text-[11px] transition-colors",
                    mode === item.value
                      ? "bg-background text-foreground shadow-sm"
                      : "text-muted-foreground hover:text-foreground",
                  )}
                >
                  {item.label}
                </button>
              ))}
            </div>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <div className="text-[10px] font-medium text-muted-foreground">画幅</div>
              <div className="mt-1.5 flex flex-wrap gap-1">
                {RATIOS.map((item) => (
                  <button
                    key={item}
                    type="button"
                    disabled={busy}
                    onClick={() => setRatio(item)}
                    className={cn(
                      "rounded-md border px-2 py-1 text-[10.5px] transition-colors",
                      ratio === item
                        ? "border-foreground/40 bg-foreground text-background"
                        : "border-border/70 text-muted-foreground hover:text-foreground",
                    )}
                  >
                    {item}
                  </button>
                ))}
              </div>
            </div>
            <div>
              <div className="text-[10px] font-medium text-muted-foreground">镜头数</div>
              <div className="mt-1.5 flex flex-wrap gap-1">
                {SHOT_COUNTS.map((item) => (
                  <button
                    key={item.value}
                    type="button"
                    disabled={busy}
                    onClick={() => setShotCount(item.value)}
                    className={cn(
                      "rounded-md border px-2 py-1 text-[10.5px] transition-colors",
                      shotCount === item.value
                        ? "border-foreground/40 bg-foreground text-background"
                        : "border-border/70 text-muted-foreground hover:text-foreground",
                    )}
                  >
                    {item.label}
                  </button>
                ))}
              </div>
            </div>
          </div>

          <div>
            <div className="text-[10px] font-medium text-muted-foreground">视觉风格</div>
            <Input
              value={style}
              disabled={busy}
              onChange={(event) => setStyle(event.target.value)}
              placeholder="例如：写实电影感、冷色雨夜、35mm 胶片"
              className="mt-1.5 h-8 text-[11.5px]"
              maxLength={200}
            />
          </div>

          <div>
            <div className="text-[10px] font-medium text-muted-foreground">补充要求</div>
            <Textarea
              value={notes}
              disabled={busy}
              onChange={(event) => setNotes(event.target.value)}
              placeholder="例如：保持主角红衣造型；不要出现现代建筑；重点写眼神特写"
              className="mt-1.5 min-h-20 text-[11.5px]"
              maxLength={1000}
            />
          </div>

          <div className="flex items-center justify-between rounded-lg border border-border/60 bg-muted/25 px-3 py-2 text-[10.5px] text-muted-foreground">
            <span className="min-w-0 truncate">
              {provider
                ? `模型：${provider.name} · ${provider.model}`
                : "还没有配置模型 Provider"}
            </span>
            <span className="shrink-0">{script ? `${script.content.length} 字` : ""}</span>
          </div>
        </div>
        <div className="flex justify-end gap-1.5">
          <Button
            variant="ghost"
            disabled={busy}
            onClick={() => onOpenChange(false)}
          >
            取消
          </Button>
          <Button
            disabled={busy || !script || !provider}
            onClick={() => void submit()}
          >
            {busy ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Clapperboard className="size-3.5" />
            )}
            {busy ? "正在拆分镜头…" : "生成分镜"}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
