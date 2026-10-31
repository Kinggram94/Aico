# Agent Platform Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 将 AI-Canvas 的多 Agent、子智能体、任务中心和 MCP 控制移植到 Auteur 的 SQLite、Provider、画布与资产体系，并在功能对等后切换旧聊天。

**Architecture:** 以 TypeScript Agent Runtime 编排模型—工具循环，Rust Provider Adapter 保留凭据与协议；Registry/Policy/Approval 是聊天和 MCP 的唯一执行路径。AgentTask、步骤和子智能体配置存 SQLite，任务中心统一投影 AgentTask 与 CanvasTask。

**Tech Stack:** TypeScript、React、Zustand、Rust、SQLite、Tauri、@modelcontextprotocol/sdk、Vitest、Testing Library。

**Spec:** `docs/superpowers/specs/2026-10-24-ai-canvas-migration-design.md`

**Depends On:** `2026-10-24-creation-and-assets.md`，包括 Canvas、CanvasTask、AssetRepository、StoryboardService 和 SkillContextService。

## Global Constraints

- Agent SQLite 迁移使用当前下一个顺序版本，不覆盖 v4/v5/v6。
- 不引入 IndexedDB，不复制 AI-Canvas 的 Provider 配置或完整 Store。
- `projectId: null` 是正式全局作用域，不伪造项目 ID。
- 子智能体只读、禁止嵌套、单父任务最多 6 个。
- MCP 默认 collaborative；外部参数不能伪造 mode、caller、project scope 或审批结果。
- 自主模式也执行 authorize；`user_choice` 永远等待用户。
- 付费生成、画布写、资产写和文件写不自动重试。
- 旧聊天功能对等前默认 legacy，灰度期间禁止影子双跑。

---

### Task 1：v7 Agent 仓储、Registry 与 Policy

**Files:**
- Create: `src/services/agent/agentToolSchemas.ts`
- Create: `src/services/agent/toolRegistry.ts`
- Create: `src/services/agent/policyEngine.ts`
- Create: `src/services/agent/agentTaskRepository.ts`
- Create: `src/types/subAgent.ts`
- Create: `src/types/mcp.ts`
- Create: `src-tauri/src/db/agent.rs`
- Create: `src-tauri/src/commands/agent.rs`
- Modify: `src/types/agent.ts`
- Modify: `src/lib/api.ts`
- Modify: `src-tauri/src/db/mod.rs`
- Modify: `src-tauri/src/models.rs`
- Modify: `src-tauri/src/commands/mod.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `tests/services/agent/toolRegistry.test.ts`
- Test: `tests/services/agent/policyEngine.test.ts`
- Test: `src-tauri/src/db/agent.rs` 内联测试

**Interfaces:**
- Produces: `AgentToolDefinition`、`AgentToolContext`、`AgentTaskRepository`、`registerAgentTool`、`evaluateAgentToolPolicy`。

- [ ] **Step 1：写 Policy 与重启修复失败测试**

```ts
it("requires approval for collaborative writes and always waits for user choice", () => {
  expect(evaluateAgentToolPolicy(collaborativeContext(), canvasWriteTool()).decision).toBe("approval");
  expect(evaluateAgentToolPolicy(autonomousContext(), userChoiceTool()).decision).toBe("approval");
  expect(evaluateAgentToolPolicy(planContext(), canvasWriteTool()).decision).toBe("deny");
});
```

Rust 测试断言启动修复只把非终态任务改 paused，不改 completed/failed/stopped。

- [ ] **Step 2：运行并确认失败**

Run:

```bash
pnpm exec vitest run tests/services/agent/policyEngine.test.ts
cargo test --manifest-path src-tauri/Cargo.toml db::agent::tests --lib
```

Expected: FAIL，因为 Registry、Policy 和 agent 表不存在。

- [ ] **Step 3：实现统一 Context 和 SQLite 快照**

```ts
export interface AgentToolContext {
  taskId: string;
  conversationId: string;
  caller: "chat" | "mcp" | "subagent";
  mode: "plan" | "collaborative" | "autonomous";
  scope: AgentScope;
  toolAllowlist?: readonly string[];
  signal: AbortSignal;
}

