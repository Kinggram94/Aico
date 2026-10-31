import type { ContextHistoryPoint } from "@/lib/context";

function formatTime(timestamp: number) {
  return new Date(timestamp).toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function ContextTrend({
  points,
  contextWindow,
}: {
  points: ContextHistoryPoint[];
  contextWindow: number;
}) {
  if (!points.length) {
    return (
      <p className="rounded-lg border border-dashed border-border/70 bg-card/30 px-3 py-6 text-center text-[10.5px] text-muted-foreground">
        完成一次回复后，这里会显示逐请求的上下文变化。
      </p>
    );
  }

  const max = Math.max(
    ...points.map((point) => Math.max(point.promptTokens + point.completionTokens, 1)),
    1,
  );
  const maxPressure = Math.max(...points.map((point) => point.pressure));
  const last = points[points.length - 1];

  return (
    <div>
      <div className="flex h-28 items-end gap-1 rounded-lg border border-border/60 bg-card/30 px-2 py-2">
        {points.map((point) => {
          const total = Math.max(point.promptTokens + point.completionTokens, 1);
          const promptShare = point.promptTokens / total;
          const outputShare = 1 - promptShare;
          const height = Math.max(3, (total / max) * 100);
          const title = [
            formatTime(point.createdAt),
            `输入 ${point.promptTokens.toLocaleString()}`,
            `输出 ${point.completionTokens.toLocaleString()}`,
            point.cachedTokens > 0
              ? `缓存 ${point.cachedTokens.toLocaleString()}`
              : null,
            `上下文 ${point.pressure.toFixed(1)}%`,
            point.durationMs ? `耗时 ${(point.durationMs / 1000).toFixed(1)}s` : null,
          ]
            .filter(Boolean)
            .join(" · ");
          return (
            <div
              key={point.id}
              className="flex h-full min-w-0 flex-1 items-end justify-center"
              title={title}
            >
              <div
                className="flex w-full max-w-[22px] flex-col justify-end overflow-hidden rounded-t-[3px]"
                style={{ height: `${height}%` }}
              >
                {outputShare > 0 ? (
                  <div
                    className="w-full bg-foreground/30"
                    style={{ height: `${outputShare * 100}%` }}
                  />
                ) : null}
                <div
                  className="w-full bg-foreground/65"
                  style={{ height: `${promptShare * 100}%` }}
                />
              </div>
            </div>
          );
        })}
      </div>
      <div className="mt-1 flex items-center justify-between gap-2 text-[9px] text-muted-foreground/60">
        <span>{formatTime(points[0].createdAt)}</span>
        <span>
          {points.length} 次请求 · 最高占用 {Math.round(maxPressure)}%
        </span>
        <span>{formatTime(last.createdAt)}</span>
      </div>
      <div className="mt-1 flex flex-wrap items-center gap-3 text-[9px] text-muted-foreground/60">
        <span className="inline-flex items-center gap-1">
          <span className="size-1.5 rounded-full bg-foreground/65" />
          输入
        </span>
        <span className="inline-flex items-center gap-1">
          <span className="size-1.5 rounded-full bg-foreground/30" />
          输出
        </span>
        <span>上下文窗口 {contextWindow.toLocaleString()}</span>
      </div>
    </div>
  );
}
