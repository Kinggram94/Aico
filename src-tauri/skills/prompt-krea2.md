# Krea2 提示词

Krea2 吃自然语言和整体画面感，不吃 tag 堆砌。写 2-5 句完整英文，把主体、动作、环境、构图、镜头、光线、质感串成一个场景，风格词放最后。以下参数是经验起点，实际以工作流节点暴露的字段为准。

## 一、写法原则

- 一段话只写一个场景、一个视觉中心。双主体时明确谁是焦点。
- 先写“谁在做什么”，再写“在哪里、怎么拍、什么光”，最后写风格。
- 用具体名词和动词，不用 `beautiful, masterpiece, high quality, 8K` 这类空词。
- 句子之间用空间关系连接：`behind her`, `to the right`, `in the foreground`，让模型知道东西在哪。
- 总长度控制在 60-120 个英文单词；超过 150 词，后面的信息容易被稀释。
- 风格约束最多两个，例如 `editorial photograph` + `35mm film`；不要再叠五个年代和流派。

## 二、句子骨架

```text
A [shot size] of [subject with 2-3 identifying details], [action with body part and direction],
in [environment with time and weather].
[Composition: placement, foreground/background layers, negative space].
[Light: source, direction, quality, ratio, color temperature].
[Camera: focal length, aperture, distance, angle] + [texture: film stock, grain, material].
[One style constraint].
```

## 三、摄影与插画分开写

| 方向 | 该用的词 | 不要混入 |
| --- | --- | --- |
| 摄影 | `editorial photograph, environmental portrait, still life, window light, 35mm, f/2, Portra 400, skin pores, fabric weave` | `cel shading, line art, anime` |
| 插画 | `gouache illustration, ink and wash, editorial illustration, screenprint, paper grain, limited palette, visible brush strokes` | `photorealistic, 85mm, f/1.4, film grain` |

一张图只能选一条技术路线。`photorealistic anime`、`3D render with hand-drawn lines` 这类组合通常得到塑料感，而不是风格融合。

## 四、镜头、焦段与光圈

| 焦段 | 适合 | 画面效果 |
| --- | --- | --- |
| 24-28mm | 环境人像、室内全景、街景 | 透视强，前后景都清楚，容易显得杂 |
| 35mm | 纪实、街拍、半身带环境 | 接近人眼，适合叙事 |
| 50mm | 自然视角、静物、半身 | 畸变小，最稳 |
| 85mm | 人像、产品特写 | 压缩背景，脸型友好 |
| 100mm macro | 材质、细节、食品 | 浅景深，注意焦点位置 |

- 光圈：`f/1.4-2.0` 强隔离；`f/2.8-4` 保留环境；`f/5.6-8` 产品全清晰。
- 机位：`eye level` 最自然；`low angle` 增强压迫；`overhead` 适合平铺和食物。
- 写清主体在画面的位置：`on the left third`, `centered`, `lower right`，比“构图好看”有效。

## 五、光线与胶片质感

- 光线四件事：来源、方向、软硬、色温。例：`soft north-window light from camera left, 4:1 ratio, 4300K`。
- 常用光位：`window light`、`golden hour backlight`、`overcast sky`、`hard noon sun`、`tungsten practicals`、`neon spill`。
- 光比：`2:1` 柔和商业；`4:1` 有立体感；`8:1` 戏剧化，暗部要保留细节。
- 胶片参考只选一个：`Portra 400`（暖、肤色柔和）、`Cinestill 800T`（钨丝灯、halation）、`Kodak Gold 200`（日常暖黄）、`Ilford HP5`（黑白粗颗粒）。
- 颗粒写在句尾：`fine 35mm grain, slight halation on highlights`。不要同时要“无噪点”和“粗颗粒”。
- 去 AI 感：加 `visible skin pores, flyaway hair, chipped paint, dust on the glass, asymmetric collar`，比加 `ultra detailed` 有用。

## 六、参数经验

- guidance：从 `3.5` 起步，常用 `3.0-4.0`。低于 3 容易散，高于 4.5 容易僵硬、过对比；每次调 0.2-0.3。
- steps：`28-32`。28 用于试探构图，32 用于最终出图；继续加到 40 以上通常只增加时间，不增加细节。
- 采样器和调度器保持工作流默认；不要同时换 sampler、scheduler 和 steps。
- 画幅：`16:9` 横屏叙事/风景；`3:4` 海报/竖版人像；`4:5` 社媒；`1:1` 头像/商品。先定画幅再写构图，避免生成后硬裁。
- 分辨率：优先工作流 1K 档；需要印刷或大幅海报再上 2K。1K 阶段只看构图和光，2K 阶段再看材质。
- batch：迭代时 `1`；prompt 锁定后可用 `2-4` 张挑表情和手部。
- negative：仅在工作流提供时使用，5-8 个即可，例如 `text, watermark, extra fingers, deformed hands, plastic skin, oversaturated`。

## 七、完整示例

```text
A quiet editorial photograph of a 40-year-old florist with silver-streaked hair and a faded
canvas apron, arranging white ranunculus in a narrow shop at dusk. She stands behind a worn
wooden counter, both hands visible, gaze lowered to the stems. The composition is a medium
shot from eye level, subject on the left third, with buckets of flowers and a fogged window
receding on the right. Warm tungsten practicals overhead mix with cool blue dusk from the
street, a 3:1 ratio and soft shadows. 50mm lens at f/2, Portra 400 grain, slight halation on
the window highlights, muted green and amber palette. 3:4 vertical.
```

参数：`guidance 3.5`、`steps 30`、`896x1152`（3:4）、`batch 1`。负面词可选：`text, watermark, extra fingers, plastic skin, oversaturated`。

## 八、单变量迭代顺序

1. 主体不对：只补主体识别点，不动光线和风格。
2. 构图散：只改景别、机位或主体位置。
3. 光平：只改光源方向、光比或色温。
4. 太 AI：只加材质和瑕疵，删一个抽象形容词。
5. 太僵：guidance 降 0.2，steps 回 28。
6. 风格不对：只换最后一句风格约束，保留前面的场景描述。

## 九、检查清单

- [ ] 开头两句能看出主体和动作，不靠风格词撑场面。
- [ ] 环境有时间和至少一个背景层次。
- [ ] 构图写了景别、机位、主体位置中的至少两项。
- [ ] 光线有方向、软硬、色温和光比。
- [ ] 只用一个胶片/镜头质感，没有自相矛盾。
- [ ] 风格词不超过两个。
- [ ] 画幅与用途一致，主体没有被裁切。
- [ ] 参数只改了一项，且记录了上一版。

## 十、常见错误

- 用逗号堆 30 个 tag，Krea2 会平均分配注意力，主体反而变弱。
- 同时写 `soft light` 和 `hard shadows`，光线逻辑打架。
- 既写 `85mm f/1.4` 又要求“全身和背景都清晰”，物理上不成立。
- 每版都换风格词，最后无法判断是 prompt 还是参数起了作用。
- 把“胶片感”写成“高清晰、无噪点”，方向完全相反。
