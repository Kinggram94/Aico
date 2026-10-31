# ComfyUI 单图流程

Aico 通过本地 ComfyUI 真正创建并运行图片任务。当前只支持图片生成；视频、音频、3D 不要调用工具尝试。整个流程只用这些工具：`server_info`、`list_workflows`、`get_canvas`、`add_stage`、`set_stage`、`run_stage`、`wait_stage`、`outputs`。

## 一、前置检查

1. `server_info`：确认 ComfyUI 已连接、版本可读、`stage_types` 包含 ImageStage。返回错误时先让用户启动 ComfyUI，不要连续重试。
2. `get_canvas`：确认画布可用、页面已打开。`available=false` 时让用户打开 ComfyUI 画布，不要直接 `add_stage`。
3. `list_workflows`，参数 `kind="image"`：拿到真实工作流 label 列表。只使用列表里原样存在的 label，不编造、不猜大小写。
4. 确认目标：模型（Krea2 / Moss / Qwen Image / Flux）、用途（电商/海报/头像/场景）、画幅、是否需要文字。

## 二、选工作流

- 第一优先级：模型匹配。用户点名 Krea2 就不要选 Flux 工作流。
- 第二优先级：用途和画幅匹配。海报选竖版工作流，电商选方图/白底工作流。
- label 可能包含模型名、分辨率或用途；只根据 label 原文判断，不假设隐藏参数。
- 没有匹配模型时，明确告诉用户“当前画布没有 Krea2 工作流”，并给出最接近的选项；不要假装已经用上。
- 一个画面概念只选一个工作流。不要为了“融合风格”同时跑两个工作流再拼。

## 三、写最终 prompt

- 不要直接把用户的一句话塞进 stage。先按对应技能扩写成可执行的画面描述。
- 英文模型用英文自然语言；Qwen Image 可用中文完整句子；画面文字用引号写原文。
- prompt 里不要放工具参数、JSON、文件路径、Markdown 图片语法。
- 一张图只写一个视觉中心；需要文字时写清内容、字体气质、位置和留白。
- 负面词只在工作流明确支持时使用；不要把负面词混进正向 prompt。
- prompt 长度控制在模型能吃完的范围：一般 60-160 个英文单词，结构化中文 200-400 字；超长描述先删背景细节。

## 四、创建 ImageStage

```text
add_stage:
  node_class: "ComfyTV.ImageStage"
  title: "雨夜花店人像"
  prompt: "<最终扩写稿>"
  workflow: "<list_workflows 返回的 label 原文>"
```

- `node_class` 必须是 `ComfyTV.ImageStage`。
- `prompt` 是最终稿，不是草稿。
- `workflow` 用 label 原文。
- 返回的 `graph_node_id` 就是后续 `set_stage`、`run_stage`、`wait_stage` 的 `node`。
- 同一个任务不要重复 `add_stage`。需要改参数时用 `set_stage` 改现有 stage。

## 五、参数覆盖

用 `set_stage` 的 `widgets` 覆盖工作流暴露的字段。只改返回结构里真实存在的参数名，不猜。

| 需求 | 常见字段 | 建议 |
| --- | --- | --- |
| 画幅 | `aspect_ratio` | 海报 3:4；横版 16:9；电商/头像 1:1；社媒 4:5（若支持） |
| 分辨率 | `resolution` | 先 1K 验证，再 2K 终稿；没有 2K 档不要硬填 |
| 步数 | `steps` | Krea2 28-32；Moss 24-32；Flux 按模型；Qwen 用工作流默认 |
| guidance | `guidance` | Krea2 3.0-4.0；Moss 3.2-3.8；Flux dev 3.0-4.0；没有该字段就不填 |
| 批量 | `batch_size` | 迭代 `1`；锁定后 `2-4` |
| 种子 | `seed` | 需要复现时固定；换构图时再放开 |

- 参数名以工作流返回为准。`resolution` 和 `aspect_ratio` 可能只暴露一个，另一个由工作流推导。
- 一次只改一个参数。改画幅时不要同时改 steps 和 guidance。
- 2K 失败时先回 1K，不要继续加分辨率。
- 批量大于 1 只用于挑表情/手部，不用于掩盖 prompt 问题。

## 六、运行与等待

