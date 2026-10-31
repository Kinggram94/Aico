import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useAudioChromeStore } from "@/stores/audioChromeStore";
import type { AudioLocalStatus } from "@/types";

function sameStatus(left: AudioLocalStatus | null, right: AudioLocalStatus): boolean {
  if (!left) return false;
  return (
    left.state === right.state &&
    left.detail === right.detail &&
    left.pid === right.pid &&
    left.port === right.port &&
    left.engineDir === right.engineDir &&
    left.modelName === right.modelName &&
    left.modelSizeBytes === right.modelSizeBytes &&
    left.startedAt === right.startedAt &&
    left.error === right.error
  );
}

export function useAudioEngine() {
  const [status, setStatus] = useState<AudioLocalStatus | null>(null);
  const [action, setAction] = useState<"start" | "stop" | null>(null);
  const publish = useAudioChromeStore((state) => state.setStatus);
  const setActions = useAudioChromeStore((state) => state.setActions);
  const lastStatus = useRef<AudioLocalStatus | null>(null);

  const apply = useCallback(
    (next: AudioLocalStatus) => {
      if (sameStatus(lastStatus.current, next)) return;
      lastStatus.current = next;
      setStatus(next);
      publish(next);
    },
    [publish],
  );

  const refresh = useCallback(async () => {
    try {
      apply(await api.audioEngineStatus());
    } catch {
      /* 保留上一帧 */
    }
  }, [apply]);

  useEffect(() => {
    let cancelled = false;
    const tick = async () => {
      if (document.hidden) return;
      try {
        const next = await api.audioEngineStatus();
        if (!cancelled) apply(next);
      } catch {
        /* ignore transient poll failures */
      }
    };
    void tick();
    const timer = window.setInterval(() => void tick(), 2000);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [apply]);

  const start = useCallback(async () => {
    setAction("start");
    try {
      apply(await api.audioEngineStart());
    } catch (error) {
      notify.error("启动声音引擎失败", error);
      await refresh();
    } finally {
      setAction(null);
    }
  }, [apply, refresh]);

  const stop = useCallback(async () => {
    setAction("stop");
    try {
      apply(await api.audioEngineStop());
    } catch (error) {
      notify.error("停止声音引擎失败", error);
      await refresh();
    } finally {
      setAction(null);
    }
  }, [apply, refresh]);

  useEffect(() => {
    setActions({
      start: () => void start(),
      stop: () => void stop(),
    });
    return () => setActions({ start: null, stop: null });
  }, [setActions, start, stop]);

  return { status, action, start, stop };
}
