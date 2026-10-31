import type {
  AudioImportedReference,
  AudioLocalState,
  AudioOutput,
  AudioOutputMode,
} from "@/types";

export const AUDIO_STATE_META: Record<
  AudioLocalState,
  { label: string; dot: string; badge: string }
> = {
  stopped: {
    label: "未运行",
    dot: "bg-muted-foreground/50",
    badge: "bg-muted text-muted-foreground",
  },
  starting: {
    label: "启动中",
    dot: "animate-pulse bg-muted-foreground/70",
    badge: "bg-muted text-muted-foreground",
  },
  stopping: {
    label: "停止中",
    dot: "animate-pulse bg-muted-foreground/70",
    badge: "bg-muted text-muted-foreground",
  },
  running: {
    label: "运行中",
    dot: "bg-emerald-500",
    badge: "bg-emerald-500/10 text-emerald-600 dark:text-emerald-400",
  },
  error: {
    label: "异常",
    dot: "bg-destructive",
    badge: "bg-destructive/8 text-destructive",
  },
};

export const AUDIO_MODE_LABEL: Record<AudioOutputMode, string> = {
  design: "声音设计",
  clone: "声音克隆",
  direction: "声音指导",
  convert: "声音变换",
};

export const AUDIO_VOICE_NAME_RE = /^[A-Za-z0-9_-]{1,64}$/;
export const AUDIO_VOICE_FIELD_RE = /^[A-Za-z0-9_.-]{1,64}$/;

/** Upload accepts the common music formats; the backend transcodes to WAV. */
export const AUDIO_UPLOAD_EXTENSIONS = [
  "mp3",
  "wav",
  "flac",
  "ogg",
  "m4a",
  "aac",
  "opus",
  "webm",
  "wma",
  "aiff",
  "au",
  "oga",
];

export const AUDIO_VIDEO_EXTENSIONS = [
  "mp4",
  "mov",
  "mkv",
  "webm",
  "avi",
  "m4v",
  "wmv",
];

export const AUDIO_MEDIA_FILTER = {
  name: "音频或视频",
  extensions: Array.from(
    new Set([...AUDIO_UPLOAD_EXTENSIONS, ...AUDIO_VIDEO_EXTENSIONS]),
  ),
};

export function isVideoPath(path: string): boolean {
  const index = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  const name = index >= 0 ? path.slice(index + 1) : path;
  const dot = name.lastIndexOf(".");
  const extension = dot >= 0 ? name.slice(dot + 1).toLowerCase() : "";
  return AUDIO_VIDEO_EXTENSIONS.includes(extension);
}

export function outputReference(output: AudioOutput): AudioImportedReference {
  return {
    path: output.outputPath ?? "",
    name: output.label,
    durationSec: output.durationSec,
    sampleRate: output.sampleRate || 24000,
    channels: 1,
    sizeBytes: 0,
  };
}

export function audioTitle(text: string, fallback: string): string {
  const line =
    text
      .split(/\r?\n/)
      .map((item) => item.trim())
      .find((item) => item.length > 0) ?? "";
  if (!line) return fallback;
  const chars = Array.from(line);
  return chars.length > 32 ? `${chars.slice(0, 32).join("")}…` : line;
}

export function formatAudioTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return "0:00";
  const whole = Math.floor(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}

export function formatAudioSize(bytes: number): string {
  if (!bytes) return "";
  const gib = bytes / 1024 / 1024 / 1024;
  if (gib >= 1) return `${gib.toFixed(1)} GB`;
  return `${Math.max(1, Math.round(bytes / 1024 / 1024))} MB`;
}

export function audioBasename(path: string): string {
  const index = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  return index >= 0 ? path.slice(index + 1) : path;
}

export function audioParentDir(path: string): string {
  const index = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  return index > 0 ? path.slice(0, index) : path;
}

export function audioClock(createdAt: number): string {
  return new Date(createdAt).toLocaleTimeString("zh-CN", {
    hour: "2-digit",
    minute: "2-digit",
  });
}
