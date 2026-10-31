export type AudioLocalState = "stopped" | "starting" | "stopping" | "running" | "error";

export interface AudioLocalStatus {
  state: AudioLocalState;
  detail: string;
  pid: number | null;
  port: number;
  engineDir: string;
  modelName: string;
  modelSizeBytes: number;
  startedAt: number | null;
  lastUsedAt?: number | null;
  logs: string[];
  error: string | null;
}

export interface AudioEngineProbe {
  valid: boolean;
  engineDir: string;
  serverPath: string;
  modelPath: string;
  modelName: string;
  modelSizeBytes: number;
  hasDll: boolean;
  error: string | null;
}

export interface AudioImportedReference {
  path: string;
  name: string;
  durationSec: number;
  sampleRate: number;
  channels: number;
  sizeBytes: number;
}

export interface AudioVoice {
  id: string;
  frames: number | null;
  seconds: number | null;
  encodeMs: number | null;
  saved: boolean | null;
  refText: string | null;
  description: string | null;
  metadata?: Record<string, string> | null;
  referencePath?: string | null;
}

export type AudioMode = "design" | "clone" | "direction";
export type AudioOutputMode = AudioMode | "convert";

export interface AudioGenerateParams {
  mode: AudioMode;
  text: string;
  instruction?: string;
  refAudio?: string;
  refText?: string;
  voiceId?: string;
  cfgScale?: number;
  seed?: number;
  temperature?: number;
  topK?: number;
  topP?: number;
  repetitionPenalty?: number;
  splitChars?: number;
  requestId?: string;
}

export interface AudioConvertParams {
  source: string;
  refAudio?: string;
  refText?: string;
  voiceId?: string;
  text?: string;
  cfgScale?: number;
  seed?: number;
  temperature?: number;
  topK?: number;
  keepAcoustic?: number;
}

export interface AudioGenerationResult {
  cancelled: boolean;
  outputPath: string | null;
  durationSec: number;
  sampleRate: number;
  mode: AudioOutputMode;
}

export interface AudioOutputFile {
  path: string;
  fileName: string;
  mode: AudioOutputMode;
  durationSec: number;
  createdAt: number;
  sizeBytes: number;
  title: string;
  text: string;
  voiceId: string | null;
  instruction: string | null;
}

export interface AudioChunkPayload {
  pcm: string;
  sampleRate: number;
  seconds: number;
  requestId?: string | null;
}

export interface AudioOutput extends AudioGenerationResult {
  label: string;
  createdAt: number;
  text: string;
}
