import { useEffect, useRef, useState } from "react";
import { Activity } from "lucide-react";
import { api } from "@/lib/api";
import type { LlmServerStatus } from "@/types";
import { toTurn, type TurnRecord } from "./inference";

function MetricCard({ label, value, unit }: { label: string; value: string; unit?: string }) {
  return (
    <div className="rounded-xl border border-border/70 bg-card/60 px-4 py-3">
      <div className="text-[10.5px] text-muted-foreground">{label}</div>
      <div className="mt-1 text-[16px] font-medium">
        {value}
        {unit ? <span className="ml-1 text-[10.5px] text-muted-foreground">{unit}</span> : null}
      </div>
    </div>
  );
}

export function LlmPerf({ status }: { status: LlmServerStatus | null }) {
  const [turns, setTurns] = useState<TurnRecord[]>([]);
  const [live, setLive] = useState<TurnRecord | null>(null);
  const busy = useRef(false);

  useEffect(() => {
    if (!status?.running || !status.port) {
      setLive(null);
      return;
    }
    const poll = async () => {
      if (busy.current) return;
      busy.current = true;
      try {
        const response = await fetch(`http://127.0.0.1:${status.port}/slots`, {
          signal: AbortSignal.timeout(1500),
        });
        if (response.ok) {
          const data = await response.json();
          const slots = Array.isArray(data)
            ? data
            : Array.isArray(data?.value)
              ? data.value
              : [];
          const slot = slots.find((item: Record<string, unknown>) => item.is_processing) ?? slots[0];
          if (slot) {
            const turn = toTurn(slot, 0);
            if (turn) setLive(turn);
          }
        }
      } catch {
        /* llama.cpp 无 /slots 或未就绪：忽略 */
      }
      try {
        const records = await api.llmReadRequestLog();
        const parsed = records
          .filter((item): item is Record<string, unknown> => Boolean(item) && typeof item === "object")
          .map((item, index) => toTurn(item, index))
          .filter((item): item is TurnRecord => item !== null);
        if (parsed.length > 0) setTurns((prev) => [...prev, ...parsed].slice(-50));
      } catch {
        /* 忽略 */
      } finally {
        busy.current = false;
      }
    };
    void poll();
    const timer = window.setInterval(poll, 5000);
    return () => window.clearInterval(timer);
  }, [status?.running, status?.port]);

  const latest = live ?? turns[turns.length - 1] ?? null;

  if (!status?.running) {
    return (
      <div className="flex h-full items-center justify-center px-8 text-center text-[12px] text-muted-foreground">
        服务未启动。启动本地模型后，这里会实时收集 Decode / Prefill 吞吐、TTFT 与 KV 命中指标。
      </div>
    );
  }

  if (!latest) {
    return (
      <div className="flex h-full items-center justify-center px-8 text-center text-[12px] text-muted-foreground">
        服务已就绪，等待下发推理请求以收集性能指标。
      </div>
    );
  }

  return (
    <div className="h-full overflow-y-auto px-4 py-4">
      <div className="grid gap-3 sm:grid-cols-4">
        <MetricCard
          label="Decode 吞吐"
          value={latest.decodeTps != null ? latest.decodeTps.toFixed(1) : "—"}
          unit="tok/s"
        />
        <MetricCard
          label="Prefill 吞吐"
          value={latest.prefillTps != null ? latest.prefillTps.toFixed(1) : "—"}
          unit="tok/s"
        />
        <MetricCard
          label="首字延迟 TTFT"
          value={latest.ttftMs != null ? `${Math.round(latest.ttftMs)}` : "—"}
          unit={latest.ttftMs != null ? "ms" : undefined}
        />
        <MetricCard
          label="KV 缓存命中"
          value={
            latest.cachedTokens != null && latest.prefillTokens
              ? `${Math.round((latest.cachedTokens / latest.prefillTokens) * 100)}%`
              : "—"
          }
        />
      </div>
      {turns.length > 0 ? (
        <div className="mt-4">
          <div className="mb-2 flex items-center gap-1.5 text-[11px] text-muted-foreground">
            <Activity className="size-3" strokeWidth={1.6} /> 逐轮明细（最近 {turns.length} 轮）
          </div>
          <div className="overflow-hidden rounded-xl border border-border/70">
            <table className="w-full text-[11px]">
              <thead>
                <tr className="border-b border-border/70 bg-muted/40 text-left text-muted-foreground">
                  <th className="px-3 py-1.5 font-medium">时间</th>
                  <th className="px-3 py-1.5 font-medium">Prefill</th>
                  <th className="px-3 py-1.5 font-medium">Decode</th>
                  <th className="px-3 py-1.5 font-medium">Tokens</th>
                  <th className="px-3 py-1.5 font-medium">TTFT</th>
                </tr>
              </thead>
              <tbody className="font-mono">
                {[...turns].reverse().map((turn) => (
                  <tr key={`${turn.id}-${turn.time}`} className="border-b border-border/40 last:border-b-0">
                    <td className="px-3 py-1.5">{turn.time}</td>
                    <td className="px-3 py-1.5">
                      {turn.prefillTps != null ? `${turn.prefillTps.toFixed(1)} tok/s` : "—"}
                    </td>
                    <td className="px-3 py-1.5">
                      {turn.decodeTps != null ? `${turn.decodeTps.toFixed(1)} tok/s` : "—"}
                    </td>
                    <td className="px-3 py-1.5">
                      {turn.decodeTokens ?? turn.prefillTokens ?? "—"}
                    </td>
                    <td className="px-3 py-1.5">
                      {turn.ttftMs != null ? `${Math.round(turn.ttftMs)} ms` : "—"}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      ) : null}
    </div>
  );
}
