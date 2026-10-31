import { AudioLines, Loader2, Play, Settings2, Square } from "lucide-react";
import { Button } from "@/components/ui/button";
import { notify } from "@/lib/toast";
import { AUDIO_STATE_META } from "@/components/sections/audio/audioUi";
import { useAudioChromeStore } from "@/stores/audioChromeStore";
import { useConfigStore } from "@/stores/configStore";
import { useUIStore } from "@/stores/uiStore";

export function AudioTitleStatus() {
  const status = useAudioChromeStore((state) => state.status);
  const start = useAudioChromeStore((state) => state.start);
  const stop = useAudioChromeStore((state) => state.stop);
  const engineDir = useConfigStore((state) => state.settings.audio.engineDir);
  const openSettings = useUIStore((state) => state.openSettings);
  const state = status?.state ?? "unknown";
  const running = state === "running";
  const transitioning = state === "starting" || state === "stopping";
  const meta = state === "unknown" ? null : AUDIO_STATE_META[state];
  const statusTitle = running
    ? `引擎运行中${status?.modelName ? ` · ${status.modelName}` : ""}`
    : meta?.label ?? "检查中";

  const begin = () => {
    if (!engineDir.trim()) {
      notify.info("请先在设置中选择声音引擎目录");
      openSettings("audio");
      return;
    }
    start?.();
  };

  return (
    <div className="flex min-w-0 items-center gap-0.5 rounded-md bg-background/50 p-0.5 backdrop-blur-md">
      <span
        data-tauri-drag-region
        title={statusTitle}
        className="inline-flex h-7 items-center gap-1.5 px-1.5 text-muted-foreground"
      >
        <AudioLines className="size-3" strokeWidth={1.6} />
        <span
          className={
            meta
              ? `size-1.5 rounded-full ${meta.dot}`
              : "size-1.5 animate-pulse rounded-full bg-muted-foreground/40"
          }
        />
      </span>
      <Button
        variant="ghost"
        size="iconSm"
        className="no-drag"
        title={
          transitioning
            ? state === "stopping"
              ? "正在停止"
              : "正在启动"
            : running
              ? "停止运行"
              : "启动引擎"
        }
        disabled={transitioning || (running ? !stop : !start)}
        onClick={() => (running ? stop?.() : begin())}
      >
        {transitioning ? (
          <Loader2 className="animate-spin" />
        ) : running ? (
          <Square />
        ) : (
          <Play />
        )}
      </Button>
      <Button
        variant="ghost"
        size="iconSm"
        className="no-drag"
        title="音坊设置"
        onClick={() => openSettings("audio")}
      >
        <Settings2 />
      </Button>
    </div>
  );
}
