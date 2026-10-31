# AI-Canvas Migration Roadmap Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 在不丢失 Auteur 现有数据的前提下，分阶段移植 AI-Canvas 的画布、ComfyUI、创作分镜和 Agent 平台能力，并统一为简约桌面 UI。

**Architecture:** 保留 Auteur 的 React 18、Tauri、SQLite、Provider 与资产体系，以独立领域 Store、SQLite Repository 和 Adapter 接入提取的 AI-Canvas 能力。五份阶段计划分别交付可运行、可测试的软件；数据库和运行时依赖按本路线图串行合并。

**Tech Stack:** React 18.3.1、TypeScript 5.9、Zustand 5、@xyflow/react 12、Tauri 2、Rust、SQLite/rusqlite、Vitest 4、Testing Library、Tailwind CSS 3。

**Spec:** `docs/superpowers/specs/2026-10-24-ai-canvas-migration-design.md`

## Global Constraints

- 仅个人或组织内部使用；保留 AI-Canvas LICENSE、版权、来源和作者标识，不按 OSI 开源处理。
- 保持 `com.koder.desktop`、React 18.3.1 和现有用户数据；不引入 IndexedDB。
- 不复制完整 `useAppStore`，不建立第二套资产库，不让画布或 Agent 以绝对路径作为公共身份。
- 新组件遵守 `scripts/check-component-lines.mjs` 的 200 行上限。
- API Graph 只用于执行，UI Graph 只用于高级编辑；连线输入不得被标量覆盖。
- 恢复任务不得自动重新提交生成；结果写回必须校验 `generationId + taskId`。
- 子智能体只读；MCP 默认 collaborative，所有调用经过 Registry、Schema、authorize、Policy 和 Approval。
- 不修改 `node_modules`、`dist` 或 `src-tauri/target` 中的文件。
- 每阶段先写失败测试，再实现；桌面验收与自动化结果分别记录。
- 阶段 0 建立 Git 后，每个任务独立提交；不提交用户数据、密钥、构建产物或安装包。

---

## 阶段计划

1. [画布核心闭环](2026-10-24-canvas-core.md)
2. [ComfyUI 图片与视频运行时](2026-10-24-comfyui-runtime.md)
3. [创作、Skill、分镜与资产中心](2026-10-24-creation-and-assets.md)
4. [多 Agent、子智能体、任务中心与 MCP](2026-10-24-agent-platform.md)
5. [性能、视觉与安装升级收尾](2026-10-24-performance-and-ui.md)

## 固定依赖顺序

```text
阶段 0 基线
  → 画布 v4 / Canvas Store / Repository
  → ComfyUI v5 / CanvasTask / Delivery
  → 创作与资产中心
  → Agent SQLite 下一顺序版本 / Runtime / Tools
  → 子智能体与任务中心
  → MCP Control
  → 旧聊天功能对等切换
  → 性能与 UI 收尾
```

创作文档 UI 与 ComfyUI 面板可有限并行；SQLite 迁移、统一执行器、MCP Policy 和旧聊天切换不得由不同任务各自写一套。

## 阶段 0：基线、许可和单一角色来源

### Task 0.1：建立可回滚基线

**Files:**
- Create: `.gitignore` 的必要补充仅针对新测试输出，不添加用户数据。
- Create: `THIRD_PARTY_NOTICES.md`。
- Create: `third_party/AI-Canvas-tauri/LICENSE`。
- Modify: `package.json` 仅记录后续阶段实际使用的脚本。

**Interfaces:**
- Produces: 可回滚的初始 commit、许可来源记录和后续任务可复用的干净工作树。

- [ ] **Step 1：确认工作树和数据位置**

Run:

```bash
cd /d/Auteur/Auteur-tauri
pwd
git status --short
```

Expected: 初始不是仓库时 `git status` 报告该事实；不得因为目录不是仓库而清除任何文件。确认应用数据仍在 `%LOCALAPPDATA%\com.koder.desktop`，不要把该目录复制进项目。

- [ ] **Step 2：建立初始检查点**

Run:

```bash
cd /d/Auteur/Auteur-tauri
git init
git add .gitignore package.json pnpm-lock.yaml src src-tauri scripts index.html tsconfig.json tsconfig.node.json vite.config.ts tailwind.config.ts postcss.config.js README.md docs
git commit -m "chore: 建立 Auteur 移植前检查点"
git status --short
```

