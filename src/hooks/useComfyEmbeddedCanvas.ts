import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type RefObject,
} from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "@/lib/api";

const LOADED_EVENT = "comfy-embedded-loaded";

export function useComfyEmbeddedCanvas(
  containerRef: RefObject<HTMLDivElement>,
  active: boolean,
) {
  const [ready, setReady] = useState(false);
  const readyRef = useRef(ready);
  readyRef.current = ready;

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void listen(LOADED_EVENT, () => {
      if (!disposed) setReady(true);
    })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    return () => {
      void api.comfyEmbeddedHide().catch(() => undefined);
    };
  }, []);

  useEffect(() => {
    if (!active) return;
    let cancelled = false;
    void api
      .comfyEmbeddedReady()
      .then((value) => {
        if (!cancelled && value) setReady(true);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [active]);

  useEffect(() => {
    if (!active) {
      void api.comfyEmbeddedHide().catch(() => undefined);
      return;
    }
    const element = containerRef.current;
    if (!element) return;
    let frame = 0;
    const place = () => {
      const rect = element.getBoundingClientRect();
      if (rect.width < 2 || rect.height < 2) return;
      void api
        .comfyEmbeddedPlace({
          x: Math.round(rect.left),
          y: Math.round(rect.top),
          width: Math.max(1, Math.round(rect.width - 8)),
          height: Math.max(1, Math.round(rect.height - 8)),
          visible: readyRef.current,
        })
        .catch(() => undefined);
    };
    const schedule = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(place);
    };
    place();
    const observer = new ResizeObserver(schedule);
    observer.observe(element);
    window.addEventListener("resize", schedule);
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      window.removeEventListener("resize", schedule);
    };
  }, [active, ready, containerRef]);

  const reload = useCallback(() => {
    setReady(false);
    void api.comfyEmbeddedReload().catch(() => undefined);
  }, []);

  return { ready, reload };
}
