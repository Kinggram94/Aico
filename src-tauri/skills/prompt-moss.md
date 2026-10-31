# Moss 提示词

Moss 适合干净、商业、材质明确的画面：产品、美妆、食品、静物、产品与人物的组合。写法重点是“形态 + 材质 + 布光 + 背景”，不是堆风格词。以下参数是经验起点，最终以工作流节点为准。

## 一、先定画面任务

- 电商主图：白底或浅灰底，产品完整、颜色准确、边缘清楚，预留文案区。
- 广告画面：场景化，产品仍是唯一主角，道具只做陪衬。
- 材质特写：微距、局部裁切，重点是高光形状和表面纹理。
- 一张图只解决一个产品。多产品时按前后景排主次，不要并排抢焦点。

## 二、五段式结构

1. 主体与形态：是什么、什么形状、比例、瓶口/盖子/手柄/标签。
2. 材质与表面：玻璃/金属/织物/膏体/食物，写清反射、粗糙度、透明度。
3. 布光：主光位置、柔光箱大小、辅光、轮廓光、背景光。
4. 背景与台面：白底/渐变/石材/亚克力，地平线高度，倒影和接触阴影。
5. 构图与画幅：产品占比、视角、留白、镜头、比例。

## 三、主体与形态

- 写几何：`cylindrical amber glass bottle with a tapered neck`、`square ceramic jar with a recessed lid`。
- 写比例：`tall and narrow`, `low and wide`, `2:1 height-to-width ratio`。
- 写标签：`minimal white label with the words "AURORA" in black sans-serif`；不存在的品牌不要编。
- 写状态：`filled to the shoulder`, `half-used`, `fresh condensation`, `one small chip on the rim`。
- 产品占画面 50-70%；广告图可降到 35-50%，但要保证标签可读。

## 四、材质与表面

| 材质 | 关键描述 | 布光要点 |
| --- | --- | --- |
| 透明玻璃 | `clear glass, thick base, crisp edge highlights, liquid meniscus` | 亮场/暗场勾边，黑旗控制杂反射 |
| 磨砂玻璃 | `frosted surface, soft diffusion, visible inner glow` | 逆光或侧逆光，避免正面平光 |
| 金属 | `brushed aluminum, anisotropic highlight, polished bevel` | 大面积白卡塑形，避免环境倒影 |
| 织物 | `coarse linen weave, soft folds, matte fiber` | 侧光强调纹理，光比 3:1 |
| 膏体/乳液 | `smooth cream, satin sheen, slow slump` | 柔光箱 + 小反光板，高光要窄 |
| 食品 | `glossy sauce, fresh crumbs, steam, oil droplets` | 侧逆光，避免过热色温 |
| 陶瓷 | `matte glaze, fine crazing, soft rim light` | 大面积柔光，保留釉面微光 |

反射形状由光源形状决定。想要一条干净的长高光，就写 `tall rectangular softbox reflection`；想要柔和高光，就写 `large diffused highlight with soft falloff`。

## 五、商业摄影布光

- 主光：`large softbox at 45 degrees front-left`，产品前方偏左，高度略高于产品。
- 辅光：右侧白卡或小柔光箱，强度约为主光 1/4，光比 4:1；需要更平就升到 2:1。
- 轮廓光：产品后方两侧各一条 `strip light`，勾出边缘，避免正面过曝。
- 顶光：`large overhead scrim` 压平顶部高光，适合瓶盖和台面。
- 背景光：单独打背景，制造 `soft gradient from center to edges`，不要把产品照亮到失去层次。
- 硬光：`bare strobe with a small reflector` 产生清晰阴影，适合广告质感；柔光适合电商。
- 色温：白底电商统一 `5500-6500K`，不要混入窗光；场景图可以有暖色实用光，但产品颜色要准。

## 六、背景控制

- 白底：`seamless white sweep, no horizon line, soft contact shadow`。
- 浅灰：`light gray gradient background, darker at the edges`，产品更立体。
- 石材/亚克力：写清纹理方向、厚度、倒影强度，避免纹理比产品还抢眼。
- 场景道具：最多 2-3 个，颜色不超过三种，全部低于产品对比度。
- 留白：明确 `clean copy space on the upper right` 或 `empty left third`，后期放字不压产品。
- 不要默认“漂浮”。需要悬浮时写清阴影落点和支撑逻辑，否则产品会像贴图。

## 七、guidance 与步数

- guidance 从 `3.5` 起步，常用 `3.2-3.8`。低于 3.2 瓶型容易漂，高于 4.0 高光容易死白、材质变硬。
- 每次调 `0.2`，不要一次从 3.5 跳到 6。
- steps：`24-32`。24-26 看构图和光位，28-32 出最终材质；超过 36 通常只增加时间。
- 采样器保持工作流默认；不要同时改 guidance、steps 和 sampler。

## 八、分辨率注意事项

- 先用工作流 1K 档验证瓶型、标签和高光，再决定是否上 2K。
- 方图用 `1024x1024` 一类档位；竖版 3:4 用 `896x1152` 或工作流等价档位；横版 16:9 用 `1536x864` 一类档位。
- 直接上 2K 容易在玻璃边缘、金属拉丝和织物纹理上出现重复细节，显存占用也接近翻倍。
- 分辨率越高，产品边缘和标签文字越需要检查；不要用“生成后缩小”掩盖结构错误。
- batch 先 `1`。需要挑高光形状时再用 `2-3`，但保持同一 prompt 和种子。
- 最终交付需要更大尺寸时，优先后期放大和锐化，不要在模型里硬拉超高分辨率。

## 九、完整示例

```text
A commercial packshot of an unbranded amber glass perfume bottle with a brushed brass cap,
tall rectangular body, thick base and a minimal white label reading "AURORA" in black
sans-serif. The bottle stands on a light-gray seamless surface with a soft contact shadow
and a faint reflection. A large softbox at 45 degrees front-left creates a tall rectangular
highlight down the left edge; a white card on the right lifts the shadow to a 4:1 ratio;
two narrow strip lights behind the bottle trace the glass edges. The background is a clean
gray gradient, darker at the corners, with empty copy space on the upper right. 100mm macro
lens at f/8, front three-quarter view, sharp label, controlled reflections. 3:4 vertical.
```

参数：`guidance 3.5`、`steps 28`、`896x1152`（3:4）、`batch 1`。负面词可选：`text errors, watermark, extra bottles, warped label, blown highlights, cluttered background`。

## 十、检查清单

- [ ] 产品形态、比例、瓶口/盖子写清楚，没有靠模型猜。
- [ ] 材质有反射、粗糙度或透明度描述。
- [ ] 主光、辅光、轮廓光至少写了两个，方向明确。
- [ ] 背景有类型、颜色和留白位置。
- [ ] 产品占比 50-70%，标签可读。
- [ ] 有接触阴影，没有无理由漂浮。
- [ ] guidance 在 3.2-3.8，steps 在 24-32。
- [ ] 分辨率先 1K 验证，再考虑 2K。

## 十一、常见错误

- 只写“高级护肤品”，没有瓶型、材质和标签，结果每次都不一样。
- 主光和轮廓光都从正面打，产品变成一片死白。
- 背景纹理、道具颜色比产品更抢眼，视觉中心跑偏。
- 玻璃产品没有控制反射，画面里出现摄影棚、相机或杂色块。
- 直接 2K 生成，标签变形、金属拉丝重复，返工成本更高。
- guidance 拉到 5 以上追求“精致”，结果高光过曝、材质变塑料。
