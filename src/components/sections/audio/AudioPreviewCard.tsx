import { useEffect, useState } from "react";
import { FolderOpen, Loader2, Play, Square } from "lucide-react";
import { cn } from "@/lib/utils";
import type { AudioOutput } from "@/types";
import type { AudioPlayerMode } from "./useAudioPlayer";
import { AudioRecentList } from "./AudioRecentList";
import { audioBasename, formatAudioTime } from "./audioUi";

const BAR_COUNT = 56;

export function AudioPreviewCard({
  output,
  recent,
  generating,
  cancelling,
  playing,
  playingPath,
  playerMode,
  elapsed,
  duration,
  peaks,
  compareSourcePath,
  compareSourceDuration,
  onCancel,
  onPlayPath,
  onSeek,
  onReveal,
  onSelectRecent,
}: {
  output: AudioOutput | null;
  recent: AudioOutput[];
  generating: boolean;
  cancelling: boolean;
  playing: boolean;
  playingPath: string | null;
  playerMode: AudioPlayerMode;
  elapsed: number;
  duration: number;
  peaks: number[];
  compareSourcePath: string | null;
  compareSourceDuration: number;
  onCancel: () => void;
  onPlayPath: (path: string | null) => void;
  onSeek: (path: string | null, seconds: number) => void;
  onReveal: (path: string) => void;
  onSelectRecent: (output: AudioOutput) => void;
}) {
  const [side, setSide] = useState<"source" | "result">("result");
  useEffect(() => {
    setSide("result");
  }, [output?.outputPath, compareSourcePath]);

  const activePath =
    side === "source" ? compareSourcePath : (output?.outputPath ?? null);
  const activeDuration =
    side === "source" ? compareSourceDuration : (output?.durationSec ?? 0);
  const live = playerMode === "live";
  const total = live
    ? duration || activeDuration || output?.durationSec || 0
    : activeDuration || duration || output?.durationSec || 0;
  const currentElapsed = live || playingPath === activePath ? elapsed : 0;
  const progress = total > 0 ? Math.min(1, currentElapsed / total) : 0;
  const activePeaks = live || playingPath === activePath ? peaks : [];
  const bars = Array.from({ length: BAR_COUNT }, (_, index) => {
    const peak = activePeaks[index] ?? 0;
    return 6 + Math.min(1, peak * 1.5) * 34;
  });
  const label = output
    ? `${output.label} · ${formatAudioTime(output.durationSec)}`
    : generating
      ? "正在生成…"
      : "尚未生成";
  const fileTitle = output?.outputPath
    ? audioBasename(output.outputPath)
    : undefined;
  const boxLabel = side === "source" ? "原音" : label;
  const boxTitle = side === "source" && compareSourcePath
    ? audioBasename(compareSourcePath)
    : fileTitle;
  const compareVisible = Boolean(
    compareSourcePath && output && output.mode === "convert",
  );

  const chooseSide = (next: "source" | "result") => {
    setSide(next);
    const nextPath = next === "source" ? compareSourcePath : output?.outputPath;
    if (playing && nextPath && playingPath !== nextPath) onPlayPath(nextPath);
  };

  return (
    <div className="rounded-xl border border-border/70 bg-card/70 p-4">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-[12px] font-medium text-muted-foreground">试听</h3>
        <div className="flex items-center gap-1.5">
          {compareVisible ? (
            <div className="flex rounded-md border border-border/70 bg-muted/30 p-0.5">
              {(["source", "result"] as const).map((value) => (
                <button
                  key={value}
                  type="button"
                  onClick={() => chooseSide(value)}
                  className={
                    side === value
                      ? "h-6 rounded px-2 text-[10.5px] text-foreground shadow-sm bg-card"
                      : "h-6 rounded px-2 text-[10.5px] text-muted-foreground hover:text-foreground"
                  }
                >
                  {value === "source" ? "原音" : "结果"}
                </button>
              ))}
            </div>
          ) : null}
          <button
            type="button"
            title="打开作品文件夹"
            disabled={!output?.outputPath}
            className="flex size-7 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-muted/70 hover:text-foreground disabled:opacity-35"
            onClick={() => output?.outputPath && onReveal(output.outputPath)}
          >
            <FolderOpen className="size-3.5" strokeWidth={1.6} />
          </button>
        </div>
      </div>

      <div className="mt-3 flex items-center gap-3">
        <button
          type="button"
          disabled={!generating && !activePath}
          title={
            generating
              ? "停止生成"
              : playing && playingPath === activePath
                ? "停止播放"
                : "播放"
          }
          className="flex size-8 shrink-0 items-center justify-center rounded-full bg-foreground text-background transition-opacity hover:opacity-85 disabled:opacity-30"
          onClick={generating ? onCancel : () => onPlayPath(activePath)}
        >
          {generating ? (
            cancelling ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Square className="size-3.5" />
            )
          ) : playing && playingPath === activePath ? (
            <Square className="size-3.5" />
          ) : (
            <Play className="ml-0.5 size-3.5" />
          )}
        </button>
        <button
          type="button"
          disabled={!activePath || generating || total <= 0}
          title="点击定位"
          className="flex h-11 min-w-0 flex-1 items-center gap-[2px] overflow-hidden text-left disabled:cursor-default"
          onClick={(event) => {
            if (!activePath || total <= 0) return;
            const rect = event.currentTarget.getBoundingClientRect();
            const ratio = Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width));
            onSeek(activePath, ratio * total);
          }}
        >
          {bars.map((height, index) => (
            <span
              key={index}
              style={{ height }}
              className={cn(
                "block w-[3px] shrink-0 rounded-full",
                index / BAR_COUNT <= progress
                  ? "bg-foreground/75"
                  : "bg-muted-foreground/25",
              )}
            />
          ))}
        </button>
      </div>

      <div className="mt-1.5 flex justify-between pl-11 text-[10.5px] tabular-nums text-muted-foreground">
        <span>{formatAudioTime(currentElapsed)}</span>
        <span>{generating && !total ? "…" : formatAudioTime(total)}</span>
      </div>
      <div
        title={boxTitle}
        className="mt-2 truncate rounded-md bg-muted/40 px-2.5 py-1.5 font-mono text-[10.5px] text-muted-foreground"
      >
        {boxLabel}
      </div>

      <AudioRecentList
        recent={recent}
        generating={generating}
        onSelect={onSelectRecent}
      />
    </div>
  );
}
