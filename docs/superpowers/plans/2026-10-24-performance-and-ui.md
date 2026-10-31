# Performance And UI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 在不改变画布、文档和任务语义的前提下完成大画布与媒体性能优化，统一 Auteur 全应用导航、Dock、主题和安装升级体验。

**Architecture:** 性能优化只作用于渲染投影和资源生命周期，权威数据仍由 Canvas Store、Asset Repository 和 Task Store 持有。UI 收尾复用现有 token、Radix、Tailwind、Lucide、useTheme 和 @tanstack/react-virtual，不增加平行样式或虚拟化体系。

**Tech Stack:** React、TypeScript、React Flow、Zustand、Tailwind CSS、Radix UI、@tanstack/react-virtual、Vitest、Testing Library、Tauri。

**Spec:** `docs/superpowers/specs/2026-10-24-ai-canvas-migration-design.md`

**Depends On:** `2026-10-24-agent-platform.md`，全部功能路径和真实 ComfyUI 验收已完成。

## Global Constraints

- LOD、可见渲染和虚拟化只能改变显示，不能删除文档、引用、历史或任务。
- 不使用脆弱墙钟单元测试冒充性能验收；性能使用同一数据集和安装包对比。
- 旧 agent、skills、gallery 路由保留兼容入口；connectors 继续表示画布。
- 输入框、编辑器、画布和 Dialog 的快捷键不得串扰。
- 默认浅色，支持深色、跟随系统和减少动效。
- 覆盖安装必须保留聊天、项目、Skill、资产、画布、任务和配置。
- 许可、版权和来源说明随应用分发。

---

### Task 1：画布渲染投影、可见节点与 LOD

**Files:**
- Create: `src/features/canvas/model/canvasRenderProjection.ts`
- Create: `src/features/canvas/services/canvasNodeLodRuntime.ts`
- Create: `src/features/canvas/hooks/useCanvasNodeLod.ts`
- Create: `src/features/canvas/components/nodes/CanvasNodeLodBoundary.tsx`
- Create: `src/features/canvas/components/CanvasEdgeLayer.tsx`
- Modify: `src/features/canvas/components/ReactFlowCanvas.tsx`
- Modify: `src/features/canvas/store/useCanvasStore.ts`
- Test: `tests/canvas/canvasRenderProjection.test.ts`
- Test: `tests/canvas/canvasNodeLodRuntime.test.ts`
- Test: `tests/canvas/canvasZoomPerformance.test.tsx`

**Interfaces:**
- Produces: `projectCanvasNodesForReactFlow`、`createCanvasNodeProjectionCache`、`createCanvasNodeLodRuntime`。

- [ ] **Step 1：写投影不改变权威数据失败测试**

```ts
it("keeps node data and references when entering far LOD", () => {
  const before = persistentContent(useCanvasStore.getState());
  const projected = projectCanvasNodesForReactFlow(before.nodes, projectionCache(), { lod: "far" });
  expect(projected[0].data.lod).toBe("far");
  expect(persistentContent(useCanvasStore.getState())).toEqual(before);
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/canvas/canvasRenderProjection.test.ts`
Expected: FAIL，因为投影与 LOD 尚未实现。

- [ ] **Step 3：实现索引、投影缓存与显示层 LOD**

```ts
export function projectCanvasNodesForReactFlow(
  nodes: CanvasNode[],
  cache: CanvasProjectionCache,
  options: CanvasProjectionOptions,
): CanvasNode[] {
  const cacheKey = `${options.lod}:${options.edgeMode}:${options.selectedNodeIds.join(",")}`;
  return nodes.map((node) => {
    const cached = cache.get(node.id);
    if (cached?.source === node && cached.cacheKey === cacheKey) return cached.projected;
    const projected = { ...node, data: projectDisplayData(node.data, options) };
    cache.set(node.id, { source: node, cacheKey, projected });
    return projected;
  });
}
```

开启 onlyRenderVisibleElements；切换画布清理索引和缓存。React Flow replace change 不以轻量 display data 覆盖 Store。边动画数量设上限，选中关联边正确，离屏不删除历史或资产引用。

- [ ] **Step 4：运行投影与缩放测试**

