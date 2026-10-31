# Canvas Core Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 用原生 React Flow 创作画布替换 Auteur 主窗口中的 ComfyUI 子 WebView，完成节点、分组、历史、拖放、自动保存和 SQLite 持久化闭环。

**Architecture:** 新建独立 `features/canvas` 模块和窄化 Zustand Store，通过 `CanvasRepository` 调用 Tauri；Rust 使用 v4 增量迁移保存完整文档快照和资产引用投影。现有路由与高级 ComfyUI 独立窗口保留。

**Tech Stack:** React 18.3.1、@xyflow/react 12.10、Zustand 5、TypeScript、Tauri 2、Rust、rusqlite、Vitest、Testing Library。

**Spec:** `docs/superpowers/specs/2026-10-24-ai-canvas-migration-design.md`

**Depends On:** `2026-10-24-ai-canvas-migration-roadmap.md` 的阶段 0。

## Global Constraints

- 不复制完整 AI-Canvas `useAppStore`，不引入 IndexedDB。
- SQLite 从 v3 升到 v4；迁移前使用 SQLite 在线备份，备份失败中止升级。
- 画布只保存 assetId，不保存 Blob 或绝对路径。
- 历史最多 50 步；选择、视口和运行进度不进入历史。
- 自动保存 2 秒防抖；保存失败阻止路由、画布和项目切换。
- ComfyUI 离线时画布仍可编辑；原生子 WebView 退出主路径但高级独立窗口保留。
- 组件不超过 200 行，样式复用 Auteur token。

---

### Task 1：React Flow 与测试烟测

**Files:**
- Modify: `package.json`
- Modify: `pnpm-lock.yaml`
- Modify: `vitest.config.ts`
- Modify: `tests/setup.ts`
- Test: `tests/canvas/reactFlowSmoke.test.tsx`
- Create: `tests/canvas/testUtils.tsx`

**Interfaces:**
- Produces: React 18 可运行的 React Flow 测试环境和 `renderCanvas(ui)` 测试辅助。

- [ ] **Step 1：安装依赖并写失败烟测**

Run:

```bash
pnpm add @xyflow/react@^12.10.2
pnpm add -D @testing-library/user-event
```

Test:

```tsx
import { ReactFlow, ReactFlowProvider } from "@xyflow/react";
import { renderCanvas } from "./testUtils";

it("mounts React Flow with React 18", () => {
  const nodes = [{ id: "n1", position: { x: 0, y: 0 }, data: { label: "节点" } }];
  const { getByText } = renderCanvas(
    <ReactFlowProvider><ReactFlow nodes={nodes} edges={[]} /></ReactFlowProvider>,
  );
  expect(getByText("节点")).toBeInTheDocument();
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/canvas/reactFlowSmoke.test.tsx`
Expected: 初次因 `renderCanvas` 不存在而 FAIL，不是 React peer 版本错误。

- [ ] **Step 3：实现测试辅助与浏览器 API stub**

```tsx
import { render, type RenderResult } from "@testing-library/react";
import type { ReactElement } from "react";

export function renderCanvas(ui: ReactElement): RenderResult {
  return render(ui);
}
```

在 `tests/setup.ts` 增加 `ResizeObserver`、`DOMMatrixReadOnly`、`matchMedia`、pointer capture 的最小 jsdom stub；stub 只实现被 React Flow 调用的方法，不引入浏览器外依赖。

- [ ] **Step 4：运行验证**

Run:

```bash
pnpm exec vitest run tests/canvas/reactFlowSmoke.test.tsx
pnpm run test:typecheck
```

Expected: PASS，React 仍为 18.3.1。

- [ ] **Step 5：提交**

```bash
git add package.json pnpm-lock.yaml vitest.config.ts tests
git commit -m "test: 建立 React Flow 画布测试环境"
```

### Task 2：画布类型、v4 迁移与 SQLite Repository

**Files:**
- Create: `src/types/canvas.ts`
- Create: `src-tauri/src/db/canvas.rs`
- Create: `src-tauri/src/commands/canvas.rs`
- Modify: `src/types/index.ts`
- Modify: `src-tauri/src/models.rs`
- Modify: `src-tauri/src/db/mod.rs`
- Modify: `src-tauri/src/commands/mod.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/Cargo.toml`
- Modify: `src/lib/api.ts`
- Test: `src-tauri/src/db/canvas.rs` 内联测试

