import type { AudioGenerateParams } from "@/types";

export interface AudioFormPayload extends AudioGenerateParams {
  streaming: boolean;
  bufferSeconds: number;
}

export interface AudioConvertPayload {
  source: string;
  sourceDuration?: number;
  refAudio?: string;
  refText?: string;
  voiceId?: string;
  text?: string;
  cfgScale: number;
  seed: number;
  temperature?: number;
  topK?: number;
  keepAcoustic: number;
}
