import type { Attachment } from "./chat";
import type { Asset } from "./library";

export type StoryboardMode = "image" | "video";

export interface StoryboardShotResult {
  status: "done" | "error" | "cancelled";
  attachments: Attachment[];
  error?: string;
  completedAt: number;
}

export interface StoryboardShot {
  id: string;
  index: number;
  scene: string;
  shot: string;
  camera: string;
  duration: number;
  description: string;
  prompt: string;
  negative: string;
  result?: StoryboardShotResult | null;
}

export interface StoryboardContent {
  version: number;
  title: string;
  scriptId: string;
  scriptName: string;
  style: string;
  aspectRatio: string;
  mode: StoryboardMode;
  shots: StoryboardShot[];
}

export interface StoryboardGenerateInput {
  scriptId: string;
  style?: string;
  aspectRatio?: string;
  shotCount?: number;
  mode?: StoryboardMode;
  notes?: string;
}

export function parseStoryboard(asset: Asset | null | undefined): StoryboardContent | null {
  if (!asset || asset.kind !== "storyboard") return null;
  try {
    const value = JSON.parse(asset.content) as Partial<StoryboardContent>;
    if (!value || !Array.isArray(value.shots)) return null;
    const shots = value.shots
      .filter((shot) => shot && typeof shot.prompt === "string")
      .map((shot, index) => ({
        id: String(shot.id ?? `shot-${index + 1}`),
        index: Number(shot.index) || index + 1,
        scene: String(shot.scene ?? ""),
        shot: String(shot.shot ?? ""),
        camera: String(shot.camera ?? ""),
        duration: Number(shot.duration) || 0,
        description: String(shot.description ?? ""),
        prompt: String(shot.prompt ?? ""),
        negative: String(shot.negative ?? ""),
        result: shot.result ?? null,
      }));
    return {
      version: Number(value.version) || 1,
      title: String(value.title ?? asset.name),
      scriptId: String(value.scriptId ?? ""),
      scriptName: String(value.scriptName ?? ""),
      style: String(value.style ?? ""),
      aspectRatio: String(value.aspectRatio ?? "9:16"),
      mode: value.mode === "video" ? "video" : "image",
      shots,
    };
  } catch {
    return null;
  }
}
