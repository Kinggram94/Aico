import { useState } from "react";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { cn } from "@/lib/utils";
import { ContextDetailsDialog } from "./ContextDetailsDialog";
import { ContextPopover } from "./ContextPopover";
import { ContextRing } from "./ContextRing";
import { useContextSnapshot } from "./useContextSnapshot";

// 上下文面板为系统级常驻能力：组成、缓存、趋势、成本统计始终可用。
export function ContextPanel({
  draft = "",
  compact = false,
}: {
  draft?: string;
  compact?: boolean;
}) {
  const [popoverOpen, setPopoverOpen] = useState(false);
  const [detailsOpen, setDetailsOpen] = useState(false);
  const snapshot = useContextSnapshot(draft);

  // 新对话还没有产生任何消息/用量时不占位显示 0% 圆环。
  if (snapshot.messages.length === 0 && snapshot.stats.completionTokens === 0) {
    return null;
  }

  const pressure = snapshot.stats.pressure;
  const tone =
    pressure >= 90
      ? "text-destructive"
      : pressure >= 70
        ? "text-warning"
        : "text-accent";

  return (
    <>
      <Popover open={popoverOpen} onOpenChange={setPopoverOpen}>
        <PopoverTrigger asChild>
          <button
            type="button"
            className={cn(
              "flex items-center transition-colors duration-[180ms]",
              compact
                ? "composer-chip size-7 justify-center p-0"
                : "gap-1.5 rounded-md px-1 py-0.5 text-[10.5px] text-muted-foreground hover:bg-rowhover hover:text-foreground",
            )}
            title="上下文用量"
          >
            <ContextRing percent={pressure} className={cn("size-4", tone)} />
            {compact ? null : (
              <span className={cn("font-mono tabular-nums", pressure >= 70 && tone)}>
                {Math.round(pressure)}%
              </span>
            )}
            {!compact && snapshot.stats.cacheRate != null ? (
              <span className="hidden font-mono text-[9px] text-muted-foreground/70 sm:inline">
                缓存 {Math.round(snapshot.stats.cacheRate)}%
              </span>
            ) : null}
          </button>
        </PopoverTrigger>
        <PopoverContent align="start" className="w-[340px] p-3">
          <ContextPopover
            snapshot={snapshot}
            onOpenDetails={() => {
              setPopoverOpen(false);
              setDetailsOpen(true);
            }}
          />
        </PopoverContent>
      </Popover>
      <ContextDetailsDialog
        open={detailsOpen}
        onOpenChange={setDetailsOpen}
        snapshot={snapshot}
      />
    </>
  );
}
