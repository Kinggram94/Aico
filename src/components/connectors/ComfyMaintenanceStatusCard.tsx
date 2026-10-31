import { AlertTriangle, Loader2, RotateCcw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { cn } from "@/lib/utils";
import type { ComfyMaintenanceStatus } from "@/types";

interface ComfyMaintenanceStatusCardProps {
  maintenance: ComfyMaintenanceStatus | null;
  busy: boolean;
  percent: number | null;
}

export function ComfyMaintenanceStatusCard({
  maintenance,
  busy,
  percent,
}: ComfyMaintenanceStatusCardProps) {
  if (!maintenance || maintenance.state === "idle") return null;
  return (
    <div
      className={cn(
        "mt-2 rounded-lg border px-3.5 py-3",
        maintenance.state === "error"
          ? "border-dangerborder bg-dangersoft"
          : "border-border bg-muted/40",
      )}
    >
      <div className="flex items-start gap-2">
        {maintenance.state === "error" ? (
          <AlertTriangle className="mt-0.5 size-3.5 shrink-0 text-destructive" />
        ) : busy ? (
          <Loader2 className="mt-0.5 size-3.5 shrink-0 animate-spin text-muted-foreground" />
        ) : (
          <RotateCcw className="mt-0.5 size-3.5 shrink-0 text-muted-foreground" />
        )}
        <div className="min-w-0 flex-1">
          <div
            className={cn(
              "text-[11px] leading-relaxed",
              maintenance.state === "error"
                ? "text-destructive"
                : "text-muted-foreground",
            )}
          >
            {maintenance.message}
          </div>
          {percent !== null && busy ? (
            <div className="mt-2 h-1 overflow-hidden rounded-full bg-muted">
              <div
                className="h-full rounded-full bg-foreground/70 transition-all"
                style={{ width: `${Math.max(4, percent)}%` }}
              />
            </div>
          ) : null}
        </div>
        {busy ? (
          <Button
            variant="ghost"
            size="sm"
            className="h-7 shrink-0 px-2 text-[11px]"
            onClick={() =>
              void api
                .comfyMaintenanceCancel()
                .catch((error) => notify.error("取消失败", error))
            }
          >
            取消
          </Button>
        ) : null}
      </div>
    </div>
  );
}
