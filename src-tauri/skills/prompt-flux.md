# Flux / F2K 提示词

Flux 系列（含 F2K）偏好自然语言长描述，通常不需要负面提示词。写完整的场景句子，把“谁、在哪、做什么、朝哪看、怎么拍、什么光”交代清楚，比堆 tag 有效。F2K 的具体参数以工作流节点为准。

## 一、模型脾气

- 文本编码器吃连贯句子，逗号 tag 堆多了会变成平均分配注意力。
- 提示词遵循度高，但前提是空间关系写清楚；没写的部分它会自由发挥。
- 写实能力强，材质、光线、皮肤和织物容易出细节；设计感需要额外描述版式和图形语言。
- 文字渲染有进步，但仍不是排版工具。短标题可用，长文案后期加。
- 基础 Flux 工作流没有 negative 输入；不要假设它一定支持。
- 句子越具体越稳：`on the left`, `behind the counter`, `facing the window` 比“构图平衡”有用。

## 二、长描述结构

按六段展开，写成 5-8 句、约 90-160 个英文单词：

```text
1. Subject: who/what, 2-3 identifying details, clothing, material, condition.
2. Action: body part, direction, speed, what changes.
3. Environment: place, time, weather, foreground/midground/background.
4. Spatial relations: left/right, front/behind, what occludes what.
5. Camera and composition: shot size, angle, lens, placement, negative space.
6. Light and texture: source, direction, ratio, film stock, material response.
7. Use/style: editorial photograph, poster design, 3D render, one constraint only.
```

不要写成“主体，动作，环境，光线，风格”这样一串名词。用 `while`, `as`, `behind`, `to the right of` 把句子连起来。

## 三、写实方向

- 镜头：`35mm documentary photograph`, `85mm portrait`, `100mm macro`, `wide-angle interior`。
- 光线：`soft window light from the left`, `hard afternoon sun`, `overcast sky`, `tungsten practicals`。
- 质感：`visible skin pores`, `fabric weave`, `brushed metal`, `wet asphalt`, `dust in the air`。
- 瑕疵：`flyaway hair`, `chipped paint`, `creased sleeve`, `fingerprints on glass`。这些比 `ultra detailed` 更能去 AI 感。
- 胶片：`Kodak Portra 400`, `Cinestill 800T`, `Ilford HP5`；只选一个，配 `fine grain` 或 `visible grain`。
- 纪实感：写 `candid`, `unposed`, `off-center`, `motion blur on the hand`，不要写 `perfect symmetry`。

## 四、设计感方向

- 版式：`editorial poster layout`, `Swiss grid`, `large negative space`, `two-column layout`, `flat lay`。
- 图形：`bold geometric shapes`, `halftone texture`, `cut-paper collage`, `screenprint misregistration`。
- 色板：给 2-3 个颜色，例如 `off-white, ink black, signal orange`。
- 字体气质：`condensed sans-serif headline`, `serif body text`, `hand-painted signage`。
- 设计图不要混入写实词。`photorealistic skin` + `flat vector shapes` 通常得到不伦不类的半写实。

## 五、构图与文字

- 先写景别和机位，再写主体位置：`medium wide shot, low angle, subject on the right third`。
- 用前景遮挡建立层次：`a blurred doorframe in the foreground`, `out-of-focus leaves at the left edge`。
- 留白要写方向和比例：`clean sky in the upper third`, `empty wall on the left`。
- 文字用引号写原文：`a sign reading "OPEN LATE"`；英文短标题控制在 2-6 个词。
- 指定字体和位置：`white condensed sans-serif lettering, centered in the upper third`。
- 文字放在平整、正对镜头的表面；玻璃、曲面、强透视墙面上的字容易变形。
- Flux 对长文字不稳定。海报文案、价格、地址建议生成干净底图后后期排版。
- 负面词字段不存在时，不要写 `no text` 试图控制文字；直接描述“干净背景，无文字区域”更有效。

## 六、负面词策略

