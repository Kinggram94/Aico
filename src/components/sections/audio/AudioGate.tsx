import { useState } from "react";
import { AudioLines, Loader2, Play, Settings2, Unplug } from "lucide-react";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import type { AudioLocalStatus } from "@/types";
import { formatAudioSize } from "./audioUi";

export function AudioGate({
  status,
  starting,
  onStart,
  onSettings,
}: {
  status: AudioLocalStatus | null;
  starting: boolean;
  onStart: () => void;
  onSettings: () => void;
}) {
  const [killing, setKilling] = useState(false);

  if (!status) {
    return (
      <div className="flex min-h-0 flex-1 items-center justify-center">
        <div className="flex items-center gap-2 text-[12px] text-muted-foreground">
          <Loader2 className="size-4 animate-spin" />
          正在检查声音引擎…
        </div>
      </div>
    );
  }

  const pathSet = Boolean(status.engineDir);
  const stopping = status.state === "stopping";
  const busy =
    starting || status.state === "starting" || status.state === "stopping";
  const problem = status.error;
  const error = !busy && (status.state === "error" || Boolean(problem));
  const title = busy
    ? stopping
      ? "正在停止声音引擎"
      : "正在启动声音引擎"
    : error
      ? "声音引擎没有启动"
      : pathSet
        ? "让文字有声音"
        : "先连接声音引擎";
  const errorDetail = error
    ? problem || status.detail || "声音引擎没有成功启动，请查看设置页的日志后重试。"
    : "";
  const portConflict = error && errorDetail.includes("端口");
  const actionLabel = busy
    ? stopping
      ? "停止中…"
      : "启动中…"
    : portConflict
      ? "结束旧引擎并重试"
      : pathSet
        ? error
          ? "重新启动"
          : "启动引擎"
        : "打开声音引擎设置";
  const size = formatAudioSize(status.modelSizeBytes);
  const modelLabel = status.modelName || "尚未检测到模型";

  const killPort = async () => {
    setKilling(true);
    try {
      const message = await api.audioKillPortOwner();
      notify.success(message);
      await onStart();
    } catch (reason) {
      notify.error("结束占用进程失败", reason);
    } finally {
      setKilling(false);
    }
  };

  return (
    <div className="relative flex min-h-0 flex-1 items-center justify-center px-6 py-10">
      <div className="w-full max-w-[620px]">
        <div className="flex flex-col items-center text-center">
          <h2 className="text-[30px] font-medium leading-tight tracking-[-0.03em] text-foreground [text-shadow:0_1px_24px_rgb(var(--background)/0.45)]">
            {title}
          </h2>
          {errorDetail ? (
            <p className="mx-auto mt-2.5 max-w-[420px] text-[11.5px] leading-6 text-destructive">
              {errorDetail}
            </p>
          ) : null}
        </div>

        <div className="mt-8 rounded-[10px] border border-border/60 bg-card/65 p-3.5 shadow-soft backdrop-blur-2xl">
          <div className="flex flex-wrap items-center gap-3">
            <div className="flex size-10 shrink-0 items-center justify-center rounded-[10px] border border-border/60 bg-background/55">
              <AudioLines className="size-4.5 text-muted-foreground" strokeWidth={1.5} />
            </div>
            <div className="min-w-0 flex-1">
              <div className="text-[12.5px] font-medium text-foreground">
                本地声音引擎
              </div>
              <div
                className="mt-0.5 truncate whitespace-nowrap font-mono text-[10px] text-muted-foreground"
                title={status.engineDir || undefined}
              >
                {pathSet
                  ? `${modelLabel}${size ? ` · ${size}` : ""}`
                  : "尚未选择声音引擎目录"}
              </div>
            </div>
            <Button
              size="sm"
              className="h-8 shrink-0 px-3 text-[11px]"
              disabled={busy || killing}
              onClick={
                portConflict
                  ? () => void killPort()
                  : pathSet
                    ? onStart
                    : onSettings
              }
            >
              {busy || killing ? (
                <Loader2 className="animate-spin" />
              ) : portConflict ? (
                <Unplug />
              ) : pathSet ? (
                <Play />
              ) : (
                <Settings2 />
              )}
              {actionLabel}
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}
