import { useState } from "react";
import { FolderOpen, Loader2, Play, Square, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import type { AudioOutput } from "@/types";
import {
  AudioOutputContextMenu,
  type AudioOutputMenuState,
} from "./AudioOutputContextMenu";
import {
  AudioWorkDialogs,
  type AudioWorkAction,
} from "./AudioWorkDialogs";
import { AUDIO_MODE_LABEL, audioClock, formatAudioTime } from "./audioUi";

export function AudioOutputList({
  outputs,
  activePath,
  playing,
  elapsed,
  duration,
  onPlay,
  onReveal,
  onDeleted,
  onUseAsReference,
  onSendToConvert,
  onRenamed,
  onVoiceSaved,
  query,
}: {
  outputs: AudioOutput[];
  activePath: string | null;
  playing: boolean;
  elapsed: number;
  duration: number;
  onPlay: (output: AudioOutput) => void;
  onReveal: (path: string) => void;
  onDeleted: (path: string) => void;
  onUseAsReference: (output: AudioOutput) => void;
  onSendToConvert: (output: AudioOutput) => void;
  onRenamed: () => void;
  onVoiceSaved: () => void;
  query?: string;
}) {
  const [pending, setPending] = useState<AudioOutput | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [menu, setMenu] = useState<AudioOutputMenuState | null>(null);
  const [workAction, setWorkAction] = useState<AudioWorkAction | null>(null);

  const remove = async () => {
    if (!pending?.outputPath) return;
    setDeleting(true);
    try {
      await api.audioDeleteOutput(pending.outputPath);
      notify.success("作品已删除");
      onDeleted(pending.outputPath);
      setPending(null);
    } catch (error) {
      notify.error("删除作品失败", error);
    } finally {
      setDeleting(false);
    }
  };

  return (
    <>
      <div className="overflow-hidden rounded-xl border border-border/70 bg-card/70">
        {outputs.length ? (
          outputs.map((output) => {
            const active = Boolean(output.outputPath && output.outputPath === activePath);
            const progress =
              active && duration > 0 ? Math.min(1, elapsed / duration) : 0;
            return (
              <div
                key={`${output.outputPath}-${output.createdAt}`}
                className="border-t border-divider first:border-t-0"
                onContextMenu={(event) => {
                  event.preventDefault();
                  if (!output.outputPath) return;
                  setMenu({
                    x: Math.min(event.clientX, window.innerWidth - 236),
                    y: Math.min(event.clientY, window.innerHeight - 210),
                    output,
                  });
                }}
              >
                <div className="flex items-center gap-2.5 px-3.5 py-2.5">
                  <button
                    type="button"
                    title={active && playing ? "停止播放" : "播放"}
                    className="flex size-7 shrink-0 items-center justify-center rounded-full border border-border text-foreground/75 hover:bg-muted"
                    onClick={() => onPlay(output)}
                  >
                    {active && playing ? (
                      <Square className="size-3" />
                    ) : (
                      <Play className="ml-0.5 size-3" />
                    )}
                  </button>
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-[12.5px]">{output.label}</div>
                    <div className="text-[10.5px] tabular-nums text-muted-foreground">
                      {AUDIO_MODE_LABEL[output.mode]} · {formatAudioTime(output.durationSec)} ·{" "}
                      {audioClock(output.createdAt)}
                    </div>
                  </div>
                  <button
                    type="button"
                    title="打开作品文件夹"
                    disabled={!output.outputPath}
                    className="flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground disabled:opacity-35"
                    onClick={() => output.outputPath && onReveal(output.outputPath)}
                  >
                    <FolderOpen className="size-3.5" />
                  </button>
                  <button
                    type="button"
                    title="删除作品"
                    className="flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-destructive/10 hover:text-destructive"
                    onClick={() => setPending(output)}
                  >
                    <Trash2 className="size-3.5" />
                  </button>
                </div>
                {active ? (
                  <div className="h-0.5 bg-muted">
                    <div
                      className="h-full bg-foreground/60 transition-[width] duration-150"
                      style={{ width: `${progress * 100}%` }}
                    />
                  </div>
                ) : null}
              </div>
            );
          })
        ) : (
          <div className="px-4 py-6 text-center text-[11.5px] text-muted-foreground">
            {query ? "没有匹配的作品。" : "还没有作品，生成后会出现在这里。"}
          </div>
        )}
      </div>

      <Dialog open={Boolean(pending)} onOpenChange={(open) => !open && setPending(null)}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle className="text-[15px]">删除作品</DialogTitle>
          </DialogHeader>
          <p className="text-[12px] leading-relaxed text-muted-foreground">
            将永久删除「{pending?.label ?? "作品"}」的 WAV 文件，无法恢复。
          </p>
          <div className="mt-1 flex justify-end gap-2">
            <Button variant="outline" size="sm" onClick={() => setPending(null)}>
              取消
            </Button>
            <Button
              variant="destructive"
              size="sm"
              disabled={deleting}
              onClick={() => void remove()}
            >
              {deleting ? <Loader2 className="animate-spin" /> : <Trash2 />}
              删除
            </Button>
          </div>
        </DialogContent>
      </Dialog>

      {menu ? (
        <AudioOutputContextMenu
          menu={menu}
          onClose={() => setMenu(null)}
          onUseAsReference={onUseAsReference}
          onSendToConvert={onSendToConvert}
          onRename={(output) => setWorkAction({ type: "rename", output })}
          onSaveVoice={(output) => setWorkAction({ type: "voice", output })}
        />
      ) : null}

      <AudioWorkDialogs
        action={workAction}
        onClose={() => setWorkAction(null)}
        onRenamed={onRenamed}
        onVoiceSaved={onVoiceSaved}
      />
    </>
  );
}
