import { useEffect, useState } from "react";
import { AudioLines, Loader2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import type { AudioImportedReference } from "@/types";
import type { AudioConvertPayload } from "./audioFormTypes";
import {
  AudioReferencePicker,
  type AudioReferenceValue,
} from "./AudioReferencePicker";
import { AudioConvertAdvanced } from "./AudioConvertAdvanced";
import { AudioWavPicker } from "./AudioWavPicker";
import { useAudioDraft } from "./useAudioDraft";

function numberOr(value: string, fallback: number): number {
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : fallback;
}

function optionalNumber(value: string): number | undefined {
  if (!value.trim()) return undefined;
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : undefined;
}

interface ConvertDraft {
  source: AudioImportedReference | null;
  text: string;
  cfg: string;
  seed: string;
  temperature: string;
  topK: string;
  keep: string;
}

const CONVERT_DEFAULT: ConvertDraft = {
  source: null,
  text: "",
  cfg: "1.0",
  seed: "42",
  temperature: "",
  topK: "",
  keep: "0",
};

export function AudioConvertPanel({
  generating,
  onConvert,
  initialSource,
  initialSourceToken,
  initialSourceText,
}: {
  generating: boolean;
  onConvert: (payload: AudioConvertPayload) => void;
  initialSource?: AudioImportedReference | null;
  initialSourceToken?: number;
  initialSourceText?: string;
}) {
  const [draft, setDraft] = useAudioDraft<ConvertDraft>("convert", CONVERT_DEFAULT);
  const { source, text, cfg, seed, temperature, topK, keep } = draft;
  const [reference, setReference] = useState<AudioReferenceValue | null>(null);
  const patch = (value: Partial<ConvertDraft>) =>
    setDraft((current) => ({ ...current, ...value }));
  const setSource = (value: AudioImportedReference | null) => patch({ source: value });
  const setText = (value: string) => patch({ text: value });
  const setCfg = (value: string) => patch({ cfg: value });
  const setSeed = (value: string) => patch({ seed: value });
  const setTemperature = (value: string) => patch({ temperature: value });
  const setTopK = (value: string) => patch({ topK: value });
  const setKeep = (value: string) => patch({ keep: value });

  useEffect(() => {
    if (!initialSource || !initialSourceToken) return;
    patch({ source: initialSource, text: initialSourceText ?? "" });
  }, [initialSourceToken]);

  const uploadMode = reference?.source === "upload";
  const targetValid = Boolean(
    reference &&
      (uploadMode
        ? reference.reference && reference.refText.trim()
        : reference.voiceId),
  );
  const canConvert = Boolean(source) && targetValid && !generating;
  const keepValue = Math.max(0, Math.min(6, Math.round(numberOr(keep, 0))));

  const submit = () => {
    if (!canConvert || !source) return;
    onConvert({
      source: source.path,
      sourceDuration: source.durationSec,
      refAudio: uploadMode ? reference?.reference?.path : undefined,
      refText: uploadMode ? reference?.refText.trim() : undefined,
      voiceId: !uploadMode ? reference?.voiceId : undefined,
      text: text.trim() || undefined,
      cfgScale: numberOr(cfg, 1.0),
      seed: Math.round(numberOr(seed, 42)),
      temperature: optionalNumber(temperature),
      topK: optionalNumber(topK),
      keepAcoustic: keepValue,
    });
  };

  return (
    <div
      className="rounded-xl border border-border/70 bg-card/70 p-5"
      onKeyDown={(event) => {
        if ((event.metaKey || event.ctrlKey) && event.key === "Enter" && canConvert) {
          event.preventDefault();
          submit();
        }
      }}
    >
      <div>
        <div className="mb-1.5 flex items-center justify-between text-[12px] text-muted-foreground">
          <span>原音频</span>
          <span className="text-[10.5px] text-muted-foreground/80">音频</span>
        </div>
        <AudioWavPicker value={source} onChange={setSource} disabled={generating} />
      </div>

      <AudioReferencePicker
        disabled={generating}
        label="目标音色"
        draftKey="reference-convert"
        onChange={setReference}
      />

      <div className="mt-4">
        <div className="mb-1.5 flex items-center justify-between text-[12px] text-muted-foreground">
          <span>原音频台词</span>
          <span className="text-[10.5px] text-muted-foreground/80">可选</span>
        </div>
        <Textarea
          value={text}
          spellCheck={false}
          placeholder="填写后可提升咬字准确度"
          className="min-h-[56px] text-[13px]"
          onChange={(event) => setText(event.target.value)}
        />
      </div>

      <AudioConvertAdvanced
        cfg={cfg}
        seed={seed}
        temperature={temperature}
        topK={topK}
        keep={keep}
        keepValue={keepValue}
        onCfgChange={setCfg}
        onSeedChange={setSeed}
        onTemperatureChange={setTemperature}
        onTopKChange={setTopK}
        onKeepChange={setKeep}
      />

      <Button className="mt-4 h-9 w-full" disabled={!canConvert} onClick={submit}>
        {generating ? <Loader2 className="animate-spin" /> : <AudioLines />}
        {generating ? "变换中…" : "变换"}
      </Button>
    </div>
  );
}
