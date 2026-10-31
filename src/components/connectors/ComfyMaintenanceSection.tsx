import { useEffect, useState } from "react";
import { Loader2, Wrench, RefreshCw, RotateCcw } from "lucide-react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import type {
  ComfyLocalStatus,
  ComfyMaintenanceStatus,
} from "@/types";
import { ComfyMaintenanceStatusCard } from "./ComfyMaintenanceStatusCard";
import { ComfyNodeManagerDialog } from "./ComfyNodeManagerDialog";

type PendingAction = "core" | "restart";

const ACTION_COPY: Record<
  PendingAction,
  { title: string; description: string; confirm: string }
> = {
  core: {
    title: "更新 ComfyUI 内核？",
    description:
      "需要先停止画布。将按所选通道（稳定版/开发版）通过 git 更新 ComfyUI 并安装 requirements.txt 依赖，可能覆盖 ComfyUI 目录的本地改动；完成后重启画布生效。",
    confirm: "开始更新",
  },
  restart: {
    title: "重启本地 ComfyUI？",
    description:
      "将重新启动本地 ComfyUI；若当前未运行则直接启动。正在生成的任务会被中断，画布会短暂断开。",
    confirm: "重启",
  },
};

interface ComfyMaintenanceSectionProps {
  status: ComfyLocalStatus | null;
  path: string;
  onRefresh: () => Promise<void> | void;
}

export function ComfyMaintenanceSection({
  status,
  path,
  onRefresh,
}: ComfyMaintenanceSectionProps) {
  const kernelChannel = useConfigStore(
    (state) => state.settings.comfyui.kernelChannel,
  );
  const updateSettings = useConfigStore((state) => state.updateSettings);
  const channel = kernelChannel === "dev" ? "dev" : "stable";
  const [maintenance, setMaintenance] =
    useState<ComfyMaintenanceStatus | null>(null);
  const [pending, setPending] = useState<PendingAction | null>(null);
  const [action, setAction] = useState<PendingAction | null>(null);
  const [nodeManagerOpen, setNodeManagerOpen] = useState(false);

  useEffect(() => {
    let cancelled = false;
    const tick = async () => {
      try {
        const next = await api.comfyMaintenanceStatus();
        if (!cancelled) setMaintenance(next);
      } catch {
        /* 页面离开或命令热更新时忽略 */
      }
    };
    void tick();
    const timer = setInterval(() => void tick(), 2500);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, []);

  const external = status?.state === "external";
  const busy =
    maintenance?.state === "starting" || maintenance?.state === "running";
  const working = busy || action !== null;
  const restartRequired = Boolean(maintenance?.restartRequired);
  const pathSet = Boolean(path.trim());
  const activeCanvas =
    status?.state === "running" ||
    status?.state === "starting" ||
    status?.state === "stopping" ||
    status?.state === "external";
  const nodesEditable = pathSet && !activeCanvas;
  const percent =
    maintenance && maintenance.total > 0
      ? Math.min(100, Math.round((maintenance.done / maintenance.total) * 100))
      : null;

  const run = async (kind: PendingAction) => {
    setPending(null);
    setAction(kind);
    try {
      if (kind === "restart") {
        await api.comfyLocalRestart();
        await onRefresh();
        setMaintenance(await api.comfyMaintenanceStatus());
        notify.success("ComfyUI 正在重启");
      } else {
        const next = await api.comfyKernelUpdate(channel);
        setMaintenance(next);
        notify.success("内核更新任务已提交");
      }
    } catch (reason) {
      notify.error(
        kind === "restart" ? "重启 ComfyUI 失败" : "更新内核失败",
        reason,
      );
    } finally {
      setAction(null);
    }
  };

  const copy = pending ? ACTION_COPY[pending] : null;
  const hint = external
    ? "外部 ComfyUI 请在原环境维护。"
    : restartRequired
      ? "更新已完成，重启后生效。"
      : !pathSet
        ? "先选择便携包路径。"
        : "";

  return (
    <>
      <section className="settings-group">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="settings-group-title mb-0">更新与维护</h3>
            {hint ? (
              <p className="mt-1 text-[12px] text-muted-foreground">{hint}</p>
            ) : null}
          </div>
          {restartRequired ? (
            <Button
              size="sm"
              disabled={working}
              onClick={() => setPending("restart")}
            >
              {action === "restart" ? (
                <Loader2 className="animate-spin" />
              ) : (
                <RotateCcw />
              )}
              重启 ComfyUI
            </Button>
          ) : null}
        </div>

        <div className="settings-card mt-2 divide-y divide-divider">
          <div className="settings-row">
            <div className="text-[14px] leading-snug">ComfyUI 内核</div>
            <div className="flex items-center gap-1.5">
              <select
                value={channel}
                onChange={(event) =>
                  updateSettings({
                    comfyui: {
                      kernelChannel: event.target.value as "stable" | "dev",
                    },
                  })
                }
                disabled={!pathSet || working}
                className="settings-select h-8 w-[104px] text-[12px]"
              >
                <option value="stable">稳定版</option>
                <option value="dev">开发版</option>
              </select>
              <Button
                variant="outline"
                size="sm"
                className="h-8 px-2.5 text-xs [&_svg]:size-3.5"
                disabled={!nodesEditable || working}
                title={
                  !pathSet
                    ? "先选择便携包路径"
                    : !nodesEditable
                      ? "请先停止画布"
                      : undefined
                }
                onClick={() => setPending("core")}
              >
                {action === "core" ? (
                  <Loader2 className="animate-spin" />
                ) : (
                  <RefreshCw />
                )}
                更新内核
              </Button>
            </div>
          </div>
          <div className="settings-row">
            <div className="text-[14px] leading-snug">节点管理</div>
            <Button
              variant="outline"
              size="sm"
              className="h-8 px-2.5 text-xs [&_svg]:size-3.5"
              disabled={!nodesEditable || working}
              title={
                !pathSet
                  ? "先选择便携包路径"
                  : !nodesEditable
                    ? "请先停止画布"
                    : undefined
              }
              onClick={() => setNodeManagerOpen(true)}
            >
              <Wrench />
              管理
            </Button>
          </div>
          <div className="settings-row">
            <div className="text-[14px] leading-snug">重启 ComfyUI</div>
            <Button
              variant="outline"
              size="sm"
              className="h-8 px-2.5 text-xs [&_svg]:size-3.5"
              disabled={!pathSet || working}
              onClick={() => setPending("restart")}
            >
              {action === "restart" ? (
                <Loader2 className="animate-spin" />
              ) : (
                <RotateCcw />
              )}
              重启
            </Button>
          </div>
        </div>

        <ComfyMaintenanceStatusCard
          maintenance={maintenance}
          busy={busy}
          percent={percent}
        />
      </section>

      <AlertDialog
        open={pending !== null}
        onOpenChange={(open) => {
          if (!open) setPending(null);
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{copy?.title}</AlertDialogTitle>
            <AlertDialogDescription>{copy?.description}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction
              disabled={
                working
                || !pathSet
                || (pending === "core" && !nodesEditable)
              }
              onClick={() => {
                if (pending) void run(pending);
              }}
            >
              {copy?.confirm}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <ComfyNodeManagerDialog
        open={nodeManagerOpen}
        onClose={() => setNodeManagerOpen(false)}
      />
    </>
  );
}
