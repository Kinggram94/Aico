import { cn } from "@/lib/utils";

export const MODEL_COLORS = [
  "bg-sky-400/70",
  "bg-violet-400/60",
  "bg-emerald-400/70",
  "bg-amber-400/70",
  "bg-rose-400/60",
  "bg-teal-400/70",
];

export interface DayBucket {
  day: string;
  total: number;
  byModel: Record<string, number>;
}

function compactTokens(value: number): string {
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(2)}M`;
  if (value >= 1_000) return `${(value / 1_000).toFixed(1)}K`;
  return String(value);
}

/** 按天堆叠柱图：每个柱内按模型分段着色，悬停显示当天总量。 */
export function UsageDailyChart({ buckets }: { buckets: DayBucket[] }) {
  if (buckets.length === 0) {
    return (
      <p className="mt-2.5 rounded-lg border border-dashed border-border px-4 py-8 text-center text-[12px] text-muted-foreground">
        这个时间范围还没有用量记录。
      </p>
    );
  }
  const maxDay = Math.max(1, ...buckets.map((item) => item.total));
  const labelStep = Math.ceil(buckets.length / 10);
  return (
    <div className="mt-2.5 flex h-40 items-end gap-1 rounded-lg border border-border bg-card px-3.5 py-3">
      {buckets.map((bucket, bucketIndex) => (
        <div
          key={bucket.day}
          className="group relative mx-auto flex h-full max-w-[42px] min-w-0 flex-1 flex-col justify-end"
          title={`${bucket.day} · ${compactTokens(bucket.total)} tokens`}
        >
          <div className="flex h-full flex-col justify-end gap-px">
            {Object.entries(bucket.byModel)
              .sort((a, b) => b[1] - a[1])
              .map(([model, value], index) => (
                <div
                  key={model}
                  className={cn("w-full rounded-[2px]", MODEL_COLORS[index % MODEL_COLORS.length])}
                  style={{ height: `${Math.max(1.5, (value / maxDay) * 100)}%` }}
                />
              ))}
          </div>
          <div className="mt-1 h-3 truncate text-center text-[10px] leading-none text-muted-foreground">
            {bucketIndex % labelStep === 0 ? bucket.day.slice(5) : ""}
          </div>
        </div>
      ))}
    </div>
  );
}
