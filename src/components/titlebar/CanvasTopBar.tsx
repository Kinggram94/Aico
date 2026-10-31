import {
  AppWindow,
  Loader2,
  Play,
  Plug,
  Settings2,
  Square,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { cn } from "@/lib/utils";
import { useCanvasChromeStore } from "@/stores/canvasChromeStore";
import { useUIStore } from "@/stores/uiStore";
import type { ConnectorState } from "@/types";

const MCP_LABELS: Record<ConnectorState, string> = {
  stopped: "MCP 未连接",
  starting: "MCP 连接中",
  running: "MCP 已连接",
  error: "MCP 异常",
};

export function CanvasTopBar() {
  const running = useCanvasChromeStore((state) => state.running);
  const localState = useCanvasChromeStore((state) => state.localState);
  const mcpState = useCanvasChromeStore((state) => state.mcpState);
  const mcpTools = useCanvasChromeStore((state) => state.mcpTools);
  const busy = useCanvasChromeStore((state) => state.busy);
  const start = useCanvasChromeStore((state) => state.start);
  const stop = useCanvasChromeStore((state) => state.stop);
  const openSettings = useUIStore((state) => state.openSettings);
  const mcpRunning = mcpState === "running";
  const stopLabel = localState === "external" ? "断开画布" : "停止运行";
  const transitioning =
    busy || localState === "starting" || localState === "stopping";
  const statusTitle = `${MCP_LABELS[mcpState]}${
    mcpRunning && mcpTools > 0 ? ` · ${mcpTools} 工具` : ""
  }`;

  const openWindow = () => {
    void api
      .openComfyCanvas()
      .catch((reason) => notify.error("打开画布窗口失败", reason));
  };

  return (
    <div className="flex min-w-0 items-center gap-0.5 rounded-md bg-background/50 p-0.5 backdrop-blur-md">
      <span
        data-tauri-drag-region
        title={statusTitle}
        className="inline-flex h-7 items-center gap-1.5 px-1.5 text-muted-foreground"
      >
        <Plug className="size-3" strokeWidth={1.6} />
        <span
          className={cn(
            "size-1.5 rounded-full",
            mcpRunning
              ? "bg-emerald-500"
              : mcpState === "starting"
                ? "animate-pulse bg-muted-foreground/70"
                : mcpState === "error"
                  ? "bg-destructive"
                  : "bg-muted-foreground/40",
          )}
        />
      </span>
      <Button
        variant="ghost"
        size="iconSm"
        className="no-drag"
        title={running ? stopLabel : "启动画布"}
        disabled={transitioning || (running ? !stop : !start)}
        onClick={() => (running ? stop?.() : start?.())}
      >
        {transitioning ? (
          <Loader2 className="animate-spin" />
        ) : running ? (
          <Square />
        ) : (
          <Play />
        )}
      </Button>
      <Button
        variant="ghost"
        size="iconSm"
        className="no-drag"
        title="ComfyUI 设置"
        onClick={() => openSettings("comfyui")}
      >
        <Settings2 />
      </Button>
      <Button
        variant="ghost"
        size="iconSm"
        className="no-drag"
        title="独立窗口"
        disabled={!running}
        onClick={openWindow}
      >
        <AppWindow />
      </Button>
    </div>
  );
}
