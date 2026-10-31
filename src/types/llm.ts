export type LlmEngineType = "llamacpp" | "ninfer" | "ninfer_kvmem";

export interface LlmEngine {
  id: string;
  name: string;
  path: string;
  backend?: string | null;
  engineType?: LlmEngineType | null;
  createdAt?: number | null;
}

export interface LlmModel {
  id: string;
  name: string;
  displayName?: string | null;
  path: string;
  sizeBytes: number;
  architecture: string;
  parameters: string;
  quantization: string;
  metadataSource?: string | null;
  defaultProfileId?: string | null;
}

export interface LlmProfile {
  id: string;
  modelId?: string | null;
  name: string;
  description: string;
  /** 实验模式：编辑器只保留预设信息与自定义注入，其余参数不参与启动命令行。 */
  experimental: boolean;
  host: string;
  port: number;
  gpuLayers: number;
  contextSize: number;
  threads: number;
  parallel: number;
  batchSize: number;
  ubatchSize: number;
  flashAttention: boolean;
  ncmoeLayers: number;
  mtp: boolean;
  mtpDraftPath?: string | null;
  specDraftNMax: number;
  cacheTypeK: string;
  cacheTypeV: string;
  jinja: boolean;
  reasoning: string;
  reasoningEffort: string;
  reasoningBudget?: number | null;
  loadMode: string;
  temperature: number;
  topP: number;
  minP: number;
  repeatPenalty: number;
  extraArgs: string;
  mmprojPath?: string | null;
  noMmprojOffload: boolean;
  engineId?: string | null;
  kvDtype?: string | null;
  prefillChunk?: number | null;
  fastPrefillKernel?: boolean | null;
  cudaMemoryPolicy?: string | null;
  deviceIndex?: number | null;
  deviceProfile?: string | null;
  chatTemplatePath?: string | null;
  deviceProfilePath?: string | null;
  specMtp?: boolean | null;
  draftTokens?: number | null;
  adaptiveMtp?: boolean | null;
  ngramDraftTokens?: number | null;
  hostCacheMib?: number | null;
  kvCapacity?: number | null;
  kvmemBudget?: number | null;
  kvmemGenReserve?: number | null;
  kvmemHostMib?: number | null;
  kvmemSessions?: number | null;
  defaultMaxTokens?: number | null;
  topK?: number | null;
  seed?: number | null;
  cudaGraphAllowanceMib?: number | null;
  vision?: boolean | null;
  visionCpu?: boolean | null;
  visionResidency?: string | null;
  visionMaxMerged?: number | null;
  mediaCacheMib?: number | null;
  mediaLiveMib?: number | null;
  mediaPreprocessThreads?: number | null;
  gdnStateFp16?: boolean | null;
  useAltPrefixCaching?: boolean | null;
  deviceSnapshotSlots?: number | null;
  preserveThinking?: boolean | null;
}

export interface LlmConfig {
  engines: LlmEngine[];
  models: LlmModel[];
  profiles: LlmProfile[];
  activeEngineId?: string | null;
  preferredModelId?: string | null;
  preferredProfileId?: string | null;
}

export interface LlmServerStatus {
  running: boolean;
  pid?: number | null;
  port?: number | null;
  modelId?: string | null;
  modelName?: string | null;
  profileId?: string | null;
  profileName?: string | null;
  startedAt?: number | null;
  engineName?: string | null;
  engineType?: string | null;
}

export interface LlmPickedFile {
  path: string;
  sizeBytes: number;
}

export interface LlmGgufMeta {
  architecture: string;
  parameters: string;
  quantization: string;
}

export interface LlmServerCandidate {
  name: string;
  path: string;
  relPath: string;
  sizeBytes: number;
}

export interface LlmPickServerResult {
  status: "selected" | "multiple" | "none" | "cancelled";
  candidates: LlmServerCandidate[];
  selectedPath?: string | null;
}

export interface LlmGpuInfo {
  vendor: string;
  supported: boolean;
  vramTotalMb?: number | null;
}

export interface LlmGpuStats {
  memoryUsedMb?: number | null;
  memoryTotalMb?: number | null;
  utilPercent?: number | null;
  powerWatts?: number | null;
}

export interface LlmOrphanProcess {
  pid: number;
  name: string;
  path?: string | null;
}

export interface LlmOrphanInfo {
  hasOrphan: boolean;
  pids: number[];
  processes: LlmOrphanProcess[];
}

export interface LlmLogPayload {
  stream: string;
  line: string;
  timestamp: number;
}

export interface LlmLifecyclePayload {
  phase: "starting" | "ready" | "stopped" | "failed";
  status?: LlmServerStatus | null;
  error?: string | null;
}
