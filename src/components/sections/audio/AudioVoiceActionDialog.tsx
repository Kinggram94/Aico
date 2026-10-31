import { useEffect, useState } from "react";
import { Loader2, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Textarea } from "@/components/ui/textarea";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useAudioVoiceStore } from "@/stores/audioVoiceStore";
import type { AudioVoice } from "@/types";
import {
  AudioVoiceMetadataFields,
  type AudioVoiceMetadataRow,
} from "./AudioVoiceMetadataFields";
import { AudioVoiceExportButton } from "./AudioVoiceExportButton";
import { AUDIO_VOICE_FIELD_RE } from "./audioUi";

export type AudioVoiceAction = "edit" | "delete";

export function AudioVoiceActionDialog({
  voice,
  action,
  onClose,
  onChanged,
}: {
  voice: AudioVoice | null;
  action: AudioVoiceAction | null;
  onClose: () => void;
  onChanged: () => void;
}) {
  const [description, setDescription] = useState("");
  const [metadataRows, setMetadataRows] = useState<AudioVoiceMetadataRow[]>([]);
  const [fieldError, setFieldError] = useState("");
  const [saving, setSaving] = useState(false);
  const bump = useAudioVoiceStore((state) => state.bump);

  useEffect(() => {
    setDescription(voice?.description ?? "");
    setMetadataRows(
      Object.entries(voice?.metadata ?? {}).map(([key, value]) => ({
        key,
        value: String(value),
      })),
    );
    setFieldError("");
  }, [voice?.id, action]);

  const buildMetadata = (): Record<string, string | null> | null => {
    const next: Record<string, string | null> = {};
    for (const row of metadataRows) {
      const key = row.key.trim();
      if (!key && !row.value.trim()) continue;
      if (!AUDIO_VOICE_FIELD_RE.test(key) || key === "description") {
        setFieldError(key || "（空）");
        return null;
      }
      next[key] = row.value;
    }
    for (const key of Object.keys(voice?.metadata ?? {})) {
      if (!(key in next)) next[key] = null;
    }
    return next;
  };

  const saveDescription = async () => {
    if (!voice) return;
    setFieldError("");
    const metadata = buildMetadata();
    if (!metadata) return;
    setSaving(true);
    try {
      await api.audioUpdateVoice(voice.id, description.trim(), metadata);
      notify.success("音色信息已更新");
      bump();
      onChanged();
      onClose();
    } catch (error) {
      notify.error("保存音色信息失败", error);
    } finally {
      setSaving(false);
    }
  };

  const removeVoice = async () => {
    if (!voice) return;
    setSaving(true);
    try {
      await api.audioDeleteVoice(voice.id, true);
      notify.success("音色已删除");
      bump();
      onChanged();
      onClose();
    } catch (error) {
      notify.error("删除音色失败", error);
    } finally {
      setSaving(false);
    }
  };

  return (
    <>
      <Dialog
        open={action === "edit" && Boolean(voice)}
        onOpenChange={(open) => !open && onClose()}
      >
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle className="text-[15px]">编辑音色信息</DialogTitle>
          </DialogHeader>
          <div className="text-[12px] text-muted-foreground">{voice?.id}</div>
          <Textarea
            value={description}
            spellCheck={false}
            placeholder="描述这个音色的特点，方便以后挑选。"
            className="min-h-[76px] text-[13px]"
            onChange={(event) => setDescription(event.target.value)}
          />
          <AudioVoiceMetadataFields
            rows={metadataRows}
            disabled={saving}
            onChange={setMetadataRows}
          />
          {fieldError ? (
            <p className="text-[10.5px] text-destructive">
              字段名只能用字母、数字、. - _，且不能是 description：{fieldError}
            </p>
          ) : null}
          <div className="flex justify-end gap-2">
            <AudioVoiceExportButton voice={voice} />
            <Button variant="outline" size="sm" onClick={onClose}>
              取消
            </Button>
            <Button size="sm" disabled={saving} onClick={() => void saveDescription()}>
              {saving ? <Loader2 className="animate-spin" /> : null}
              保存
            </Button>
          </div>
        </DialogContent>
      </Dialog>

      <Dialog
        open={action === "delete" && Boolean(voice)}
        onOpenChange={(open) => !open && onClose()}
      >
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle className="text-[15px]">删除音色</DialogTitle>
          </DialogHeader>
          <p className="text-[12px] leading-relaxed text-muted-foreground">
            将从声音库移除「{voice?.id}」。
            {voice?.saved ? "对应的 .breeze 文件也会一并删除，无法恢复。" : "临时音色重启引擎后本来就会消失。"}
          </p>
          <div className="flex justify-end gap-2">
            <Button variant="outline" size="sm" onClick={onClose}>
              取消
            </Button>
            <Button
              variant="destructive"
              size="sm"
              disabled={saving}
              onClick={() => void removeVoice()}
            >
              {saving ? <Loader2 className="animate-spin" /> : <Trash2 />}
              删除
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </>
  );
}
