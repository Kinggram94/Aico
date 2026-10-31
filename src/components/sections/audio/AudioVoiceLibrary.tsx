import { useCallback, useEffect, useState } from "react";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import type { AudioOutput, AudioVoice } from "@/types";
import { AudioWorkSection } from "./AudioWorkSection";
import { AudioVoiceActionDialog } from "./AudioVoiceActionDialog";
import type { AudioVoiceAction } from "./AudioVoiceActionDialog";
import { AudioVoiceRow } from "./AudioVoiceRow";
import { AudioVoiceToolbar } from "./AudioVoiceToolbar";
import { useAudioLibraryPreview } from "./useAudioLibraryPreview";

export function AudioVoiceLibrary({
  outputs,
  activePath,
  playing,
  elapsed,
  duration,
  onUseVoice,
  onPlayOutput,
  onRevealOutput,
  onDeletedOutput,
  onUseOutputAsReference,
  onSendOutputToConvert,
  onRenamed,
}: {
  outputs: AudioOutput[];
  activePath: string | null;
  playing: boolean;
  elapsed: number;
  duration: number;
  onUseVoice: (id: string) => void;
  onPlayOutput: (output: AudioOutput) => void;
  onRevealOutput: (path: string) => void;
  onDeletedOutput: (path: string) => void;
  onUseOutputAsReference: (output: AudioOutput) => void;
  onSendOutputToConvert: (output: AudioOutput) => void;
  onRenamed: () => void;
}) {
  const [voices, setVoices] = useState<AudioVoice[]>([]);
  const [loading, setLoading] = useState(true);
  const [query, setQuery] = useState("");
  const [action, setAction] = useState<AudioVoiceAction | null>(null);
  const [target, setTarget] = useState<AudioVoice | null>(null);
  const defaultVoiceId = useConfigStore(
    (state) => state.settings.audio.defaultVoiceId,
  );
  const update = useConfigStore((state) => state.updateSettings);
  const flush = useConfigStore((state) => state.flushSettings);
  const preview = useAudioLibraryPreview();

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const list = await api.audioListVoices();
      setVoices(
        [...list].sort(
          (left, right) => Number(Boolean(right.saved)) - Number(Boolean(left.saved)),
        ),
      );
      const current = useConfigStore.getState().settings.audio.defaultVoiceId;
      if (current && !list.some((voice) => voice.id === current)) {
        update({ audio: { defaultVoiceId: "" } });
        void flush();
      }
    } catch (error) {
      notify.error("读取音色库失败", error);
    } finally {
      setLoading(false);
    }
  }, [update, flush]);

  useEffect(() => {
    void load();
  }, [load]);

  const setDefault = (id: string) => {
    update({ audio: { defaultVoiceId: id } });
    void flush();
    notify.success("已设为 Aico 朗读音色", id);
  };


  const openAction = (voice: AudioVoice, next: AudioVoiceAction) => {
    setTarget(voice);
    setAction(next);
  };

  const keyword = query.trim().toLowerCase();
  const filteredVoices = keyword
    ? voices.filter((voice) =>
        [
          voice.id,
          voice.description ?? "",
          voice.refText ?? "",
          ...Object.entries(voice.metadata ?? {}).flat(),
        ]
          .join("\n")
          .toLowerCase()
          .includes(keyword),
      )
    : voices;

  return (
    <div className="mt-5 space-y-6">
      <section>
        <div className="mb-2 flex items-center justify-between gap-2">
          <div className="text-[13px] font-medium text-muted-foreground">
            音色 {filteredVoices.length ? `· ${filteredVoices.length}` : ""}
          </div>
          <AudioVoiceToolbar
            query={query}
            onQueryChange={setQuery}
            loading={loading}
            onRefresh={() => void load()}
          />
        </div>

        <div className="overflow-hidden rounded-xl border border-border/70 bg-card/70">
          {filteredVoices.length ? (
            filteredVoices.map((voice) => (
              <AudioVoiceRow
                key={voice.id}
                voice={voice}
                isDefault={voice.id === defaultVoiceId}
                onUse={() => onUseVoice(voice.id)}
                onSetDefault={() => setDefault(voice.id)}
                onEdit={() => openAction(voice, "edit")}
                onDelete={() => openAction(voice, "delete")}
                previewing={
                  Boolean(voice.referencePath) &&
                  preview.playingPath === voice.referencePath
                }
                onPreview={() => preview.toggle(voice.referencePath ?? null)}
              />
            ))
          ) : (
            <div className="px-4 py-6 text-center text-[11.5px] text-muted-foreground">
              {loading
                ? "正在读取音色库…"
                : keyword
                  ? "没有匹配的音色。"
                  : "还没有音色，去声音克隆里保存一个。"}
            </div>
          )}
        </div>
      </section>

      <AudioWorkSection
        outputs={outputs}
        query={query}
        activePath={activePath}
        playing={playing}
        elapsed={elapsed}
        duration={duration}
        onPlay={onPlayOutput}
        onReveal={onRevealOutput}
        onDeleted={onDeletedOutput}
        onUseAsReference={onUseOutputAsReference}
        onSendToConvert={onSendOutputToConvert}
        onRenamed={onRenamed}
        onVoiceSaved={() => void load()}
      />

      <AudioVoiceActionDialog
        voice={target}
        action={action}
        onClose={() => {
          setAction(null);
          setTarget(null);
        }}
        onChanged={() => void load()}
      />
    </div>
  );
}
