import { useState } from "react";
import { ChevronDown } from "lucide-react";
import { Input } from "@/components/ui/input";

export function AudioAdvancedFields({
  cfg,
  seed,
  temperature,
  topK,
  splitChars,
  onCfgChange,
  onSeedChange,
  onTemperatureChange,
  onTopKChange,
  onSplitChange,
}: {
  cfg: string;
  seed: string;
  temperature: string;
  topK: string;
  splitChars: string;
  onCfgChange: (value: string) => void;
  onSeedChange: (value: string) => void;
  onTemperatureChange: (value: string) => void;
  onTopKChange: (value: string) => void;
  onSplitChange: (value: string) => void;
}) {
  const [open, setOpen] = useState(false);

  return (
    <>
      <div className="mt-3 grid grid-cols-2 gap-3">
        <div>
          <div className="mb-1.5 text-[12px] text-muted-foreground">CFG 比例</div>
          <Input
            value={cfg}
            inputMode="decimal"
            className="h-8 text-[12px] tabular-nums"
            onChange={(event) => onCfgChange(event.target.value)}
          />
        </div>
        <div>
          <div className="mb-1.5 text-[12px] text-muted-foreground">种子</div>
          <Input
            value={seed}
            inputMode="numeric"
            className="h-8 text-[12px] tabular-nums"
            onChange={(event) => onSeedChange(event.target.value)}
          />
        </div>
      </div>

      <div className="mt-2 border-t border-divider pt-2.5">
        <button
          type="button"
          className="flex items-center gap-1 text-[12px] text-muted-foreground hover:text-foreground"
          onClick={() => setOpen((value) => !value)}
        >
          高级参数
          <ChevronDown className={open ? "size-3.5 rotate-180" : "size-3.5"} />
        </button>
        {open ? (
          <div className="mt-2 grid grid-cols-3 gap-2">
            <div>
              <div className="mb-1 text-[11px] text-muted-foreground">温度</div>
              <Input
                value={temperature}
                inputMode="decimal"
                placeholder="默认"
                className="h-8 text-[12px]"
                onChange={(event) => onTemperatureChange(event.target.value)}
              />
            </div>
            <div>
              <div className="mb-1 text-[11px] text-muted-foreground">Top-K</div>
              <Input
                value={topK}
                inputMode="numeric"
                placeholder="默认"
                className="h-8 text-[12px]"
                onChange={(event) => onTopKChange(event.target.value)}
              />
            </div>
            <div>
              <div className="mb-1 text-[11px] text-muted-foreground">分段长度</div>
              <Input
                value={splitChars}
                inputMode="numeric"
                className="h-8 text-[12px]"
                onChange={(event) => onSplitChange(event.target.value)}
              />
            </div>
          </div>
        ) : null}
      </div>
    </>
  );
}
