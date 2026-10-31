import { Play, Scissors, Square, Trash2 } from "lucide-react";
import type { AudioImportedReference } from "@/types";
import { formatAudioTime } from "./audioUi";

export function AudioWavRow({
  reference,
  disabled,
  playing,
  onPlay,
  onRemove,
  onTrim,
}: {
  reference: AudioImportedReference;
  disabled: boolean;
  playing: boolean;
  onPlay: () => void;
  onRemove: () => void;
  onTrim?: () => void;
}) {
  return (
    <div className="flex items-center gap-2 rounded-lg border border-border/70 bg-background/60 px-3 py-2">
      <div className="min-w-0 flex-1">
        <div className="truncate text-[12.5px]">{reference.name}</div>
        <div className="text-[10.5px] tabular-nums text-muted-foreground">
          {formatAudioTime(reference.durationSec)} · {reference.sampleRate} Hz
        </div>
      </div>
      <button
        type="button"
        disabled={disabled}
        title={playing ? "停止试听" : "试听"}
        className="flex size-7 items-center justify-center rounded-full border border-border text-foreground/75 hover:bg-muted"
        onClick={onPlay}
      >
        {playing ? <Square className="size-3" /> : <Play className="ml-0.5 size-3" />}
      </button>
      {onTrim ? (
        <button
          type="button"
          disabled={disabled}
          title="裁剪片段"
          className="flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground disabled:opacity-40"
          onClick={onTrim}
        >
          <Scissors className="size-3.5" />
        </button>
      ) : null}
      <button
        type="button"
        disabled={disabled}
        title="移除"
        className="flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground"
        onClick={onRemove}
      >
        <Trash2 className="size-3.5" />
      </button>
    </div>
  );
}
