import { Input } from "@/components/ui/input";

export function AudioConvertAdvanced({
  cfg,
  seed,
  temperature,
  topK,
  keep,
  keepValue,
  onCfgChange,
  onSeedChange,
  onTemperatureChange,
  onTopKChange,
  onKeepChange,
}: {
  cfg: string;
  seed: string;
  temperature: string;
  topK: string;
  keep: string;
  keepValue: number;
  onCfgChange: (value: string) => void;
  onSeedChange: (value: string) => void;
  onTemperatureChange: (value: string) => void;
  onTopKChange: (value: string) => void;
  onKeepChange: (value: string) => void;
}) {
  return (
    <>
      <div className="mt-4 grid grid-cols-[1fr_1fr_96px] gap-3">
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
        <div>
          <div className="mb-1.5 text-[12px] text-muted-foreground">保留旋律</div>
          <Input
            value={keep}
            inputMode="numeric"
            className="h-8 text-[12px] tabular-nums"
            onChange={(event) => onKeepChange(event.target.value)}
            onBlur={() => onKeepChange(String(keepValue))}
          />
        </div>
      </div>
      <div className="mt-3 grid grid-cols-2 gap-3">
        <div>
          <div className="mb-1.5 text-[12px] text-muted-foreground">温度</div>
          <Input
            value={temperature}
            inputMode="decimal"
            placeholder="默认 0.3"
            className="h-8 text-[12px] tabular-nums"
            onChange={(event) => onTemperatureChange(event.target.value)}
          />
        </div>
        <div>
          <div className="mb-1.5 text-[12px] text-muted-foreground">Top-K</div>
          <Input
            value={topK}
            inputMode="numeric"
            placeholder="默认 1"
            className="h-8 text-[12px] tabular-nums"
            onChange={(event) => onTopKChange(event.target.value)}
          />
        </div>
      </div>
      <p className="mt-2 text-[10.5px] leading-relaxed text-muted-foreground/80">
        整段返回，不流式；保留旋律语音用 0，唱歌可试 1–2，超过 2 可能不稳定。
      </p>
    </>
  );
}
