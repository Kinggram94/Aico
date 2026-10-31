import { useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { notify } from "@/lib/toast";

export function useAudioFilePreview(path: string | null | undefined) {
  const [playing, setPlaying] = useState(false);
  const audioRef = useRef<HTMLAudioElement | null>(null);

  useEffect(() => {
    setPlaying(false);
    audioRef.current?.pause();
    audioRef.current = null;
  }, [path]);

  const toggle = () => {
    if (!path) return;
    if (!audioRef.current) {
      const audio = new Audio(convertFileSrc(path));
      audio.onended = () => setPlaying(false);
      audioRef.current = audio;
    }
    if (playing) {
      audioRef.current.pause();
      audioRef.current.currentTime = 0;
      setPlaying(false);
    } else {
      void audioRef.current
        .play()
        .then(() => setPlaying(true))
        .catch((error) => notify.error("试听失败", error));
    }
  };

  return { playing, toggle };
}
