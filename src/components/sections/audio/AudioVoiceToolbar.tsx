import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Loader2, RefreshCw, Upload } from "lucide-react";
import { Input } from "@/components/ui/input";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";

export function AudioVoiceToolbar({
  query,
  onQueryChange,
  loading,
  onRefresh,
}: {
  query: string;
  onQueryChange: (value: string) => void;
  loading: boolean;
  onRefresh: () => void;
}) {
  const [importing, setImporting] = useState(false);

  const importVoice = async () => {
    setImporting(true);
    try {
      const chosen = await open({
        multiple: false,
        filters: [{ name: "Breeze 音色", extensions: ["breeze"] }],
      });
      if (typeof chosen !== "string") return;
      const info = await api.audioImportVoice(chosen);
      notify.success(
        "音色已导入",
        info.requiresRestart ? "重启声音引擎后可用" : undefined,
      );
    } catch (error) {
      notify.error("导入音色失败", error);
    } finally {
      setImporting(false);
    }
  };

  return (
    <div className="flex items-center gap-1.5">
      <Input
        value={query}
        spellCheck={false}
        placeholder="搜索音色、台词或作品"
        className="h-7 w-44 text-[11px]"
        onChange={(event) => onQueryChange(event.target.value)}
      />
      <button
        type="button"
        title="导入 .breeze 音色"
        disabled={importing}
        className="flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground disabled:opacity-40"
        onClick={() => void importVoice()}
      >
        {importing ? (
          <Loader2 className="size-3.5 animate-spin" />
        ) : (
          <Upload className="size-3.5" />
        )}
      </button>
      <button
        type="button"
        title="刷新音色库"
        disabled={loading}
        className="flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground disabled:opacity-40"
        onClick={onRefresh}
      >
        {loading ? (
          <Loader2 className="size-3.5 animate-spin" />
        ) : (
          <RefreshCw className="size-3.5" />
        )}
      </button>
    </div>
  );
}
