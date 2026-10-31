import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import type { ContextSnapshot } from "@/lib/context";
import { ContextCompositionBar } from "./ContextCompositionBar";

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <p className="flex items-center justify-between gap-2">
      <span className="text-muted-foreground">{label}</span>
      <span className="font-mono tabular-nums text-foreground/75">{value}</span>
    </p>
  );
}

export function ContextPopover({
  snapshot,
  onOpenDetails,
}: {
  snapshot: ContextSnapshot;
  onOpenDetails: () => void;
}) {
  const stats = snapshot.stats;
  if (!snapshot.hasConversation) {
    return (
      <div>
        <div className="text-xs font-semibold">上下文用量</div>
        <p className="mt-2 text-[10.5px] leading-relaxed text-muted-foreground">
          打开一个对话后，这里会显示上下文组成、缓存命中、首字延迟和逐请求趋势。
        </p>
      </div>
    );
  }

  const tone =
    stats.pressure >= 90
      ? "text-destructive"
      : stats.pressure >= 70
        ? "text-warning"
        : "text-foreground";
  const barTone =
    stats.pressure >= 90
      ? "bg-destructive"
      : stats.pressure >= 70
        ? "bg-warning"
        : "bg-foreground/70";

  return (
    <div>
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <div className="text-xs font-semibold">上下文用量</div>
          <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
            {stats.providerName}
            {stats.model ? ` · ${stats.model}` : ""}
          </div>
        </div>
        <span className="shrink-0 rounded bg-muted px-1.5 py-0.5 text-[9px] text-muted-foreground">
          {stats.sourceLabel}
        </span>
      </div>

      <div className="mt-2 flex items-baseline justify-between gap-2">
        <span className={cn("font-mono text-xl tabular-nums", tone)}>
          {Math.round(stats.pressure)}%
        </span>
        <span className="font-mono text-[10px] tabular-nums text-muted-foreground">
          {stats.promptTokens.toLocaleString()} /{" "}
          {stats.contextWindow.toLocaleString()}
        </span>
      </div>
      <div className="mt-1 h-1.5 overflow-hidden rounded-full bg-muted">
        <div
          className={cn("h-full rounded-full transition-all duration-300", barTone)}
          style={{ width: `${Math.max(2, Math.min(100, stats.pressure))}%` }}
        />
      </div>

      <div className="mt-3">
        <div className="mb-1.5 text-[10px] font-medium text-muted-foreground">
          组成
        </div>
        <ContextCompositionBar
          segments={snapshot.segments}
          showLegend
          maxItems={4}
        />
      </div>

      <div className="mt-3 grid grid-cols-2 gap-x-4 gap-y-1.5 border-t border-border/60 pt-2.5 text-[10.5px]">
        <Stat label="输入" value={stats.promptTokens.toLocaleString()} />
        <Stat label="输出" value={stats.completionTokens.toLocaleString()} />
        <Stat
          label="缓存"
          value={
            stats.cachedTokens > 0
              ? `${stats.cachedTokens.toLocaleString()} · ${Math.round(stats.cacheRate ?? 0)}%`
              : "—"
          }
        />
        <Stat
          label="首字"
          value={
            stats.firstTokenMs != null
              ? `${(stats.firstTokenMs / 1000).toFixed(2)}s`
              : "—"
          }
        />
        <Stat
          label="速度"
          value={stats.speed != null ? `${Math.round(stats.speed)} tok/s` : "—"}
        />
        <Stat label="工具步数" value={String(stats.steps)} />
      </div>

      <div className="mt-3 flex items-end justify-between gap-3 border-t border-border/60 pt-2">
        <p className="text-[9.5px] leading-relaxed text-muted-foreground/60">
          {stats.estimated
            ? "当前为本地估算；完成回复后会使用供应商返回的实际用量。"
            : "用量来自模型接口返回；组成按实际输入量投影。"}
        </p>
        <Button
          variant="outline"
          size="sm"
          className="h-7 shrink-0 px-2 text-[10.5px]"
          onClick={onOpenDetails}
        >
          查看详情
        </Button>
      </div>
    </div>
  );
}
