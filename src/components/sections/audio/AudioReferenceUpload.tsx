import { Loader2, Upload } from "lucide-react";
import { Textarea } from "@/components/ui/textarea";
import type { AudioImportedReference } from "@/types";
import { AudioWavRow } from "./AudioWavRow";

export function AudioReferenceUpload({
  reference,
  refText,
  disabled,
  importing,
  playing,
  onPick,
  onTogglePlay,
  onRemove,
  onTrim,
  onChangeText,
}: {
  reference: AudioImportedReference | null;
  refText: string;
  disabled: boolean;
  importing: boolean;
  playing: boolean;
  onPick: () => void;
  onTogglePlay: () => void;
  onRemove: () => void;
  onTrim?: () => void;
  onChangeText: (value: string) => void;
}) {
  return (
    <>
      {reference ? (
        <div className="mt-2">
          <AudioWavRow
            reference={reference}
            disabled={disabled}
            playing={playing}
            onPlay={onTogglePlay}
            onRemove={onRemove}
            onTrim={onTrim}
          />
        </div>
      ) : (
        <button
          type="button"
          disabled={disabled || importing}
          onClick={onPick}
          className="mt-2 flex w-full items-center justify-center gap-2 rounded-lg border border-dashed border-border/80 py-4 text-[12px] text-muted-foreground transition-colors hover:border-borderhover hover:text-foreground disabled:opacity-50"
        >
          {importing ? <Loader2 className="size-3.5 animate-spin" /> : <Upload className="size-3.5" />}
          选择音频或视频
        </button>
      )}

      <div className="mt-2">
        <div className="flex items-center justify-between">
          <div className="text-[12px] text-muted-foreground">参考台词</div>
          <div className="text-[10.5px] text-muted-foreground/80">必填</div>
        </div>
        <Textarea
          value={refText}
          disabled={disabled}
          spellCheck={false}
          placeholder="与参考音频逐字对应的台词"
          className="mt-1.5 min-h-[52px] text-[13px]"
          onChange={(event) => onChangeText(event.target.value)}
        />
      </div>
    </>
  );
}
