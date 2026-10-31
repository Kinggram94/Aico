import { AlertTriangle } from "lucide-react";

export function WorkflowPromptWarning({ note }: { note: string }) {
  return (
    <div className="mt-2 flex items-start gap-1.5 rounded-md border border-amber-500/25 bg-amber-500/10 px-2.5 py-1.5 text-[10.5px] leading-relaxed text-amber-700 dark:text-amber-400">
      <AlertTriangle className="mt-0.5 size-3 shrink-0" />
      <span>{note}</span>
    </div>
  );
}
