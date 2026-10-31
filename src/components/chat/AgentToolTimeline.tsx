import { AlertCircle, Check, Loader2 } from "lucide-react";
import { formatDuration } from "@/lib/utils";
import type { ToolRun } from "@/types";

interface AgentToolTimelineProps {
  runs: ToolRun[];
  streaming?: boolean;
}

export function AgentToolTimeline({ runs, streaming }: AgentToolTimelineProps) {
  if (!runs.length) return null;
  const running = runs.some((item) => item.status === "running");

  return (
    <details
      open={streaming || running}
      className="mb-3 rounded-lg border border-border/60 bg-muted/20 px-3 py-2"
    >
      <summary className="flex cursor-pointer list-none items-center gap-2 text-[11.5px] text-muted-foreground [&::-webkit-details-marker]:hidden">
        <span className="font-medium text-foreground">执行过程</span>
        <span>{runs.length} 步</span>
        <span className="ml-auto text-[10.5px]">
          {streaming || running ? "进行中" : "已完成"}
        </span>
      </summary>
      <div className="mt-2 space-y-1.5">
        {runs.map((run) => (
          <div key={run.id} className="flex items-start gap-2 text-[11.5px]">
            <span className="mt-0.5 shrink-0">
              {run.status === "running" ? (
                <Loader2 className="size-3.5 animate-spin text-accent" />
              ) : run.status === "done" ? (
                <Check className="size-3.5 text-emerald-500" />
              ) : (
                <AlertCircle className="size-3.5 text-destructive" />
              )}
            </span>
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-2">
                <span className="font-medium text-foreground">{run.label}</span>
                {run.durationMs ? (
                  <span className="text-[10px] text-muted-foreground/60">
                    {formatDuration(run.durationMs)}
                  </span>
                ) : null}
              </div>
              {run.detail ? (
                <div className="truncate text-[10.5px] text-muted-foreground/70">
                  {run.detail}
                </div>
              ) : null}
            </div>
          </div>
        ))}
      </div>
    </details>
  );
}
