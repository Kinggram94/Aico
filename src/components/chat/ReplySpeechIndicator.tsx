import { Loader2, Square, Volume2 } from "lucide-react";
import { useReplySpeechStore } from "@/stores/replySpeechStore";

export function ReplySpeechIndicator() {
  const phase = useReplySpeechStore((state) => state.phase);
  if (phase === "idle") return null;

  return (
    <button
      type="button"
      title="停止朗读"
      className="no-drag flex h-7 shrink-0 items-center gap-1.5 rounded-md px-2 text-[11px] text-muted-foreground transition-colors hover:bg-muted/60 hover:text-foreground"
      onClick={() => useReplySpeechStore.getState().stopSpeech()}
    >
      {phase === "loading" ? (
        <Loader2 className="size-3.5 animate-spin" />
      ) : (
        <Volume2 className="size-3.5" />
      )}
      <span className="hidden sm:inline">朗读中</span>
      <Square className="size-3" />
    </button>
  );
}
