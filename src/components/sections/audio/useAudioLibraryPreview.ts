import { useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { notify } from "@/lib/toast";

export function useAudioLibraryPreview() {
  const [playingPath, setPlayingPath] = useState<string | null>(null);
  const audioRef = useRef<HTMLAudioElement | null>(null);

  useEffect(
    () => () => {
      audioRef.current?.pause();
      audioRef.current = null;
    },
    [],
  );

  const toggle = (path: string | null) => {
    if (!path) return;
    if (playingPath === path) {
      audioRef.current?.pause();
      setPlayingPath(null);
      return;
    }
    audioRef.current?.pause();
    const audio = new Audio(convertFileSrc(path));
    audioRef.current = audio;
    audio.onplay = () => setPlayingPath(path);
    audio.onended = () => setPlayingPath((current) => (current === path ? null : current));
    audio.onerror = () => {
      setPlayingPath(null);
      notify.error("试听参考音频失败");
    };
    void audio.play().catch((error) => {
      setPlayingPath(null);
      notify.error("试听失败", error);
    });
  };

  return { playingPath, toggle };
}
