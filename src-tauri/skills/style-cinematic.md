# 电影感

“电影感”不是一种滤镜，而是镜头选择、构图、光线、色彩和胶片质感共同作用的结果。写提示词时，把“电影感”拆成这五件事，每一项都给可见参数。

## 一、镜头语言

| 焦段 | 叙事功能 | 画面特征 |
| --- | --- | --- |
| 18-24mm | 建立空间、环境压迫 | 透视强，前后景都被纳入，边缘易变形 |
| 35mm | 环境人像、街头叙事 | 接近人眼，主体与环境平衡 |
| 50mm | 观察式、对话场景 | 自然、克制，适合中景 |
| 85mm | 亲密特写、人物情绪 | 背景压缩，脸型友好 |
| 100mm 以上 | 细节、远距离压缩 | 空间被压平，适合孤独感 |

- 宽银幕：`2.39:1 anamorphic` 适合横向叙事；`1.85:1` 更接近普通电影；`16:9` 适合流媒体。工作流不支持 2.39:1 时，用 16:9 生成，后期加遮幅，不要硬拉变形。
- 机位：低机位增强压迫和英雄感；平视更客观；俯拍削弱人物；荷兰角只在失衡、危险时用。
- 运镜要有动机：跟随人物、揭示空间、逼近情绪。不要为了“电影感”无理由推拉。
- 快门：24fps 配 1/48 秒快门，运动有自然拖影；写 `180-degree shutter` 比“运动模糊”准确。
- 景深：`f/1.4-2.0` 隔离人物；`f/4` 保留环境；`f/8` 群像和全景。不要一边要浅景深一边要全景深。

## 二、构图

- 先定画幅，再定主体位置。宽银幕适合左右分布，竖版适合上下层次。
- 三分法用于自然放置；中心对称用于秩序、压迫或仪式感；不要把两者混在同一张图。
- 负空间是叙事工具：人物看向画面外，就在视线方向留白；孤独感靠大面积空白，不靠“悲伤”两个字。
- 前景遮挡建立层次：门框、雨伞、车窗、烟雾、人群背影。前景要虚、暗或局部，不能抢主体。
- 引导线：道路、走廊、桌面边缘、灯光排列，把观众视线推向主体。
- 框中框：门、窗、镜子、车窗，制造窥视感和距离感。
- 头顶留白：宽银幕可以少留，竖版要多留；不要切掉下巴或关节。

## 三、光线

- 光要有来源。写 `motivated by a sodium streetlamp behind the subject`，不要只写“戏剧光”。
- 主光决定情绪：侧光立体，逆光轮廓，顶光压抑，底光诡异，顺光平实。
- 光比：`2:1` 柔和；`4:1` 标准电影；`8:1` 黑色电影；`16:1` 只剩剪影。暗部要保留细节，不要死黑。
- 硬光与软光：硬光来自小光源，阴影边缘清楚；软光来自大柔光箱或窗光，阴影过渡柔和。两者不要在同一画面里无理由打架。
- 实用光源：霓虹、路灯、台灯、车灯、冰箱灯、电视屏。让光源出现在画面里，或明确它在画外。
- 逆光加介质：雨、雾、烟、灰尘、蒸汽，能让轮廓光和光束可见。
- 色温对比：钨丝灯 `3200K` 与日光 `5600K` 同框，是常见的冷暖分离；不要让白平衡随机漂移。
- 日拍夜：`day-for-night, underexposed blue ambient, hard moonlight`，比直接写“夜景”更可控。

## 四、色彩

- 先定 2-3 个主色：一个主导色、一个辅助色、一个肤色/中性色。例：`sodium amber, deep teal, warm skin tone`。
- 用色彩分区：暗部偏冷、高光偏暖，或反过来；中间调保持中性，肤色不要被染色。
- 对比度：黑色电影高对比、低饱和；自然主义低对比、保留高光细节；不要同时要“高对比”和“灰雾感”。
- 色彩要有动机：霓虹街区的洋红、医院走廊的青绿、沙漠公路的土黄。不要为了“高级”随便套青橙。
- 检查肤色：无论色调多强，脸部应是最先被看到的地方；肤色偏绿或偏灰通常是失败信号。

## 五、胶片质感

