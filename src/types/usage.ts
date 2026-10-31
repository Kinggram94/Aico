/** 按天 × 供应商 × 模型的 token 消耗行（计费口径 = Σ 全部模型请求）。 */
export interface UsageDailyRow {
  day: string;
  /** 旧数据为空串；定价匹配优先用它，回退 model。 */
  providerId: string;
  model: string;
  inputTokens: number;
  cachedTokens: number;
  outputTokens: number;
  totalTokens: number;
  requests: number;
}

export interface UsageConversationRow {
  conversationId: string;
  title: string;
  inputTokens: number;
  outputTokens: number;
  totalTokens: number;
  requests: number;
}

export interface UsageStats {
  daily: UsageDailyRow[];
  conversations: UsageConversationRow[];
}

/** 按定价算费用；未定价（三档全 0）返回 null。 */
export function costOf(
  input: number,
  cached: number,
  output: number,
  pricing: { inputPerMillion: number; cachedInputPerMillion: number; outputPerMillion: number },
): number | null {
  if (
    !(pricing.inputPerMillion > 0) &&
    !(pricing.cachedInputPerMillion > 0) &&
    !(pricing.outputPerMillion > 0)
  ) {
    return null;
  }
  const uncached = Math.max(0, input - cached);
  return (
    (uncached / 1_000_000) * (pricing.inputPerMillion || 0) +
    (cached / 1_000_000) * (pricing.cachedInputPerMillion || 0) +
    (output / 1_000_000) * (pricing.outputPerMillion || 0)
  );
}
