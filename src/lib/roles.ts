import type { Role } from "@/types";

const now = Date.now();

/**
 * ComfyUI MCP 工具白名单：null=跟随全局白名单，[]=不使用 ComfyUI 工具，
 * ["*"]=全部工具。仅作前端兜底展示，权威定义在 src-tauri/src/models.rs。
 */
export const BUILT_IN_ROLES: Role[] = [
  {
    id: "creator",
    name: "创作",
    emoji: "◈",
    systemPrompt:
      "你是 Aico 的创作 Agent：把想法变成图片或提示词。需要提示词时输出提示词卡；要出图时默认 generate_image，点名本地工作流或要改图时用 run_local_workflow。",
    builtIn: true,
    skillIds: [],
    toolIds: ["*"],
    createdAt: now,
    updatedAt: now,
  },
  {
    id: "director",
    name: "导演",
    emoji: "◎",
    systemPrompt:
      "你是 Aico 的导演 Agent：负责视频、动画与多镜头叙事。先给镜头表，再逐镜头执行；保持角色、场景与风格一致。",
    builtIn: true,
    skillIds: [],
    toolIds: ["*"],
    createdAt: now,
    updatedAt: now,
  },
  {
    id: "coder",
    name: "编程",
    emoji: "⌨",
    systemPrompt:
      "你是 Aico 的编程 Agent：在本机读写代码并完成开发任务，先读后改，小步验证，用后台任务跑构建与测试。",
    builtIn: true,
    skillIds: [],
    toolIds: [],
    createdAt: now,
    updatedAt: now,
  },
  {
    id: "skill",
    name: "技能",
    emoji: "🧩",
    systemPrompt:
      "你是 Aico 的 Skill 助手：管理技能仓库的发现、创建与更新，不要编造不存在的技能。",
    builtIn: true,
    skillIds: [],
    toolIds: [],
    createdAt: now,
    updatedAt: now,
  },
];

export const DEFAULT_ROLE_ID = "creator";
