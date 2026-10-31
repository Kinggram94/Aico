import { useState } from "react";
import { AudioLines, Loader2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import type { AudioImportedReference, AudioMode } from "@/types";
import { AudioAdvancedFields } from "./AudioAdvancedFields";
import type { AudioFormPayload } from "./audioFormTypes";
import {
  AudioReferencePicker,
  type AudioReferenceValue,
} from "./AudioReferencePicker";
import { useSpeechDraft } from "./useSpeechDraft";

function optionalNumber(value: string): number | undefined {
  if (!value.trim()) return undefined;
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : undefined;
}

export function AudioSpeechForm({
  mode,
  generating,
  initialVoiceId,
  initialReference,
  initialRefText,
  initialReferenceToken,
  onGenerate,
}: {
  mode: AudioMode;
  generating: boolean;
  initialVoiceId?: string;
  initialReference?: AudioImportedReference | null;
  initialRefText?: string;
  initialReferenceToken?: number;
  onGenerate: (payload: AudioFormPayload) => void;
}) {
  const { draft, patch } = useSpeechDraft(mode);
  const { text, instruction, cfg, seed, temperature, topK, splitChars, streaming, buffer } =
    draft;
  const setText = (value: string) => patch({ text: value });
  const setInstruction = (value: string) => patch({ instruction: value });
  const setCfg = (value: string) => patch({ cfg: value });
  const setSeed = (value: string) => patch({ seed: value });
  const setTemperature = (value: string) => patch({ temperature: value });
  const setTopK = (value: string) => patch({ topK: value });
  const setSplitChars = (value: string) => patch({ splitChars: value });
  const setStreaming = (value: boolean) => patch({ streaming: value });
  const setBuffer = (value: number) => patch({ buffer: value });
  const [reference, setReference] = useState<AudioReferenceValue | null>(null);

  const uploadMode = reference?.source === "upload";
  const referenceValid =
    mode === "design" ||
    (uploadMode
      ? Boolean(reference?.reference) && Boolean(reference?.refText.trim())
      : Boolean(reference?.voiceId));
  const canGenerate = Boolean(text.trim()) && referenceValid && !generating;

  const submit = () => {
    if (!canGenerate) return;
    onGenerate({
      mode,
      text: text.trim(),
      instruction:
        mode === "design" || mode === "direction"
          ? instruction.trim() || undefined
          : undefined,
      refAudio:
        mode !== "design" && uploadMode ? reference?.reference?.path : undefined,
      refText:
        mode !== "design" && uploadMode ? reference?.refText.trim() : undefined,
      voiceId:
        mode !== "design" && !uploadMode ? reference?.voiceId : undefined,
      cfgScale: optionalNumber(cfg) ?? 1.0,
      seed: optionalNumber(seed) ?? 42,
      temperature: optionalNumber(temperature),
      topK: optionalNumber(topK),
      splitChars: optionalNumber(splitChars),
      streaming,
      bufferSeconds: buffer,
    });
  };

  return (
    <div
      className="rounded-xl border border-border/70 bg-card/70 p-4"
      onKeyDown={(event) => {
        if ((event.metaKey || event.ctrlKey) && event.key === "Enter" && canGenerate) {
          event.preventDefault();
          submit();
        }
      }}
    >
      <div>
        <div className="mb-1 flex items-center justify-between">
          <div className="text-[12px] text-muted-foreground">朗读文本</div>
          <button
            type="button"
            title="清空文本与描述"
            className="rounded-md px-1.5 py-0.5 text-[10.5px] text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
            onClick={() => patch({ text: "", instruction: "" })}
          >
            清空
          </button>
        </div>
        <Textarea
          value={text}
          spellCheck={false}
          placeholder="输入要朗读的文字"
          className="min-h-[84px] text-[13px] leading-relaxed"
          onChange={(event) => setText(event.target.value)}
        />
        <p className="mt-1 text-[10.5px] text-muted-foreground/80">
          支持（笑）（叹气）（清嗓）等语气标签。
        </p>
      </div>

      {mode !== "clone" ? (
        <div className="mt-3">
          <div className="mb-1 text-[12px] text-muted-foreground">
            {mode === "design" ? "音色描述" : "指导语"}
          </div>
          <Textarea
            value={instruction}
            spellCheck={false}
            placeholder={
              mode === "design"
                ? "温暖、沉静的年轻女声，吐字清晰，语气从容。"
                : "语速放慢，语气克制、严肃。"
            }
            className="min-h-[52px] text-[13px]"
            onChange={(event) => setInstruction(event.target.value)}
          />
        </div>
      ) : null}

      {mode !== "design" ? (
        <AudioReferencePicker
          disabled={generating}
          draftKey={`reference-${mode}`}
          initialVoiceId={initialVoiceId}
          initialReference={initialReference}
          initialRefText={initialRefText}
          initialReferenceToken={initialReferenceToken}
          onChange={setReference}
        />
      ) : null}

      <AudioAdvancedFields
        cfg={cfg}
        seed={seed}
        temperature={temperature}
        topK={topK}
        splitChars={splitChars}
        onCfgChange={setCfg}
        onSeedChange={setSeed}
        onTemperatureChange={setTemperature}
        onTopKChange={setTopK}
        onSplitChange={setSplitChars}
      />

      <Button className="mt-3 h-9 w-full" disabled={!canGenerate} onClick={submit}>
        {generating ? (
          <Loader2 className="animate-spin" />
        ) : (
          <AudioLines />
        )}
        {generating ? "生成中…" : "生成"}
      </Button>

      <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2 border-t border-divider pt-2.5">
        <label className="flex items-center gap-2 text-[12px] text-foreground/80">
          <Switch checked={streaming} onCheckedChange={setStreaming} />
          流式输出
        </label>
        <div className="flex items-center gap-2 text-[11px] text-muted-foreground">
          缓冲 {buffer.toFixed(2)} 秒
          <Slider
            className="w-24"
            value={[buffer]}
            min={0}
            max={4}
            step={0.25}
            disabled={!streaming}
            onValueChange={([value]) => setBuffer(value ?? 1.25)}
          />
        </div>
      </div>
    </div>
  );
}
