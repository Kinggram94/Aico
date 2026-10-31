import { useEffect, useState } from "react";
import { Loader2, Save } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useAudioVoiceStore } from "@/stores/audioVoiceStore";
import type { AudioOutput } from "@/types";
import { AUDIO_VOICE_NAME_RE } from "./audioUi";

export type AudioWorkAction =
  | { type: "rename"; output: AudioOutput }
  | { type: "voice"; output: AudioOutput };

export function AudioWorkDialogs({
  action,
  onClose,
  onRenamed,
  onVoiceSaved,
}: {
  action: AudioWorkAction | null;
  onClose: () => void;
  onRenamed: () => void;
  onVoiceSaved: () => void;
}) {
  const [title, setTitle] = useState("");
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [transcript, setTranscript] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const bump = useAudioVoiceStore((state) => state.bump);

  useEffect(() => {
    if (!action) return;
    setTitle(action.output.label);
    setName("");
    setDescription("");
    setTranscript(action.output.text ?? "");
    setError("");
    setSaving(false);
  }, [action]);

  const output = action?.output;

  const saveRename = async () => {
    if (!output?.outputPath) return;
    const next = title.trim();
    if (!next) {
      setError("标题不能为空");
      return;
    }
    setSaving(true);
    setError("");
    try {
      await api.audioRenameOutput(output.outputPath, next);
      notify.success("作品已重命名");
      onRenamed();
      onClose();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSaving(false);
    }
  };

  const saveVoice = async () => {
    if (!output?.outputPath) return;
    const cleanName = name.trim();
    if (!AUDIO_VOICE_NAME_RE.test(cleanName)) {
      setError("名称仅允许字母、数字、- 和 _，最多 64 个字符");
      return;
    }
    if (!transcript.trim()) {
      setError("参考台词不能为空");
      return;
    }
    setSaving(true);
    setError("");
    try {
      await api.audioSaveVoice(
        cleanName,
        output.outputPath,
        transcript.trim(),
        description.trim() || undefined,
      );
      notify.success("音色已保存", cleanName);
      bump();
      onVoiceSaved();
      onClose();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSaving(false);
    }
  };

  return (
    <>
      <Dialog
        open={action?.type === "rename"}
        onOpenChange={(open) => !open && onClose()}
      >
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle className="text-[15px]">重命名作品</DialogTitle>
          </DialogHeader>
          <Input
            value={title}
            disabled={saving}
            placeholder="作品标题"
            className="h-8 text-[12px]"
            onChange={(event) => setTitle(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") void saveRename();
            }}
          />
          {error ? <p className="text-[11px] text-destructive">{error}</p> : null}
          <div className="flex justify-end gap-2">
            <Button variant="outline" size="sm" onClick={onClose}>
              取消
            </Button>
            <Button size="sm" disabled={saving} onClick={() => void saveRename()}>
              {saving ? <Loader2 className="animate-spin" /> : null}
              保存
            </Button>
          </div>
        </DialogContent>
      </Dialog>

      <Dialog
        open={action?.type === "voice"}
        onOpenChange={(open) => !open && onClose()}
      >
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle className="text-[15px]">保存为音色</DialogTitle>
          </DialogHeader>
          <div className="truncate text-[12px] text-muted-foreground">
            {output?.label}
          </div>
          <Input
            value={name}
            disabled={saving}
            placeholder="音色名称，例如 harbour_01"
            className="h-8 text-[12px]"
            onChange={(event) => setName(event.target.value.trim())}
          />
          <Input
            value={description}
            disabled={saving}
            placeholder="描述（可选）"
            className="h-8 text-[12px]"
            onChange={(event) => setDescription(event.target.value)}
          />
          <div>
            <div className="mb-1 text-[12px] text-muted-foreground">参考台词</div>
            <Textarea
              value={transcript}
              disabled={saving}
              spellCheck={false}
              placeholder="与作品音频逐字对应的台词"
              className="min-h-[68px] text-[13px]"
              onChange={(event) => setTranscript(event.target.value)}
            />
          </div>
          <p className="text-[10.5px] text-muted-foreground/80">
            名称仅字母、数字、- 和 _；已自动填入作品生成文本，可手动校正。
          </p>
          {error ? <p className="text-[11px] text-destructive">{error}</p> : null}
          <div className="flex justify-end gap-2">
            <Button variant="outline" size="sm" onClick={onClose}>
              取消
            </Button>
            <Button size="sm" disabled={saving} onClick={() => void saveVoice()}>
              {saving ? <Loader2 className="animate-spin" /> : <Save />}
              保存音色
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </>
  );
}
