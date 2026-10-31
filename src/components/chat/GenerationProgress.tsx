import { useEffect, useState } from "react";
import { Check, CircleStop, Loader2, X } from "lucide-react";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { formatDuration } from "@/lib/utils";
import type { GenerationState } from "@/types";

const PHASE_LABEL: Record<GenerationState["phase"], string> = {
  queued: "已提交 ComfyUI",
  running: "ComfyUI 正在生成",
  done: "生成完成",
  cancelled: "生成已取消",
  error: "生成失败",
};

export function GenerationProgress({
  generation,
}: {
  generation: GenerationState;
}) {
  const active =
    generation.phase === "queued" || generation.phase === "running";
  const [now, setNow] = useState(Date.now());
  const [cancelling, setCancelling] = useState(false);

  useEffect(() => {
    if (!active) return;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [active]);

  const cancel = async () => {
    if (!generation.promptId || cancelling) return;
    setCancelling(true);
    try {
      const message = await api.comfyCancelGeneration(generation.promptId);
      notify.info("取消队列任务", message);
    } catch (error) {
      notify.error("取消失败", error);
    } finally {
      setCancelling(false);
    }
  };

  const elapsed = active
    ? Math.max(generation.elapsedMs ?? 0, now - generation.startedAt)
    : generation.elapsedMs ?? 0;
  const detail = [
    generation.queuePosition != null
      ? `队列剩余 ${generation.queuePosition}`
      : null,
    elapsed > 0 ? formatDuration(elapsed) : null,
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <div className="mb-3 flex items-center gap-2.5 rounded-[10px] border border-border/60 bg-muted/20 px-3 py-2">
      <span className="flex size-5 shrink-0 items-center justify-center">
        {generation.phase === "running" || generation.phase === "queued" ? (
          <Loader2 className="size-3.5 animate-spin text-muted-foreground" />
        ) : generation.phase === "done" ? (
          <Check className="size-3.5 text-emerald-500" />
        ) : generation.phase === "cancelled" ? (
          <CircleStop className="size-3.5 text-muted-foreground" />
        ) : (
          <X className="size-3.5 text-destructive" />
        )}
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2 text-[11.5px]">
          <span className="font-medium text-foreground">
            {PHASE_LABEL[generation.phase]}
          </span>
          {detail ? (
            <span className="text-muted-foreground">{detail}</span>
          ) : null}
        </div>
        {generation.promptId ? (
          <div className="truncate font-mono text-[10px] text-muted-foreground/60">
            prompt {generation.promptId.slice(0, 8)}
          </div>
        ) : null}
      </div>
      {active && generation.promptId ? (
        <button
          type="button"
          onClick={() => void cancel()}
          disabled={cancelling}
          className="flex h-7 shrink-0 items-center gap-1.5 rounded-md border border-border/70 px-2 text-[11px] text-muted-foreground transition-colors hover:border-destructive/40 hover:text-destructive disabled:opacity-50"
          title="取消这个队列任务（不影响当前对话）"
        >
          {cancelling ? (
            <Loader2 className="size-3 animate-spin" />
          ) : (
            <CircleStop className="size-3" />
          )}
          取消任务
        </button>
      ) : null}
    </div>
  );
}
