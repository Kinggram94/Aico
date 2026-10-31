import { useCallback, useEffect, useState } from "react";
import { api } from "@/lib/api";
import type { RemoteStatus } from "@/types";

export function useRemoteStatus(active = true) {
  const [status, setStatus] = useState<RemoteStatus | null>(null);
  const refresh = useCallback(async () => {
    try {
      setStatus(await api.remoteStatus());
    } catch {
      /* 轮询失败时保留上一帧 */
    }
  }, []);

  useEffect(() => {
    if (!active) return;
    void refresh();
    const timer = window.setInterval(() => void refresh(), 2500);
    return () => window.clearInterval(timer);
  }, [active, refresh]);

  return { status, setStatus, refresh };
}
