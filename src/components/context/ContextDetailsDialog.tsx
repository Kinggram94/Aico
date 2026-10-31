import { Badge } from "@/components/ui/badge";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type { ContextSnapshot } from "@/lib/context";
import { ContextCompositionBar } from "./ContextCompositionBar";
import { ContextMetrics } from "./ContextMetrics";
import { ContextTrend } from "./ContextTrend";

function formatTime(timestamp: number) {
  return new Date(timestamp).toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function ContextDetailsDialog({
  open,
  onOpenChange,
  snapshot,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  snapshot: ContextSnapshot;
}) {
  const stats = snapshot.stats;
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[86vh] w-[min(820px,calc(100vw-2rem))] max-w-none overflow-y-auto">
        <DialogHeader>
          <DialogTitle>上下文详情</DialogTitle>
          <DialogDescription>
            {snapshot.title}
            {stats.providerName ? ` · ${stats.providerName}` : ""}
            {stats.model ? ` · ${stats.model}` : ""}
          </DialogDescription>
        </DialogHeader>

        {!snapshot.hasConversation ? (
          <p className="rounded-lg border border-dashed border-border/70 bg-card/30 px-4 py-8 text-center text-[11px] text-muted-foreground">
            打开一个对话后查看上下文组成和逐请求趋势。
          </p>
        ) : (
          <div className="space-y-5">
            <section>
              <div className="flex items-center justify-between gap-3">
                <h3 className="text-[12px] font-semibold">概览</h3>
                <Badge variant="secondary" className="px-1.5 py-0 text-[9px]">
                  {stats.sourceLabel}
                </Badge>
              </div>
              <div className="mt-2">
                <ContextMetrics stats={stats} />
              </div>
            </section>

            <section>
                <h3 className="text-[12px] font-semibold">上下文组成</h3>
                <p className="mt-0.5 text-[10px] text-muted-foreground/70">
                  窗口 {stats.contextWindow.toLocaleString()} · 预留输出上限{" "}
                  {stats.maxOutputTokens.toLocaleString()}
                </p>
                <ContextCompositionBar
                  segments={snapshot.segments}
                  showLegend
                  className="mt-2 rounded-lg border border-border/60 bg-card/30 px-3 py-2.5"
                />
              </section>

              <section>
                <h3 className="text-[12px] font-semibold">逐请求趋势</h3>
                <p className="mt-0.5 text-[10px] text-muted-foreground/70">
                  最近 {snapshot.history.length} 次请求的输入与输出；悬停查看明细。
                </p>
                <div className="mt-2">
                  <ContextTrend
                    points={snapshot.history}
                    contextWindow={stats.contextWindow}
                  />
                </div>
              </section>

            <section>
              <h3 className="text-[12px] font-semibold">最近消息</h3>
              <div className="mt-2 divide-y divide-border/50 rounded-lg border border-border/60 bg-card/30 px-3">
                {snapshot.messages.length ? (
                  snapshot.messages.map((row) => (
                    <div key={row.id} className="flex items-center gap-2 py-1.5">
                      <span className="w-8 shrink-0 rounded bg-muted px-1 py-0.5 text-center text-[9px] text-muted-foreground">
                        {row.label}
                      </span>
                      <span className="text-[9.5px] text-muted-foreground/60">
                        {formatTime(row.createdAt)}
                      </span>
                      {row.attachments ? (
                        <span className="text-[9px] text-muted-foreground/60">
                          附件 {row.attachments}
                        </span>
                      ) : null}
                      {row.tools ? (
                        <span className="text-[9px] text-muted-foreground/60">
                          工具 {row.tools}
                        </span>
                      ) : null}
                      <span
                        className="ml-auto font-mono text-[10px] tabular-nums text-muted-foreground"
                        title={
                          row.reasoningTokens
                            ? `含推理约 ${row.reasoningTokens.toLocaleString()} tokens`
                            : undefined
                        }
                      >
                        {row.tokens.toLocaleString()}
                      </span>
                    </div>
                  ))
                ) : (
                  <p className="py-4 text-center text-[10.5px] text-muted-foreground/60">
                    还没有可显示的消息
                  </p>
                )}
              </div>
            </section>

            <p className="border-t border-border/60 pt-3 text-[9.5px] leading-relaxed text-muted-foreground/60">
              有供应商实际用量时，组成按实际输入量投影；工具、技能注入等无法从前端精确拆分的部分归入“工具 / 技能 / 其他”。本地估算与实际上游计量可能存在差异。
            </p>
          </div>
        )}
      </DialogContent>
    </Dialog>
  );
}
