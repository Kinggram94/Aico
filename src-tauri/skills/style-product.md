# 产品摄影

产品摄影先分任务：电商白底要“准确、完整、可裁”，广告场景要“氛围、材质、品牌感”。两者不能用同一套 prompt。先定用途，再写背景、材质、反射、布光和镜头。

## 一、先定用途

| 用途 | 画面目标 | 画幅与构图 |
| --- | --- | --- |
| 电商主图 | 颜色准确、产品完整、边缘清楚 | 1:1，产品占 60-75%，居中，留少量安全边 |
| 电商详情 | 材质、细节、使用场景 | 3:4 或 4:5，可裁切，局部特写 |
| 广告海报 | 氛围、品牌调性、视觉冲击 | 3:4 或 16:9，产品 35-60%，留文案区 |
| 社媒种草图 | 生活感、使用关系 | 4:5，产品与手/人物同框，留白给字 |
| 材质特写 | 纹理、工艺、反射 | 1:1 或 3:4，微距，焦点落在关键细节 |

先问清“这张图放在哪、要不要留字、要不要裁成正方形”。用途不清，后面所有参数都会反复。

## 二、白底产品图

- 背景：`seamless pure white sweep, no visible horizon`；不要写“白色背景”就结束，模型经常生成灰底或带纹理的墙。
- 色温：`5500-6500K`，产品颜色要准；不要让暖光把白色产品染黄。
- 曝光：背景比产品亮约 0.5-1 档，但不要死白溢出；产品高光保留细节。
- 阴影：`soft contact shadow directly beneath the product`，方向与主光一致；不要无理由漂浮。
- 倒影：需要时写 `faint mirror reflection on a glossy white acrylic surface`；不需要时明确 `no reflection`。
- 构图：产品居中，四周留 8-12% 安全边；瓶盖、标签、提手不能贴边。
- 电商白底不要加道具、花瓣、水珠墙。任何额外元素都会让主图不合规。

## 三、场景产品图

- 台面：`honed travertine`, `dark walnut`, `brushed stainless steel`, `frosted acrylic`；写清纹理方向和厚度。
- 背景：`soft plaster wall`, `gradient backdrop`, `out-of-focus window`；背景对比度低于产品。
- 道具：最多 2-3 个，颜色不超过三种，全部服务于产品。道具不能遮挡标签和关键结构。
- 地平线：低地平线显产品高大；高地平线显场景紧凑。不要让地平线穿过产品中部。
- 光线动机：窗光、晨光、台灯、霓虹。场景图可以有环境光，但产品仍要最亮或最饱和。
- 留白：广告图提前留 `clean copy space on the upper left`，不要把产品放正中间再硬塞文字。

## 四、材质与表面

| 材质 | 关键描述 | 容易翻车的点 |
| --- | --- | --- |
| 透明玻璃 | `clear glass, thick base, crisp edge highlights, liquid meniscus` | 反射里出现摄影棚/相机；液体和玻璃糊成一块 |
| 磨砂玻璃 | `frosted surface, soft inner glow, diffused edge` | 正面平光导致完全没有体积 |
| 金属 | `brushed aluminum, anisotropic highlight, polished bevel` | 拉丝方向乱；高光切成碎片 |
| 塑料 | `matte ABS, soft specular highlight, molded seam` | 过度抛光，像陶瓷或金属 |
| 织物 | `coarse linen weave, soft folds, matte fiber` | 纹理重复；褶皱像纸 |
| 皮革 | `pebbled grain, satin sheen, worn edge` | 纹理过大，像 reptile 皮肤 |
| 膏体/乳液 | `smooth cream, satin sheen, slow slump` | 高光太宽，像塑料块 |
| 食品 | `glossy sauce, fresh crumbs, steam, oil droplets` | 颜色过饱和；食物像蜡 |

材质要写“表面反应”，不是只写材质名。`glass` 不够，`glass with a tall rectangular highlight and a dark edge line` 才能控制反射。

## 五、反射控制

- 反射形状由光源形状决定。要长条高光就写 `tall rectangular softbox reflection`；要柔和高光就写 `large diffused highlight with soft falloff`。
- 玻璃：亮场用白色背景透光勾边；暗场用黑旗压暗背景，再用两条 strip light 勾边。
- 金属：用大面积白卡和黑卡塑形，避免环境倒影；拉丝金属的高光要顺着拉丝方向。
- 镜面/亚克力：控制倒影强度，`faint reflection` 或 `no reflection` 二选一，不要模糊。
- 反射要跟随曲面：瓶身的高光应该是弧形，不是一条直线。
- 画面里不要出现摄影棚、柔光箱、相机或摄影师的倒影。

