import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCanvasEngineActions } from "@/hooks/useCanvasEngineActions";
import { api } from "@/lib/api";
import { useCanvasChromeStore } from "@/stores/canvasChromeStore";
import { useConfigStore } from "@/stores/configStore";
import { useUIStore } from "@/stores/uiStore";
import { loadWallpaperConfig, onWallpaperChange } from "@/wallpaper/wallpaper-config";
import type { ComfyLocalStatus, ConnectorView } from "@/types";
import { CanvasWorkspace } from "./CanvasWorkspace";

function sameLocalStatus(
  left: ComfyLocalStatus | null,
  right: ComfyLocalStatus,
): boolean {
  if (!left) return false;
  return (
    left.state === right.state &&
    left.detail === right.detail &&
    left.pid === right.pid &&
    left.root === right.root &&
    left.port === right.port &&
    left.startedAt === right.startedAt
  );
}

export function CanvasView() {
  const path = useConfigStore((state) => state.settings.comfyui.portablePath);
  const openSettings = useUIStore((state) => state.openSettings);
  const settingsOpen = useUIStore((state) => state.settingsOpen);
  const searchOpen = useUIStore((state) => state.searchOpen);
  const onboardingOpen = useUIStore((state) => state.onboardingOpen);
  const providerDialogOpen = useUIStore((state) => state.providerDialogOpen);
  const remotePairOpen = useUIStore((state) => state.remotePairOpen);
  const mobileSidebarOpen = useUIStore((state) => state.mobileSidebarOpen);
  const lightbox = useUIStore((state) => state.lightbox);
  const setCanvasStatus = useCanvasChromeStore((state) => state.setStatus);
  const detached = useCanvasChromeStore((state) => state.detached);
  const motionAt = useRef(0);
  const [local, setLocal] = useState<ComfyLocalStatus | null>(null);
  const [wallpaperActive, setWallpaperActive] = useState(() => {
    const config = loadWallpaperConfig();
    return config.enabled && config.opacity > 0 && Boolean(config.image);
  });

  useEffect(() => {
    const sync = () => {
      const config = loadWallpaperConfig();
      setWallpaperActive(
        config.enabled && config.opacity > 0 && Boolean(config.image),
      );
    };
    sync();
    return onWallpaperChange(sync);
  }, []);

  const applyStatus = useCallback(
    (nextLocal: ComfyLocalStatus | null, connectors: ConnectorView[] | null) => {
      if (nextLocal) {
        setLocal((current) =>
          sameLocalStatus(current, nextLocal) ? current : nextLocal,
        );
      }
      if (!nextLocal && !connectors) return;
      const nextMcp = connectors?.find(
        (item) => item.config.id === "comfyui-mcp",
      );
      const current = useCanvasChromeStore.getState();
      const next = {
        running: nextLocal
          ? nextLocal.state === "running" ||
            (nextLocal.state === "external" && !current.detached)
          : current.running,
        localState: nextLocal?.state ?? current.localState,
        mcpState: nextMcp?.runtime.state ?? current.mcpState,
        mcpTools: nextMcp?.runtime.toolCount ?? current.mcpTools,
      };
      if (
        current.running !== next.running ||
        current.localState !== next.localState ||
        current.mcpState !== next.mcpState ||
        current.mcpTools !== next.mcpTools
      ) {
        setCanvasStatus(next);
      }
    },
    [setCanvasStatus],
  );

  const refresh = useCallback(async () => {
    const [nextLocal, connectors] = await Promise.all([
      api.comfyLocalStatus().catch(() => null),
      api.connectorsList().catch(() => null),
    ]);
    applyStatus(nextLocal, connectors);
  }, [applyStatus]);

  // Moving or resizing the native window already keeps the compositor busy;
  // pause the status poll so its IPC/render burst cannot land mid-drag.
  useEffect(() => {
    const appWindow = getCurrentWindow();
    let disposed = false;
    const unlisteners: Array<() => void> = [];
    const bump = () => {
      motionAt.current = performance.now();
    };
    void Promise.all([appWindow.onMoved(bump), appWindow.onResized(bump)])
      .then(([moved, resized]) => {
        if (disposed) {
          moved();
          resized();
        } else {
          unlisteners.push(moved, resized);
        }
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      for (const unlisten of unlisteners) unlisten();
    };
  }, []);

  useEffect(() => {
    let cancelled = false;
    const tick = async () => {
      if (document.hidden) return;
      if (performance.now() - motionAt.current < 900) return;
      const [nextLocal, connectors] = await Promise.all([
        api.comfyLocalStatus().catch(() => null),
        api.connectorsList().catch(() => null),
      ]);
      if (!cancelled) applyStatus(nextLocal, connectors);
    };
    void tick();
    const timer = setInterval(() => void tick(), 1500);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [applyStatus]);

  const openComfySettings = useCallback(
    () => openSettings("comfyui"),
    [openSettings],
  );
  const { starting, start: startCanvas } = useCanvasEngineActions({
    local,
    path,
    refresh,
    openSettings: openComfySettings,
  });

  const localRunning =
    local?.state === "running" ||
    (local?.state === "external" && !detached);
  const uiBlocked =
    settingsOpen ||
    searchOpen ||
    onboardingOpen ||
    providerDialogOpen ||
    remotePairOpen ||
    mobileSidebarOpen ||
    Boolean(lightbox);

  return (
    <CanvasWorkspace
      local={local}
      detached={detached}
      path={path}
      starting={starting}
      embeddedVisible={localRunning && !uiBlocked}
      wallpaperActive={wallpaperActive}
      onStart={() => void startCanvas()}
      onOpenSettings={() => openSettings("comfyui")}
    />
  );
}
