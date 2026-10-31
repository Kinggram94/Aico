import type { SkillMeta } from "@/types";

export const KIND_LABELS: Record<string, string> = {
  core: "基础",
  style: "风格",
  pipeline: "流程",
  library: "模块库",
  custom: "自定义",
};

export function groupOf(skill: SkillMeta) {
  const tag = skill.tags
    .map((item) => item.trim())
    .find((item) => item && item !== "模型");
  return tag || KIND_LABELS[skill.kind] || "未分类";
}
