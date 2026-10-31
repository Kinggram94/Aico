import { useCallback, useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import type {
  ComfyMaintenanceStatus,
  ComfyNodeView,
} from "@/types";
import { ComfyInstallNodeRow } from "./ComfyInstallNodeRow";
import { ComfyMaintenanceStatusCard } from "./ComfyMaintenanceStatusCard";
import { ComfyNodeManagerList } from "./ComfyNodeManagerList";
import { ComfyNodeUninstallDialog } from "./ComfyNodeUninstallDialog";
import { useComfyNodeUpdates } from "./useComfyNodeUpdates";

interface ComfyNodeManagerDialogProps {
  open: boolean;
  onClose: () => void;
}

export function ComfyNodeManagerDialog({
  open,
  onClose,
}: ComfyNodeManagerDialogProps) {
  const [nodes, setNodes] = useState<ComfyNodeView[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [gitUrl, setGitUrl] = useState("");
  const [installing, setInstalling] = useState(false);
  const [rowBusy, setRowBusy] = useState<string | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<ComfyNodeView | null>(null);
  const [maintenance, setMaintenance] =
    useState<ComfyMaintenanceStatus | null>(null);
  const wasBusy = useRef(false);
  const {
    updateIds,
    checking,
    check: checkUpdates,
    clear: clearUpdate,
  } = useComfyNodeUpdates(open);

  const refreshNodes = useCallback(async () => {
    setError(null);
    try {
      setNodes(await api.comfyNodesList());
    } catch (reason) {
      setError(String(reason));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (!open) return;
    setLoading(true);
    void refreshNodes();
    let cancelled = false;
    const tick = async () => {
      try {
        const next = await api.comfyMaintenanceStatus();
        if (cancelled) return;
        setMaintenance(next);
        const busy = next.state === "starting" || next.state === "running";
        if (busy) {
          wasBusy.current = true;
        } else if (wasBusy.current) {
          wasBusy.current = false;
          void refreshNodes();
        }
      } catch {
        /* 对话框关闭或命令热更新时忽略 */
      }
    };
    void tick();
    const timer = setInterval(() => void tick(), 2500);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [open, refreshNodes]);

  const taskBusy =
    installing ||
    maintenance?.state === "starting" ||
    maintenance?.state === "running";
  const working = taskBusy || rowBusy !== null || checking;
  const canCheckUpdates = nodes.some((node) => node.hasGit);

  const install = async () => {
    const url = gitUrl.trim();
    if (!url) return;
    setInstalling(true);
    try {
      const next = await api.comfyInstallNode(url);
      setMaintenance(next);
      wasBusy.current = next.state === "starting" || next.state === "running";
      setGitUrl("");
      notify.success("节点安装任务已提交");
    } catch (reason) {
      notify.error("安装节点失败", reason);
    } finally {
      setInstalling(false);
    }
  };

  const update = async (node: ComfyNodeView) => {
    setRowBusy(node.id);
    try {
      const next = await api.comfyNodeUpdate(node.id);
      setMaintenance(next);
      wasBusy.current = next.state === "starting" || next.state === "running";
      clearUpdate(node.id);
      notify.success("节点更新任务已提交");
    } catch (reason) {
      notify.error("更新节点失败", reason);
    } finally {
      setRowBusy(null);
    }
  };

  const toggle = async (node: ComfyNodeView) => {
    setRowBusy(node.id);
    try {
      setNodes(await api.comfyNodeSetEnabled(node.id, !node.enabled));
    } catch (reason) {
      notify.error(node.enabled ? "禁用节点失败" : "启用节点失败", reason);
    } finally {
      setRowBusy(null);
    }
  };

  const uninstall = async () => {
    if (!deleteTarget) return;
    setRowBusy(deleteTarget.id);
    try {
      setNodes(await api.comfyNodeUninstall(deleteTarget.id));
      setDeleteTarget(null);
      notify.success("节点已卸载");
    } catch (reason) {
      notify.error("卸载节点失败", reason);
    } finally {
      setRowBusy(null);
    }
  };

  return (
    <>
      <Dialog open={open} onOpenChange={(value) => !value && onClose()}>
        <DialogContent className="max-w-2xl">
          <DialogHeader>
            <DialogTitle className="text-[15px]">节点管理</DialogTitle>
          </DialogHeader>
          <ComfyInstallNodeRow
            disabled={working}
            gitUrl={gitUrl}
            installing={installing}
            checking={checking}
            canCheckUpdates={canCheckUpdates}
            onGitUrlChange={setGitUrl}
            onInstall={() => void install()}
            onCheckUpdates={() => void checkUpdates()}
          />
          <ComfyMaintenanceStatusCard
            maintenance={maintenance}
            busy={Boolean(taskBusy)}
            percent={null}
          />
          <ComfyNodeManagerList
            nodes={nodes}
            loading={loading}
            error={error}
            working={working}
            rowBusy={rowBusy}
            updateIds={updateIds}
            onUpdate={(node) => void update(node)}
            onToggle={(node) => void toggle(node)}
            onUninstall={setDeleteTarget}
          />
          <DialogFooter>
            <Button variant="outline" onClick={onClose}>
              关闭
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <ComfyNodeUninstallDialog
        node={deleteTarget}
        onClose={() => setDeleteTarget(null)}
        onConfirm={() => void uninstall()}
      />
    </>
  );
}
