import { cn } from "@/lib/utils";

export function StreamingDots({ className }: { className?: string }) {
  return (
    <span className={cn("inline-flex items-center gap-1 text-accent", className)}>
      <i className="typing-dot" />
      <i className="typing-dot" />
      <i className="typing-dot" />
    </span>
  );
}
