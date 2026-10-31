import { AudioLines, Pencil, Play, Square, Star, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import type { AudioVoice } from "@/types";
import { formatAudioTime } from "./audioUi";

export function AudioVoiceRow({
  voice,
  isDefault,
  onUse,
  onSetDefault,
  onEdit,
  onDelete,
  previewing,
  onPreview,
}: {
  voice: AudioVoice;
  isDefault: boolean;
  onUse: () => void;
  onSetDefault: () => void;
  onEdit: () => void;
  onDelete: () => void;
  previewing: boolean;
  onPreview: () => void;
}) {
  const metadata = Object.entries(voice.metadata ?? {});
  return (
    <div className="flex items-center gap-3 border-t border-divider px-3.5 py-3 first:border-t-0">
      {voice.referencePath ? (
        <button
          type="button"
          title={previewing ? "停止试听参考" : "试听参考音频"}
          className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-muted/60 text-foreground/65 transition-colors hover:bg-muted hover:text-foreground"
          onClick={onPreview}
        >
          {previewing ? (
            <Square className="size-3.5" />
          ) : (
            <Play className="ml-0.5 size-3.5" />
          )}
        </button>
      ) : (
        <div className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-muted/60">
          <AudioLines className="size-4 text-foreground/65" strokeWidth={1.6} />
        </div>
      )}
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5">
          <span className="truncate text-[13px] font-medium">{voice.id}</span>
          <span
            className={
              voice.saved
                ? "rounded bg-emerald-500/10 px-1 py-px text-[9.5px] text-emerald-600 dark:text-emerald-400"
                : "rounded bg-muted px-1 py-px text-[9.5px] text-muted-foreground"
            }
          >
            {voice.saved ? "已保存" : "临时"}
          </span>
        </div>
        {voice.description ? (
          <div className="mt-0.5 truncate text-[11px] text-muted-foreground">
            {voice.description}
          </div>
        ) : null}
        {voice.refText ? (
          <div className="mt-0.5 truncate text-[10.5px] text-muted-foreground/80">
            台词：{voice.refText}
          </div>
        ) : null}
        {metadata.length ? (
          <div className="mt-0.5 truncate text-[10px] text-muted-foreground/70">
            {metadata.map(([key, value]) => `${key}: ${value}`).join(" · ")}
          </div>
        ) : null}
      </div>
      <span className="shrink-0 text-[11px] tabular-nums text-muted-foreground">
        {voice.seconds ? formatAudioTime(voice.seconds) : "—"}
      </span>
      <button
        type="button"
        title={isDefault ? "Aico 朗读音色" : "设为 Aico 朗读音色"}
        className="flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground"
        onClick={onSetDefault}
      >
        <Star
          className={cn("size-3.5", isDefault && "fill-amber-400 text-amber-500")}
        />
      </button>
      <Button
        variant="outline"
        size="sm"
        className="h-7 px-2 text-[11.5px]"
        onClick={onUse}
      >
        使用
      </Button>
      <button
        type="button"
        title="编辑描述"
        className="flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground"
        onClick={onEdit}
      >
        <Pencil className="size-3.5" />
      </button>
      <button
        type="button"
        title="删除音色"
        className="flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-destructive/10 hover:text-destructive"
        onClick={onDelete}
      >
        <Trash2 className="size-3.5" />
      </button>
    </div>
  );
}
