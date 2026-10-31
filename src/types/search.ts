export type SearchProvider = "tavily" | "bocha" | "searxng" | "custom";

export interface SearchSettingsPublic {
  enabled: boolean;
  provider: SearchProvider | string;
  endpoint: string;
  maxResults: number;
  hasKey: boolean;
  ready: boolean;
}

export interface SearchSettingsDraft {
  enabled: boolean;
  provider: SearchProvider | string;
  endpoint: string;
  apiKey?: string;
  clearKey?: boolean;
  maxResults: number;
}
