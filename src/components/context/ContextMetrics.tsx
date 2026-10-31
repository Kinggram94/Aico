import type { ContextStats } from "@/lib/context";

function Metric({
  label,
  value,
  sub,
}: {
  label: string;
  value: string;
  sub?: string;
}) {
  return (
    <div className="rounded-lg border border-border/60 bg-card/40 px-2.5 py-2">
      <div className="text-[9.5px] text-muted-foreground">{label}</div>
      <div className="mt-0.5 font-mono text-[14px] tabular-nums">{value}</div>
      {sub ? (
        <div className="mt-0.5 truncate font-mono text-[9px] text-muted-foreground/60">
          {sub}
        </div>
      ) : null}
    </div>
  );
}

export function ContextMetrics({ stats }: { stats: ContextStats }) {
  return (
    <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
      <Metric
        label="上下文占用"
        value={`${stats.pressure.toFixed(1)}%`}
        sub={`${stats.contextTokens.toLocaleString()} / ${stats.contextWindow.toLocaleString()}`}
      />
      <Metric
        label="累计输入"
        value={stats.promptTokens.toLocaleString()}
        sub="计费口径（多步累加）"
      />
      <Metric
        label="输出"
        value={stats.completionTokens.toLocaleString()}
        sub="completion tokens"
      />
      <Metric
        label="缓存命中"
        value={stats.cachedTokens.toLocaleString()}
        sub={
          stats.cacheRate != null
            ? `${stats.cacheRate.toFixed(1)}%`
            : "供应商未返回"
        }
      />
      <Metric
        label="会话轮次"
        value={stats.turns.toLocaleString()}
        sub="助手回复数"
      />
      <Metric
        label="预估成本"
        value={
          stats.totalCost != null
            ? `${stats.currency}${stats.totalCost < 0.01 && stats.totalCost > 0 ? stats.totalCost.toFixed(4) : stats.totalCost.toFixed(2)}`
            : "—"
        }
        sub={stats.totalCost != null ? "按供应商单价累计" : "未配置单价"}
      />
      <Metric
        label="首字延迟"
        value={
          stats.firstTokenMs != null
            ? `${(stats.firstTokenMs / 1000).toFixed(2)}s`
            : "—"
        }
        sub="本轮运行"
      />
      <Metric
        label="生成速度"
        value={stats.speed != null ? `${Math.round(stats.speed)}` : "—"}
        sub="tok/s"
      />
      <Metric
        label="耗时"
        value={
          stats.elapsedMs != null
            ? `${(stats.elapsedMs / 1000).toFixed(1)}s`
            : "—"
        }
        sub={stats.steps ? `${stats.steps} 步工具` : undefined}
      />
      <Metric
        label="草稿"
        value={stats.draftTokens.toLocaleString()}
        sub={stats.estimated ? "已计入估算" : "尚未发送"}
      />
    </div>
  );
}
