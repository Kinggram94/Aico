import { Play } from "lucide-react";
import type { AudioOutput } from "@/types";
import { audioClock, formatAudioTime } from "./audioUi";

export function AudioRecentList({
  recent,
  generating,
  onSelect,
}: {
  recent: AudioOutput[];
  generating: boolean;
  onSelect: (output: AudioOutput) => void;
}) {
  return (
    <div className="mt-4 border-t border-divider pt-3">
      <div className="text-[12px] text-muted-foreground">最近生成</div>
      <div className="mt-1">
        {recent.length ? (
          recent.map((item) => (
            <button
              key={`${item.outputPath}-${item.createdAt}`}
              type="button"
              disabled={generating}
              onClick={() => onSelect(item)}
              className="flex h-7 w-full items-center gap-2 rounded-md px-1 text-left transition-colors hover:bg-muted/60 disabled:opacity-45"
            >
              <Play className="size-2.5 shrink-0 text-muted-foreground" />
              <span className="min-w-0 truncate text-[12px] text-foreground/85">
                {item.label}
              </span>
              <span className="ml-auto shrink-0 text-[10.5px] tabular-nums text-muted-foreground">
                {formatAudioTime(item.durationSec)}
              </span>
              <span className="w-10 shrink-0 text-right text-[10.5px] tabular-nums text-muted-foreground">
                {audioClock(item.createdAt)}
              </span>
            </button>
          ))
        ) : (
          <div className="py-1.5 text-[11px] text-muted-foreground/80">
            本次会话还没有作品
          </div>
        )}
      </div>
    </div>
  );
}
