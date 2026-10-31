import { useState } from "react";
import { Loader2, Upload } from "lucide-react";
import type { AudioImportedReference } from "@/types";
import { AudioMediaClipDialog } from "./AudioMediaClipDialog";
import { AudioWavRow } from "./AudioWavRow";
import { useAudioFilePreview } from "./useAudioFilePreview";
import { useAudioMediaPick } from "./useAudioMediaPick";

export function AudioWavPicker({
  value,
  onChange,
  disabled,
}: {
  value: AudioImportedReference | null;
  onChange: (value: AudioImportedReference | null) => void;
  disabled: boolean;
}) {
  const [trimPath, setTrimPath] = useState<string | null>(null);
  const media = useAudioMediaPick(onChange);
  const { playing, toggle: togglePlay } = useAudioFilePreview(value?.path);

  return (
    <>
      {value ? (
        <div className="mt-1.5">
          <AudioWavRow
            reference={value}
            disabled={disabled}
            playing={playing}
            onPlay={togglePlay}
            onTrim={() => setTrimPath(value.path)}
            onRemove={() => onChange(null)}
          />
        </div>
      ) : (
        <button
          type="button"
          disabled={disabled || media.importing}
          onClick={() => void media.pick()}
          className="mt-1.5 flex w-full items-center justify-center gap-2 rounded-lg border border-dashed border-border/80 py-5 text-[12px] text-muted-foreground transition-colors hover:border-borderhover hover:text-foreground disabled:opacity-50"
        >
          {media.importing ? (
            <Loader2 className="size-3.5 animate-spin" />
          ) : (
            <Upload className="size-3.5" />
          )}
          选择音频或视频
        </button>
      )}

      <AudioMediaClipDialog
        path={media.clipPath}
        onClose={media.closeClip}
        onExtracted={media.finishClip}
      />
      <AudioMediaClipDialog
        path={trimPath}
        name={value?.name}
        onClose={() => setTrimPath(null)}
        onExtracted={onChange}
      />
    </>
  );
}
