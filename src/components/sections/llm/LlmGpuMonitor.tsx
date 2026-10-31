import { useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Gpu } from "lucide-react";
import { api } from "@/lib/api";
import { useUIStore } from "@/stores/uiStore";
import type { LlmGpuStats } from "@/types";

const POLL_MS = 2000;

function fmtGib(mb?: number | null): string {
  if (mb === undefined || mb === null) return "—";
  return `${(mb / 1024).toFixed(1)}G`;
}

/** 顶栏左侧的简易 GPU 监控胶囊：显存条 + 利用率（nvidia-smi，2s 刷新）。 */
export function LlmGpuMonitor() {
  const [supported, setSupported] = useState<boolean | null>(null);
  const [stats, setStats] = useState<LlmGpuStats | null>(null);
  const [inView, setInView] = useState(false);
  const modelView = useUIStore((state) => state.view === "llm");
  const hostRef = useRef<HTMLDivElement>(null);
  const busy = useRef(false);
  const lastMove = useRef(0);

  useEffect(() => {
    api
      .llmGpuInfo()
      .then((info) => setSupported(info.supported))
      .catch(() => setSupported(false));
  }, []);

  // 只有 GPU 胶囊真正在视口内才轮询；滚出视口/切到其他页面立即停止。
  useEffect(() => {
    const element = hostRef.current;
    if (!supported || !modelView || !element) {
      setInView(false);
      return;
    }
    const observer = new IntersectionObserver(
      ([entry]) => setInView(entry.isIntersecting),
      { threshold: 0.1 },
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, [supported, modelView]);

  useEffect(() => {
    if (!supported || !modelView || !inView) return;
    let disposed = false;
    let dragging = false;
    let unlisten: (() => void) | undefined;
    const markMoving = () => {
      lastMove.current = Date.now();
    };
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as HTMLElement | null;
      if (target?.closest("[data-tauri-drag-region]")) {
        dragging = true;
        markMoving();
      }
    };
    const onPointerMove = () => {
      if (dragging) markMoving();
    };
    const onPointerUp = () => {
      if (dragging) {
        dragging = false;
        markMoving();
      }
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    document.addEventListener("pointermove", onPointerMove, true);
    document.addEventListener("pointerup", onPointerUp, true);
    void getCurrentWindow()
      .onMoved(markMoving)
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      })
      .catch(() => undefined);

    const poll = async () => {
      if (busy.current || document.hidden) return;
      // nvidia-smi 是独立进程；拖动/缩放窗口期间跳过，避免周期性卡顿。
      if (Date.now() - lastMove.current < 900) return;
      busy.current = true;
      try {
        setStats(await api.llmGpuStats());
      } catch {
        /* 轮询失败静默跳过 */
      } finally {
        busy.current = false;
      }
    };
    void poll();
    const timer = window.setInterval(() => void poll(), POLL_MS);
    return () => {
      disposed = true;
      window.clearInterval(timer);
      unlisten?.();
      document.removeEventListener("pointerdown", onPointerDown, true);
      document.removeEventListener("pointermove", onPointerMove, true);
      document.removeEventListener("pointerup", onPointerUp, true);
    };
  }, [supported, modelView, inView]);

  if (supported === null || !supported || !modelView) return null;

  const vramPercent =
    stats?.memoryUsedMb != null && stats.memoryTotalMb
      ? Math.min(100, (stats.memoryUsedMb / stats.memoryTotalMb) * 100)
      : null;
  const util =
    stats?.utilPercent != null ? `${Math.round(stats.utilPercent)}%` : "—";

  return (
    <div
      ref={hostRef}
      className="flex h-8 w-[206px] shrink-0 items-center gap-2 rounded-lg border border-border/60 bg-background/40 px-2.5 backdrop-blur-[2px]"
      title={`显存 ${fmtGib(stats?.memoryUsedMb)}/${fmtGib(stats?.memoryTotalMb)} · GPU 利用率 ${util}`}
    >
      <Gpu className="size-3.5 shrink-0 text-muted-foreground" strokeWidth={1.6} />
      <div className="h-1 w-14 overflow-hidden rounded-full bg-muted">
        <div
          className="h-full rounded-full bg-foreground/60 transition-all duration-500"
          style={{ width: `${vramPercent ?? 0}%` }}
        />
      </div>
      <span className="font-mono text-[10px] tabular-nums text-muted-foreground">
        {fmtGib(stats?.memoryUsedMb)}/{fmtGib(stats?.memoryTotalMb)}
      </span>
      <span className="font-mono text-[10px] tabular-nums text-foreground/80">
        {util}
      </span>
    </div>
  );
}