1. `run_stage(node=<graph_node_id>)` 提交任务。
2. `wait_stage(node=<graph_node_id>)` 调用一次。它会在本地循环等待，通常直接返回 `done` 或 `error`。
3. 返回 `running` 表示本地等待到达上限，任务可能仍在渲染；告诉用户仍在生成，必要时再等一次，不要重复建 stage。
4. 不要自己写轮询循环，也不要连续多次 `wait_stage` 刷屏。
5. 完成后图片自动回传到聊天；需要核对产物时调用 `outputs`，不要在回复里写文件路径或 Markdown 图片。
6. `wait_stage` 返回 `error` 时，先读错误文本，再决定是改 prompt、改参数还是让用户处理环境。

## 七、验收标准

- 主体：数量、外观、动作与 prompt 一致，没有多手多脚、主体融合。
- 构图：景别、机位、主体位置、画幅正确，主体没有被裁切。
- 光线与材质：光有方向，材质不塑料，颜色没有明显偏色。
- 文字：需要文字时，内容、位置、字体气质基本正确；错字严重就重做或后期。
- 画面完整：没有水印、乱码、明显重复纹理、破碎反射。

## 八、单变量重试

- prompt 层：主体识别点、构图、光线、材质/风格，一次只改一类。
- 参数层：画幅/分辨率、steps、guidance、seed，一次只改一个。
- 复用同一个 stage：`set_stage` 改 prompt 或 widgets，再 `run_stage`，不要新建 stage。
- 记录：版本、改动项、结果、是否保留。两次以内应能判断方向。
- 最多重试 2 次。仍失败就重写 prompt 或换更匹配的工作流，不要在同一配置上循环。

## 九、错误处理

| 错误 | 判断 | 处理 |
| --- | --- | --- |
| ComfyUI 未连接 | `server_info` 失败 | 让用户启动 ComfyUI，检查地址/端口，再重试一次 |
| 画布未打开 | `get_canvas` 返回不可用 | 让用户打开 ComfyUI 画布页面，不要盲建 stage |
| 工作流不存在 | label 不在列表 | 重新 `list_workflows`，用原文 label；不要猜名字 |
| 模型缺失 | 错误提到 model/checkpoint 找不到 | 告诉用户安装或切换工作流；重试无效 |
| 显存不足 | 错误提到 CUDA out of memory | 降到 1K、`batch_size 1`、关闭其他任务；重试一次 |
| 等待超时 | `wait_stage` 返回 running | 说明仍在渲染，再等一次或查看 `outputs`；不要重复提交 |
| 没有产物 | `done` 但无图片 | 调用 `outputs` 核对；检查工作流输出节点 |
| 生成报错 | 其他 error | 只改一个变量重试；仍失败则换工作流或告知用户 |

## 十、回复模板

用中文 2-5 句，不输出 JSON、工具参数或文件路径：

- 成功：说明用了哪个工作流、生成了几张、画幅/分辨率，以及是否还有需要用户确认的地方。
- 部分成功：说明哪张可用、哪张失败，失败原因是什么。
- 失败：说明是环境问题（未连接/页面未打开/模型缺失）还是生成问题（显存/参数/工作流），并给出下一步动作。

## 十一、检查清单

- [ ] `server_info` 和 `get_canvas` 都正常。
- [ ] `list_workflows` 返回的 label 原文已记录。
- [ ] 工作流与模型、用途、画幅匹配。
- [ ] prompt 已扩写，不是用户原句。
- [ ] `add_stage` 的 `node_class` 是 `ComfyTV.ImageStage`。
- [ ] 默认 1K、1:1、batch 1，没有一上来拉满。
- [ ] `set_stage` 只改真实存在的 widgets。
- [ ] `wait_stage` 只调用一次，超时没有重复建 stage。
- [ ] 重试不超过 2 次，每次只改一个变量。

## 十二、常见错误

- 没查工作流就直接编一个 label，`add_stage` 必然失败。
- 画布没打开就反复重试，浪费时间；先让用户打开页面。
- 把用户原句直接塞进 prompt，生成结果和需求对不上。
- 同时改 prompt、分辨率、steps、guidance，失败后无法定位。
- `wait_stage` 返回 running 就重复 `add_stage`，画布上堆出多个相同任务。
- 显存不足还继续上 2K，越试越慢。
- 模型缺失时反复重试，而不是让用户安装或换工作流。
