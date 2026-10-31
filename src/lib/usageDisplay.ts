import { useConfigStore } from "@/stores/configStore";

export function compactTokens(value: number): string {
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(2)}M`;
  if (value >= 1_000) return `${(value / 1_000).toFixed(1)}K`;
  return String(value);
}

export function compactCost(value: number, currency: string): string {
  const symbol = currency || "¥";
  if (value >= 100) return `${symbol}${value.toFixed(0)}`;
  if (value >= 1) return `${symbol}${value.toFixed(2)}`;
  return `${symbol}${value.toFixed(4)}`;
}

/** 定价匹配：优先稳定 providerId，旧数据没有 ID 时再按模型名匹配。 */
export function matchPricing(model: string, providerId?: string) {
  const providers = useConfigStore.getState().providers;
  if (providerId) {
    const provider = providers.find((item) => item.id === providerId);
    if (provider) return provider.pricing ?? null;
  }
  const exact = providers.find((item) => item.model && item.model === model);
  if (exact?.pricing) return exact.pricing;
  const loose = providers.find(
    (item) => item.model && (model.includes(item.model) || item.model.includes(model)),
  );
  return loose?.pricing ?? null;
}
