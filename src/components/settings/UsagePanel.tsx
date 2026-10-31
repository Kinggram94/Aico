import { useCallback, useEffect, useMemo, useState } from "react";
import { Loader2 } from "lucide-react";
import { api } from "@/lib/api";
import { useConfigStore } from "@/stores/configStore";
import { compactCost, compactTokens, matchPricing } from "@/lib/usageDisplay";
import { cn } from "@/lib/utils";
import { costOf, type UsageStats } from "@/types/usage";
import {
  MODEL_COLORS,
  UsageDailyChart,
  type DayBucket,
} from "@/components/sections/UsageDailyChart";
import { PanelHeading } from "./SettingRow";

const RANGES = [7, 30, 90] as const;

export function UsagePanel() {
  const [days, setDays] = useState<number>(30);
  const [stats, setStats] = useState<UsageStats | null>(null);
  const [loaded, setLoaded] = useState(false);
  const providers = useConfigStore((state) => state.providers);

  const refresh = useCallback(async (range: number) => {
    try {
      setStats(await api.usageStats(range));
    } catch (error) {
      setStats(null);
      console.warn("usage stats failed", error);
    } finally {
      setLoaded(true);
    }
  }, []);

  useEffect(() => {
    setLoaded(false);
    void refresh(days);
  }, [days, refresh, providers.length]);

  const { buckets, byModel, totals } = useMemo(() => {
    const map = new Map<string, DayBucket>();
    const models = new Map<
      string,
      {
        input: number;
        cached: number;
        output: number;
        total: number;
        requests: number;
        providers: Set<string>;
      }
    >();
    const sum = { input: 0, cached: 0, output: 0, total: 0, requests: 0, cost: 0, priced: false };
    for (const row of stats?.daily ?? []) {
      const bucket = map.get(row.day) ?? { day: row.day, total: 0, byModel: {} };
      bucket.total += row.totalTokens;
      bucket.byModel[row.model || "未知模型"] =
        (bucket.byModel[row.model || "未知模型"] ?? 0) + row.totalTokens;
      map.set(row.day, bucket);
      const item = models.get(row.model) ?? {
        input: 0,
        cached: 0,
        output: 0,
        total: 0,
        requests: 0,
        providers: new Set<string>(),
      };
      if (row.providerId) item.providers.add(row.providerId);
      item.input += row.inputTokens;
      item.cached += row.cachedTokens;
      item.output += row.outputTokens;
      item.total += row.totalTokens;
      item.requests += row.requests;
      models.set(row.model, item);
      sum.input += row.inputTokens;
      sum.cached += row.cachedTokens;
      sum.output += row.outputTokens;
      sum.total += row.totalTokens;
      sum.requests += row.requests;
    }
    for (const [model, item] of models) {
      const providerId =
        item.providers.size === 1 ? [...item.providers][0] : undefined;
      const pricing = matchPricing(model, providerId);
      const cost = pricing ? costOf(item.input, item.cached, item.output, pricing) : null;
      if (cost != null) {
        sum.cost += cost;
        sum.priced = true;
      }
    }
    return {
      buckets: [...map.values()].sort((a, b) => a.day.localeCompare(b.day)),
      byModel: [...models.entries()].sort((a, b) => b[1].total - a[1].total),
      totals: sum,
    };
  }, [stats]);

  const MODEL_COLOR_COUNT = MODEL_COLORS.length;

  return (
    <div className="pb-2">
      <PanelHeading title="用量" />
      <div className="mb-5 mt-4 flex items-center gap-2">
        <div className="settings-segmented">
          {RANGES.map((range) => (
            <button
              key={range}
              type="button"
              data-active={days === range}
              onClick={() => setDays(range)}
              className="settings-segmented-item px-3"
            >
              最近 {range} 天
            </button>
          ))}
        </div>
        {!loaded ? <Loader2 className="size-3.5 animate-spin text-muted-foreground" /> : null}
      </div>

      <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
        {[
          { label: "总消耗", value: compactTokens(totals.total) },
          { label: "输入 / 输出", value: `${compactTokens(totals.input)} / ${compactTokens(totals.output)}` },
          { label: "缓存命中", value: totals.input > 0 ? `${((totals.cached / totals.input) * 100).toFixed(0)}%` : "—" },
          {
            label: "折算费用",
            value: totals.priced ? compactCost(totals.cost, providers[0]?.pricing?.currency ?? "¥") : "未定价",
          },
        ].map((card) => (
          <div
            key={card.label}
            className="flex h-[72px] flex-col justify-center rounded-lg border border-border bg-card px-3.5"
          >
            <div className="text-[11px] leading-none text-muted-foreground">{card.label}</div>
            <div
              className={cn(
                "mt-2 text-[16px] leading-none tabular-nums",
                card.value === "未定价" ? "text-muted-foreground" : "font-mono",
              )}
            >
              {card.value}
            </div>
          </div>
        ))}
      </div>

      <h2 className="settings-group-title mb-0 mt-6">按天消耗</h2>
      <UsageDailyChart buckets={buckets} />

      <h2 className="settings-group-title mb-0 mt-6">按模型</h2>
      <div className="mt-2.5 space-y-1.5">
        {byModel.length === 0 ? (
          <p className="text-[12px] text-muted-foreground">—</p>
        ) : (
          byModel.map(([model, item], index) => {
            const providerId =
              item.providers.size === 1 ? [...item.providers][0] : undefined;
            const pricing = matchPricing(model, providerId);
            const cost = pricing ? costOf(item.input, item.cached, item.output, pricing) : null;
            return (
              <div
                key={model}
                className="flex items-center gap-3 rounded-lg border border-border bg-card px-3.5 py-2.5 transition-colors duration-[180ms] hover:bg-rowhover"
              >
                <span className={cn("size-2.5 shrink-0 rounded-sm", MODEL_COLORS[index % MODEL_COLOR_COUNT])} />
                <span className="min-w-0 flex-1 truncate font-mono text-[12px]">{model || "未知模型"}</span>
                <span className="font-mono text-[11px] text-muted-foreground">{item.requests} 次</span>
                <span className="font-mono text-[11px] text-muted-foreground">
                  {compactTokens(item.input)} 入 / {compactTokens(item.output)} 出
                </span>
                <span className="w-20 text-right font-mono text-[12px] font-medium">
                  {cost != null ? compactCost(cost, pricing?.currency ?? "¥") : compactTokens(item.total)}
                </span>
              </div>
            );
          })
        )}
      </div>

      <h2 className="settings-group-title mb-0 mt-6">消耗最高的会话</h2>
      <div className="mt-2.5 space-y-1.5">
        {(stats?.conversations ?? []).length === 0 ? (
          <p className="text-[12px] text-muted-foreground">—</p>
        ) : (
          stats?.conversations.map((row) => (
            <div
              key={row.conversationId}
              className="flex items-center gap-3 rounded-lg border border-border bg-card px-3.5 py-2.5 transition-colors duration-[180ms] hover:bg-rowhover"
            >
              <span className="min-w-0 flex-1 truncate text-[12.5px]">{row.title || "未命名会话"}</span>
              <span className="font-mono text-[11px] text-muted-foreground">{row.requests} 次</span>
              <span className="w-20 text-right font-mono text-[12px] font-medium">
                {compactTokens(row.totalTokens)}
              </span>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
