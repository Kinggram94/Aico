import type { LlmProfile } from "@/types";

function readFlag(input: string, flags: string[]): string | null {
  for (const flag of flags) {
    const escaped = flag.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    const match = input.match(
      new RegExp(`(?:^|\\s)${escaped}(?:=|\\s+)(?:"([^"]*)"|'([^']*)'|(\\S+))`),
    );
    const value = match?.[1] ?? match?.[2] ?? match?.[3];
    if (value) return value;
  }
  return null;
}

function formatContext(value: number): string {
  return `${value >= 1024 ? `${Math.round(value / 1024)}K` : value} 上下文`;
}

function formatKv(value: string): string {
  return `${value.toUpperCase()} KV`;
}

/**
 * Profile chips shown on the model card/row.
 *
 * Experimental profiles do not launch the normal context/parallel/KV fields;
 * their summary must come from the flags the user injected in Extra Arguments.
 */
export function profileChips(profile: LlmProfile | undefined): string[] {
  if (!profile) return [];
  if (!profile.experimental) {
    return [
      profile.kvDtype ? formatKv(profile.kvDtype) : null,
      formatContext(profile.contextSize),
      `${profile.parallel} Slots`,
    ].filter(Boolean) as string[];
  }

  const args = profile.extraArgs;
  const context = Number(readFlag(args, ["--max-context", "--ctx-size", "-c"]));
  const slots = Number(readFlag(args, ["--max-concurrency", "--parallel", "-np"]));
  let kv = readFlag(args, ["--kv-dtype"]);
  if (!kv) {
    const k = readFlag(args, ["--cache-type-k"]);
    const v = readFlag(args, ["--cache-type-v"]);
    kv = k && v ? `${k}/${v}` : k ?? v;
  }

  const chips = [
    kv ? formatKv(kv) : null,
    Number.isFinite(context) && context > 0 ? formatContext(context) : null,
    Number.isFinite(slots) && slots > 0 ? `${slots} Slots` : null,
  ].filter(Boolean) as string[];

  return chips.length ? chips : ["自定义参数"];
}
