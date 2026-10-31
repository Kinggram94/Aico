import type { Asset, LocalWorkflow, WorkflowMediaTarget } from "@/types";
import type { ImageContinueSource } from "@/stores/imageContinueStore";

export type ImageContinueMode = "vary" | "edit" | "upscale";

export const IMAGE_CONTINUE_MODES: Array<{
  value: ImageContinueMode;
  label: string;
  hint: string;
}> = [
  { value: "vary", label: "再生成一版", hint: "沿用提示词和参考图，换一个随机种子" },
  { value: "edit", label: "编辑", hint: "用图生图工作流改写这张图" },
  { value: "upscale", label: "放大", hint: "用放大工作流提升清晰度" },
];

export interface ContinueDefaults {
  defaultImageWorkflow: string;
  defaultEditWorkflow: string;
  defaultUpscaleWorkflow: string;
}

const MODE_KINDS: Record<ImageContinueMode, string[]> = {
  vary: ["image", "edit"],
  edit: ["edit"],
  upscale: ["upscale"],
};

export function continueCandidates(
  workflows: LocalWorkflow[],
  mode: ImageContinueMode,
) {
  const kinds = MODE_KINDS[mode];
  return workflows.filter(
    (workflow) => workflow.runnable && kinds.includes(workflow.kind),
  );
}

export function pickContinueWorkflow(
  workflows: LocalWorkflow[],
  mode: ImageContinueMode,
  sourceFilename: string | undefined,
  defaults: ContinueDefaults,
) {
  const candidates = continueCandidates(workflows, mode);
  if (!candidates.length) return null;
  if (mode === "vary" && sourceFilename) {
    const original = candidates.find(
      (workflow) => workflow.filename === sourceFilename,
    );
    if (original) return original;
  }
  const configured =
    mode === "edit"
      ? defaults.defaultEditWorkflow
      : mode === "upscale"
        ? defaults.defaultUpscaleWorkflow
        : defaults.defaultImageWorkflow;
  return (
    candidates.find((workflow) => workflow.filename === configured) ??
    candidates[0]
  );
}

export interface ContinueMediaPlan {
  target: WorkflowMediaTarget | null;
  error: string | null;
}

export function planContinueMedia(
  workflow: LocalWorkflow | null,
  mode: ImageContinueMode,
): ContinueMediaPlan {
  if (!workflow) return { target: null, error: "还没有选择工作流" };
  const images = workflow.mediaTargets.filter((target) => target.kind === "image");
  const otherMissing = workflow.mediaTargets.filter(
    (target) => target.kind !== "image" && !target.current.trim(),
  );
  if (images.length > 1 || otherMissing.length) {
    return {
      target: null,
      error: "这个工作流需要多个参考素材，请用完整工作流面板",
    };
  }
  if (mode === "vary") {
    return { target: images[0] ?? null, error: null };
  }
  if (!images.length) {
    return {
      target: null,
      error: "这个工作流不接收参考图，换一个编辑/放大工作流",
    };
  }
  return { target: images[0], error: null };
}

export function assetContinueSources(
  assets: Asset[],
  projectId: string | null,
): Record<string, ImageContinueSource> {
  return Object.fromEntries(
    assets
      .filter((asset) => asset.kind === "image")
      .map((asset) => [
        asset.id,
        {
          name: asset.name,
          path: asset.path,
          thumbPath: asset.thumbPath,
          prompt: asset.content,
          workflowFilename: asset.tags
            .find((tag) => tag.startsWith("workflow:"))
            ?.slice("workflow:".length),
          assetId: asset.id,
          projectId,
        },
      ]),
  );
}
