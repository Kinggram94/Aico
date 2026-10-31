import type { LlmProfile } from "@/types";

const base: LlmProfile = {
  id: "",
  modelId: null,
  name: "",
  description: "",
  experimental: false,
  host: "0.0.0.0",
  port: 9931,
  gpuLayers: 35,
  contextSize: 8192,
  threads: 8,
  parallel: 1,
  batchSize: 512,
  ubatchSize: 256,
  flashAttention: true,
  ncmoeLayers: 0,
  mtp: false,
  mtpDraftPath: null,
  specDraftNMax: 3,
  cacheTypeK: "f32",
  cacheTypeV: "f32",
  jinja: true,
  reasoning: "auto",
  reasoningEffort: "auto",
  reasoningBudget: -1,
  loadMode: "mmap",
  temperature: 0.7,
  topP: 0.9,
  minP: 0.05,
  repeatPenalty: 1.1,
  extraArgs: "",
  mmprojPath: null,
  noMmprojOffload: false,
  engineId: null,
  kvDtype: null,
  prefillChunk: null,
  fastPrefillKernel: null,
  cudaMemoryPolicy: null,
  deviceIndex: null,
  deviceProfile: null,
  chatTemplatePath: null,
  deviceProfilePath: null,
  specMtp: null,
  draftTokens: null,
  adaptiveMtp: null,
  ngramDraftTokens: null,
  hostCacheMib: null,
  kvCapacity: null,
  kvmemBudget: null,
  kvmemGenReserve: null,
  kvmemHostMib: null,
  kvmemSessions: null,
  defaultMaxTokens: null,
  topK: null,
  seed: null,
  cudaGraphAllowanceMib: null,
  vision: null,
  visionCpu: null,
  visionResidency: null,
  visionMaxMerged: null,
  mediaCacheMib: null,
  mediaLiveMib: null,
  mediaPreprocessThreads: null,
  gdnStateFp16: null,
  useAltPrefixCaching: null,
  deviceSnapshotSlots: null,
  preserveThinking: null,
};

/** 所有模型共用一个默认模板；引擎专属参数在模板内部带默认值，不再预置多套。 */
const GGUF_TEMPLATE: LlmProfile = {
  ...base,
  id: "tpl-default",
  name: "默认模板",
  description: "统一默认参数；打开实验模式后可用自定义注入覆盖",
};

// NInfer 默认参数：对齐官方 64K 推荐配置；对外仍只显示“默认模板”。
const NINFER_TEMPLATE: LlmProfile = {
  ...base,
  id: "tpl-default",
  name: "默认模板",
  description: "NInfer 推荐参数；打开实验模式后可用自定义注入覆盖",
  host: "127.0.0.1",
  port: 18081,
  gpuLayers: 99,
  contextSize: 65536,
  reasoning: "on",
  reasoningEffort: "xhigh",
  temperature: 1.0,
  topP: 0.95,
  minP: 0.0,
  repeatPenalty: 1.0,
  kvDtype: "k8v4",
  prefillChunk: 256,
  fastPrefillKernel: false,
  cudaMemoryPolicy: "default",
  deviceIndex: 0,
  deviceProfile: "auto",
  specMtp: true,
  draftTokens: 4,
  adaptiveMtp: true,
  ngramDraftTokens: 31,
  hostCacheMib: 6144,
  kvCapacity: 65536,
  defaultMaxTokens: 0,
  topK: 20,
  seed: 42,
  cudaGraphAllowanceMib: 72,
  gdnStateFp16: true,
  useAltPrefixCaching: true,
  deviceSnapshotSlots: 1,
  preserveThinking: true,
  kvmemBudget: 36864,
  kvmemGenReserve: 16384,
  kvmemHostMib: 16384,
  kvmemSessions: 1,
};

export function templatesFor(path: string): LlmProfile[] {
  return path.toLowerCase().endsWith(".ninfer")
    ? [NINFER_TEMPLATE]
    : [GGUF_TEMPLATE];
}

/** 导入模型时只创建一个默认预设，并返回它的 id。 */
export function ensureTemplates(
  profiles: LlmProfile[],
  modelPath: string,
  modelId: string,
): { profiles: LlmProfile[]; defaultProfileId: string } {
  const template = templatesFor(modelPath)[0];
  const id = crypto.randomUUID();
  return {
    profiles: [...profiles, { ...template, id, modelId }],
    defaultProfileId: id,
  };
}

/** 新建/复制预设时按引擎架构取同一个默认模板参数。 */
export function templateForEngine(engineType: string): LlmProfile {
  const template = engineType === "llamacpp" ? GGUF_TEMPLATE : NINFER_TEMPLATE;
  return {
    ...template,
    id: "",
    name: "新预设",
    description: "",
    experimental: false,
  };
}
