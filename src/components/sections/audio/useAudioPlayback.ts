import { useState } from "react";
import { notify } from "@/lib/toast";
import type { AudioOutput } from "@/types";

export interface AudioCompareSource {
  path: string;
  duration: number;
  text: string;
  resultPath: string;
}

interface PlaybackPlayer {
  playing: boolean;
  mode: "idle" | "live" | "file";
  filePath: string | null;
  playFile: (path: string, startAt?: number) => Promise<void>;
  seek: (seconds: number) => void;
  stop: () => void;
}

export function useAudioPlayback(
  player: PlaybackPlayer,
  setResult: (output: AudioOutput) => void,
) {
  const [compare, setCompare] = useState<AudioCompareSource | null>(null);

  const togglePath = (path: string | null) => {
    if (!path) return;
    if (player.playing && player.filePath === path) {
      player.stop();
      return;
    }
    void player.playFile(path).catch((error) => notify.error("播放失败", error));
  };

  const playOutput = (output: AudioOutput) => {
    setResult(output);
    togglePath(output.outputPath);
  };

  const seekPath = (path: string | null, seconds: number) => {
    if (!path) return;
    if (player.mode === "file" && player.filePath === path) {
      player.seek(seconds);
      return;
    }
    void player
      .playFile(path, seconds)
      .catch((error) => notify.error("播放失败", error));
  };

  return { compare, setCompare, playOutput, togglePath, seekPath };
}
