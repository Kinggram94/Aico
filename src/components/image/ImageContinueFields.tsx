import { ImageOff, Loader2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import { assetUrl } from "@/lib/assets";
import {
  IMAGE_CONTINUE_MODES,
  type ImageContinueMode,
} from "@/lib/imageContinue";
import { cn } from "@/lib/utils";
import type { ImageContinueSource } from "@/stores/imageContinueStore";
import type { LocalWorkflow } from "@/types";

const KIND_LABELS: Record<string, string> = {
  image: "文生图",
  edit: "编辑",
  upscale: "放大",
};

interface ImageContinueFieldsProps {
  source: ImageContinueSource;
  mode: ImageContinueMode;
  onMode: (mode: ImageContinueMode) => void;
  candidates: LocalWorkflow[];
  loading: boolean;
  filename: string;
  onFilename: (value: string) => void;
  selected: LocalWorkflow | null;
  prompt: string;
  onPrompt: (value: string) => void;
  error: string | null;
  busy: boolean;
  onOpenSettings: () => void;
}

export function ImageContinueFields({
  source,
  mode,
  onMode,
  candidates,
  loading,
  filename,
  onFilename,
  selected,
  prompt,
  onPrompt,
  error,
  busy,
  onOpenSettings,
}: ImageContinueFieldsProps) {
  const thumbnail = assetUrl(source.thumbPath || source.path);
  const activeMode = IMAGE_CONTINUE_MODES.find((item) => item.value === mode);

  return (
    <div className="space-y-4 px-6 py-4">
      <div className="flex gap-3">
        <div className="size-20 shrink-0 overflow-hidden rounded-lg border border-border/70 bg-muted/40">
          {thumbnail ? (
            <img src={thumbnail} alt={source.name} className="size-full object-cover" />
          ) : (
            <span className="flex size-full items-center justify-center text-muted-foreground">
              <ImageOff className="size-4" />
            </span>
          )}
        </div>
        <div className="flex min-w-0 flex-1 flex-wrap content-start gap-1.5">
          {IMAGE_CONTINUE_MODES.map((item) => (
            <button
              key={item.value}
              type="button"
              title={item.hint}
              disabled={busy}
              onClick={() => onMode(item.value)}
              className={cn(
                "rounded-md px-2.5 py-1.5 text-[11px] transition-colors",
                mode === item.value
                  ? "bg-foreground text-background"
                  : "bg-muted/45 text-muted-foreground hover:text-foreground",
              )}
            >
              {item.label}
            </button>
          ))}
          <p className="mt-1 w-full text-[10px] leading-relaxed text-muted-foreground/70">
            {activeMode?.hint}
          </p>
        </div>
      </div>

      <div>
        <div className="mb-1.5 flex items-center justify-between gap-2">
          <span className="text-[11px] font-medium">工作流</span>
          {selected ? (
            <span className="truncate font-mono text-[9.5px] text-muted-foreground/60">
              {selected.filename}
            </span>
          ) : null}
        </div>
        {loading ? (
          <div className="flex items-center gap-2 text-[11px] text-muted-foreground">
            <Loader2 className="size-3.5 animate-spin" /> 正在扫描本地工作流…
          </div>
        ) : candidates.length ? (
          <select
            value={filename}
            disabled={busy}
            onChange={(event) => onFilename(event.target.value)}
            className="settings-select h-9 w-full text-[12px]"
          >
            {candidates.map((workflow) => (
              <option key={workflow.filename} value={workflow.filename}>
                {workflow.name} · {KIND_LABELS[workflow.kind] ?? workflow.kind}
              </option>
            ))}
          </select>
        ) : (
          <div className="rounded-lg border border-dashed border-border/70 px-3 py-2.5 text-[10.5px] leading-relaxed text-muted-foreground">
            没有可运行的{activeMode?.label}工作流。请先在「设置 → 画布 → 默认工作流」指定。
            <Button
              size="sm"
              variant="ghost"
              className="ml-1 h-6 px-1.5 text-[10px]"
              onClick={onOpenSettings}
            >
              去设置
            </Button>
          </div>
        )}
      </div>

      <div>
        <div className="mb-1.5 text-[11px] font-medium">提示词</div>
        <Textarea
          rows={4}
          value={prompt}
          disabled={busy}
          onChange={(event) => onPrompt(event.target.value)}
          placeholder={
            mode === "edit"
              ? "描述要改什么，例如：把背景换成雪天，保持人物不变"
              : mode === "upscale"
                ? "放大/修复通常不需要提示词，可留空"
                : "沿用原提示词，也可以补充改动要求"
          }
          className="text-[12px] leading-relaxed"
        />
      </div>

      {error && selected ? (
        <p className="text-[10.5px] leading-relaxed text-destructive/85">{error}</p>
      ) : mode === "edit" && !prompt.trim() ? (
        <p className="text-[10.5px] leading-relaxed text-muted-foreground">
          编辑模式先描述要改什么，再开始生成。
        </p>
      ) : null}
    </div>
  );
}
