import type { Conversation } from "./chat";

export type AssetKind = "script" | "storyboard" | "prompt" | "image" | "audio" | "video";
export type AssetSubtype = "character" | "scene" | "wardrobe" | "prop" | "other";

export interface Asset {
  id: string;
  kind: AssetKind;
  subtype: AssetSubtype;
  name: string;
  content: string;
  path: string;
  thumbPath?: string | null;
  mime: string;
  size: number;
  width?: number | null;
  height?: number | null;
  model: string;
  tags: string[];
  source: string;
  createdAt: number;
}

export interface AssetPage {
  items: Asset[];
  total: number;
}

export interface AssetLineage {
  name: string;
  path: string;
  thumbPath?: string | null;
}

export interface PromptAssetDraft {
  title: string;
  content: string;
  model?: string;
  tags?: string[];
}

export interface UpdateAssetInput {
  name?: string;
  content?: string;
  model?: string;
  tags?: string[];
  subtype?: AssetSubtype;
}

export interface PromptCard {
  title: string;
  model?: string;
  prompt: string;
  negative?: string;
  aspect_ratio?: string;
  resolution?: string;
  notes?: string;
  [key: string]: unknown;
}

export type SkillKind = "core" | "style" | "pipeline" | "library" | "custom" | string;

export interface SkillMeta {
  id: string;
  name: string;
  baseName: string;
  description: string;
  kind: SkillKind;
  model: string;
  tags: string[];
  builtIn: boolean;
  overridden?: boolean;
  alias?: string;
  folder?: boolean;
  fileCount?: number;
  files?: string[];
  category?: string;
}

export interface LibraryImportResult {
  imported: number;
  skipped: number;
  categories: number;
}

export interface SkillDraft {
  id?: string | null;
  name: string;
  description: string;
  kind: SkillKind;
  model: string;
  tags: string[];
  content: string;
}

export interface SkillFolderDraft {
  name: string;
  description: string;
  kind: SkillKind;
  model: string;
  tags: string[];
  content: string;
}

export interface Project {
  id: string;
  name: string;
  description: string;
  createdAt: number;
  updatedAt: number;
  conversationCount: number;
  assetCount: number;
  coverThumb?: string | null;
}

export interface ProjectDraft {
  name: string;
  description: string;
}

export interface ProjectDetail {
  project: Project;
  conversations: Conversation[];
  assets: Asset[];
}

export interface GalleryItem {
  path: string;
  name: string;
  kind: "image" | "video";
  size: number;
  width: number;
  height: number;
  modifiedAt: number;
  thumbPath?: string | null;
  model: string;
  workflow: string;
  prompt: string;
  imported: boolean;
}

export interface GalleryScan {
  dir: string;
  items: GalleryItem[];
  total: number;
  offset: number;
  nextOffset: number;
  truncated: boolean;
  autoDetected: boolean;
}

export interface GalleryPathFailure {
  path: string;
  error: string;
}

export interface GalleryImportReport {
  imported: { path: string; asset: Asset }[];
  failed: GalleryPathFailure[];
}

export interface GalleryDeleteReport {
  deleted: string[];
  failed: GalleryPathFailure[];
}

export interface WorkflowPresetInfo {
  id: string;
  keywords: string[];
  kind: string;
  stage: string;
  label: string;
  fallbacks: string[];
  note: string;
  local: boolean;
}

export interface WorkflowSyncReport {
  dir: string;
  created: string[];
  skipped: string[];
  bound: string[];
  errors: string[];
}