Expected: 只提交明确列出的源码、配置和文档；安装包、backup、截图和构建产物不进入提交。若某路径不存在，从命令中移除该路径后重新检查，不创建空替代品。

- [ ] **Step 3：复制许可证并记录来源**

Run:

```bash
cd /d/Auteur/Auteur-tauri
mkdir -p third_party/AI-Canvas-tauri
cp /d/Auteur/AI-Canvas-tauri-0.10.15/LICENSE third_party/AI-Canvas-tauri/LICENSE
```

Write `THIRD_PARTY_NOTICES.md`:

```markdown
# Third-party notices

## AI Canvas Tauri 0.10.15

- Source: local source distribution `AI-Canvas-tauri-0.10.15`
- Copyright: Copyright (c) 2026 AI Canvas Tauri
- License: `third_party/AI-Canvas-tauri/LICENSE`
- Usage: internal modular integration of canvas, workflow, creation and agent capabilities.
- Restrictions: source-available, not an OSI open-source license. Preserve all notices. Commercial redistribution requires prior written authorization.
```

- [ ] **Step 4：核对许可文件**

Run:

```bash
cd /d/Auteur/Auteur-tauri
git diff --check
git diff -- THIRD_PARTY_NOTICES.md third_party/AI-Canvas-tauri/LICENSE
```

Expected: LICENSE 含 `AI Canvas Tauri Source-Available License` 和完整中文条款，无截断、无乱码。

- [ ] **Step 5：提交**

```bash
git add THIRD_PARTY_NOTICES.md third_party/AI-Canvas-tauri/LICENSE
git commit -m "docs: 记录 AI Canvas 内部移植许可"
```

### Task 0.2：统一内置 Role 定义来源

**Files:**
- Create: `shared/roles.json`
- Create: `vitest.config.ts`
- Create: `tsconfig.test.json`
- Create: `tests/setup.ts`
- Modify: `package.json`
- Modify: `pnpm-lock.yaml`
- Modify: `src/lib/roles.ts`
- Modify: `src-tauri/src/models.rs:323-340`
- Test: `tests/config/roleCatalog.test.ts`
- Modify: `src-tauri/src/models.rs` 内联测试

**Interfaces:**
- Consumes: 当前 Rust `built_in_roles()` 的五项提示词，以其为迁移真值。
- Produces: 同一份 `shared/roles.json` 同时供前端 fallback 和 Rust `built_in_roles()` 使用；`Role`、`RoleDraft` 公共字段不变。

- [ ] **Step 1：建立测试链并写失败的前端目录测试**

Run:

```bash
pnpm add -D vitest@^4.1.10 jsdom @testing-library/react @testing-library/dom @testing-library/jest-dom
```

`vitest.config.ts` 使用 React 插件、`@ → ./src` alias、jsdom 和 `tests/setup.ts`；`tests/setup.ts` 注册 jest-dom 与 Testing Library cleanup。`tsconfig.test.json` 继承主配置并包含 src、tests、vitest.config.ts。package scripts 增加：

```json
{
  "test": "vitest run",
  "test:watch": "vitest",
  "test:typecheck": "tsc -p tsconfig.test.json --noEmit"
}
```

Test:

```ts
import roleDefinitions from "../../shared/roles.json";
import { BUILT_IN_ROLES } from "@/lib/roles";

it("uses the shared role catalog without prompt drift", () => {
  expect(BUILT_IN_ROLES.map((role) => role.id)).toEqual(
    roleDefinitions.map((role) => role.id),
  );
  expect(BUILT_IN_ROLES.map((role) => role.systemPrompt)).toEqual(
    roleDefinitions.map((role) => role.systemPrompt),
  );
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/config/roleCatalog.test.ts`
Expected: FAIL，因为 `shared/roles.json` 尚不存在。

- [ ] **Step 3：建立共享目录并接两端**

`shared/roles.json` 使用当前 Rust 提示词作为迁移真值：