- 基础 Flux 不提供 negative；有 negative 节点时再用，数量 3-6 个。
- 只写已知问题：`watermark, extra fingers, deformed hands, plastic skin, oversaturated`。
- 不要把想要的特征写进负面词。想要“柔和光线”就写 `soft diffused light`，不要只写 `no harsh shadows`。
- 负面词越长，越容易误伤主体细节。先用正面描述解决 80% 的问题。
- 如果工作流同时有 positive 和 negative，先改 positive，再考虑 negative。

## 七、参数经验

- Flux.1 dev：guidance 常用 `3.0-4.0`，从 `3.5` 起步；steps `20-28`。
- Flux.1 schnell：通常 `guidance 0`、`steps 4`；不要拿 dev 的参数套 schnell。
- F2K / Flux.2 系列：以工作流暴露的 guidance、steps 为准；没有该字段就不要填。
- 分辨率：1-1.3MP 级别最稳，`1024x1024`、`896x1152`（3:4）、`1536x864`（16:9）；不要用极端长宽比。
- 需要 2MP 以上时先确认工作流支持；直接拉高分辨率容易出现重复纹理和构图松散。
- batch 先 `1`；prompt 锁定后再用 `2-4` 挑手部和表情。
- 一次只改一个参数，尤其是 guidance 和 steps 不要同时动。

## 八、完整示例

```text
A candid documentary photograph of a night-shift diner cook in his late fifties, with a
sweat-dampened white T-shirt, a stained apron and a thin silver watch, standing behind a
stainless-steel counter at 2 a.m. He is flipping an egg with his right hand while his left
hand holds a chipped ceramic plate, eyes on the pan. The diner interior recedes behind him:
red vinyl stools in the foreground, a coffee machine on the right, a fogged window on the
left with wet street reflections. Medium shot from eye level, subject on the right third,
the left side left open for the window and rain. Warm tungsten overheads mix with cool
blue street light through the glass, a 3:1 ratio. 35mm lens at f/2, Portra 400 grain,
visible skin texture, slight motion blur on the spatula. A red neon sign reading "OPEN LATE"
glows in the upper-left window. Editorial photograph, 16:9 horizontal.
```

参数：`guidance 3.5`、`steps 24`、`1536x864`（16:9）、`batch 1`。文字只保留 `OPEN LATE` 两个词；更长文案后期加。

## 九、常见失败与修正

| 现象 | 原因 | 修正 |
| --- | --- | --- |
| 漏掉主体/道具 | 句子太长，信息被稀释 | 拆成短句，把关键物体放到前半句 |
| 画面像 tag 拼贴 | 逗号堆词，没有空间关系 | 改写成完整句子，补 left/right/behind |
| 文字乱码 | 文字太长或透视太强 | 缩短到 2-6 个词，放平视区域，或后期排版 |
| 皮肤塑料 | 只有 `beautiful skin` | 加毛孔、细纹、飞发、真实光比 |
| 画面过锐 | 堆 `8K, ultra sharp` | 改 `fine grain, natural contrast`，降低锐化词 |
| 风格不统一 | 写实和平面图形混写 | 只保留一条技术路线 |

## 十、检查清单

- [ ] 5-8 句完整英文，不是 tag 列表。
- [ ] 主体、动作、环境、空间关系齐全。
- [ ] 景别、机位、主体位置、留白至少写了两项。
- [ ] 光线有来源、方向、光比和色温。
- [ ] 质感落在材质、镜头、胶片或瑕疵上。
- [ ] 风格约束只有一个，没有写实/插画混用。
- [ ] 文字短、带引号、位置平整；长文案准备后期。
- [ ] guidance/steps 与工作流模型匹配，只改了一项。

## 十一、常见错误

- 把 Flux 当 Stable Diffusion 用，写一长串逗号 tag，结果主体被稀释。
- 在基础 Flux 工作流里找 negative 字段，找不到还反复重试。
- 用 `no text, no watermark` 代替干净构图描述，文字没消失，画面先变脏。
- 一张图同时要写实人像、扁平插画和 3D 渲染，模型只能折中。
- 直接上 2K 追求细节，结果织物和金属出现重复纹理。
- 不写视线和朝向，人物永远看向镜头，叙事感消失。
