# Creation And Assets Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 完成小说、剧本、写真、提示词和结构化分镜创作，并将文档、Skill、画布和 ComfyUI 输出整合到统一资产中心。

**Architecture:** 保留 Auteur 当前 Asset、Project、Skill、Storyboard 和旧聊天能力，以 Repository 和兼容归一化层扩展。文档仍使用现有 script 资产，写真使用 prompt 资产，画布只保存资产引用；新 Agent Runtime 接入前，旧聊天继续执行对话创作。

**Tech Stack:** React、TypeScript、Zustand、Rust、SQLite、Tauri、Vitest、Testing Library、Tailwind CSS。

**Spec:** `docs/superpowers/specs/2026-10-24-ai-canvas-migration-design.md`

**Depends On:** `2026-10-24-comfyui-runtime.md`，以及路线图阶段 0 的统一 Role 目录。

## Global Constraints

- 不新建平行文档库、写真库或资产库。
- 文档使用 `assets.kind="script"` 与 `document:*` tags；写真使用 `prompt` 与 `creation:portrait` tag。
- 绑定资产后正文只有一个权威来源；画布节点不保存第二份正文。
- 旧分镜 v1 必须可读；Attachment ID 不得冒充 Asset ID。
- Skill 大型 library 只注入命中条目，空结果不得回落为整库注入。
- 项目删除默认 detach；资产删除先检查画布引用。
- 新 Agent Runtime 未切换前不重写旧聊天。

---

### Task 1：Asset Repository、文档类型与 v6 增量迁移

**Files:**
- Create: `src/types/creation.ts`
- Create: `src/services/assets/assetRepository.ts`
- Create: `src/services/creation/documentService.ts`
- Modify: `src/types/library.ts`
- Modify: `src/types/index.ts`
- Modify: `src/lib/api.ts`
- Modify: `src-tauri/src/models.rs`
- Modify: `src-tauri/src/db/mod.rs`
- Modify: `src-tauri/src/db/assets.rs`
- Modify: `src-tauri/src/commands/assets.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `tests/services/assets/assetRepository.test.ts`
- Test: `src-tauri/src/db/assets.rs` 内联测试

**Interfaces:**
- Produces: `DocumentKind`、`DocumentDraft`、`AssetRepository.getAsset/searchAssets/saveDocument`。

- [ ] **Step 1：写旧文档与并发更新失败测试**

```rust
#[test]
fn document_update_uses_optimistic_timestamp() {
    let db = open_v5_fixture_with_script("doc-1");
    db.migrate_to_latest().unwrap();
    let original = db.get_asset("doc-1").unwrap();
    db.update_document_content("doc-1", "新正文", original.created_at).unwrap();
    assert!(db.update_document_content("doc-1", "覆盖正文", original.created_at).is_err());
    assert_eq!(db.get_asset("doc-1").unwrap().content, "新正文");
}
```

- [ ] **Step 2：运行并确认失败**

Run: `cargo test --manifest-path src-tauri/Cargo.toml document_update_uses_optimistic_timestamp --lib`
Expected: FAIL，因为文档并发更新接口不存在。

- [ ] **Step 3：实现 v6 元数据和 Repository**

```ts
export type DocumentKind = "novel" | "script" | "outline" | "markdown";

export interface DocumentDraft {
  assetId?: string;
  kind: DocumentKind;
  name: string;
  content: string;
  projectId: string | null;
  expectedUpdatedAt?: number;
}
```

v6 为 assets 增加 nullable `updated_at` 与 `generation_json`，旧行分别回填 created_at 和 `{}`，不改 ID；新增 `document_revisions(asset_id, revision, content, created_at)`，组合键为 `(asset_id, revision)`。`saveDocument` 更新已有 script 资产或调用现有创建命令，并在同一事务写入新正文版本；tags 合并 `document:${kind}`，不移除用户 tags。新增 `get_asset/search_assets/list_document_revisions` commands，搜索继续使用现有 scoped SQL。

- [ ] **Step 4：运行迁移与 Repository 测试**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml db::assets::tests --lib
pnpm exec vitest run tests/services/assets/assetRepository.test.ts
```

