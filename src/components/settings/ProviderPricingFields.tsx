import { Input } from "@/components/ui/input";
import type { ProviderPricing } from "@/types/settings";

/** 供应商定价（可选）：每百万 token 三档单价 + 币种。全 0 视为未定价。 */
export function ProviderPricingFields({
  value,
  onChange,
}: {
  value: ProviderPricing;
  onChange: (next: ProviderPricing) => void;
}) {
  const set = (patch: Partial<ProviderPricing>) => onChange({ ...value, ...patch });
  const numberField = (label: string, key: keyof ProviderPricing) => (
    <label className="flex items-center gap-2 text-[11px] text-muted-foreground">
      <span className="w-16 shrink-0">{label}</span>
      <Input
        type="number"
        min={0}
        step="any"
        value={String(value[key])}
        onChange={(event) => {
          const parsed = Number(event.target.value);
          set({ [key]: Number.isFinite(parsed) && parsed >= 0 ? parsed : 0 } as Partial<ProviderPricing>);
        }}
        className="h-8 flex-1 font-mono text-xs"
        placeholder="0"
      />
    </label>
  );
  return (
    <div className="space-y-2">
      <div className="flex items-center justify-between">
        <span className="text-[11.5px] font-medium">单价（每百万 token，可选）</span>
        <Input
          value={value.currency}
          onChange={(event) => set({ currency: event.target.value.slice(0, 3) })}
          className="h-7 w-14 px-2 text-center text-xs"
          placeholder="¥"
        />
      </div>
      <div className="grid gap-2 sm:grid-cols-3">
        {numberField("输入", "inputPerMillion")}
        {numberField("缓存输入", "cachedInputPerMillion")}
        {numberField("输出", "outputPerMillion")}
      </div>
    </div>
  );
}
