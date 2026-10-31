import { useCallback, useEffect, useState, type ReactNode } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import { FolderOpen, Loader2, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import type { ComfyLocalStatus } from "@/types";
import { ComfyLocalCard, type ComfyLocalAction } from "./ComfyLocalCard";
import { ComfyMaintenanceSection } from "./ComfyMaintenanceSection";

export function ComfyLocalSection({
  beforeMaintenance,
}: {
  beforeMaintenance?: ReactNode;
}) {
  const path = useConfigStore((state) => state.settings.comfyui.portablePath);
  const update = useConfigStore((state) => state.updateSettings);
  const flush = useConfigStore((state) => state.flushSettings);
  const [status, setStatus] = useState<ComfyLocalStatus | null>(null);
  const [action, setAction] = useState<ComfyLocalAction>(null);
  const [logsOpen, setLogsOpen] = useState(false);

  const refresh = useCallback(async () => {
    try {
      setStatus(await api.comfyLocalStatus());
    } catch {
      /* 状态轮询失败时保留上一帧，不打断页面 */
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    const tick = async () => {
      try {
        const next = await api.comfyLocalStatus();
        if (!cancelled) setStatus(next);
      } catch {
        /* ignore transient poll failures */
      }
    };
    void tick();
    const timer = setInterval(() => void tick(), 3000);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, []);

  const pick = async () => {
    setAction("pick");
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: "选择 ComfyUI 便携包文件夹",
      });
      if (typeof selected === "string") {
        update({ comfyui: { portablePath: selected } });
        await flush();
        await refresh();
      }
    } catch (reason) {
      notify.error("选择文件夹失败", reason);
    } finally {
      setAction(null);
    }
  };

  const start = async () => {
    if (!path.trim()) {
      notify.error("请先选择 ComfyUI 便携包文件夹");
      return;
    }
    setAction("start");
    try {
      await flush();
      const next = await api.comfyLocalStart();
      setStatus(next);
      if (next.state === "external") {
        notify.info("检测到外部 ComfyUI，已跳过启动");
      }
    } catch (reason) {
      notify.error("启动 ComfyUI 失败", reason);
      await refresh();
    } finally {
      setAction(null);
    }
  };

  const stop = async () => {
    setAction("stop");
    try {
      setStatus(await api.comfyLocalStop());
    } catch (reason) {
      notify.error("停止 ComfyUI 失败", reason);
      await refresh();
    } finally {
      setAction(null);
    }
  };

  const clearPath = async () => {
    update({ comfyui: { portablePath: "" } });
    await flush();
    await refresh();
  };

  const openFolder = () => {
    if (!path.trim()) {
      notify.error("请先选择 ComfyUI 便携包文件夹");
      return;
    }
    void openPath(path).catch((reason) => notify.error("打开目录失败", reason));
  };

  return (
    <section className="settings-group">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <h2 className="settings-group-title">运行环境</h2>
        <div className="flex items-center gap-1.5">
          {path ? (
            <Button
              variant="ghost"
              size="sm"
              disabled={
                action !== null ||
                status?.state === "running" ||
                status?.state === "starting" ||
                status?.state === "stopping"
              }
              onClick={() => void clearPath()}
            >
              <X /> 清除
            </Button>
          ) : null}
          <Button
            variant="ghost"
            size="sm"
            disabled={
              action !== null ||
              status?.state === "running" ||
              status?.state === "starting" ||
              status?.state === "stopping"
            }
            title="添加 ComfyUI 便携包目录"
            onClick={() => void pick()}
          >
            {action === "pick" ? (
              <Loader2 className="animate-spin" />
            ) : (
              <FolderOpen />
            )}
            添加
          </Button>
        </div>
      </div>

      <ComfyLocalCard
        path={path}
        status={status}
        action={action}
        logsOpen={logsOpen}
        onStart={() => void start()}
        onStop={() => void stop()}
        onOpenFolder={openFolder}
        onToggleLogs={() => setLogsOpen((value) => !value)}
      />

      {beforeMaintenance}

      <ComfyMaintenanceSection status={status} path={path} onRefresh={refresh} />
    </section>
  );
}
