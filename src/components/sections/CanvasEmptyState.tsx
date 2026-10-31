import { Frame, Loader2, Play, Settings2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import type { ComfyLocalState } from "@/types";

export function CanvasEmptyState({
  state,
  detail,
  path,
  starting,
  onStart,
  onOpenSettings,
}: {
  state: ComfyLocalState;
  detail?: string;
  path: string;
  starting: boolean;
  onStart: () => void;
  onOpenSettings: () => void;
}) {
  const pathSet = Boolean(path.trim());
  const showStarting = state === "starting" || (starting && state !== "external");
  const showStopping = state === "stopping";
  const busy = showStarting || showStopping;
  const error = !busy && state === "error";
  const title = busy
    ? showStopping
      ? "正在停止画布"
      : "正在启动画布"
    : error
      ? "画布没有启动"
      : pathSet
        ? "把想法铺进画布"
        : "先连接 ComfyUI";
  const errorDetail = error
    ? detail || "ComfyUI 没有成功启动，请查看设置页的日志后重试。"
    : "";
  const actionLabel = busy
    ? showStopping
      ? "停止中…"
      : "启动中…"
    : pathSet
      ? error
        ? "重新启动"
        : "启动画布"
      : "打开 ComfyUI 设置";

  return (
    <div className="relative z-10 flex h-full items-center justify-center px-6 py-10">
      <div className="w-full max-w-[620px]">
        <div className="flex flex-col items-center text-center">
          <h2 className="text-[30px] font-medium leading-tight tracking-[-0.03em] text-foreground [text-shadow:0_1px_24px_rgb(var(--background)/0.45)]">
            {title}
          </h2>
          {errorDetail ? (
            <p className="mx-auto mt-2.5 max-w-[420px] text-[11.5px] leading-6 text-destructive">
              {errorDetail}
            </p>
          ) : null}
        </div>

        <div className="mt-8 rounded-[10px] border border-border/60 bg-card/65 p-3.5 shadow-soft backdrop-blur-2xl">
          <div className="flex flex-wrap items-center gap-3">
            <div className="flex size-10 shrink-0 items-center justify-center rounded-[10px] border border-border/60 bg-background/55">
              <Frame className="size-4.5 text-muted-foreground" strokeWidth={1.5} />
            </div>
            <div className="min-w-0 flex-1">
              <div className="text-[12.5px] font-medium text-foreground">
                本地 ComfyUI
              </div>
              <div
                className="mt-0.5 truncate font-mono text-[10px] text-muted-foreground"
                title={path || undefined}
              >
                {pathSet ? path : "尚未选择便携包路径"}
              </div>
            </div>
            <Button
              size="sm"
              className="h-8 shrink-0 px-3 text-[11px]"
              disabled={busy}
              onClick={pathSet ? onStart : onOpenSettings}
            >
              {busy ? (
                <Loader2 className="animate-spin" />
              ) : pathSet ? (
                <Play />
              ) : (
                <Settings2 />
              )}
              {actionLabel}
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}
