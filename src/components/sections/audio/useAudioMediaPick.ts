import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import type { AudioImportedReference } from "@/types";
import { AUDIO_MEDIA_FILTER, isVideoPath } from "./audioUi";

/** Pick an audio file directly, or open the clip dialog for a video. */
export function useAudioMediaPick(
  onPicked: (reference: AudioImportedReference) => void,
) {
  const [importing, setImporting] = useState(false);
  const [clipPath, setClipPath] = useState<string | null>(null);

  const pick = async () => {
    try {
      const chosen = await open({
        multiple: false,
        filters: [AUDIO_MEDIA_FILTER],
      });
      if (typeof chosen !== "string") return;
      if (isVideoPath(chosen)) {
        await api.audioAllowMedia(chosen);
        setClipPath(chosen);
        return;
      }
      setImporting(true);
      try {
        onPicked(await api.audioImportReference(chosen));
      } finally {
        setImporting(false);
      }
    } catch (error) {
      notify.error("导入音频失败", error);
    }
  };

  const finishClip = (reference: AudioImportedReference) => {
    onPicked(reference);
    setClipPath(null);
  };

  return {
    importing,
    clipPath,
    pick,
    closeClip: () => setClipPath(null),
    finishClip,
  };
}
