export interface FreeModel {
  source: string;
  id: string;
  name: string;
  description: string;
  contextWindow: number | null;
  maxOutputTokens: number | null;
  supportsImages: boolean;
  supportsTools: boolean;
  mayLogPrompts: boolean;
}

export interface FreeSource {
  id: string;
  name: string;
  description: string;
  models: FreeModel[];
  error: string | null;
}

export interface FreeCatalog {
  sources: FreeSource[];
  fetchedAt: number;
  stale: boolean;
}

export interface FreePin {
  source: string;
  model: string;
  name: string;
  contextWindow: number | null;
  maxOutputTokens: number | null;
  supportsImages: boolean;
  supportsTools: boolean;
  mayLogPrompts: boolean;
}
