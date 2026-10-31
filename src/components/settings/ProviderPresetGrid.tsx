import { cn } from "@/lib/utils";
import { PROVIDER_PRESETS } from "@/lib/providers";
import type { ProviderPreset } from "@/types";

interface ProviderPresetGridProps {
  selectedId?: string | null;
  onSelect: (preset: ProviderPreset) => void;
}

export function ProviderPresetGrid({ selectedId, onSelect }: ProviderPresetGridProps) {
  return (
    <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
      {PROVIDER_PRESETS.map((preset) => (
        <button
          key={preset.id}
          type="button"
          onClick={() => onSelect(preset)}
          className={cn(
            "flex items-center gap-2 rounded-lg border px-2.5 py-2 text-left transition-all duration-[180ms] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/25",
            selectedId === preset.id
              ? "border-accent/40 bg-accent/10"
              : "border-border/70 bg-card/40 hover:border-accent/25 hover:bg-card",
          )}
        >
          <span
            className={cn(
              "flex size-7 shrink-0 items-center justify-center rounded-md text-[10px] font-semibold",
              selectedId === preset.id
                ? "accent-gradient text-accent-foreground"
                : "bg-muted text-muted-foreground",
            )}
          >
            {preset.abbr}
          </span>
          <span className="min-w-0">
            <span className="block truncate text-[11.5px] font-medium">{preset.name}</span>
            <span className="block truncate text-[9.5px] text-muted-foreground">
              {preset.kind === "local" ? "本地" : "在线"} · {preset.model || "自定义"}
            </span>
          </span>
        </button>
      ))}
    </div>
  );
}
