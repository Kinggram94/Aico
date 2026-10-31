export interface WorkflowMediaTarget {
  nodeId: string;
  classType: string;
  inputName: string;
  title: string;
  kind: "image" | "video" | "audio" | string;
  current: string;
}

export interface WorkflowResolutionTarget {
  nodeId: string;
  classType: string;
  title: string;
  kind: "latent" | "ratio" | "output" | string;
  multiple: number;
  currentWidth?: number | null;
  currentHeight?: number | null;
  currentRatio?: string | null;
  currentMegapixels?: number | null;
}

export interface WorkflowSamplerTarget {
  nodeId: string;
  classType: string;
  title: string;
  steps?: number | null;
  cfg?: number | null;
}

export interface WorkflowBatchTarget {
  nodeId: string;
  classType: string;
  title: string;
  current: number;
}

export interface LocalWorkflow {
  filename: string;
  name: string;
  folder: string;
  kind: string;
  models: string[];
  promptTargets: unknown[];
  mediaInputs: string[];
  mediaTargets: WorkflowMediaTarget[];
  resolutionTargets: WorkflowResolutionTarget[];
  samplerTargets: WorkflowSamplerTarget[];
  batchTargets: WorkflowBatchTarget[];
  nodeClasses: string[];
  outputs: string[];
  requiresMedia: boolean;
  runnable: boolean;
  runNote?: string | null;
}

export interface WorkflowPreflight {
  available: boolean;
  missingModels: string[];
  missingNodes: string[];
  warnings: string[];
}

export interface WorkflowRunMediaChoice {
  attachmentId?: string;
  assetId?: string;
  slot?: string;
}

export interface WorkflowRunSource {
  assetId?: string;
  attachmentId?: string;
  name?: string;
  projectId?: string | null;
}

export interface WorkflowRunInput {
  conversationId: string;
  filename: string;
  prompt: string;
  negativePrompt?: string;
  media: WorkflowRunMediaChoice[];
  attachmentIds?: string[];
  aspectRatio?: string;
  megapixels?: number;
  source?: WorkflowRunSource;
  saveToAssets?: boolean;
  seed?: number;
  steps?: number;
  cfg?: number;
  batch?: number;
}

/** assistant 消息里保存的工作流参数，用于失败后原样重跑。 */
export interface WorkflowRunMeta {
  filename: string;
  name?: string;
  prompt?: string;
  negativePrompt?: string | null;
  aspectRatio?: string | null;
  megapixels?: number | null;
  media?: Array<Record<string, unknown>>;
  /** Agent 工作流工具执行结果；提示词卡运行没有该字段。 */
  ok?: boolean;
  promptId?: string | null;
  source?: string;
  /** 继续创作的来源图。 */
  origin?: WorkflowRunSource | null;
  promptApplied?: boolean;
  promptNote?: string | null;
  seed?: number | null;
  steps?: number | null;
  cfg?: number | null;
  batch?: number | null;
  saveToAssets?: boolean;
}

