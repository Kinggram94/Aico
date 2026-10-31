import { CheckCircle2, XCircle } from "lucide-react";
import { cn } from "@/lib/utils";
import type { ProviderTestResult } from "@/types";

export function ProviderTestBanner({ result }: { result: ProviderTestResult }) {
  return (
    <div
      className={cn(
        "flex items-start gap-2 rounded-lg border px-3 py-2 text-xs leading-relaxed",
        result.ok
          ? "border-success/25 bg-success/10 text-success"
          : "border-destructive/25 bg-destructive/10 text-destructive",
      )}
    >
      {result.ok ? (
        <CheckCircle2 className="mt-0.5 size-3.5 shrink-0" />
      ) : (
        <XCircle className="mt-0.5 size-3.5 shrink-0" />
      )}
      <span>
        {result.message}
        {result.latencyMs ? ` · ${result.latencyMs}ms` : ""}
      </span>
    </div>
  );
}
