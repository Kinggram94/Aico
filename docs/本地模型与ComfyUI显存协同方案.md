# 本地模型与 ComfyUI 显存协同运行 — 技术落地方案

适用：Aico（Tauri 2 + Rust）· RTX 5070 Ti 16G 单卡
依据：《模型卸载与 ComfyUI 协同运行思路》（2026-10-24）· Aico 现有代码结构
版本：v1（2026-10-27）

---

## 0. 现状盘点（Aico 已有的地基）

| 能力 | 现有实现 | 位置 |
| --- | --- | --- |
| LLM 托管进程（启停/杀树/日志） | `ProcessState` + `ManagedProcess`，taskkill /T /F | `src-tauri/src/llm_runtime/process.rs` |
| LLM 预设（含低显存档） | `LlmProfile`（均衡/深度思考/低显存模板自动生成） | `llm_runtime/mod.rs`、`profileTemplates.ts` |
| 显存/利用率探测 | nvidia-smi 轮询，`GpuStats{memory_used_mb, util_percent}` | `llm_runtime/metrics.rs::query_gpu_stats` |
| 一键清理 | `llm_free_memory`（杀残留引擎 + EmptyWorkingSet） | 0.29.17 |
| ComfyUI 连接器 | 连接/断开/日志/内嵌画布，端口 8188 | `comfy.rs`、`commands/connectors.rs` |
| 生图管线 | 连接器 MCP 工具 / 本地工作流 | `commands/generation.rs`、`llm/agent.rs` |
| 全局可观测 | `llm-runtime-log` / `llm-runtime-lifecycle` 事件 + GPU 监控胶囊 | `llmStore.ts`、`LlmGpuMonitor.tsx` |

**缺口**：生成链路没有"让位/复位"钩子；没有 `/free` 调用；没有任务级显存预算判断；没有"一键全杀"。

---

## 1. 总架构：VRAM 调度器（新增 `src-tauri/src/vram.rs`）

新建一个独立模块做调度中枢，所有钩子都收敛到它，避免散落在各生成链路里：

```
vram.rs
├─ probe()             → 复用 metrics::query_gpu_stats，返回 (used_mb, free_mb)
├─ ensure_budget(need_mb) → 三级让位决策，返回让位动作枚举
├─ yield_for_task(need_mb) → 执行让位（L1/L2/L3），返回 YieldTicket
├─ restore(ticket)      → 按 ticket 复位（秒级换入 or 异步重载）
└─ comfy_free()         → POST /free（无论成功失败都要调）
```

**状态机**：`Idle → Yielding → TaskRunning → Restoring → Idle`。
用一把 Mutex 存当前状态 + 当前 YieldTicket，防止并发任务交叉让位/复位。

### 1.1 三级让位（对应思路文件第三节 `_ensure_draw_vram`）

```
need_mb 从哪来：
  P0 先用「按工作流类型的静态预算表」（见 §4 预算表）；
  P1 再升级为解析工作流 JSON 里 checkpoint/sampler 尺寸估算。
```

- **L1 不动**：`free_mb > need_mb + 1024`（1G 安全余量）→ 直接放行。
- **L2 降档**：不够时，若当前 LLM 预设不是"低显存保留档"→ 停止当前服务并以**保留档预设**重启（复用 `llm_runtime` 的 start，秒级换入）。
- **L3 全卸**：降档后仍不够 → `llm_runtime::process::stop`（杀整棵进程树，显存全释放）。
- 让位动作记录进 `YieldTicket { mode: None/Degrade/Stop, prev_profile_id, task_id }`，供复位使用。

### 1.2 任务后清理（对应 `_comfy_free + _restore_vram`）

```
finally 语义（关键铁律）：
  spawn 任务 → 无论成功/失败/取消：
    1) comfy_free()：POST http://127.0.0.1:8188/free {"unload_models":true,"free_memory":true}
       （连接器未运行则跳过；非 200 记入 llm-runtime-log）
    2) restore(ticket)：L2 → 重启回原预设（异步）；L3 → 提示用户"已复位聊天模型"并异步重启
```

- 复位实现：直接调 `llm_start_server(model_id, profile_id)`（已有命令）。
- 复位失败要写事件日志并在 GPU 监控旁提示，不允许静默。

### 1.3 视频两段式（H3）特例（对应第五节）

- 工作流标记为视频/H3 类时，**跳过 L1/L2，强制 L3 全卸**（用户既定铁律）。
- 二采（Refine）前再执行一次 `comfy_free()`，同 seed 重提命中缓存只跑 Refine。
- 实现：工作流元数据加 `"vram_class": "video_h3"` 字段（本地工作流 JSON 的约定字段），vram.rs 据此选策略。

---

## 2. 挂钩位置（改哪里）