**Interfaces:**
- Produces: `CanvasRecord`、`CanvasContent`、`CanvasRepository` 所需的 Tauri commands。
- Produces Rust: `list_canvases`、`load_canvas`、`create_canvas`、`save_canvas`、`delete_canvas`、`canvas_asset_ref_count`。

- [ ] **Step 1：写 v3 到 v4 的失败迁移测试**

```rust
#[test]
fn upgrades_v3_without_losing_existing_assets() {
    let db = open_v3_fixture_with_asset("asset-1");
    db.migrate_to_latest().unwrap();
    assert_eq!(db.user_version().unwrap(), 4);
    assert_eq!(db.get_asset("asset-1").unwrap().id, "asset-1");
    assert!(db.latest_backup_path().exists());
}
```

- [ ] **Step 2：运行并确认失败**

Run: `cargo test --manifest-path src-tauri/Cargo.toml upgrades_v3_without_losing_existing_assets --lib`
Expected: FAIL，因为 v4 迁移与备份接口尚未实现。

- [ ] **Step 3：实现类型和事务保存**

```ts
export interface CanvasContent {
  nodes: CanvasNode[];
  edges: CanvasEdge[];
  groups: CanvasGroup[];
}

export interface CanvasRecord {
  id: string;
  projectId: string | null;
  title: string;
  schemaVersion: 1;
  revision: number;
  document: CanvasContent;
  previewPath: string | null;
  createdAt: number;
  updatedAt: number;
}
```

v4 创建 `canvas_documents` 与 `canvas_asset_refs`。`project_id` 使用 `ON DELETE SET NULL`；引用组合唯一。给 rusqlite 增加 `backup` feature，在写迁移前执行在线备份。保存使用：

```rust
let changed = tx.execute(
    "UPDATE canvas_documents
     SET title = ?3, document_json = ?4, revision = revision + 1, updated_at = ?5
     WHERE id = ?1 AND revision = ?2",
    params![id, expected_revision, title, document_json, now],
)?;
if changed != 1 {
    return Err(AppError::msg("画布已被其他操作更新"));
}
```

同事务删除并重建该画布引用投影；完全相同内容先返回旧记录，不递增 revision。commands 在 `commands/mod.rs` 和 `generate_handler!` 注册，前端 `api` 增加类型化封装。

- [ ] **Step 4：运行 Repository 全组测试**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml db::canvas::tests --lib
cargo check --manifest-path src-tauri/Cargo.toml --lib
```

Expected: 覆盖 stale revision、原子引用、无变化保存、非法 document、项目 SET NULL 和旧数据保留，全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/types src/lib/api.ts src-tauri/src src-tauri/Cargo.toml src-tauri/Cargo.lock
git commit -m "feat: 增加画布文档与 SQLite 持久化"
```

### Task 3：独立 Canvas Store 与历史

**Files:**
- Create: `src/features/canvas/model/canvasContent.ts`
- Create: `src/features/canvas/store/types.ts`
- Create: `src/features/canvas/store/canvasNodesSlice.ts`
- Create: `src/features/canvas/store/canvasHistorySlice.ts`
- Create: `src/features/canvas/store/useCanvasStore.ts`
- Test: `tests/canvas/store.test.ts`

**Interfaces:**
- Consumes: Task 2 的 `CanvasRecord`、`CanvasContent`。
- Produces: `useCanvasStore`、`persistentContent`、`canvasAssetRefs`、节点 CRUD、undo/redo。

- [ ] **Step 1：写历史与 revision 失败测试**

```ts
it("coalesces a drag into one history entry and ignores selection", () => {
  const store = canvasStoreFixture();
  const id = store.getState().createNode("text", { x: 0, y: 0 });
  const before = store.getState().history.length;
  store.getState().onNodesChange([{ id, type: "select", selected: true }]);
  expect(store.getState().history).toHaveLength(before);
  store.getState().undo();
  expect(store.getState().nodes).toHaveLength(0);
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/canvas/store.test.ts`
Expected: FAIL，因为 Store 尚未创建。

