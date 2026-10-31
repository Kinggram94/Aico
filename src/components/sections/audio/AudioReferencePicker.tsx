import { useEffect, useState } from "react";
import { api } from "@/lib/api";
import { useAudioVoiceStore } from "@/stores/audioVoiceStore";
import type { AudioImportedReference, AudioVoice } from "@/types";
import { AudioReferenceUpload } from "./AudioReferenceUpload";
import { AudioSavedVoicePicker } from "./AudioSavedVoicePicker";
import { AudioMediaClipDialog } from "./AudioMediaClipDialog";
import { AudioVoiceSaveFields } from "./AudioVoiceSaveFields";
import { useAudioDraft } from "./useAudioDraft";
import { useAudioFilePreview } from "./useAudioFilePreview";
import { useAudioMediaPick } from "./useAudioMediaPick";

export interface AudioReferenceValue {
  source: "upload" | "saved";
  reference: AudioImportedReference | null;
  refText: string;
  voiceId: string;
  saveVoice: boolean;
  saveName: string;
  saveDescription: string;
}

const DEFAULT_REFERENCE: AudioReferenceValue = {
  source: "upload",
  reference: null,
  refText: "",
  voiceId: "",
  saveVoice: false,
  saveName: "",
  saveDescription: "",
};

export function AudioReferencePicker({
  disabled,
  onChange,
  label = "参考声音",
  allowSave = true,
  initialVoiceId,
  initialReference,
  initialRefText,
  initialReferenceToken,
  draftKey = "reference",
}: {
  disabled: boolean;
  onChange: (value: AudioReferenceValue) => void;
  label?: string;
  allowSave?: boolean;
  initialVoiceId?: string;
  initialReference?: AudioImportedReference | null;
  initialRefText?: string;
  initialReferenceToken?: number;
  draftKey?: string;
}) {
  const [draft, setDraft] = useAudioDraft<AudioReferenceValue>(
    draftKey,
    DEFAULT_REFERENCE,
  );
  const { source, reference, refText, voiceId, saveVoice, saveName, saveDescription } =
    draft;
  const [voices, setVoices] = useState<AudioVoice[]>([]);
  const [trimPath, setTrimPath] = useState<string | null>(null);
  const { playing, toggle: togglePlay } = useAudioFilePreview(reference?.path);
  const revision = useAudioVoiceStore((state) => state.revision);
  const patch = (value: Partial<AudioReferenceValue>) =>
    setDraft((current) => ({ ...current, ...value }));
  const setReference = (value: AudioImportedReference | null) =>
    patch({ reference: value });
  const setRefText = (value: string) => patch({ refText: value });
  const setVoiceId = (value: string) => patch({ voiceId: value });
  const setSource = (value: "upload" | "saved") => patch({ source: value });
  const media = useAudioMediaPick((picked) => {
    setReference(picked);
    setRefText("");
  });

  useEffect(() => {
    api
      .audioListVoices()
      .then((list) => {
        const sorted = [...list].sort(
          (left, right) => Number(Boolean(right.saved)) - Number(Boolean(left.saved)),
        );
        setVoices(sorted);
        setDraft((current) =>
          sorted.some((voice) => voice.id === current.voiceId)
            ? current
            : { ...current, voiceId: sorted[0]?.id || "" },
        );
      })
      .catch(() => undefined);
  }, [source, revision, setDraft]);

  useEffect(() => {
    if (!initialVoiceId) return;
    patch({ source: "saved", voiceId: initialVoiceId });
  }, [initialVoiceId]);

  useEffect(() => {
    if (!initialReference || !initialReferenceToken) return;
    patch({
      source: "upload",
      reference: initialReference,
      refText: initialRefText ?? "",
      saveVoice: false,
      saveName: "",
      saveDescription: "",
    });
  }, [initialReferenceToken]);

  useEffect(() => {
    onChange({ source, reference, refText, voiceId, saveVoice, saveName, saveDescription });
  }, [source, reference, refText, voiceId, saveVoice, saveName, saveDescription, onChange]);

  const remove = () => patch({ reference: null, refText: "", saveVoice: false });

  const selected = voices.find((voice) => voice.id === voiceId);

  return (
    <div className="mt-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="text-[12px] text-muted-foreground">{label}</div>
        <div className="flex rounded-lg border border-border/70 bg-muted/30 p-0.5">
          {(["upload", "saved"] as const).map((value) => (
            <button
              key={value}
              type="button"
              disabled={disabled}
              onClick={() => setSource(value)}
              className={
                source === value
                  ? "h-6 rounded-md bg-card px-2 text-[11px] text-foreground shadow-sm"
                  : "h-6 rounded-md px-2 text-[11px] text-muted-foreground hover:text-foreground"
              }
            >
              {value === "upload" ? "上传参考" : "音色库"}
            </button>
          ))}
        </div>
      </div>

      {source === "upload" ? (
        <>
          <AudioReferenceUpload
            reference={reference}
            refText={refText}
            disabled={disabled}
            importing={media.importing}
            playing={playing}
            onPick={() => void media.pick()}
            onTogglePlay={togglePlay}
            onRemove={remove}
            onTrim={() => reference && setTrimPath(reference.path)}
            onChangeText={setRefText}
          />
          {allowSave ? (
            <AudioVoiceSaveFields
              disabled={disabled}
              referenceReady={Boolean(reference)}
              referencePath={reference?.path ?? null}
              refText={refText}
              saveVoice={saveVoice}
              name={saveName}
              description={saveDescription}
              onToggle={(value) => patch({ saveVoice: value })}
              onChangeName={(value) => patch({ saveName: value })}
              onChangeDescription={(value) => patch({ saveDescription: value })}
            />
          ) : null}
        </>
      ) : (
        <AudioSavedVoicePicker
          voices={voices}
          voiceId={voiceId}
          selected={selected}
          disabled={disabled}
          onChange={setVoiceId}
        />
      )}

      <AudioMediaClipDialog
        path={media.clipPath}
        onClose={media.closeClip}
        onExtracted={media.finishClip}
      />
      <AudioMediaClipDialog
        path={trimPath}
        name={reference?.name}
        onClose={() => setTrimPath(null)}
        onExtracted={setReference}
      />
    </div>
  );
}
