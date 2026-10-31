import { useCallback, useEffect, useState } from "react";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useCanvasChromeStore } from "@/stores/canvasChromeStore";
import type { ComfyLocalStatus } from "@/types";

/** Start/stop ComfyUI from the canvas title bar; busy state lives in the chrome store. */
export function useCanvasEngineActions({
  local,
  path,
  refresh,
  openSettings,
}: {
  local: ComfyLocalStatus | null;
  path: string;
  refresh: () => Promise<void>;
  openSettings: () => void;
}) {
  const [starting, setStarting] = useState(false);
  const setActions = useCanvasChromeStore((state) => state.setActions);
  const setBusy = useCanvasChromeStore((state) => state.setBusy);
  const setDetached = useCanvasChromeStore((state) => state.setDetached);

  const waitForComfy = useCallback(async () => {
    const deadline = Date.now() + 120000;
    let stoppedSince: number | null = null;
    while (Date.now() < deadline) {
      const status = await api.comfyLocalStatus().catch(() => null);
      await refresh();
      if (status?.state === "running" || status?.state === "external") return;
      if (status?.state === "error") {
        throw new Error(status.detail || "ComfyUI 启动失败");
      }
      if (status?.state === "stopped") {
        stoppedSince ??= Date.now();
        if (Date.now() - stoppedSince > 4000) {
          throw new Error(status.detail || "ComfyUI 没有启动");
        }
      } else {
        stoppedSince = null;
      }
      await new Promise((resolve) => setTimeout(resolve, 1000));
    }
    throw new Error("ComfyUI 启动超时，请查看设置页日志");
  }, [refresh]);

  const start = useCallback(async () => {
    const current = await api.comfyLocalStatus().catch(() => null);
    const localReady = current?.state === "running" || current?.state === "external";
    if (!localReady && !path.trim()) {
      notify.info("请先在设置中配置 ComfyUI 便携包路径");
      openSettings();
      return;
    }
    setStarting(true);
    try {
      setDetached(false);
      if (!localReady) {
        const started = await api.comfyLocalStart();
        if (started.state !== "running" && started.state !== "external") {
          await waitForComfy();
        }
      }
      await api.connectorStart("comfyui-mcp");
      await refresh();
    } catch (reason) {
      notify.error("启动画布失败", reason);
      await refresh();
    } finally {
      setStarting(false);
    }
  }, [openSettings, path, refresh, setDetached, waitForComfy]);

  const stop = useCallback(async () => {
    setStarting(true);
    try {
      if (local?.state === "external") {
        await api.connectorStop("comfyui-mcp").catch(() => undefined);
        setDetached(true);
        notify.info("已断开外部 ComfyUI", "外部进程仍在运行");
        await refresh();
        return;
      }
      setDetached(false);
      await api.comfyLocalStop();
      await api.connectorStop("comfyui-mcp").catch(() => undefined);
      await refresh();
    } catch (reason) {
      notify.error("停止画布失败", reason);
      await refresh();
    } finally {
      setStarting(false);
    }
  }, [local?.state, refresh, setDetached]);

  useEffect(() => {
    setActions({
      start: () => void start(),
      stop: () => void stop(),
    });
    return () => setActions({ start: null, stop: null });
  }, [setActions, start, stop]);

  useEffect(() => {
    setBusy(starting);
  }, [setBusy, starting]);

  return { starting, start, stop };
}
