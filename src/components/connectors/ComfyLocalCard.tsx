import {
  FolderOpen,
  Loader2,
  Monitor,
  Play,
  ScrollText,
  Square,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import type { ComfyLocalState, ComfyLocalStatus } from "@/types";
import { ComfyLogPanel } from "./ComfyLogPanel";

export type ComfyLocalAction = "pick" | "start" | "stop" | null;

const STATE_META: Record<
  ComfyLocalState,
  { label: string; dot: string; badge: string }
> = {
  stopped: {
    label: "未运行",
    dot: "bg-muted-foreground/50",
    badge: "bg-muted text-muted-foreground",
  },
  starting: {
    label: "启动中",
    dot: "animate-pulse bg-muted-foreground/70",
    badge: "bg-muted text-muted-foreground",
  },
  stopping: {
    label: "停止中",
    dot: "animate-pulse bg-muted-foreground/70",
    badge: "bg-muted text-muted-foreground",
  },
  running: {
    label: "运行中",
    dot: "bg-emerald-500",
    badge: "bg-emerald-500/10 text-emerald-600 dark:text-emerald-400",
  },
  error: {
    label: "异常",
    dot: "bg-destructive",
    badge: "bg-destructive/8 text-destructive",
  },
  external: {
    label: "外部运行",
    dot: "bg-muted-foreground/60",
    badge: "bg-muted text-muted-foreground",
  },
};

interface ComfyLocalCardProps {
  path: string;
  status: ComfyLocalStatus | null;
  action: ComfyLocalAction;
  logsOpen: boolean;
  onStart: () => void;
  onStop: () => void;
  onOpenFolder: () => void;
  onToggleLogs: () => void;
}

export function ComfyLocalCard({
  path,
  status,
  action,
  logsOpen,
  onStart,
  onStop,
  onOpenFolder,
  onToggleLogs,
}: ComfyLocalCardProps) {
  const state = status?.state ?? "stopped";
  const meta = STATE_META[state];
  const running = state === "running";
  const starting = state === "starting";
  const stopping = state === "stopping";
  const external = state === "external";
  const pathSet = Boolean(path.trim());
  const logs = status?.logs ?? [];

  return (
    <>
      <div className="settings-card p-5">
        <div className="flex items-start gap-3">
          <div className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-muted/60">
            <Monitor className="size-4 text-muted-foreground" strokeWidth={1.6} />
          </div>
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="text-[13.5px] font-medium">本地便携包</span>
              <span
                className={cn(
                  "inline-flex h-5 items-center gap-1.5 rounded-[5px] px-1.5 text-[10px] font-medium",
                  meta.badge,
                )}
              >
                <span className={cn("size-1.5 rounded-full", meta.dot)} />
                {meta.label}
              </span>
              {status?.pid ? (
                <span className="text-[11px] text-muted-foreground">
                  PID {status.pid}
                </span>
              ) : null}
              <span className="text-[11px] text-muted-foreground">
                端口 {status?.port ?? 8188}
              </span>
            </div>
            <div
              className="mt-1 truncate font-mono text-[11px] text-muted-foreground"
              title={path || status?.root || ""}
            >
              {path || "尚未选择文件夹"}
            </div>
          </div>
          <div className="flex shrink-0 items-center gap-1.5">
            {running || starting || stopping ? (
              <Button
                variant="outline"
                size="sm"
                className="h-8 px-2.5 text-xs [&_svg]:size-3.5"
                disabled={action === "stop" || stopping}
                onClick={onStop}
              >
                {action === "stop" ? (
                  <Loader2 className="animate-spin" />
                ) : (
                  <Square />
                )}
                停止
              </Button>
            ) : (
              <Button
                size="sm"
                className="h-8 px-2.5 text-xs [&_svg]:size-3.5"
                disabled={!pathSet || external || action === "start"}
                onClick={onStart}
              >
                {action === "start" ? (
                  <Loader2 className="animate-spin" />
                ) : (
                  <Play />
                )}
                启动
              </Button>
            )}
            <Button
              variant="ghost"
              size="iconSm"
              className="size-8 [&_svg]:size-3.5"
              title="打开便携包目录"
              disabled={!pathSet}
              onClick={onOpenFolder}
            >
              <FolderOpen />
            </Button>
            <Button
              variant="ghost"
              size="sm"
              className="h-8 px-2.5 text-xs [&_svg]:size-3.5"
              disabled={!logs.length}
              onClick={onToggleLogs}
            >
              <ScrollText /> 日志
            </Button>
          </div>
        </div>

        {logsOpen ? <ComfyLogPanel logs={logs} /> : null}
      </div>
    </>
  );
}
