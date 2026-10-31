import { cn } from "@/lib/utils";
import type { ContextSegment } from "@/lib/context";

export function ContextCompositionBar({
  segments,
  showLegend = false,
  maxItems,
  className,
}: {
  segments: ContextSegment[];
  showLegend?: boolean;
  maxItems?: number;
  className?: string;
}) {
  const total = segments.reduce((sum, item) => sum + item.tokens, 0);
  if (!total) {
    return (
      <p className="text-[10.5px] text-muted-foreground/70">
        暂无可估算的上下文内容
      </p>
    );
  }

  const visible = maxItems ? segments.slice(0, maxItems) : segments;
  const hidden = maxItems ? segments.slice(maxItems) : [];
  const hiddenTokens = hidden.reduce((sum, item) => sum + item.tokens, 0);

  return (
    <div className={className}>
      <div className="flex h-2 overflow-hidden rounded-full bg-muted">
        {segments.map((segment) => (
          <div
            key={segment.key}
            className={cn("h-full transition-all duration-300", segment.className)}
            style={{ width: `${(segment.tokens / total) * 100}%` }}
            title={`${segment.label} · ${segment.tokens.toLocaleString()} tokens`}
          />
        ))}
      </div>
      {showLegend ? (
        <div className="mt-2.5 space-y-1.5">
          {visible.map((segment) => (
            <div
              key={segment.key}
              className="flex items-center gap-2 text-[10.5px] text-muted-foreground"
            >
              <span className={cn("size-2 shrink-0 rounded-full", segment.className)} />
              <span className="min-w-0 flex-1 truncate">{segment.label}</span>
              <span className="font-mono tabular-nums text-foreground/70">
                {segment.tokens.toLocaleString()}
              </span>
              <span className="w-10 text-right font-mono tabular-nums text-muted-foreground/60">
                {Math.round((segment.tokens / total) * 100)}%
              </span>
            </div>
          ))}
          {hiddenTokens > 0 ? (
            <div className="flex items-center gap-2 text-[10.5px] text-muted-foreground">
              <span className="size-2 shrink-0 rounded-full bg-muted-foreground/30" />
              <span className="min-w-0 flex-1 truncate">其他</span>
              <span className="font-mono tabular-nums text-foreground/70">
                {hiddenTokens.toLocaleString()}
              </span>
              <span className="w-10 text-right font-mono tabular-nums text-muted-foreground/60">
                {Math.round((hiddenTokens / total) * 100)}%
              </span>
            </div>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
