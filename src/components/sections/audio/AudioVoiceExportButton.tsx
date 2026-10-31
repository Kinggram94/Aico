import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Download, Loader2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import type { AudioVoice } from "@/types";

export function AudioVoiceExportButton({ voice }: { voice: AudioVoice | null }) {
  const [exporting, setExporting] = useState(false);
  if (!voice || !voice.saved) return null;

  const exportVoice = async () => {
    setExporting(true);
    try {
      const directory = await open({
        directory: true,
        multiple: false,
        title: "导出音色到文件夹",
      });
      if (typeof directory !== "string") return;
      const result = await api.audioExportVoice(voice.id, directory);
      notify.success(
        "音色已导出",
        result.wavPath
          ? `${voice.id}.breeze + 参考 WAV`
          : `${voice.id}.breeze（没有参考 WAV）`,
      );
    } catch (error) {
      notify.error("导出音色失败", error);
    } finally {
      setExporting(false);
    }
  };

  return (
    <Button
      variant="outline"
      size="sm"
      className="mr-auto"
      disabled={exporting}
      onClick={() => void exportVoice()}
    >
      {exporting ? <Loader2 className="animate-spin" /> : <Download />}
      导出
    </Button>
  );
}
