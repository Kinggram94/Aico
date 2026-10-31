import { useEffect, useRef, useState, type SyntheticEvent } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { Loader2, Play, Scissors } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Slider } from "@/components/ui/slider";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import type { AudioImportedReference } from "@/types";
import { audioBasename, formatAudioTime, isVideoPath } from "./audioUi";

export function AudioMediaClipDialog({
  path,
  name,
  onClose,
  onExtracted,
}: {
  path: string | null;
  name?: string | null;
  onClose: () => void;
  onExtracted: (reference: AudioImportedReference) => void;
}) {
  const mediaRef = useRef<HTMLMediaElement | null>(null);
  const [duration, setDuration] = useState(0);
  const [start, setStart] = useState(0);
  const [end, setEnd] = useState(0);
  const [extracting, setExtracting] = useState(false);
  const [error, setError] = useState("");
  const [previewing, setPreviewing] = useState(false);
  const video = Boolean(path && isVideoPath(path));

  useEffect(() => {
    setDuration(0);
    setStart(0);
    setEnd(0);
    setError("");
    setPreviewing(false);
    setExtracting(false);
  }, [path]);

  const ready = duration > 0 && end - start >= 0.2;
  const changeStart = (value: number[]) => {
    setStart(Math.max(0, Math.min(value[0] ?? 0, end - 0.2)));
  };
  const changeEnd = (value: number[]) => {
    setEnd(Math.min(duration, Math.max(value[0] ?? 0, start + 0.2)));
  };

  const preview = () => {
    const media = mediaRef.current;
    if (!media || !ready) return;
    media.currentTime = start;
    void media
      .play()
      .then(() => setPreviewing(true))
      .catch((reason) => notify.error("试听失败", reason));
  };

  const extract = async () => {
    if (!path || !ready) return;
    setExtracting(true);
    setError("");
    try {
      const reference = await api.audioExtractReference(
        path,
        start,
        end,
        name ? `${name} · 裁剪` : null,
      );
      notify.success(video ? "已截取音频片段" : "已裁剪音频片段");
      onExtracted(reference);
      onClose();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setExtracting(false);
    }
  };

  const mediaProps = {
    src: path ? convertFileSrc(path) : undefined,
    controls: true,
    preload: "metadata" as const,
    onLoadedMetadata: (event: SyntheticEvent<HTMLMediaElement>) => {
      const value = event.currentTarget.duration;
      if (Number.isFinite(value) && value > 0) {
        setDuration(value);
        setStart(0);
        setEnd(Math.min(value, 30));
      }
    },
    onTimeUpdate: (event: SyntheticEvent<HTMLMediaElement>) => {
      if (previewing && event.currentTarget.currentTime >= end) {
        event.currentTarget.pause();
        setPreviewing(false);
      }
    },
    ref: (element: HTMLMediaElement | null) => {
      mediaRef.current = element;
    },
  };

  return (
    <Dialog open={Boolean(path)} onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="max-w-xl">
        <DialogHeader>
          <DialogTitle className="text-[15px]">
            {video ? "从视频截取片段" : "裁剪音频片段"}
          </DialogTitle>
        </DialogHeader>
        {path ? (
          <div className="truncate text-[11px] text-muted-foreground">
            {name?.trim() || audioBasename(path)}
          </div>
        ) : null}
        {video ? (
          <video {...mediaProps} className="max-h-[280px] w-full rounded-lg bg-black" />
        ) : (
          <audio {...mediaProps} className="w-full" />
        )}

        <div className="space-y-3">
          <div>
            <div className="mb-1.5 flex items-center justify-between text-[11.5px] text-muted-foreground">
              <span>入点</span>
              <span className="tabular-nums">{formatAudioTime(start)}</span>
            </div>
            <Slider
              value={[start]}
              min={0}
              max={Math.max(duration, 0.2)}
              step={0.1}
              disabled={!duration || extracting}
              onValueChange={changeStart}
            />
          </div>
          <div>
            <div className="mb-1.5 flex items-center justify-between text-[11.5px] text-muted-foreground">
              <span>出点</span>
              <span className="tabular-nums">{formatAudioTime(end)}</span>
            </div>
            <Slider
              value={[end]}
              min={0}
              max={Math.max(duration, 0.2)}
              step={0.1}
              disabled={!duration || extracting}
              onValueChange={changeEnd}
            />
          </div>
        </div>

        <div className="text-[11px] text-muted-foreground">
          片段长度 {formatAudioTime(Math.max(0, end - start))}
        </div>
        {error ? (
          <p className="text-[11.5px] leading-relaxed text-destructive">{error}</p>
        ) : null}

        <div className="flex items-center justify-end gap-2">
          <Button
            variant="outline"
            size="sm"
            className="mr-auto"
            disabled={!ready || extracting}
            onClick={preview}
          >
            <Play />
            试听片段
          </Button>
          <Button variant="outline" size="sm" onClick={onClose}>
            取消
          </Button>
          <Button size="sm" disabled={!ready || extracting} onClick={() => void extract()}>
            {extracting ? <Loader2 className="animate-spin" /> : <Scissors />}
            {video ? "截取" : "保存片段"}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
