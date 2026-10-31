import { useEffect, useRef, useState } from "react";
import { Activity, Copy, Eraser, X } from "lucide-react";
import { notify } from "@/lib/toast";
import { useLlmStore } from "@/stores/llmStore";
import type { LlmLogPayload, LlmServerStatus } from "@/types";
import { LlmPerf } from "./LlmPerf";

function levelOf(payload: LlmLogPayload): "err" | "wrn" | "sys" | "out" {
  const line = payload.line.toLowerCase();
  if (payload.stream === "stderr" && (line.includes("error") || line.includes("err "))) return "err";
  if (payload.stream === "stderr" && (line.includes("warn") || line.includes("wrn"))) return "wrn";
  if (payload.stream === "system") return "sys";
  return "out";
}

const LEVEL_STYLE: Record<string, string> = {
  err: "text-red-500",
  wrn: "text-amber-500",
  sys: "text-sky-500",
  out: "text-foreground/85",
};

export function LlmLogDrawer({
  status,
  onClose,
  height,
  onResize,
}: {
  status: LlmServerStatus | null;
  onClose: () => void;
  height: number;
  onResize: (height: number) => void;
}) {
  const [tab, setTab] = useState<"logs" | "perf">("logs");
  const logs = useLlmStore((state) => state.logs);
  const clearLogs = useLlmStore((state) => state.clearLogs);
  const bottomRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (tab === "logs") bottomRef.current?.scrollIntoView({ block: "end" });
  }, [logs, tab]);

  const startResize = (event: React.MouseEvent) => {
    event.preventDefault();
    const startY = event.clientY;
    const startHeight = height;
    const onMove = (move: MouseEvent) => {
      const next = startHeight + (startY - move.clientY);
      onResize(Math.max(160, Math.min(window.innerHeight * 0.7, next)));
    };
    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  const copyAll = async () => {
    const text = logs
      .map((item) => `[${new Date(item.timestamp).toLocaleTimeString()}] ${item.line}`)
      .join("\n");
    try {
      await navigator.clipboard.writeText(text);
      notify.success("日志已复制");
    } catch {
      notify.error("复制失败");
    }
  };

  return (
    <div
      className="absolute inset-x-0 bottom-0 z-10 flex flex-col"
      style={{ height }}
    >
      <div
        onMouseDown={startResize}
        className="h-1.5 shrink-0 cursor-row-resize bg-transparent transition-colors hover:bg-foreground/10"
      />
      <div className="flex min-h-0 flex-1 flex-col border-t border-border/70 bg-background/95 backdrop-blur">
        <div className="flex h-11 shrink-0 items-center gap-2 px-4">
          <button
            type="button"
            onClick={() => setTab("logs")}
            className={`flex h-7 items-center gap-1.5 rounded-md px-2.5 text-[12px] ${
              tab === "logs" ? "bg-muted/70 text-foreground" : "text-muted-foreground hover:text-foreground"
            }`}
          >
            运行日志
          </button>
          <button
            type="button"
            onClick={() => setTab("perf")}
            className={`flex h-7 items-center gap-1.5 rounded-md px-2.5 text-[12px] ${
              tab === "perf" ? "bg-muted/70 text-foreground" : "text-muted-foreground hover:text-foreground"
            }`}
          >
            <Activity className="size-3.5" strokeWidth={1.6} /> 分析
          </button>
          {tab === "logs" ? (
            <>
              <button
                type="button"
                onClick={() => void copyAll()}
                className="flex h-7 items-center gap-1 rounded-md border border-border/70 px-2.5 text-[11.5px] text-foreground/80 hover:bg-muted/60"
              >
                <Copy className="size-3.5" strokeWidth={1.6} /> 复制
              </button>
              <button
                type="button"
                onClick={clearLogs}
                className="flex h-7 items-center gap-1 rounded-md border border-border/70 px-2.5 text-[11.5px] text-foreground/80 hover:bg-muted/60"
              >
                <Eraser className="size-3.5" strokeWidth={1.6} /> 清空
              </button>
            </>
          ) : null}
          <button
            type="button"
            onClick={onClose}
            className="ml-auto rounded p-1.5 text-muted-foreground hover:bg-muted/60 hover:text-foreground"
            title="收起"
          >
            <X className="size-4" strokeWidth={1.6} />
          </button>
        </div>
        {tab === "logs" ? (
          <div className="min-h-0 flex-1 overflow-y-auto px-4 pb-3 font-mono text-[11.5px] leading-relaxed">
            {logs.length === 0 ? (
              <p className="font-sans text-muted-foreground">
                启动服务后，引擎输出会实时显示在这里。
              </p>
            ) : (
              logs.map((item, index) => (
                <div key={`${item.timestamp}-${index}`} className={LEVEL_STYLE[levelOf(item)]}>
                  <span className="mr-2 text-muted-foreground/50">
                    {new Date(item.timestamp).toLocaleTimeString()}
                  </span>
                  {item.line}
                </div>
              ))
            )}
            <div ref={bottomRef} />
          </div>
        ) : (
          <div className="min-h-0 flex-1 overflow-hidden">
            <LlmPerf status={status} />
          </div>
        )}
      </div>
    </div>
  );
}
