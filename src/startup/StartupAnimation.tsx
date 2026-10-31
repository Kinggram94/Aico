import { useEffect, useRef, useState } from "react";
import { cn } from "@/lib/utils";
import "./startup-animation.css";

const STARTUP_URL = "/startup/yanami/index.html?embedded=1&intro=1";

export function StartupAnimation({
  reduceMotion,
  onFinish,
}: {
  reduceMotion: boolean;
  onFinish: () => void;
}) {
  const iframeRef = useRef<HTMLIFrameElement>(null);
  const onFinishRef = useRef(onFinish);
  const exitStartedRef = useRef(false);
  const exitTimerRef = useRef<number | undefined>(undefined);
  const [leaving, setLeaving] = useState(false);
  onFinishRef.current = onFinish;

  useEffect(() => {
    const beginExit = () => {
      if (exitStartedRef.current) return;
      exitStartedRef.current = true;
      setLeaving(true);
      exitTimerRef.current = window.setTimeout(
        () => onFinishRef.current(),
        420,
      );
    };
    const onMessage = (event: MessageEvent) => {
      if (event.source !== iframeRef.current?.contentWindow) return;
      const data = event.data as
        | { type?: string; action?: string }
        | undefined;
      if (
        data?.type === "aemeath-boot" &&
        (data.action === "complete" || data.action === "assetError")
      ) {
        beginExit();
      }
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      iframeRef.current?.contentWindow?.postMessage(
        { type: "aico-skip" },
        "*",
      );
      window.setTimeout(beginExit, 800);
    };
    window.addEventListener("message", onMessage);
    window.addEventListener("keydown", onKey);
    const fallback = window.setTimeout(beginExit, 20000);
    return () => {
      window.removeEventListener("message", onMessage);
      window.removeEventListener("keydown", onKey);
      window.clearTimeout(fallback);
      window.clearTimeout(exitTimerRef.current);
    };
  }, []);

  const beginErrorExit = () => {
    if (exitStartedRef.current) return;
    exitStartedRef.current = true;
    setLeaving(true);
    exitTimerRef.current = window.setTimeout(
      () => onFinishRef.current(),
      300,
    );
  };

  const src = reduceMotion ? `${STARTUP_URL}&reduced=1` : STARTUP_URL;

  return (
    <iframe
      ref={iframeRef}
      className={cn("boot-frame", leaving && "boot-frame-leaving")}
      src={src}
      title="Aico 启动动画"
      data-no-tooltip="1"
      onError={beginErrorExit}
    />
  );
}