Run: `pnpm exec vitest run tests/canvas/canvasRenderProjection.test.ts tests/canvas/canvasNodeLodRuntime.test.ts tests/canvas/canvasZoomPerformance.test.tsx`
Expected: 引用保持、单节点更新、切换隔离、边选择和缩放数据不变全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/features/canvas tests/canvas
git commit -m "perf: 优化大画布渲染与节点 LOD"
```

### Task 2：媒体生命周期、资产网格与长文档虚拟化

**Files:**
- Create: `src/features/canvas/hooks/useViewportMediaSource.ts`
- Create: `src/components/shared/ViewportVideo.tsx`
- Create: `src/components/shared/viewportVideoResource.ts`
- Create: `src/components/shared/VirtualizedDocument.tsx`
- Create: `src/components/shared/VirtualizedAssetGrid.tsx`
- Modify: `src/components/assets/AssetGrid.tsx`
- Modify: `src/components/assets/OutputGalleryPanel.tsx`
- Modify: `src/components/creation/DocumentEditor.tsx`
- Modify: `src/components/storyboard/StoryboardTable.tsx`
- Modify: `src/components/chat/Lightbox.tsx`
- Test: `tests/hooks/useViewportMediaSource.test.tsx`
- Test: `tests/components/shared/ViewportVideo.test.tsx`
- Test: `tests/components/shared/VirtualizedDocument.test.tsx`

**Interfaces:**
- Produces: `useViewportMediaSource`、`releaseViewportVideoElement`、统一虚拟化预览组件。

- [ ] **Step 1：写视频释放失败测试**

```tsx
it("releases video resources when leaving the viewport", async () => {
  const video = document.createElement("video");
  const pause = vi.spyOn(video, "pause");
  const load = vi.spyOn(video, "load");
  releaseViewportVideoElement(video);
  expect(pause).toHaveBeenCalledOnce();
  expect(video.getAttribute("src")).toBeNull();
  expect(load).toHaveBeenCalledOnce();
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/components/shared/ViewportVideo.test.tsx`
Expected: FAIL，因为资源释放函数不存在。

- [ ] **Step 3：实现释放和有界观察器**

```ts
export function releaseViewportVideoElement(video: HTMLVideoElement): void {
  video.pause();
  video.removeAttribute("src");
  video.load();
}
```

使用现有 @tanstack/react-virtual；接近视口才挂载媒体，离开后延迟释放，最后一个 observer 监听者移除后 disconnect。文档预览分块，但全文编辑器不使用会破坏 IME、光标、搜索和保存的虚拟化。

- [ ] **Step 4：运行媒体和文档测试**

Run: `pnpm exec vitest run tests/hooks/useViewportMediaSource.test.tsx tests/components/shared`
Expected: 播放释放、observer 回收、资产选择不变、中文/代码/IME 不丢字全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/features/canvas/hooks src/components tests/hooks tests/components/shared
git commit -m "perf: 优化媒体与长文档资源生命周期"
```

### Task 3：全应用导航、Dock 与快捷键分层

**Files:**
- Create: `src/components/shell/AppDock.tsx`
- Create: `src/components/shell/TaskCenterButton.tsx`
- Create: `src/components/shell/SidebarProjectSwitcher.tsx`
- Create: `src/components/shell/SidebarRail.tsx`
- Create: `src/hooks/useShortcutScope.ts`
- Modify: `src/App.tsx`
- Modify: `src/components/shell/AppSidebar.tsx`
- Modify: `src/components/shell/MainView.tsx`
- Modify: `src/components/sections/SectionView.tsx`
- Modify: `src/stores/uiStore.ts`
- Modify: `src/hooks/useHotkeys.ts`
- Modify: `src/components/settings/SettingsDialog.tsx`
- Modify: `src/components/settings/SettingsNav.tsx`
- Test: `tests/components/shell/AppSidebar.test.tsx`
- Test: `tests/hooks/useHotkeys.test.tsx`

**Interfaces:**
- Produces: 创作/画布/资产/项目主导航、232px/64px 侧栏、统一右侧 Dock 和 ShortcutScope。

- [ ] **Step 1：写旧路由与快捷键隔离失败测试**

```tsx
it("keeps legacy destinations reachable and isolates editor undo", async () => {
  renderCanvas(<App />);
  await userEvent.click(screen.getByRole("button", { name: "技能" }));
  expect(screen.getByRole("dialog")).toBeInTheDocument();
  await userEvent.keyboard("{Escape}");
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(useCanvasStore.getState().history).toHaveLength(0);
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/components/shell/AppSidebar.test.tsx tests/hooks/useHotkeys.test.tsx`
Expected: FAIL，因为导航和 scope 尚未统一。

- [ ] **Step 3：实现兼容路由与 ShortcutScope**

```ts
export function resolveLegacyView(view: string): AppView {
  if (view === "gallery") return "assets";
  if (view === "agent" || view === "skills") return "chat";
  return view as AppView;
}
```

旧 agents/skills 打开对应设置页，gallery 打开资产 output 页签，插件能力仍有设置入口。ShortcutScope 按 dialog > editor > canvas > global 排序，Esc 只关闭最上层；保留 Ctrl/Cmd+B/K/N/, 与发送快捷键。Dock 与检查器共用右侧区域，小地图自动避让。

- [ ] **Step 4：运行导航和行数检查**

Run:

```bash
pnpm exec vitest run tests/components/shell tests/hooks/useHotkeys.test.tsx
pnpm run lint:lines
```

Expected: 旧路由可达、输入不串扰、Dock 定位、窗口缩放不重叠和保存失败阻止切换全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/App.tsx src/components/shell src/components/sections src/components/settings src/stores/uiStore.ts src/hooks tests
git commit -m "refactor: 统一全应用导航与交互层级"
```

### Task 4：主题、空状态、许可打包与最终验收

**Files:**
- Create: `src/components/shared/EmptyState.tsx`
- Modify: `src/index.css`
- Modify: `src/hooks/useTheme.ts`
- Modify: `src/components/settings/AppearancePanel.tsx`
- Modify: `src/components/ui/dialog.tsx`
- Modify: `src/components/ui/dropdown-menu.tsx`
- Modify: `src/components/ui/alert-dialog.tsx`
- Modify: `src/components/titlebar/WindowControls.tsx`
- Modify: `tailwind.config.ts`
- Modify: `src-tauri/tauri.conf.json` 仅资源配置，不放宽 CSP 或权限
- Modify: `THIRD_PARTY_NOTICES.md` 仅更新实际移植模块清单
- Test: `tests/components/settings/AppearancePanel.test.tsx`
- Test: `tests/hooks/useTheme.test.tsx`

**Interfaces:**
- Produces: 统一主题与空状态、随包许可、可执行的安装升级验收矩阵。

- [ ] **Step 1：写主题不重置工作状态失败测试**

```tsx
it("changes theme without resetting the current canvas or draft", async () => {
  renderCanvas(<App />);
  const before = useCanvasStore.getState().document;
  await userEvent.click(screen.getByRole("button", { name: "深色" }));
  expect(document.documentElement.classList.contains("dark")).toBe(true);
  expect(useCanvasStore.getState().document).toBe(before);
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/hooks/useTheme.test.tsx`
Expected: FAIL，因为主题资源清理或状态保持尚未完成。

- [ ] **Step 3：实现主题与减少动效**

```css
:root {
  --motion-fast: 120ms;
  --motion-normal: 180ms;
}

@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after {
    animation-duration: 1ms;
    transition-duration: 1ms;
    scroll-behavior: auto;
  }
}
```

同时支持应用 reduceMotion 设置和系统偏好；主题切换不重建 App、Canvas、文档或任务 Store。资源打包加入 third_party LICENSE 与 notices，不修改 CSP、capability 或 asset scope。

- [ ] **Step 4：运行全量自动化和构建**

Run:

```bash
pnpm exec vitest run
pnpm run test:typecheck
pnpm run lint:lines
pnpm exec tsc --noEmit
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml --lib
cargo check --manifest-path src-tauri/Cargo.toml --lib
git diff --check
```

Expected: 全部 PASS。随后执行 `pnpm tauri:dev` 与 `pnpm tauri:build`，按同一数据集验收大画布、长文档、媒体、任务中心和四条创作流程。

- [ ] **Step 5：执行覆盖安装验收并提交**

桌面矩阵：

- 覆盖旧版本后聊天、项目、Skill、资产、画布、任务和配置保留。
- 浅色、深色、跟随系统、减少动效、窗口缩放与最小窗口可用。
- ComfyUI 离线时文档和画布可编辑，高级编辑器仍可打开。
- 断网、ComfyUI 重启、下载失败和应用重启无重复生成或数据丢失。
- 性能对比使用同一数据集、同一安装包和同一机器，记录节点数、媒体数、交互现象和内存，不编造 FPS。

```bash
git add src src-tauri/tauri.conf.json tailwind.config.ts THIRD_PARTY_NOTICES.md tests
git commit -m "feat: 完成 Auteur 视觉与性能收尾"
```
