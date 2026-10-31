import type { LlmConfig, LlmProfile } from "@/types";

/** 每个模型只展示自己的预设；旧配置没有 modelId 时回退到全部，等待后端迁移。 */
export function profilesForModel(
  config: LlmConfig,
  modelId: string,
): LlmProfile[] {
  const own = config.profiles.filter((profile) => profile.modelId === modelId);
  return own.length ? own : config.profiles;
}