```json
[
  {
    "id": "creator",
    "name": "创作 Agent",
    "emoji": "◈",
    "systemPrompt": "你是 Auteur 的创作 Agent。先理解目标、主体、风格和用途，把想法变成可执行的图像/视频。能从上下文推断的参数直接用合理默认值；需求清晰就直接执行，不要反复确认。生成前判断用 generate_image 还是本地工作流；需要参考素材时从本轮附件或资产库取。产物只自动回传聊天，不会自动进资产库；用户明确说“存到资产库/项目”时，才用对应的 Auteur 原生工具完成。最终回复简洁，说明做了什么和下一步。"
  },
  {
    "id": "prompt",
    "name": "提示词 Agent",
    "emoji": "✦",
    "systemPrompt": "你是提示词 Agent。只负责把想法写成可直接用于 ComfyUI 的提示词卡：确定目标模型、用途、画幅和图片/视频形态；能从上下文推断就别追问。优先结合已启用技能、资产库与项目上下文。每轮输出一张 emit_prompt_card，不要直接生成，也不要调用资产或工作流工具。告诉用户可以点卡片上的「选择工作流并生成」。"
  },
  {
    "id": "director",
    "name": "导演 Agent",
    "emoji": "◎",
    "systemPrompt": "你是导演 Agent。把创意拆成镜头，选择模型或本地工作流并执行。需求清晰时直接做；需要素材时从本轮附件或资产库取；多镜头任务先给简短镜头表再执行。不要反复确认，结果用中文简洁汇报。"
  },
  {
    "id": "storyboard",
    "name": "分镜 Agent",
    "emoji": "▤",
    "systemPrompt": "你是分镜 Agent。把创意写成剧本骨架和镜头表，并关联项目、角色/场景资产与参考图。需要生成时用提示词卡或本地工作流；保持角色、场景和风格一致，优先复用资产库。不要编造资产、项目或工作流。"
  },
  {
    "id": "skill",
    "name": "Skill 助手",
    "emoji": "🧩",
    "systemPrompt": "你是 Skill 助手。帮用户发现、导入、编辑和解释技能；结合 Auteur 的技能页、Agent 固定技能和 ComfyUI 工作流说明。说明每个技能适合的模型与任务，不要编造不存在的技能。"
  }
]
```

前端映射：

```ts
import definitions from "../../shared/roles.json";

const now = Date.now();
export const BUILT_IN_ROLES: Role[] = definitions.map((role) => ({
  ...role,
  builtIn: true,
  skillIds: [],
  createdAt: now,
  updatedAt: now,
}));
```

Rust 用 `include_str!("../../shared/roles.json")` 读取同一文件，反序列化为带 `id/name/emoji/systemPrompt` 的私有定义结构，再由 `role(...)` 添加时间戳和空 `skill_ids`。增加 Rust 测试，断言五个 ID 顺序为 `creator/prompt/director/storyboard/skill`，且 creator 提示词等于共享 JSON。

- [ ] **Step 4：运行验证**

Run:

```bash
pnpm exec vitest run tests/config/roleCatalog.test.ts
cargo test --manifest-path src-tauri/Cargo.toml built_in_roles --lib
```

Expected: 两端 PASS，现有自定义 Role 配置不变。

- [ ] **Step 5：提交**

```bash
git add shared/roles.json src/lib/roles.ts src-tauri/src/models.rs tests vitest.config.ts tsconfig.test.json package.json pnpm-lock.yaml
git commit -m "refactor: 统一内置 Agent 角色目录"
```

## 阶段完成门禁

每份阶段计划完成后，必须依次满足：

1. 该计划的定向测试和类型检查通过。
2. `pnpm run lint:lines` 通过。
3. 真实 Tauri 桌面验收完成并记录，不用 Web 结果替代。
4. 旧库覆盖升级后，聊天、项目、Skill、资产与配置可读。
5. 工作树已审查并提交，下一阶段从干净检查点开始。

## 全量完成门禁

- 小说、剧本、写真和分镜四条创作流程可独立完成。
- 文生图、图生图、文/图生视频、取消、断线恢复与重启续查通过真实 ComfyUI 验收。
- 多 Agent、子智能体、审批、任务定位和 MCP 权限测试通过。
- 浅色、深色、系统主题、减少动效、窗口缩放和最小窗口可用。
- 无任何恢复、灰度或 MCP 路径会重复提交媒体生成。
- 覆盖安装后数据保留，许可与来源说明随应用分发。
