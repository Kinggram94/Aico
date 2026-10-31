import { useCallback, useEffect, useState } from "react";
import { api } from "@/lib/api";
import type { AudioOutput } from "@/types";
import { AUDIO_MODE_LABEL } from "./audioUi";

export function useAudioOutputs(running: boolean) {
  const [outputs, setOutputs] = useState<AudioOutput[]>([]);

  const refresh = useCallback(async () => {
    try {
      const list = await api.audioListOutputs();
      const next = list.map((file) => ({
        cancelled: false,
        outputPath: file.path,
        durationSec: file.durationSec,
        sampleRate: 24000,
        mode: file.mode,
        label: file.title || AUDIO_MODE_LABEL[file.mode] || "作品",
        createdAt: file.createdAt,
        text: file.text,
      }));
      setOutputs(next);
      return next;
    } catch {
      return [];
    }
  }, []);

  useEffect(() => {
    if (running) void refresh();
  }, [running, refresh]);

  return { outputs, refresh };
}