- [ ] **Step 3：实现最小 Store**

```ts
export const useCanvasStore = create<CanvasStore>((set, get) => ({
  document: null,
  nodes: [],
  edges: [],
  groups: [],
  history: [],
  historyIndex: -1,
  dirty: false,
  saveState: "idle",
  loadDocument(record) {
    set({
      document: recordToDocument(record),
      nodes: record.document.nodes,
      edges: record.document.edges,
      groups: record.document.groups,
      dirty: false,
      saveState: "saved",
    });
  },
}));
```

节点变更统一调用 `commitPersistentChange`，先保留历史快照，再更新 nodes/edges/groups、dirty 和 revision。拖动开始只提交一次历史，拖动过程更新瞬时位置。`persistentContent` 删除 selected、dragging、measured 和运行时字段；`canvasAssetRefs` 从节点资产及引用字段生成去重投影。

- [ ] **Step 4：运行 Store 测试**

Run: `pnpm exec vitest run tests/canvas/store.test.ts`
Expected: CRUD、自连线拒绝、50 步上限、redo 分支清理、瞬时字段过滤全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/features/canvas src/types/canvas.ts tests/canvas/store.test.ts
git commit -m "feat: 增加独立画布 Store 与撤销历史"
```

### Task 4：分组、剪贴板与资产引用

**Files:**
- Create: `src/features/canvas/store/canvasGroupSlice.ts`
- Create: `src/features/canvas/store/canvasClipboardSlice.ts`
- Modify: `src/features/canvas/store/useCanvasStore.ts`
- Test: `tests/canvas/groups.test.ts`
- Test: `tests/canvas/clipboard.test.ts`

**Interfaces:**
- Produces: `groupSelected`、`ungroupSelected`、`toggleGroup`、`copySelection`、`paste`、`setActiveAsset`。

- [ ] **Step 1：写分组粘贴失败测试**

```ts
it("remaps pasted group, children and internal edges", () => {
  const fixture = groupedCanvasFixture();
  fixture.store.getState().copySelection();
  const ids = fixture.store.getState().paste({ x: 400, y: 200 });
  const pasted = fixture.store.getState().nodes.filter((node) => ids.includes(node.id));
  expect(new Set(pasted.map((node) => node.id)).size).toBe(pasted.length);
  expect(pasted.filter((node) => node.parentId).every((node) => ids.includes(node.parentId!))).toBe(true);
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/canvas/groups.test.ts tests/canvas/clipboard.test.ts`
Expected: FAIL，因为分组和粘贴 action 未实现。

- [ ] **Step 3：实现 ID 重映射与坐标转换**

```ts
const idMap = new Map(copiedNodes.map((node) => [node.id, createId("node")]));
const pastedNodes = copiedNodes.map((node) => ({
  ...node,
  id: idMap.get(node.id)!,
  parentId: node.parentId ? idMap.get(node.parentId) : undefined,
  position: offsetPosition(node.position, origin, destination),
  selected: false,
}));
const pastedEdges = copiedEdges.map((edge) => ({
  ...edge,
  id: createId("edge"),
  source: idMap.get(edge.source)!,
  target: idMap.get(edge.target)!,
}));
```

分组/解组保持视觉坐标，父节点排在子节点前；删除只移除画布引用。`setActiveAsset` 拒绝不在 `assetIds` 中的 ID。

- [ ] **Step 4：运行测试**

Run: `pnpm exec vitest run tests/canvas/groups.test.ts tests/canvas/clipboard.test.ts`
Expected: 组坐标、组内边、跨组边剔除、媒体 assetId 保留、activeAsset 合法化全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/features/canvas/store tests/canvas/groups.test.ts tests/canvas/clipboard.test.ts
git commit -m "feat: 增加画布分组与剪贴板"
```

### Task 5：自动保存、视口与资产生命周期 Adapter

**Files:**
- Create: `src/features/canvas/services/canvasRepository.ts`
- Create: `src/features/canvas/services/tauriCanvasRepository.ts`
- Create: `src/features/canvas/services/canvasAssetService.ts`
- Create: `src/features/canvas/services/canvasLifecycle.ts`
- Create: `src/features/canvas/services/canvasViewport.ts`
- Create: `src/features/canvas/hooks/useCanvasDocument.ts`
- Create: `src/features/canvas/hooks/useCanvasAssets.ts`
- Modify: `src/stores/uiStore.ts`
- Modify: `src/hooks/useBootstrap.ts`
- Test: `tests/canvas/autosave.test.tsx`
- Test: `tests/canvas/assets.test.ts`

**Interfaces:**
- Produces: `CanvasRepository`、`useCanvasDocument`、`flushActiveCanvas`、`importCanvasPaths`、`read/writeCanvasViewport`。

```ts
export interface CanvasRepository {
  list(projectId?: string | null): Promise<CanvasRecord[]>;
  load(id: string): Promise<CanvasRecord>;
  create(projectId: string | null, title: string): Promise<CanvasRecord>;
  save(input: {
    id: string;
    expectedRevision: number;
    title: string;
    document: CanvasContent;
  }): Promise<CanvasRecord>;
  remove(id: string): Promise<void>;
}
```

- [ ] **Step 1：写保存中继续编辑的失败测试**

```ts
it("saves edits made while an earlier save is in flight", async () => {
  const repository = deferredCanvasRepository();
  const lifecycle = createCanvasLifecycle(repository);
  lifecycle.update(contentRevision(1));
  lifecycle.update(contentRevision(2));
  await lifecycle.flush();
  expect(repository.savedDocuments()).toEqual([contentRevision(2)]);
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/canvas/autosave.test.tsx`
Expected: FAIL，因为 lifecycle 尚未实现。

- [ ] **Step 3：实现串行保存和 flush**

```ts
async function flushActiveCanvas(): Promise<boolean> {
  const state = useCanvasStore.getState();
  if (!state.document || !state.dirty) return true;
  try {
    const saved = await repository.save({
      id: state.document.id,
      expectedRevision: state.document.revision,
      title: state.document.title,
      document: persistentContent(state),
    });
    useCanvasStore.getState().markSaved(saved);
    return useCanvasStore.getState().dirty ? flushActiveCanvas() : true;
  } catch {
    useCanvasStore.setState({ saveState: "error", dirty: true });
    return false;
  }
}
```

保存期间新修改保留 dirty，只有 Rust 返回的 revision 可写回；`markSaved` 必须比较本次请求的内容指纹，若期间已有新编辑，只更新已确认 revision，不清除 dirty 或覆盖新 nodes/edges/groups。视口 key 为 `auteur.canvas.viewport.${canvasId}`。媒体分别复用 `api.importAsset`、`savePastedImage` 和 `saveAttachmentAsset`。路由与 Tauri close 都先 flush；`onCloseRequested` 仅在成功后再 close，避免重复监听。

- [ ] **Step 4：运行测试**

Run: `pnpm exec vitest run tests/canvas/autosave.test.tsx tests/canvas/assets.test.ts`
Expected: 防抖、冲突、失败阻止切换、视口不改 revision、文档无 path/Blob 全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/features/canvas src/stores/uiStore.ts src/hooks/useBootstrap.ts tests/canvas
git commit -m "feat: 接入画布自动保存与资产适配"
```

### Task 6：React Flow 工作区与 Auteur 主题

**Files:**
- Create: `src/features/canvas/components/CanvasEditor.tsx`
- Create: `src/features/canvas/components/ReactFlowCanvas.tsx`
- Create: `src/features/canvas/components/CanvasToolbar.tsx`
- Create: `src/features/canvas/components/CanvasInspector.tsx`
- Create: `src/features/canvas/components/CanvasViewportControls.tsx`
- Create: `src/features/canvas/components/nodeTypes.ts`
- Create: `src/features/canvas/components/nodes/TextNode.tsx`
- Create: `src/features/canvas/components/nodes/MediaNode.tsx`
- Create: `src/features/canvas/components/nodes/GroupNode.tsx`
- Create: `src/styles/reactflow.css`
- Modify: `src/components/sections/CanvasView.tsx`
- Modify: `src/components/sections/CanvasWorkspace.tsx`
- Modify: `src/components/titlebar/CanvasTopBar.tsx`
- Modify: `src/main.tsx`
- Modify: `src/index.css`
- Test: `tests/canvas/CanvasWorkspace.test.tsx`

**Interfaces:**
- Consumes: Task 3–5 的 Store、document 和 asset adapter。
- Produces: 可离线编辑的主画布页面；`CanvasTopBar` 保留 `api.openComfyCanvas` 高级入口。

- [ ] **Step 1：写离线画布失败测试**

```tsx
it("edits a text node while ComfyUI is offline", async () => {
  mockComfyStatus({ running: false });
  renderCanvas(<CanvasEditor />);
  await userEvent.click(screen.getByRole("button", { name: "添加文本" }));
  expect(await screen.findByDisplayValue("未命名文本")).toBeInTheDocument();
  expect(screen.queryByTestId("comfy-embedded-webview")).not.toBeInTheDocument();
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/canvas/CanvasWorkspace.test.tsx`
Expected: FAIL，因为 `CanvasEditor` 尚未接入。

- [ ] **Step 3：实现受控 React Flow 与顶栏**

```tsx
export function ReactFlowCanvas() {
  const nodes = useCanvasStore((state) => state.nodes);
  const edges = useCanvasStore((state) => state.edges);
  return (
    <ReactFlow
      nodes={nodes}
      edges={edges}
      nodeTypes={nodeTypes}
      onNodesChange={useCanvasStore.getState().onNodesChange}
      onEdgesChange={useCanvasStore.getState().onEdgesChange}
      onConnect={useCanvasStore.getState().connect}
      onlyRenderVisibleElements
      fitView
    >
      <MiniMap pannable zoomable />
    </ReactFlow>
  );
}
```

`nodeTypes` 在模块顶层创建。`CanvasView` 不再以 ComfyUI 状态决定挂载；`CanvasTopBar` 显示保存状态、撤销重做和高级编辑器。官方 React Flow CSS 先于 `index.css`，Auteur 覆盖集中在 `styles/reactflow.css`。

- [ ] **Step 4：运行组件与行数检查**

Run:

```bash
pnpm exec vitest run tests/canvas/CanvasWorkspace.test.tsx
pnpm run lint:lines
pnpm run test:typecheck
```

Expected: 离线编辑、主路径无 WebView、检查器与小地图不重叠、全部组件行数合规。

- [ ] **Step 5：提交**

```bash
git add src/features/canvas/components src/components src/styles/reactflow.css src/main.tsx src/index.css tests/canvas/CanvasWorkspace.test.tsx
git commit -m "feat: 用原生无限画布替换内嵌 ComfyUI"
```

### Task 7：快捷键、吸附、原生拖放与删除保护

**Files:**
- Create: `src/features/canvas/hooks/useCanvasShortcuts.ts`
- Create: `src/features/canvas/hooks/useCanvasDrop.ts`
- Create: `src/features/canvas/hooks/useNodeSnap.ts`
- Modify: `src/features/canvas/components/CanvasEditor.tsx`
- Modify: `src-tauri/src/commands/assets.rs`
- Modify: `src-tauri/src/commands/data.rs`
- Modify: `src-tauri/src/db/projects.rs`
- Modify: `src/components/sections/ProjectsView.tsx`
- Test: `tests/canvas/shortcuts.test.tsx`
- Test: `tests/canvas/drop.test.tsx`
- Test: `src-tauri/src/commands/assets.rs` 内联测试

**Interfaces:**
- Produces: 完整桌面交互、资产删除引用保护、项目删除影响预览和清空数据的画布清理。

- [ ] **Step 1：写快捷键与删除保护失败测试**

```tsx
it("does not undo the canvas while editing text", async () => {
  renderCanvas(<CanvasEditor />);
  const input = await screen.findByDisplayValue("正文");
  input.focus();
  await userEvent.keyboard("{Control>}z{/Control}");
  expect(useCanvasStore.getState().nodes).toHaveLength(1);
});
```

Rust 测试断言 `canvas_asset_ref_count(asset_id) > 0` 时 `delete_asset` 返回冲突且文件仍存在。

- [ ] **Step 2：运行并确认失败**

Run:

```bash
pnpm exec vitest run tests/canvas/shortcuts.test.tsx
cargo test --manifest-path src-tauri/Cargo.toml canvas_asset_delete_guard --lib
```

Expected: 两项均 FAIL，因为守卫尚未实现。

- [ ] **Step 3：接入交互与引用守卫**

```ts
export function isEditableTarget(target: EventTarget | null): boolean {
  return target instanceof HTMLElement &&
    (target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName));
}
```

快捷键在 editable target 中直接返回；Delete、Ctrl/Cmd+Z/Y/C/V/A、F、G、M 与现有全局快捷键去重。吸附使用 8px 阈值并只修改被拖节点 change。Tauri 原生 drop 读取 paths，再调用 `importCanvasPaths`，不使用非标准 `File.path`。

`delete_asset` 先检查引用再删记录；项目删除默认解除归档，画布由 SET NULL 保留；确认框显示真实画布数量；`clear_all_data` 明确清理 refs 和 documents。

- [ ] **Step 4：运行阶段全量验证**

Run:

```bash
pnpm exec vitest run tests/canvas
pnpm run test:typecheck
pnpm run lint:lines
cargo test --manifest-path src-tauri/Cargo.toml --lib
cargo check --manifest-path src-tauri/Cargo.toml --lib
```

Expected: 全部 PASS；再进行 `pnpm tauri:dev` 桌面验收，验证重启恢复、拖放、分组、快捷键、深浅主题、高级编辑器和保存失败不切换。

- [ ] **Step 5：提交**

```bash
git add src tests src-tauri/src
git commit -m "feat: 完成画布桌面交互与引用保护"
```

### Task 8：画布笔记与绘图扩展

**Files:**
- Create: `src/features/canvas/model/canvasNoteGeometry.ts`
- Create: `src/features/canvas/hooks/useCanvasDrawing.ts`
- Create: `src/features/canvas/components/nodes/NoteNode.tsx`
- Create: `src/features/canvas/components/CanvasDrawingToolbar.tsx`
- Modify: `src/features/canvas/components/nodeTypes.ts`
- Modify: `src/features/canvas/components/CanvasEditor.tsx`
- Modify: `src/features/canvas/components/ReactFlowCanvas.tsx`
- Test: `tests/canvas/canvasNoteGeometry.test.ts`
- Test: `tests/canvas/drawing.test.tsx`

**Interfaces:**
- Produces: `CanvasNoteData`、`createNoteFromDraft`、`useCanvasDrawing`；笔记与普通节点共用选择、历史和持久化。

- [ ] **Step 1：写绘图只产生一个历史步骤的失败测试**

```ts
it("commits one note and one history entry after a freehand stroke", () => {
  const store = canvasStoreFixture();
  const drawing = createDrawingController(store);
  drawing.pointerDown(point(10, 10), "pen");
  drawing.pointerMove(point(30, 40));
  drawing.pointerUp(point(80, 90));
  expect(store.getState().nodes.filter((node) => node.type === "note")).toHaveLength(1);
  expect(store.getState().history).toHaveLength(1);
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/canvas/drawing.test.tsx`
Expected: FAIL，因为绘图 controller 尚未实现。

- [ ] **Step 3：实现草稿投影与几何**

```ts
export function createNoteFromDraft(draft: CanvasDrawingDraft): CanvasNode {
  return {
    id: createId("note"),
    type: "note",
    position: draft.bounds.origin,
    data: {
      title: "画布笔记",
      role: "source",
      assetIds: [],
      note: {
        tool: draft.tool,
        points: simplifyStroke(draft.points),
        style: draft.style,
      },
    },
  };
}
```

绘制期间只使用瞬态 draft node，pointerUp 才调用一次持久化 commit；绘图时禁用 pane 拖动和框选，Escape 取消草稿。文本、矩形、箭头与自由绘制共用几何函数，撤销恢复正常节点语义。

- [ ] **Step 4：运行绘图和全阶段测试**

Run:

```bash
pnpm exec vitest run tests/canvas
pnpm run test:typecheck
pnpm run lint:lines
```

Expected: 各工具几何、取消、单步历史、保存重开、输入快捷键隔离和深浅主题全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/features/canvas tests/canvas
git commit -m "feat: 增加画布笔记与绘图工具"
```
