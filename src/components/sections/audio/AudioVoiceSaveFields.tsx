import { useState } from "react";
import { Loader2, Save } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useAudioVoiceStore } from "@/stores/audioVoiceStore";
import { AUDIO_VOICE_NAME_RE } from "./audioUi";

export function AudioVoiceSaveFields({
  disabled,
  referenceReady,
  referencePath,
  refText,
  saveVoice,
  name,
  description,
  onToggle,
  onChangeName,
  onChangeDescription,
}: {
  disabled: boolean;
  referenceReady: boolean;
  referencePath: string | null;
  refText: string;
  saveVoice: boolean;
  name: string;
  description: string;
  onToggle: (value: boolean) => void;
  onChangeName: (value: string) => void;
  onChangeDescription: (value: string) => void;
}) {
  const [saving, setSaving] = useState(false);
  const bump = useAudioVoiceStore((state) => state.bump);
  const cleanName = name.trim();
  const nameInvalid = Boolean(cleanName) && !AUDIO_VOICE_NAME_RE.test(cleanName);
  const canSave = Boolean(
    saveVoice &&
      !disabled &&
      !saving &&
      referenceReady &&
      referencePath &&
      refText.trim() &&
      cleanName &&
      !nameInvalid,
  );

  const save = async () => {
    if (!canSave || !referencePath) return;
    setSaving(true);
    try {
      const voice = await api.audioSaveVoice(
        cleanName,
        referencePath,
        refText.trim(),
        description.trim() || undefined,
      );
      notify.success("音色已保存", voice.id);
      bump();
    } catch (error) {
      notify.error("保存音色失败", error);
    } finally {
      setSaving(false);
    }
  };

  return (
    <>
      <div className="mt-2 flex items-center justify-between rounded-lg border border-border/60 px-3 py-2">
        <span className="text-[12px] text-foreground/80">保存为音色</span>
        <Switch
          checked={saveVoice}
          disabled={disabled || !referenceReady}
          onCheckedChange={onToggle}
        />
      </div>
      {saveVoice ? (
        <div className="mt-1.5 space-y-1.5">
          <Input
            value={name}
            disabled={disabled || saving}
            placeholder="音色名称，例如 harbour_01"
            className="h-8 text-[12px]"
            onChange={(event) => onChangeName(event.target.value.trim())}
          />
          <Input
            value={description}
            disabled={disabled || saving}
            placeholder="描述（可选）"
            className="h-8 text-[12px]"
            onChange={(event) => onChangeDescription(event.target.value)}
          />
          <div className="flex items-center justify-between gap-2">
            <p
              className={
                nameInvalid
                  ? "text-[10.5px] text-destructive"
                  : "text-[10.5px] text-muted-foreground/80"
              }
            >
              {nameInvalid
                ? "仅字母、数字、- 和 _，最多 64 个字符。"
                : "名字合法且台词已填写即可保存。"}
            </p>
            <Button
              variant="outline"
              size="sm"
              className="h-7 shrink-0 px-2.5 text-[11px]"
              disabled={!canSave}
              onClick={() => void save()}
            >
              {saving ? <Loader2 className="animate-spin" /> : <Save />}
              保存音色
            </Button>
          </div>
        </div>
      ) : null}
    </>
  );
}
