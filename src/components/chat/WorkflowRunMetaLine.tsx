import { Copy, RotateCcw } from "lucide-react";
import { notify } from "@/lib/toast";
import type { WorkflowRunMeta } from "@/types";

export function WorkflowRunMetaLine({
  run,
  onRetry,
}: {
  run: WorkflowRunMeta;
  onRetry?: () => void;
}) {
  const seed = typeof run.seed === "number" ? run.seed : null;
  const label = run.name || run.filename;
  return (
    <div className="mt-2 flex flex-wrap items-center gap-1.5 text-[10px] text-muted-foreground/65">
      <span className="max-w-[280px] truncate rounded bg-muted/45 px-1.5 py-0.5">
        {label}
      </span>
      {seed !== null ? (
        <button
          type="button"
          title="复制种子"
          onClick={() =>
            void navigator.clipboard
              .writeText(String(seed))
              .then(() => notify.success("种子已复制"))
          }
          className="inline-flex items-center gap-1 rounded px-1 py-0.5 font-mono transition-colors hover:bg-muted/60 hover:text-foreground"
        >
          seed {seed} <Copy className="size-2.5" />
        </button>
      ) : null}
      {onRetry ? (
        <button
          type="button"
          title="沿用本张图的工作流与参数再跑一张"
          onClick={onRetry}
          className="inline-flex items-center gap-1 rounded px-1 py-0.5 transition-colors hover:bg-muted/60 hover:text-foreground"
        >
          <RotateCcw className="size-2.5" /> 同参数再跑
        </button>
      ) : null}
    </div>
  );
}
