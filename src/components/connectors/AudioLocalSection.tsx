import { useCallback, useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import { FolderOpen, Loader2, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import type { AudioLocalStatus } from "@/types";
import { AudioLocalCard, type AudioLocalAction } from "./AudioLocalCard";

export function AudioLocalSection() {
  const path = useConfigStore((state) => state.settings.audio.engineDir);
  const update = useConfigStore((state) => state.updateSettings);
  const flush = useConfigStore((state) => state.flushSettings);
  const [status, setStatus] = useState<AudioLocalStatus | null>(null);
  const [action, setAction] = useState<AudioLocalAction>(null);
  const [logsOpen, setLogsOpen] = useState(false);

  const refresh = useCallback(async () => {
    try {
      setStatus(await api.audioEngineStatus());
    } catch {
      /* 状态轮询失败时保留上一帧，不打断设置页 */
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    const tick = async () => {
      try {
        const next = await api.audioEngineStatus();
        if (!cancelled) setStatus(next);
      } catch {
        /* ignore transient poll failures */
      }
    };
    void tick();
    const timer = setInterval(() => void tick(), 2000);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [path]);

  const pick = async () => {
    setAction("pick");
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: "选择 Breeze-TTS 引擎文件夹",
      });
      if (typeof selected === "string") {
        update({ audio: { engineDir: selected } });
        await flush();
        try {
          const probe = await api.audioEngineProbe(selected);
          if (!probe.valid) {
            notify.error(
              "引擎目录不完整",
              probe.error ?? "请选择包含 breeze-server.exe、libbreeze.dll 与 .gguf 的文件夹",
            );
          }
        } catch (reason) {
          notify.error("检测声音引擎失败", reason);
        }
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
      notify.error("请先选择声音引擎文件夹");
      return;
    }
    setAction("start");
    try {
      await flush();
      setStatus(await api.audioEngineStart());
    } catch (reason) {
      notify.error("启动声音引擎失败", reason);
      await refresh();
    } finally {
      setAction(null);
    }
  };

  const stop = async () => {
    setAction("stop");
    try {
      setStatus(await api.audioEngineStop());
    } catch (reason) {
      notify.error("停止声音引擎失败", reason);
      await refresh();
    } finally {
      setAction(null);
    }
  };

  const clearPath = async () => {
    update({ audio: { engineDir: "" } });
    await flush();
    await refresh();
  };

  const openFolder = () => {
    const target = status?.engineDir || path;
    if (!target.trim()) {
      notify.error("请先选择声音引擎文件夹");
      return;
    }
    void openPath(target).catch((reason) => notify.error("打开目录失败", reason));
  };

  const busy =
    action !== null ||
    status?.pid != null ||
    status?.state === "running" ||
    status?.state === "starting" ||
    status?.state === "stopping";

  return (
    <section className="settings-group">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <h2 className="settings-group-title">运行环境</h2>
        <div className="flex items-center gap-1.5">
          {path ? (
            <Button
              variant="ghost"
              size="sm"
              disabled={busy}
              onClick={() => void clearPath()}
            >
              <X /> 清除
            </Button>
          ) : null}
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            title="添加 Breeze-TTS 引擎目录"
            onClick={() => void pick()}
          >
            {action === "pick" ? <Loader2 className="animate-spin" /> : <FolderOpen />}
            添加
          </Button>
        </div>
      </div>

      <AudioLocalCard
        path={path}
        status={status}
        action={action}
        logsOpen={logsOpen}
        onStart={() => void start()}
        onStop={() => void stop()}
        onOpenFolder={openFolder}
        onToggleLogs={() => setLogsOpen((value) => !value)}
      />
    </section>
  );
}