export function registerAgentTool<TInput>(definition: AgentToolDefinition<TInput>): () => void {
  if (registry.has(definition.id)) throw new Error(`Agent 工具已注册: ${definition.id}`);
  registry.set(definition.id, definition as AgentToolDefinition);
  return () => registry.delete(definition.id);
}
```

创建 agent_tasks、agent_steps、subagent_profiles；agent_packages 在实现复合包时同批建立。任务和步骤同一事务保存，revision 防并发覆盖；启动修复活动步骤回 pending、审批失效，绝不自动执行。

- [ ] **Step 4：运行 Registry、Policy 与迁移测试**

Run:

```bash
pnpm exec vitest run tests/services/agent/toolRegistry.test.ts tests/services/agent/policyEngine.test.ts
cargo test --manifest-path src-tauri/Cargo.toml db::agent::tests --lib
```

Expected: Schema、effect、模式矩阵、原子快照、旧数据保留和重启修复全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/services/agent src/types src-tauri/src src/lib/api.ts tests/services/agent
git commit -m "feat: 建立 Agent 工具权限与任务仓储"
```

### Task 2：Provider Adapter、上下文与 Agent Runtime

**Files:**
- Create: `src/services/agent/providerAdapter.ts`
- Create: `src/services/agent/contextManager.ts`
- Create: `src/services/agent/contextCompressionService.ts`
- Create: `src/services/agent/agentBudgetService.ts`
- Create: `src/services/agent/agentRoundExecutor.ts`
- Create: `src/services/agent/agentRuntime.ts`
- Create: `src/services/agent/agentTaskControl.ts`
- Create: `src/stores/agentStore.ts`
- Create: `src-tauri/src/commands/agent_runtime.rs`
- Modify: `src/lib/api.ts`
- Modify: `src-tauri/src/commands/mod.rs`
- Modify: `src-tauri/src/llm/types.rs`
- Modify: `src-tauri/src/llm/mod.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `tests/services/agent/agentRuntime.test.ts`
- Test: `tests/services/agent/contextManager.test.ts`
- Test: `src-tauri/src/commands/agent_runtime.rs` 内联测试

**Interfaces:**
- Produces: `AgentRuntime.start/pause/resume/stop/resolveApproval`、Rust `agent_provider_stream` command。

- [ ] **Step 1：写截断与预算失败测试**

```ts
it("keeps a length-truncated partial and does not execute proposed tools", async () => {
  const runtime = agentRuntimeFixture([lengthResponseWithToolCall()]);
  const task = await runtime.start(startInput());
  expect(task.status).toBe("paused");
  expect(task.partialText).toBe("未完成正文");
  expect(toolExecutor.calls).toBe(0);
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/services/agent/agentRuntime.test.ts`
Expected: FAIL，因为 Runtime 尚未实现。

- [ ] **Step 3：实现 Rust 凭据边界和 TS 循环**

```ts
export async function runAgentLoop(options: AgentLoopOptions): Promise<AgentExecutionOutcome> {
  let task = await repository.get(options.taskId);
  while (task.status === "running" && withinBudget(task)) {
    const context = await assembleAgentContext(task, repository);
    const round = await providerAdapter.complete(context, options.signal);
    task = await appendModelStep(task, round);
    if (round.finishReason === "length") return pauseWithPartial(task);
    if (!round.toolCalls.length) return completeTask(task);
    task = await executeApprovedToolCalls(task, round.toolCalls, options.signal);
  }
  return pauseForBudget(task);
}
```

Rust command 只接收 providerId、模型、脱敏消息和工具定义，API Key 由 SettingsStore 内部解析；复用 `llm::stream_chat` 与 `supports_tools`，codex_responses 不伪造工具能力。AbortController、Promise、Channel 和凭据不入库。

- [ ] **Step 4：运行 Runtime 与 Provider 测试**

Run:

```bash
pnpm exec vitest run tests/services/agent
cargo test --manifest-path src-tauri/Cargo.toml commands::agent_runtime::tests --lib
cargo test --manifest-path src-tauri/Cargo.toml llm::tests --lib
```

Expected: 多轮 Observation、预算、暂停取消、压缩失败、迟到结果和能力门禁全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/services/agent src/stores/agentStore.ts src-tauri/src src/lib/api.ts tests/services/agent
git commit -m "feat: 接入多轮 Agent Runtime"
```

### Task 3：画布、资产、分镜、Skill 与工作流工具

**Files:**
- Create: `src/services/agent/agentToolExecution.ts`
- Create: `src/services/agent/tools/index.ts`
- Create: `src/services/agent/tools/canvasTools.ts`
- Create: `src/services/agent/tools/assetTools.ts`
- Create: `src/services/agent/tools/storyboardTools.ts`
- Create: `src/services/agent/tools/skillTools.ts`
- Create: `src/services/agent/tools/workflowTools.ts`
- Create: `src/services/agent/tools/projectTools.ts`
- Test: `tests/services/agent/tools/canvasTools.test.ts`
- Test: `tests/services/agent/tools/assetTools.test.ts`
- Test: `tests/services/agent/tools/storyboardTools.test.ts`
- Test: `tests/services/agent/tools/workflowTools.test.ts`

**Interfaces:**
- Produces: `executeRegisteredAgentToolCall`，聊天和 MCP 的唯一工具执行入口。

- [ ] **Step 1：写过期 revision 无副作用失败测试**

```ts
it("rejects a stale canvas write before side effects", async () => {
  const canvas = canvasServiceSpy({ revision: 8 });
  const result = await executeRegisteredAgentToolCall(toolCallWithRevision(7));
  expect(result.status).toBe("error");
  expect(canvas.writeCalls).toBe(0);
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/services/agent/tools/canvasTools.test.ts`
Expected: FAIL，因为统一执行器不存在。

- [ ] **Step 3：实现 Schema → authorize → Policy → execute**

```ts
export async function executeRegisteredAgentToolCall(input: ExecuteToolInput): Promise<AgentToolExecutionResult> {
  const prepared = prepareAgentToolCall(input.call, input.context);
  if (!prepared.ok) return prepared.result;
  const authorization = prepared.definition.authorize?.(input.context, prepared.input);
  if (authorization && !authorization.allowed) return deniedResult(authorization.reason);
  const policy = evaluateAgentToolPolicy(input.context, prepared.definition);
  if (policy.decision === "deny") return deniedResult(policy.reason);
  if (policy.decision === "approval") await input.waitForApproval(policy.approvalId, input.signal);
  return prepared.definition.execute(input.context, prepared.input);
}
```

画布工具使用 canvasId + projectId + baseRevision；资产返回 ID 和脱敏摘要；创建媒体节点与实际生成是不同工具；写操作禁止自动重试，瞬时只读网络错误最多三次。

- [ ] **Step 4：运行全部工具测试**

Run: `pnpm exec vitest run tests/services/agent/tools`
Expected: 未注册工具、越权项目、不可信文本、revision、审批、媒体未知提交与脱敏全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/services/agent tests/services/agent/tools
git commit -m "feat: 注册创作画布与工作流 Agent 工具"
```

### Task 4：只读子智能体与多 Agent 配置

**Files:**
- Create: `src/services/agent/subAgentService.ts`
- Create: `src/services/agent/subAgentMaterials.ts`
- Create: `src/services/agent/subAgentProfileService.ts`
- Create: `src/components/settings/SubAgentSettings.tsx`
- Create: `src/components/settings/AgentCatalogPanel.tsx`
- Modify: `src/components/settings/AgentPanel.tsx`
- Modify: `src/components/settings/SettingsDialog.tsx`
- Modify: `src-tauri/src/commands/agent.rs`
- Test: `tests/services/agent/subAgentService.test.ts`
- Test: `tests/services/agent/subAgentMaterials.test.ts`

**Interfaces:**
- Produces: `runSubAgent`、`SUB_AGENT_TOOL_ALLOWLIST`、多 Agent/Profile 设置 UI。

- [ ] **Step 1：写伪造写工具拒绝测试**

```ts
it("rejects writes even when a write tool is maliciously registered for a subagent", async () => {
  registerAgentTool(fakeCanvasWriteTool());
  await expect(runSubAgent(subAgentInputWithTool("canvas_update_nodes"))).rejects.toThrow("只读");
  expect(canvasServiceSpy().writeCalls).toBe(0);
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/services/agent/subAgentService.test.ts`
Expected: FAIL，因为子智能体隔离不存在。

- [ ] **Step 3：实现三层只读防线**

```ts
export function assertSubAgentTool(context: AgentToolContext, definition: AgentToolDefinition): void {
  if (context.caller !== "subagent") return;
  if (definition.effect !== "read" || !SUB_AGENT_TOOL_ALLOWLIST.has(definition.id)) {
    throw new Error("子智能体只能使用授权的只读工具");
  }
  if (definition.id === "agent_run_sub_agent") throw new Error("子智能体不能嵌套");
}
```

发现、prepare、execute 三层都调用该断言；材料加载再次校验授权项目/文档/资产。子任务 parentTaskId、expertDepth=1、mode=plan，最多 6 个，不写会话消息，失败保留父任务已有结果。

- [ ] **Step 4：运行子智能体测试**

Run: `pnpm exec vitest run tests/services/agent/subAgentService.test.ts tests/services/agent/subAgentMaterials.test.ts`
Expected: 写工具、越权材料、嵌套、第七个子任务、父任务写权限不继承全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/services/agent src/components/settings src-tauri/src/commands/agent.rs tests/services/agent
git commit -m "feat: 增加只读子智能体与 Agent 配置"
```

### Task 5：统一任务中心与审批 Dock

**Files:**
- Create: `src/services/tasks/taskViewService.ts`
- Create: `src/stores/taskCenterStore.ts`
- Create: `src/components/tasks/TaskCenterDock.tsx`
- Create: `src/components/tasks/TaskList.tsx`
- Create: `src/components/tasks/AgentTaskTimeline.tsx`
- Create: `src/components/tasks/AgentApprovalCard.tsx`
- Create: `src/components/tasks/SubAgentTaskSteps.tsx`
- Create: `src/components/tasks/CanvasTaskRow.tsx`
- Modify: `src/components/shell/MainView.tsx`
- Modify: `src/stores/uiStore.ts`
- Modify: `src/components/chat/AgentToolTimeline.tsx`
- Test: `tests/services/tasks/taskViewService.test.ts`
- Test: `tests/components/tasks/TaskCenterDock.test.tsx`

**Interfaces:**
- Produces: `TaskView`、`taskViewService.list/openLocator/control`、统一右侧 Dock。

- [ ] **Step 1：写任务定位不重新生成失败测试**

```tsx
it("locates a canvas task without starting generation", async () => {
  const start = vi.fn();
  renderCanvas(<TaskCenterDock tasks={[canvasTaskView()]} onStartGeneration={start} />);
  await userEvent.click(screen.getByRole("button", { name: "定位节点" }));
  expect(useCanvasStore.getState().selectedNodeIds).toEqual(["node-1"]);
  expect(start).not.toHaveBeenCalled();
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/components/tasks/TaskCenterDock.test.tsx`
Expected: FAIL，因为任务中心不存在。

- [ ] **Step 3：实现统一投影与动作**

```ts
export type TaskView = AgentTaskView | SubAgentTaskView | CanvasGenerationTaskView;

export function taskControls(task: TaskView): TaskControl[] {
  if (task.kind === "canvas_generation") {
    return task.status === "paused" ? ["resume_delivery"] : ["cancel"];
  }
  return task.status === "waiting_approval" ? ["approve", "stop"] : ["pause", "stop"];
}
```

Dock 分运行中、等待审批、历史；子智能体显示为父任务步骤。媒体恢复只 resume_delivery，文本定位到会话/文档。已有消息内工具时间线继续显示简要轨迹，不创建第二执行器。

- [ ] **Step 4：运行任务中心测试**

Run: `pnpm exec vitest run tests/services/tasks tests/components/tasks`
Expected: 投影、审批归属、过期审批、定位、重启 paused、孤儿任务产物保留全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/services/tasks src/stores/taskCenterStore.ts src/components/tasks src/components/shell src/stores/uiStore.ts tests
git commit -m "feat: 增加统一 Agent 与媒体任务中心"
```

### Task 6：外部 MCP 控制与 secret 边界

**Files:**
- Create: `src/services/mcp/mcpControlService.ts`
- Create: `src/services/mcp/mcpBridgeService.ts`
- Create: `src/services/mcp/mcpAuditService.ts`
- Create: `src/components/settings/McpControlSettings.tsx`
- Create: `src-tauri/src/mcp_control/mod.rs`
- Create: `src-tauri/src/mcp_control/bridge.rs`
- Create: `src-tauri/src/mcp_control/secret_store.rs`
- Create: `scripts/auteur-mcp.mjs`
- Modify: `src/components/settings/AgentPanel.tsx`
- Modify: `src/types/settings.ts`
- Modify: `src-tauri/src/models.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/state.rs`
- Modify: `package.json`
- Modify: `pnpm-lock.yaml`
- Test: `tests/services/mcp/mcpControlService.test.ts`
- Test: `src-tauri/src/mcp_control/bridge.rs` 内联测试

**Interfaces:**
- Produces: `McpControlService.listTools/callTool/cancel`、loopback stdio bridge、Rust secret store。

- [ ] **Step 1：写 MCP 伪造权限失败测试**

```ts
it("ignores forged autonomous and approval fields", async () => {
  const result = await mcpControl.callTool({
    sessionId: collaborativeSession(),
    requestId: "r1",
    name: "canvas_update_nodes",
    arguments: { mode: "autonomous", approved: true, canvasId: "c1", nodes: [] },
  });
  expect(result.status).toBe("waiting_approval");
  expect(canvasServiceSpy().writeCalls).toBe(0);
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/services/mcp/mcpControlService.test.ts`
Expected: FAIL，因为 MCP Control 不存在。

- [ ] **Step 3：实现本机会话配置和统一执行器**

```ts
export async function callMcpTool(input: McpCallInput): Promise<McpToolCallResult> {
  const session = requireValidSession(input.sessionId);
  const context = contextFromLocalSession(session);
  return executeRegisteredAgentToolCall({
    taskId: session.taskId,
    call: { name: input.name, arguments: input.arguments },
    context,
    signal: input.signal,
    waitForApproval: approvalBridge.forMainWindowOnly,
  });
}
```

默认关闭，stdio 只 loopback；token 只存 Rust secret store，不进 config/SQLite/Event/log。外部客户端没有审批解决端口。Streamable HTTP 若启用，单独高风险确认并保留 Bearer、Host/Origin、1 MiB 请求体和有界并发，不放宽 CSP。

- [ ] **Step 4：运行 MCP 与 Rust 安全测试**

Run:

```bash
pnpm exec vitest run tests/services/mcp
cargo test --manifest-path src-tauri/Cargo.toml mcp_control::bridge::tests --lib
cargo test --manifest-path src-tauri/Cargo.toml mcp_control::secret_store::tests --lib
```

Expected: 伪造权限、审批、取消、token 脱敏、错误 session、超大请求和未授权连接全部 PASS。

- [ ] **Step 5：提交**

```bash
git add src/services/mcp src/components/settings src/types/settings.ts src-tauri/src scripts/auteur-mcp.mjs package.json pnpm-lock.yaml tests/services/mcp
git commit -m "feat: 增加受权限约束的 MCP 控制"
```

### Task 7：旧聊天功能对等、灰度与退休重复路径

**Files:**
- Create: `src/services/chat/chatRuntimeRouter.ts`
- Create: `src/services/chat/agentChatAdapter.ts`
- Create: `src/services/chat/legacyChatAdapter.ts`
- Modify: `src/stores/chatStore.ts`
- Modify: `src/types/events.ts`
- Modify: `src/types/chat.ts`
- Modify: `src/components/chat/ChatView.tsx`
- Modify: `src/components/chat/MessageItem.tsx`
- Modify: `src/components/composer/Composer.tsx`
- Modify: `src-tauri/src/llm/run.rs`
- Modify: `src-tauri/src/db/messages.rs`
- Test: `tests/services/chat/chatRuntimeRouter.test.ts`
- Test: `tests/services/chat/agentChatAdapter.test.ts`
- Test: `tests/services/chat/chatParity.test.ts`

**Interfaces:**
- Produces: `ChatRuntimeRouter.send/regenerate/resend/cancel`，legacy 默认，v2 功能对等后切换。

- [ ] **Step 1：写旧消息无损失败测试**

```ts
it("reads identical legacy messages under both runtimes", async () => {
  const before = await loadConversationSnapshot(legacyDb());
  await router.send(v2Input());
  const after = await loadConversationSnapshot(legacyDb());
  expect(after.messages.slice(0, before.messages.length)).toEqual(before.messages);
  expect(after.attachments.slice(0, before.attachments.length)).toEqual(before.attachments);
});
```

- [ ] **Step 2：运行并确认失败**

Run: `pnpm exec vitest run tests/services/chat/chatParity.test.ts`
Expected: FAIL，因为 Router 和 v2 Adapter 尚未实现。

- [ ] **Step 3：实现兼容 facade 和对等门禁**

```ts
export function createChatRuntimeRouter(config: ChatRuntimeConfig): ChatRuntimeRouter {
  const legacy = createLegacyChatAdapter();
  const agent = createAgentChatAdapter();
  return {
    send: (input) => config.runtime === "v2" ? agent.send(input) : legacy.send(input),
    regenerate: (input) => config.runtime === "v2" ? agent.regenerate(input) : legacy.regenerate(input),
    resend: (input) => config.runtime === "v2" ? agent.resend(input) : legacy.resend(input),
    cancel: (runId) => config.runtime === "v2" ? agent.cancel(runId) : legacy.cancel(runId),
  };
}
```

保留原 conversations/messages/attachments/branch ID；v2 只增量写 agentTaskId metadata。对等清单覆盖会话 CRUD、搜索、分支、流式正文、推理、usage、附件、提示词卡、工具时间线、审批、artifact、工作流、Role、Provider 和每轮 Skill。默认 legacy；回滚前暂停 v2，不重复消息或媒体。

- [ ] **Step 4：运行功能对等与全阶段测试**

Run:

```bash
pnpm exec vitest run tests/services/chat tests/services/agent tests/services/mcp tests/services/tasks tests/components/tasks
pnpm run test:typecheck
cargo test --manifest-path src-tauri/Cargo.toml --lib
```

Expected: 全部 PASS，并完成真实 API 的 legacy/v2 对照验收；门禁通过后才默认 v2，重复旧执行路径另行提交退休，不删除历史表。

- [ ] **Step 5：提交**

```bash
git add src/services/chat src/stores/chatStore.ts src/types src/components/chat src/components/composer src-tauri/src tests/services/chat
git commit -m "feat: 完成 Agent Runtime 聊天对等切换"
```
