export interface TurnRecord {
  id: string;
  time: string;
  prefillTps?: number | null;
  decodeTps?: number | null;
  prefillTokens?: number | null;
  decodeTokens?: number | null;
  cachedTokens?: number | null;
  ttftMs?: number | null;
}

function pickNumber(source: unknown, paths: string[]): number | null {
  for (const path of paths) {
    let value: unknown = source;
    for (const key of path.split(".")) {
      if (value && typeof value === "object" && key in (value as Record<string, unknown>)) {
        value = (value as Record<string, unknown>)[key];
      } else {
        value = undefined;
        break;
      }
    }
    if (typeof value === "number" && Number.isFinite(value)) return value;
  }
  return null;
}

/** 兼容 NInfer --request-log-jsonl 与 llama.cpp /slots 两种字段口径。 */
export function toTurn(value: Record<string, unknown>, index: number): TurnRecord | null {
  // NInfer request_done 事件：字段口径与 llama.cpp 完全不同，单独映射
  if (value.event === "request_done") {
    const completionTokens = pickNumber(value, ["result.completion_tokens"]);
    const decodeSeconds = pickNumber(value, [
      "engine_timing.decode.device_wait_exposed_seconds",
    ]);
    const totalDeviceSeconds = pickNumber(value, [
      "engine_timing.device_wait_exposed_seconds",
    ]);
    const queueWaitSeconds = pickNumber(value, ["engine_timing.queue_wait_seconds"]);
    const computedPrefill = pickNumber(value, ["result.computed_prefill_tokens"]);
    const prefillSeconds =
      totalDeviceSeconds != null && decodeSeconds != null
        ? totalDeviceSeconds - decodeSeconds
        : null;
    const record: TurnRecord = {
      id: String(
        pickNumber(value, ["request.request_id"]) ?? `ninfer-${index}`,
      ),
      time: new Date(
        typeof value.timestamp_unix_ms === "number"
          ? value.timestamp_unix_ms
          : Date.now(),
      ).toLocaleTimeString(),
      prefillTps:
        computedPrefill != null && prefillSeconds != null && prefillSeconds > 0
          ? computedPrefill / prefillSeconds
          : null,
      decodeTps:
        completionTokens != null && decodeSeconds != null && decodeSeconds > 0
          ? completionTokens / decodeSeconds
          : null,
      prefillTokens: pickNumber(value, ["result.prompt_tokens"]),
      decodeTokens: completionTokens,
      cachedTokens: pickNumber(value, ["result.prefix_cache_hit_tokens"]),
      ttftMs:
        prefillSeconds != null
          ? (prefillSeconds + (queueWaitSeconds ?? 0)) * 1000
          : null,
    };
    return record;
  }
  const record: TurnRecord = {
    id: String(value.request_id ?? value.id ?? value.id_task ?? index),
    time: new Date().toLocaleTimeString(),
    prefillTps: pickNumber(value, [
      "timings.prompt_per_second",
      "prompt_per_second",
      "timings.prompt_tps",
    ]),
    decodeTps: pickNumber(value, [
      "timings.predicted_per_second",
      "predicted_per_second",
      "timings.predicted_tps",
    ]),
    prefillTokens: pickNumber(value, [
      "timings.prompt_n",
      "prompt_n",
      "usage.prompt_tokens",
      "n_prompt_tokens",
    ]),
    decodeTokens: pickNumber(value, [
      "timings.predicted_n",
      "predicted_n",
      "usage.completion_tokens",
      "n_decoded",
    ]),
    cachedTokens: pickNumber(value, ["timings.cache_n", "cache_n", "n_prompt_tokens_cache"]),
    ttftMs: pickNumber(value, ["timings.ttft_ms", "ttft_ms", "queue_wait_ms", "timings.queue_ms"]),
  };
  const hasData =
    record.prefillTps != null ||
    record.decodeTps != null ||
    record.decodeTokens != null ||
    record.prefillTokens != null;
  return hasData ? record : null;
}
