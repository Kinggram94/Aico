import { ArrowUp, Loader2, Square } from "lucide-react";
import { cn } from "@/lib/utils";

interface ComposerSendButtonProps {
  running: boolean;
  busy: boolean;
  sending: boolean;
  submitting: boolean;
  canSend: boolean;
  onSend: () => void;
  onStop: () => void;
}

export function ComposerSendButton({
  running,
  busy,
  sending,
  submitting,
  canSend,
  onSend,
  onStop,
}: ComposerSendButtonProps) {
  if (running) {
    return (
      <button
        type="button"
        className="ml-0.5 flex size-7 shrink-0 items-center justify-center rounded-[10px] bg-secondary text-foreground transition-colors duration-[180ms] hover:bg-secondary/70"
        title="停止生成"
        onClick={onStop}
      >
        <Square className="size-3 fill-current" />
      </button>
    );
  }

  const disabled = busy || !canSend;
  return (
    <button
      type="button"
      className={cn(
        "ml-0.5 flex size-7 shrink-0 items-center justify-center rounded-[10px] transition-all duration-[180ms]",
        disabled
          ? "bg-foreground/[0.08] text-foreground/35"
          : "bg-foreground text-background hover:opacity-85",
      )}
      title="发送"
      disabled={disabled}
      onClick={onSend}
    >
      {sending || submitting ? (
        <Loader2 className="size-3.5 animate-spin" />
      ) : (
        <ArrowUp className="size-3.5" strokeWidth={2} />
      )}
    </button>
  );
}