Expected: 旧资产逐字保留、时间戳冲突不覆盖、项目范围搜索和生成元数据脱敏全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/types src/services src/lib/api.ts src-tauri/src tests/services/assets
git commit -m "feat: 增加统一文档与资产仓储"
```

### Task 2：六种创作模式与文档工作区

**Files:**
- Create: `src/components/creation/CreationView.tsx`
- Create: `src/components/creation/CreationModeTabs.tsx`
- Create: `src/components/creation/DocumentEditor.tsx`
- Create: `src/components/creation/DocumentInspector.tsx`
- Create: `src/components/creation/CreationResultActions.tsx`
- Create: `src/components/creation/PortraitPromptPanel.tsx`
- Create: `src/services/creation/creationRecipes.ts`
- Create: `src/stores/creationStore.ts`
- Modify: `src/components/sections/SectionView.tsx`
- Modify: `src/components/composer/Composer.tsx`
- Modify: `src/stores/uiStore.ts`
- Test: `tests/services/creation/creationRecipes.test.ts`
- Test: `tests/components/creation/DocumentEditor.test.tsx`

**Interfaces:**
- Produces: `CreationMode = creation|novel|script|storyboard|prompt|portrait`、`creationRecipes`、文档编辑与保存入口。

- [ ] **Step 1：写模式映射失败测试**

```ts
it("keeps novel and portrait independent from storyboard", () => {
  expect(creationRecipes.novel.roleId).toBe("creator");
  expect(creationRecipes.novel.resultKind).toBe("document");
  expect(creationRecipes.portrait.roleId).toBe("prompt");
  expect(creationRecipes.portrait.resultKind).toBe("prompt");
  expect(creationRecipes.novel.requiredSkillKinds).not.toContain("storyboard");
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/services/creation/creationRecipes.test.ts`
Expected: FAIL，因为配方目录不存在。

- [ ] **Step 3：实现配方与文档保存**

```ts
export const creationRecipes = {
  creation: { roleId: "creator", resultKind: "message", defaultSkills: ["prompt-image-core"] },
  novel: { roleId: "creator", resultKind: "document", defaultSkills: ["lib-script"] },
  script: { roleId: "creator", resultKind: "document", defaultSkills: ["lib-script"] },
  storyboard: { roleId: "storyboard", resultKind: "storyboard", defaultSkills: ["lib-storyboard"] },
  prompt: { roleId: "prompt", resultKind: "prompt", defaultSkills: ["prompt-image-core"] },
  portrait: { roleId: "prompt", resultKind: "prompt", defaultSkills: ["style-portrait"] },
} satisfies Record<CreationMode, CreationRecipe>;
```

用户显式 Role/Skill 覆盖默认配方。文档编辑只调用 `saveDocument`；保存失败保留草稿和未保存标记。DocumentInspector 通过 `list_document_revisions` 展示版本，恢复版本也调用 `saveDocument` 形成新 revision，不改写历史。对话创作仍调用旧 `chatStore.send`，不重写执行器。

- [ ] **Step 4：运行创作 UI 测试**

Run:

```bash
pnpm exec vitest run tests/services/creation tests/components/creation/DocumentEditor.test.tsx
pnpm run lint:lines
```

Expected: 六模式、绑定正文单源、离线保存、旧文档打开、失败保留和版本恢复形成新 revision 全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/components/creation src/services/creation src/stores/creationStore.ts src/components/sections src/components/composer src/stores/uiStore.ts tests
git commit -m "feat: 增加多类型创作工作区"
```

### Task 3：引用编辑器、提示词预设与 Skill 条目检索

**Files:**
- Create: `src/components/creation/MentionEditor.tsx`
- Create: `src/components/creation/MentionPicker.tsx`
- Create: `src/components/creation/PromptPanel.tsx`
- Create: `src/components/creation/PromptInputPreview.tsx`
- Create: `src/services/creation/promptReferences.ts`
- Create: `src/services/skills/skillContextService.ts`
- Create: `src/components/settings/SkillsPanel.tsx`
- Modify: `src/components/composer/Composer.tsx`
- Modify: `src/components/composer/ComposerAssetPicker.tsx`
- Modify: `src/components/composer/ComposerSkillPicker.tsx`
- Modify: `src/components/settings/SettingsDialog.tsx`
- Modify: `src/components/settings/SettingsNav.tsx`
- Modify: `src-tauri/src/skills.rs`
- Modify: `src-tauri/src/commands/skills.rs`
- Modify: `src-tauri/src/llm/agent.rs`
- Modify: `src/lib/api.ts`
- Test: `tests/services/creation/promptReferences.test.ts`
- Test: `tests/services/skills/skillContextService.test.ts`
- Test: `src-tauri/src/skills.rs` 内联测试

**Interfaces:**
- Produces: `PromptReferenceService.parse/resolve`、`ResolvedPromptInput`、`searchSkillEntries`、`buildSkillContext`。

- [ ] **Step 1：写引用身份与 Skill 防整库注入失败测试**

```ts
it("resolves by id after rename and never falls back to the whole library", async () => {
  const resolved = await promptReferences.resolve("@{asset-1:旧名称}", { projectId: "p1" });
  expect(resolved.assetIds).toEqual(["asset-1"]);
  const context = await buildSkillContext({ skillIds: ["lib-style-photo"], query: "无匹配条目" });
  expect(context).toBe("");
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/services/creation/promptReferences.test.ts tests/services/skills/skillContextService.test.ts`
Expected: FAIL，因为解析与检索服务不存在。

- [ ] **Step 3：实现统一解析与检索**

```ts
export function parsePromptReferences(text: string): PromptReference[] {
  return [...text.matchAll(/@\{([^}:]+):([^}]*)\}/g)].map((match) => ({
    id: match[1],
    label: match[2],
    start: match.index,
    end: match.index + match[0].length,
  }));
}
```

解析后通过 Asset Repository 校验存在和项目范围；label 不参与身份。Rust `search_skill_entries` 返回有界条目和原始 ID，`buildSkillContext` 只组合预算内命中内容。预设继续复用现有 PromptPreset 配置，新增按节点类型绑定，不复制 AI-Canvas 全 Store。

- [ ] **Step 4：运行引用与 Skill 回归**

Run:

```bash
pnpm exec vitest run tests/services/creation tests/services/skills
cargo test --manifest-path src-tauri/Cargo.toml skills::tests --lib
cargo test --manifest-path src-tauri/Cargo.toml llm::agent::tests --lib
```

Expected: 改名、伪造/跨项目引用、显式输入优先、空检索、Skill 删除与上下文预算全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/components/creation src/components/composer src/components/settings src/services src-tauri/src src/lib/api.ts tests
git commit -m "feat: 统一提示词引用与 Skill 检索"
```

### Task 4：旧分镜兼容与稳定镜头编辑

**Files:**
- Create: `src/services/storyboard/storyboardCompatibility.ts`
- Create: `src/services/storyboard/storyboardService.ts`
- Create: `src/components/storyboard/StoryboardEditor.tsx`
- Create: `src/components/storyboard/StoryboardTable.tsx`
- Create: `src/components/storyboard/StoryboardRowEditor.tsx`
- Create: `src/components/storyboard/ShotMediaBinder.tsx`
- Create: `src/components/storyboard/ShotPromptPreview.tsx`
- Modify: `src/types/storyboard.ts`
- Modify: `src/components/storyboard/StoryboardDialog.tsx`
- Modify: `src/components/storyboard/StoryboardGenerateDialog.tsx`
- Modify: `src-tauri/src/commands/storyboards.rs`
- Test: `tests/services/storyboard/storyboardCompatibility.test.ts`
- Test: `tests/services/storyboard/storyboardService.test.ts`
- Test: `tests/components/storyboard/StoryboardTable.test.tsx`

**Interfaces:**
- Produces: `normalizeStoryboard`、`StoryboardService.createFromScript/updateRows/reorder/bindShotMedia`。

- [ ] **Step 1：写旧分镜与稳定 ID 失败测试**

```ts
it("keeps shot identity and legacy fields across reorder", () => {
  const normalized = normalizeStoryboard(legacyStoryboardWithResult());
  const reordered = reorderShots(normalized.rows, [normalized.rows[1].id, normalized.rows[0].id]);
  expect(reordered[0].id).toBe(normalized.rows[1].id);
  expect(reordered[0].index).toBe(1);
  expect(reordered[0].legacy?.result).toEqual(normalized.rows[1].legacy?.result);
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/services/storyboard/storyboardCompatibility.test.ts`
Expected: FAIL，因为兼容层不存在。

- [ ] **Step 3：实现归一化和行更新**

```ts
export function normalizeLegacyShot(row: LegacyShot, index: number): ShotRow {
  return {
    id: row.id ?? createId("shot"),
    index: index + 1,
    shotType: row.shot,
    cameraMovement: row.camera,
    visual: row.description,
    negativePrompt: row.negative,
    referenceAssetIds: [],
    legacy: { result: row.result },
  };
}
```

保留未知兼容字段，旧 result 不直接改名为 assetId。重排只改 index；更新使用字段白名单与 expectedUpdatedAt；绑定媒体必须经真实 Asset Repository 验证。

- [ ] **Step 4：运行分镜测试**

Run:

```bash
pnpm exec vitest run tests/services/storyboard tests/components/storyboard/StoryboardTable.test.tsx
cargo test --manifest-path src-tauri/Cargo.toml commands::storyboards::tests --lib
```

Expected: v1 往返、稳定 ID、字段白名单、非法时长、重复 ID 和真实媒体绑定全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/services/storyboard src/components/storyboard src/types/storyboard.ts src-tauri/src/commands/storyboards.rs tests
git commit -m "feat: 完善结构化分镜与镜头绑定"
```

### Task 5：文档/分镜画布节点与逐镜生成

**Files:**
- Create: `src/features/canvas/components/nodes/DocumentNode.tsx`
- Create: `src/features/canvas/components/nodes/ShotlistNode.tsx`
- Create: `src/features/canvas/services/canvasCreationService.ts`
- Create: `src/features/canvas/services/shotGenerationService.ts`
- Modify: `src/features/canvas/components/nodeTypes.ts`
- Modify: `src/features/canvas/components/CanvasInspector.tsx`
- Modify: `src/components/creation/CreationResultActions.tsx`
- Test: `tests/canvas/documentNodes.test.tsx`
- Test: `tests/canvas/shotGeneration.test.ts`

**Interfaces:**
- Consumes: Canvas Store、Asset Repository、StoryboardService、CanvasTaskService。
- Produces: `sendAssetToCanvas`、`openBoundDocument`、`generateShot`、`applyShotResult`。

- [ ] **Step 1：写旧结果不覆盖新镜头失败测试**

```ts
it("does not apply an old generation to a replacement shot", async () => {
  const shot = shotRow("shot-a");
  const task = generationTask({ generationId: "old", request: shotRequest(shot) });
  await applyShotResult(task, shotAsset("new-image"));
  expect(currentShot("shot-a").imageAssetId).not.toBe("new-image");
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/canvas/shotGeneration.test.ts`
Expected: FAIL，因为逐镜交付守卫不存在。

- [ ] **Step 3：实现资产引用和逐镜任务**

```ts
export async function sendAssetToCanvas(input: {
  canvasId: string;
  assetId: string;
  position: XYPosition;
}): Promise<string> {
  const asset = await assetRepository.getAsset(input.assetId);
  const kind = canvasKindForAsset(asset);
  return useCanvasStore.getState().createAssetNode({ kind, asset, position: input.position });
}
```

文档节点打开同一资产编辑器；分镜节点读取同一 storyboard 资产。逐镜生成请求附带 shotId + generationId + taskId；写回时三者及当前镜头版本都必须匹配。等待期间编辑其他镜头或移动节点不阻塞交付。

- [ ] **Step 4：运行节点与逐镜生成测试**

Run: `pnpm exec vitest run tests/canvas/documentNodes.test.tsx tests/canvas/shotGeneration.test.ts`
Expected: 文档单源、资产引用、镜头替换防覆盖、节点移动不阻塞、重启只恢复交付全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/features/canvas src/components/creation tests/canvas
git commit -m "feat: 打通文档分镜与逐镜生成"
```

### Task 6：统一资产中心与 output 图库

**Files:**
- Create: `src/components/assets/AssetCenterView.tsx`
- Create: `src/components/assets/AssetFilters.tsx`
- Create: `src/components/assets/AssetGrid.tsx`
- Create: `src/components/assets/AssetInspector.tsx`
- Create: `src/components/assets/OutputGalleryPanel.tsx`
- Create: `src/components/assets/AssetReferenceList.tsx`
- Create: `src/services/assets/assetReferenceService.ts`
- Modify: `src/components/sections/AssetsView.tsx`
- Modify: `src/components/sections/GalleryView.tsx`
- Modify: `src/components/sections/SectionView.tsx`
- Modify: `src/components/sections/ProjectsView.tsx`
- Modify: `src-tauri/src/commands/projects.rs`
- Modify: `src/lib/api.ts`
- Test: `tests/components/assets/AssetCenterView.test.tsx`
- Test: `tests/services/assets/assetReferenceService.test.ts`

**Interfaces:**
- Produces: 已收藏/output 双页签、统一检查器、反向定位、项目删除影响预览。

- [ ] **Step 1：写图库去重与反向定位失败测试**

```ts
it("deduplicates gallery imports and locates canvas references by asset id", async () => {
  await importGalleryFixture("output.png");
  await importGalleryFixture("output.png");
  expect(await countAssetsNamed("output.png")).toBe(1);
  expect(await assetReferences("asset-1")).toContainEqual({ canvasId: "c1", nodeId: "n1" });
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/components/assets/AssetCenterView.test.tsx tests/services/assets/assetReferenceService.test.ts`
Expected: FAIL，因为统一资产中心尚未接入。

- [ ] **Step 3：实现统一视图与项目 detach**

```tsx
export function AssetCenterView() {
  const tab = useAssetCenterStore((state) => state.tab);
  return (
    <SectionShell title="资产">
      <AssetFilters />
      {tab === "library" ? <AssetGrid /> : <OutputGalleryPanel />}
      <AssetInspector />
    </SectionShell>
  );
}
```

图库沿用 gallery_imports 去重；检查器展示提示词、生成参数、来源和 canvas_asset_refs。项目删除默认 detach，确认框列出画布、文档、资产和会话数量；永久删除是独立动作并重新检查引用。磁盘 output 删除不删除已导入资产。

- [ ] **Step 4：运行阶段全量验证**

Run:

```bash
pnpm exec vitest run tests/components/assets tests/services/assets tests/services/creation tests/services/storyboard tests/canvas
pnpm run test:typecheck
pnpm run lint:lines
cargo test --manifest-path src-tauri/Cargo.toml --lib
```

Expected: 全部 PASS；桌面验收小说、剧本、写真、分镜四条流程、发送到画布、图库导入和项目 detach。

- [ ] **Step 5：提交**

```bash
git add src/components/assets src/components/sections src/services/assets src-tauri src/lib/api.ts tests
git commit -m "feat: 完成统一创作资产中心"
```
