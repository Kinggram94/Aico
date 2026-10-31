import { useEffect, useRef } from "react";
import { Loader2 } from "lucide-react";
import { useComfyEmbeddedCanvas } from "@/hooks/useComfyEmbeddedCanvas";
import { cn } from "@/lib/utils";
import type { ComfyLocalStatus } from "@/types";
import { CanvasEmptyState } from "./CanvasEmptyState";

export function CanvasWorkspace({
  local,
  detached,
  path,
  starting,
  embeddedVisible,
  wallpaperActive,
  onStart,
  onOpenSettings,
}: {
  local: ComfyLocalStatus | null;
  detached: boolean;
  path: string;
  starting: boolean;
  embeddedVisible: boolean;
  wallpaperActive: boolean;
  onStart: () => void;
  onOpenSettings: () => void;
}) {
  const canvasRef = useRef<HTMLDivElement>(null);
  const lastStartedAt = useRef<number | null>(null);
  const { ready, reload } = useComfyEmbeddedCanvas(canvasRef, embeddedVisible);
  const state = detached ? "stopped" : (local?.state ?? "stopped");
  const running = state === "running" || state === "external";
  const showWallpaper = wallpaperActive && !running;

  useEffect(() => {
    if (!running) return;
    const startedAt = local?.startedAt ?? null;
    if (!startedAt) return;
    if (lastStartedAt.current !== null && lastStartedAt.current !== startedAt) {
      reload();
    }
    lastStartedAt.current = startedAt;
  }, [running, local?.startedAt, reload]);

  return (
    <div
      ref={canvasRef}
      className={cn(
        "relative min-h-0 min-w-0 flex-1",
        showWallpaper ? "canvas-wallpaper" : "canvas-idle",
      )}
    >
      {running ? (
        !ready ? (
          <div className="relative z-10 flex h-full items-center justify-center">
            <div className="flex items-center gap-2 rounded-full border border-border/60 bg-card/65 px-4 py-2 text-[11px] text-muted-foreground shadow-soft backdrop-blur-xl">
              <Loader2 className="size-3.5 animate-spin" />
              正在加载画布…
            </div>
          </div>
        ) : null
      ) : (
        <CanvasEmptyState
          state={state}
          detail={local?.detail}
          path={path}
          starting={starting}
          onStart={onStart}
          onOpenSettings={onOpenSettings}
        />
      )}
    </div>
  );
}
