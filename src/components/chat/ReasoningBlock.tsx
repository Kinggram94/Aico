import { useEffect, useState } from "react";
import { ChevronDown, Sparkles } from "lucide-react";
import { cn, formatDuration } from "@/lib/utils";

interface ReasoningBlockProps {
  reasoning: string;
  streaming?: boolean;
  durationMs?: number;
}

export function ReasoningBlock({
  reasoning,
  streaming = false,
  durationMs,
}: ReasoningBlockProps) {
  const [open, setOpen] = useState(streaming);

  useEffect(() => {
    if (!streaming) setOpen(false);
  }, [streaming]);

  if (!reasoning.trim()) return null;

  return (
    <div className="mb-3 overflow-hidden rounded-lg border border-border/70 bg-muted/25">
      <button
        type="button"
        onClick={() => setOpen((value) => !value)}
        className="flex w-full items-center gap-2 px-3 py-2 text-left text-xs text-muted-foreground transition-colors hover:bg-muted/60 hover:text-foreground"
      >
        <Sparkles className={cn("size-3.5 text-accent", streaming && "animate-pulse")} />
        <span className="font-medium">思考过程</span>
        {durationMs ? (
          <span className="text-[11px] text-muted-foreground/70">
            {formatDuration(durationMs)}
          </span>
        ) : null}
        {streaming ? (
          <span className="ml-1 flex items-center gap-1 text-[11px] text-accent">
            <i className="typing-dot" />
            <i className="typing-dot" />
            <i className="typing-dot" />
          </span>
        ) : null}
        <ChevronDown
          className={cn(
            "ml-auto size-3.5 transition-transform duration-200",
            open && "rotate-180",
          )}
        />
      </button>
      <div
        className={cn(
          "grid transition-all duration-200 ease-out",
          open ? "grid-rows-[1fr] opacity-100" : "grid-rows-[0fr] opacity-0",
        )}
      >
        <div className="overflow-hidden">
          <div className="max-h-64 overflow-y-auto whitespace-pre-wrap border-t border-border/60 px-3 py-2.5 text-[12.5px] leading-relaxed text-muted-foreground">
            {reasoning}
            {streaming ? <span className="stream-caret ml-0.5" /> : null}
          </div>
        </div>
      </div>
    </div>
  );
}