## 六、商业布光

- 主光：`large softbox at 45 degrees front-left`，面积越大，高光越柔。
- 辅光：右侧白卡或小柔光箱，强度约主光 1/4；需要更平就升到 1/2。
- 轮廓光：产品后方两侧 `strip lights`，勾边不勾正面；玻璃和深色产品尤其需要。
- 顶光：`large overhead scrim` 压平顶部高光，适合瓶盖、台面和金属顶面。
- 背景光：单独打背景，做 `soft gradient, darker at the edges`；不要把背景打到和产品一样亮。
- 光比：电商 `2:1-3:1`；广告 `4:1-6:1`；硬光广告可以更高，但暗部要保留材质。
- 阴影：`soft contact shadow` 适合电商；`crisp directional shadow` 适合广告。两者不要同时出现。
- 色温：白底统一 `5500-6500K`；场景图可以冷暖混用，但产品颜色要准。

## 七、镜头与后期

- 焦段：`50mm` 自然视角；`85-100mm macro` 产品特写；`24-35mm` 场景图带环境。
- 光圈：`f/8-11` 产品全清晰；`f/2.8-4` 细节特写和背景虚化。
- 视角：`front three-quarter view` 最常用；`top-down flat lay` 适合套装；`eye level` 适合瓶身。
- 机位高度：与产品中部平齐最稳；俯拍要校正透视，避免上大下小。
- 后期：去灰尘、去指纹、校正透视、统一白平衡、局部锐化；不要过度磨皮，材质会被抹平。
- 需要大幅面时，用 1K 验证构图和光位，再用 2K 或后期放大；不要直接超高分辨率硬生成。
- 电商图保留真实颜色；广告图可以调色，但产品主色不能偏离实物太多。

## 八、电商与广告的差异

| 维度 | 电商 | 广告 |
| --- | --- | --- |
| 背景 | 纯白/浅灰，干净 | 场景、道具、材质台面 |
| 构图 | 居中、完整、安全边 | 可裁切、可偏心、留文案区 |
| 光线 | 均匀、低对比、颜色准 | 有方向、有光比、可有硬光 |
| 道具 | 尽量没有 | 2-3 个，服务产品 |
| 人物 | 通常不出现 | 手模/模特可出现，但不抢产品 |
| 后期 | 去瑕、校正、准确 | 调色、合成、氛围 |

## 九、完整示例

```text
A commercial packshot of an unbranded frosted-glass skincare jar with a brushed silver lid,
standing on a seamless pure white surface with a soft contact shadow and no reflection.
The jar is centered, occupying 65% of the frame, with even safety margins on all sides.
A large softbox at 45 degrees front-left creates a broad, soft highlight across the frosted
glass; a white card on the right lifts the shadow to a 2:1 ratio; a narrow strip light
behind the jar traces the right edge. 100mm macro lens at f/8, front three-quarter view,
sharp label edges, accurate cool-white color, no color cast. 1:1 square e-commerce image.
```

参数建议：先用 1K 方图验证瓶型和标签，再用 2K 出终稿；`batch 1`；negative 可选 `text errors, watermark, warped label, blown highlights, cluttered background, floating object`。

## 十、检查清单

- [ ] 用途明确：电商白底、广告场景还是细节特写。
- [ ] 背景类型、颜色、地平线和留白写清楚。
- [ ] 材质有表面反应、反射形状和边缘高光。
- [ ] 主光、辅光、轮廓光至少写了两个，方向明确。
- [ ] 光比和色温明确，产品颜色没有偏色。
- [ ] 有接触阴影，没有无理由漂浮。
- [ ] 产品占比和画幅匹配用途，标签可读。
- [ ] 道具不超过 3 个，没有遮挡产品。

## 十一、常见错误

- 只写“产品摄影、白色背景”，结果背景发灰、产品漂浮、边缘糊。
- 玻璃和金属没有控制反射，画面里出现摄影棚和杂色块。
- 电商主图加花瓣、石头、水珠，产品占比不到一半，无法上架。
- 广告图道具比产品更亮、更饱和，视觉中心跑到背景。
- 主光和轮廓光都从正面打，产品变成一片死白。
- 过度锐化和磨皮，材质纹理消失，像 3D 塑料模型。
- 先生成再想文案区，最后文字只能压在产品上。
