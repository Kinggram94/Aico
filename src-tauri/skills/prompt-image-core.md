# 图像提示词基础

把一句模糊需求变成可执行的画面说明。稳定做法只有四步：六槽位拆解、按顺序扩写、单变量迭代、按失败类型修正。

## 一、六槽位

| 槽位 | 要回答的问题 | 可执行写法 |
| --- | --- | --- |
| 主体 | 谁/什么，靠什么被认出来 | 年龄、体型、发型、服装、职业痕迹、独有配饰；给 2-3 个识别点 |
| 动作 | 正在做什么，身体怎么动 | 动词 + 身体部位 + 方向 + 速度；避免“站着”“很美”这类静态词 |
| 环境 | 在哪里，前后景有什么 | 地点、时间、天气、空气介质、前景/中景/背景各一层 |
| 构图 | 观众从哪里看，主体放哪 | 景别、机位高度、主体位置、留白比例、遮挡关系 |
| 光线 | 光从哪来，硬还是软 | 光源、方向、软硬、光比、色温、实用光源 |
| 质感 | 画面摸起来是什么感觉 | 材质反应、镜头/胶片、颗粒、灰尘、皮肤纹理、磨损 |

可直接粘贴的片段：

- 主体：`a 32-year-old ceramicist, short black bob, clay-stained indigo apron, silver ring on the right thumb`
- 动作：`lifting a celadon cup with her right hand, elbow bent, eyes following the rim`
- 环境：`a narrow pottery studio at 7 a.m., unglazed shelves, clay dust in the air, rain on the window`
- 构图：`medium close-up, eye level, subject on the right third, 30% empty wall on the left`
- 光线：`soft north-window light from camera left, 4:1 ratio, 4300K, weak bounce from the wooden table`
- 质感：`matte clay dust, coarse linen weave, visible skin pores, subtle 35mm grain`

风格和画幅不是第七、第八槽位，而是最后追加的约束：`editorial photograph`、`35mm film still`、`3:4 vertical poster`。先写画面，再写风格，顺序反了容易被风格词带跑。

## 二、从模糊想法到可执行提示词

1. 先写用途：电商主图、海报、头像、分镜、社媒配图。用途决定画幅、留白和主体占比。
2. 选一个视觉中心：一张图只回答一个问题。双主体时明确谁是第一视觉中心。
3. 按六槽位填表，每个槽位至少一个可见细节；填不出来的槽位就是生成结果会自由发挥的地方。
4. 合成 2-5 句自然语言：主体和动作在前，环境和构图在中，光线和质感在后，风格压尾。
5. 单独补画幅、负面词、参考图。参考图只承担身份/构图/风格中的一项，不要让它同时承担三项。
6. 先生成 baseline，记录 prompt、工作流、种子、分辨率，再开始改。

英文骨架：

```text
[Shot size] of [subject with 2-3 identifying details], [action with body part and direction],
in [environment with time, weather and background layers].
[Composition: placement, negative space, foreground occlusion].
[Light: source, direction, quality, ratio, color temperature].
[Texture: material response, lens, film grain, imperfections]. [Style constraint].
```

模糊需求与可执行版本：

```text
模糊：一个女孩在咖啡馆看书，氛围好一点。

可执行：A medium close-up of a 26-year-old woman with a loose dark braid and a faded green
wool coat, seated at a rain-streaked café window, turning a worn paperback with her left hand.
She is placed on the right third, with the empty window and blurred street occupying the left.
Soft overcast daylight from camera left, 3:1 ratio, 5200K, a warm practical lamp behind her.
35mm lens at f/2, fine grain, visible skin texture, muted green-and-amber palette. 3:4 vertical.
```

## 三、单变量迭代

- 固定项：工作流、模型、种子、分辨率、批量数。只改一个变量，否则无法判断因果。
- 推荐顺序：主体识别点 → 动作 → 构图 → 光线 → 质感 → 风格词。越靠前，影响越大。
- 一次只改一句或一个参数。改“光线方向”时，不要同时改镜头和风格。
- 记录表：版本、改动项、结果（命中/部分命中/失败）、保留或回退。三次以内就能定位问题。
- 判断标准：主体一眼认对、构图不散、光线有方向、质感不塑料。四项中有一项不达标就针对该项改。
- 如果第二版更差，直接回退第一版，不要在原 prompt 上继续叠词。
- 同一 stage 上最多重试 2 次；仍不稳定就重写 prompt，而不是继续加形容词。

## 四、负面词策略

- 只在工作流明确提供 negative 字段时使用；没有该字段就改写正面描述。
- 数量控制在 5-10 个，按问题分组；超过 20 个通常互相冲突或稀释主体。
- 基础组：`text, watermark, logo, extra fingers, deformed hands, plastic skin, oversaturated, blurry, low contrast`
- 材质组：`waxy skin, repetitive texture, broken reflections, floating objects`
- 构图组：`cluttered background, cropped head, cut-off limbs, duplicate subject`
- 不要把想要的东西写进负面词。想要“干净背景”就写 `seamless light-gray background`，而不是只写 `no clutter`。
- 负面词不能替代具体描述。“不要丑”不会让人变好看，写清脸型、光线和皮肤质感才有用。

## 五、常见失败诊断

| 现象 | 大概率原因 | 修正 |
| --- | --- | --- |
| 主体认不出 | 识别点太少，背景太抢 | 主体前置，补 2-3 个外观细节，压低背景对比 |
| 画面很散 | 没有视觉中心，元素过多 | 删到只剩一个主体，写明景别和主体位置 |
| 手/肢体崩 | 动作复杂、手部占比大 | 改简单动作、藏手、裁切，或用参考图锁定姿势 |
| 文字乱码 | 文字太长、透视太强 | 缩短到 2-6 个词，放平视区域；必要时后期排版 |
| 风格脏 | 同时堆多个风格/年代 | 只留一个风格约束，删掉其余标签 |
| AI 塑料感 | 只有形容词，没有材质和瑕疵 | 加毛孔、飞发、灰尘、磨损、真实光比和颗粒 |
| 画面过满 | 背景每层都有内容 | 指定留白比例，背景降对比或做虚化 |
| 颜色偏 | 没写色温和色板 | 指定主色 2-3 个、白平衡和光线颜色 |

## 六、交付前检查清单

- [ ] 主体有 2-3 个可识别细节，不依赖“美女/帅哥/高级感”。
- [ ] 动作写到身体部位和方向，不是静态摆拍。
- [ ] 景别、机位、主体位置、留白比例至少写了两项。
- [ ] 光线有来源、方向、软硬和色温，最好有光比。
- [ ] 质感落在材质、镜头、颗粒或瑕疵上。
- [ ] 风格词不超过 2 个，且不互相冲突。
- [ ] 画幅与用途匹配，主体没有被裁切的风险。
- [ ] 负面词只针对已知问题，没有把想要的特征写进去。

## 七、常见错误

- 用“电影感、氛围感、高级感”代替镜头、光线和材质，结果每次都不一样。
- 一张图塞两个场景、三种风格、四行文字，模型只能随机取舍。
- 迭代时同时改 prompt、步数、分辨率和种子，最后不知道哪项有效。
- 把负面词当万能药，越加越长，主体反而被削弱。
- 不记录种子和参数，命中一次后无法复现。
