import { ArrowRight } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ProviderPresetGrid } from "@/components/settings/ProviderPresetGrid";
import type { ProviderPreset } from "@/types";

interface OnboardingPresetStepProps {
  preset: ProviderPreset | null;
  onSelect: (preset: ProviderPreset) => void;
  onSkip: () => void;
  onContinue: () => void;
}

export function OnboardingPresetStep({
  preset,
  onSelect,
  onSkip,
  onContinue,
}: OnboardingPresetStepProps) {
  return (
    <>
      <ProviderPresetGrid selectedId={preset?.id ?? null} onSelect={onSelect} />
      <div className="mt-4 flex flex-wrap gap-2">
        <Button variant="ghost" size="sm" onClick={onSkip}>
          稍后设置
        </Button>
      </div>
      <div className="mt-auto flex justify-end pt-6">
        <Button variant="gradient" disabled={!preset} onClick={onContinue}>
          继续 <ArrowRight />
        </Button>
      </div>
    </>
  );
}