- 颗粒：`fine 35mm grain` 或 `visible 16mm grain`。颗粒要均匀，不能只在暗部结块。
- 光晕：`halation around practical lights`，适合霓虹和钨丝灯；不要全画面发光。
- 色差：`subtle chromatic aberration at the frame edges`，只在边缘，不要中心。
- 片门晃动：`slight gate weave`，适合复古；现代数字电影不需要。
- 灰尘/划痕：`a few dust specks and fine scratches`，少量即可；多了像废片。
- 镜头呼吸：`subtle lens breathing during focus pull`，适合特写；不要每个镜头都呼吸。
- 胶片参考只选一个：`Kodak Vision3 500T`（夜景、钨丝灯）、`Kodak Portra 400`（日光、肤色）、`Fuji Eterna 500T`（低饱和青绿）。不要同时套三种 stock。

## 六、时代与类型参考

| 参考 | 可执行特征 |
| --- | --- |
| 70 年代新好莱坞 | 35mm、暖黄、低机位、变焦推拉、颗粒、自然主义表演 |
| 90 年代香港霓虹片 | 2.39:1、洋红/青绿霓虹、雨夜、手持、快速推拉、烟雾 |
| 法国新浪潮 | 黑白或低饱和、跳切、街头自然光、手持、直视镜头 |
| 黑色电影 | 高对比、百叶窗阴影、低角度、广角、雨夜、烟 |
| 当代自然主义 | 窗光、低对比、柔和肤色、长镜头、静止机位 |
| 复古未来主义 | 霓虹、体积雾、金属与玻璃、洋红/青色、广角低机位 |

只写类型名没用，至少补三个可见特征：镜头、光线、色彩或材质。

## 七、把空泛词换成参数

| 空泛写法 | 可执行写法 |
| --- | --- |
| `cinematic` | `40mm anamorphic, 2.39:1, low angle, sodium backlight, 6:1 ratio, halation` |
| `moody` | `single window light from camera left, 8:1 ratio, deep shadows with detail` |
| `vintage` | `Kodak Vision3 500T, fine grain, slight gate weave, 1970s wardrobe` |
| `beautiful` | `soft side light, visible skin texture, calm gaze, muted olive palette` |
| `epic` | `wide establishing shot, tiny figure against a large landscape, low horizon` |
| `dark` | `underexposed shadows, one practical lamp, no fill, silhouette edges` |

## 八、模板与示例

```text
A [shot size] from [angle] of [subject] in [environment], framed in [aspect ratio].
[Composition: placement, foreground, negative space].
[Light: motivated source, direction, ratio, color temperature].
[Lens: focal length, aperture, shutter] + [film texture: stock, grain, halation].
[Color palette] + [one era/genre constraint].
```

```text
A medium-wide shot from a low angle of a lone courier standing under a sodium streetlamp
in a rain-soaked alley at 2 a.m., framed in 2.39:1. He is on the right third, with wet
asphalt and a receding row of red lanterns occupying the left. The streetlamp behind him
provides a hard backlight and a 6:1 ratio; a weak cyan spill from a shuttered shop fills
the shadow side. 40mm anamorphic lens at f/2, 180-degree shutter, Kodak Vision3 500T,
fine grain, halation around the lamp, subtle chromatic aberration at the edges. Sodium
amber, deep teal and warm skin tones. 1990s Hong Kong neon noir.
```

## 九、检查清单

- [ ] 写清焦段、机位、景别中的至少两项。
- [ ] 画幅明确，宽银幕没有硬拉变形。
- [ ] 构图有主体位置、前景/背景层次和留白方向。
- [ ] 光线有来源、方向、光比和色温。
- [ ] 色彩不超过三个主色，肤色没有被染绿/染灰。
- [ ] 胶片质感只选 1-2 项，没有全都要。
- [ ] 时代/类型参考配了至少三个可见特征。
- [ ] 没有用“电影感、氛围感、高级感”代替具体参数。

## 十、常见错误

- 只写 `cinematic lighting`，结果既没有方向也没有光比。
- 2.39:1 的构图塞进 1:1 画幅，人物和留白全被裁掉。
- 同时要 `hard shadows` 和 `soft diffused light`，光线逻辑自相矛盾。
- 每个画面都加霓虹、雨、烟、颗粒，质感过载，主体反而消失。
- 用青橙色调覆盖所有场景，肤色和产品颜色都不准。
- 把“复古”写成“高清晰、无颗粒”，方向完全相反。
- 机位、焦段、光比都不写，只靠类型名，生成结果无法复现。