### 2.1 生图/视频提交入口（唯一钩子点）
`commands/generation.rs` 与 MCP 生成工具（`llm/agent.rs::generate_image`）最终都汇聚到 ComfyUI 提交。
在该提交函数最前面加：

```rust
let ticket = vram::yield_for_task(need_mb, vram_class).await?;
// ... 提交 & 轮询（现有逻辑不动）...
let result = /* 现有提交与取结果 */;
vram::comfy_free().await;      // 铁律 1
vram::restore(ticket).await;   // 铁律 2
```

失败/取消路径同样执行 `comfy_free + restore`（Rust 中用 defer 风格封装或保证每个 return 前调用）。

### 2.2 串行队列（铁律：同一时刻只跑一个生成队列）
Aico 已有 `ActiveGeneration` 跟踪（`run.rs::track_generation`）。在 vram.rs 加一把任务锁：
`try_lock()` 失败直接返回"已有生成任务在跑"，不给第二个任务放行——比排队更符合"分时复用"。

### 2.3 一键全杀（第六节，管理界面按钮）
扩展现有 `llm_free_memory` 为 `system_kill_all`：
1. `llm_runtime::process::stop`（杀 LLM 服务树）；
2. ComfyUI 连接器 stop（`connectors.rs` 已有）+ 杀残留 8188 进程；
3. `llm_free_memory` 兜底清孤儿 + 整理工作集；
4. 事件广播 + GPU 监控自动归零。
UI：模型页顶栏清理按钮旁加「全部停止」长按/确认按钮（防误触），放置在 GPU 胶囊 tooltip 展开菜单里。

---

## 3. 预算表（写进 vram.rs 常量，可配置化到设置）

```rust
const BUDGET_TABLE: &[(&str, u32)] = &[
    ("chat_27b_q4",   12_000),  // 聊天大模型本身
    ("img_2_5mp",      6_000),  // MOSS/Krea2 画图
    ("video_h3_pass1",10_000),  // H3 一采
    ("video_h3_refine",14_000), // H3 二采 → 强制独占
];
const SAFETY_MARGIN_MB: u32 = 1024;
```

后续 P1：解析工作流 JSON（checkpoint 名 → 尺寸、latent 分辨率）动态估算，替换静态表。

---

## 4. UI 层（最小改动）

1. **让位/复位 toggle**（设置 → 连接器 或 模型页）：三态开关「自动让位（默认）/ 仅提示 / 不让位」——
   写入 `settings.comfyui.vram_yield_mode`，vram.rs 读取。
2. **GPU 监控胶囊**升级：显示"当前策略 + 让位状态"小圆点（绿=Idle / 黄=TaskRunning / 红=Yielding）。
3. **一键全杀**按钮（见 §2.3）。
4. **事件可见**：让位/复位/`/free` 结果全部走 `llm-runtime-log`，用户在日志抽屉"分析"旁能看到调度时间线。

---

## 5. 实施阶段拆分

| 阶段 | 内容 | 工作量 |
| --- | --- | --- |
| **P0（已实现 0.29.22）** | `vram.rs` 骨架 + 串行锁 + L1 显存够放行 / L3 全卸（L2 降档移入 P1）+ `/free` + 复位 + 生图漏斗单钩子（RAII Guard 全路径清理）+ 设置→画布「显存分时复用」开关 | 已完成 |
| **P1** | H3 视频强制独占 + 工作流 vram_class 标记 + 一键全杀按钮 + 让位模式开关 | P0 打通后半个迭代 |
| **P2** | 工作流 JSON 动态显存估算替换静态预算表；失败恢复自愈（复位失败重试）；让位事件时间线 UI | 按需 |

**P0 验收用例**（对应思路文件第七节）：
1. 聊天 27B Q4 运行中（~11G）→ 提交 MOSS 2.5MP 生图 → 应触发 L2/L3 → 生图成功 → `/free` → LLM 自动复位 → 继续对话无需重启软件。
2. 连续两次 H3：第二次 Refine 前必有 `/free`，不再出现 `Fault failed: 2`。
3. 生图中途手动停止对话生成 → `/free` + 复位仍然执行（finally 路径）。
4. 一键全杀后 nvidia-smi 显存回落到桌面基线（<1G）。

---

## 6. 风险与对策

- **复位耗时**：27B Q4 重载 30-90 秒 → L2 降档（保留小上下文）做"秒级"中间态；UI 上对话输入框在复位期间置灰并显示倒计时。
- **nvidia-smi 缺失/超时**：probe 失败按"最保守"处理（视为显存不足走 L2）并提示安装驱动。
- **用户手动抢跑**：vram.rs 任务锁保证并发提交被拒，而不是互相残杀。
- **ComfyUI 第三方/远程实例**：`/free` 仅对本机 8188 生效；远程连接器跳过并提示。
