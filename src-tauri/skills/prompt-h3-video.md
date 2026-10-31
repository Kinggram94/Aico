# MiniMax H3 视频提示词

H3 生成的是“画面 + 声音”的完整时间线，不是一张图的扩写。先确认输入模式，再按固定字段写；正文用英文，对白、歌词和画面可见文字保留原语言。总时长必须落在 4-15 秒，并与描述里的切点一致。

## 一、先确认输入模式

| 模式 | 输入 | 结构差异 |
| --- | --- | --- |
| T2VA | 纯文本 | 直接写三字段，从零建立完整时间线 |
| I2VA | 首帧图 | 首行首帧指令 + 从首帧向前发展的路径 |
| FL2VA | 首帧 + 尾帧 | 首行双帧对齐指令 + 首帧到尾帧的连续路径 |
| L2VA | 尾帧图 | 首行尾帧指令 + 推断合理前态，逐渐落到尾帧 |
| Ref2VA | 多图/视频/音频 | 六段式：subject_definitions 到 non_diegetic_music |

## 二、通用格式

- 关键帧模式的第一行必须是对齐指令，空一行后接核心字段。
- 基础模式字段顺序：`integrated_multimodal_description` → `overall_soundscape` → `non_diegetic_music`。
- `[Shot 1]` 不加时间戳；后续镜头写 `[Shot 2] At 00:03.500, ...`，切点严格递增且在时长内。
- 运镜写成自然英语：类型 + 幅度 + 速度，例如 `The camera pushes in with small amplitude at slow speed toward the letter.`
- 运镜类型可用：`Zoom In/Out`、`Push In/Pull Out`、`Pan Left/Right`、`Truck Left/Right`、`Tilt Up/Down`、`Pedestal Up/Down`、`Arc Shot`、`Tracking Shot`、`Static Shot`、`POV`、`Shake Slightly/Strongly`。
- 只有景别或轻微角度变化时，优先运镜，不要切镜头。切镜头要带来新信息：新主体、新空间、新状态、新视角或新时间。
- 说话人用稳定 ID：`(S1)`、`(S2)`；对白写成 `<d>[English] ...</d>`，原文逐字保留，不翻译、不改写。
- 画外音用固定短语 `says in an off-screen voiceover`，并说明对应人物嘴唇保持闭合。
- 对白跨切点用 `<scenetrans>`；被结尾截断用 `<cutoff>`；画面可见文字放英文双引号，保留原文。

## 三、时长与镜头规划

- 4-6 秒：1 个镜头，1-2 个动作，不要塞入完整起承转合。
- 7-10 秒：2-3 个镜头，每个镜头 2-4 秒，至少有一次有效切镜或明显运镜。
- 11-15 秒：3-4 个镜头，给每个动作留出发生和反应的时间。
- 一个镜头只承担一个主要动作；切点写在动作前后，所有切点必须小于等于总时长。

## 四、T2VA：从文本建立时间线

T2VA 没有首帧指令，第一行直接写 `integrated_multimodal_description:`。开头先定风格和初始构图，再按时间推进主体、环境、动作、镜头、声音；下面示例按 8 秒写，切点在 4.5 秒。

```text
integrated_multimodal_description: [Shot 1] Live-action, cinematic, a medium-wide shot frames a night-market noodle stall at 11 p.m., steam rising from a steel pot under a bare tungsten bulb. The vendor, a woman in her fifties with short gray hair and a faded red apron (S1), lifts a handful of noodles with a wire skimmer and says: <d>[Chinese] 最后一份了。</d> The camera pushes in with small amplitude at slow speed as she shakes the skimmer and steam curls across her face. [Shot 2] At 00:04.500, the camera cuts to a close-up of the noodles sliding into a paper bowl, the broth catching the tungsten highlight, while her final words carry over from the previous shot.

overall_soundscape: A low gas burner hisses beneath the pot while distant market chatter and occasional bicycle bells continue. Noodles slap against the metal skimmer, and broth pours with a steady, close-up splash.

non_diegetic_music: A sparse, slow-tempo erhu line over a soft low drone, fading out after the second shot begins.
```

## 五、I2VA：从首帧向前发展

首行固定为对齐指令；正文先锚定首帧里的风格、人物、服装、构图和场景，再写动作起点、连续发展、结果或反应。下面示例按 6 秒单镜头写；不要重新描述一张静态图，也不要让人物换衣服。

```text
For the target video, at 0.00 seconds into the target video, <Picture 1> (from [Shot 1]) is fully referenced.

integrated_multimodal_description: [Shot 1] Live-action, cinematic, the young woman shown in <Picture 1> remains beside the rain-covered train window, preserving her appearance, dark coat, seat position and the carriage layout. The camera trucks right with small amplitude at slow speed as she lifts her gaze from a folded letter toward the passing city lights. Her reflection slides across the glass; she folds the letter along its existing crease and says: <d>[English] I get off at the next station.</d> She tucks the letter into her coat pocket as the train lights flicker once.

overall_soundscape: The train wheels produce a steady metallic rhythm beneath a low ventilation hum. Rain ticks against the window while paper rustles softly in her hands.

non_diegetic_music: Sustained cello notes at a slow tempo with widely spaced piano tones, gradually decreasing in volume.
```

## 六、FL2VA 与 L2VA：首尾帧的路径

FL2VA 首行：

```text
How the reference pictures align with the target video — Picture 1 (from Shot 1) aligns with the 0.00-second mark of the target video; Picture 2 (from Shot N) aligns with the S.SS-second mark of the target video.
```

- 首帧是开头，尾帧是结尾，正文写两者之间的连续变化：动作、姿势、物体状态、构图、光线；`S.SS` 换成总时长，保留两位小数。
- 优先单镜头，让模型连续插值；只有明确需要时才切多镜头。
- 最后一个 `[Shot N]` 必须在结尾落到尾帧，尾帧不能提前出现。
- 推荐路径：首帧状态 → 可见中间变化 → 差异逐渐缩小 → 尾帧状态。

L2VA 首行：

```text
How the reference pictures align with the target video — <Picture 1> (from [Shot N]) aligns with the S.SS-second mark of the target video.
```

- 尾帧只锚定最后一刻，正文先建立合理前态，再写动作和状态如何逐渐收敛到尾帧。
- 最后镜头必须精确落在尾帧的构图、姿态、光线和物体位置上。

## 七、Ref2VA：六段式

Ref2VA 按顺序写六段，标签在所有段里保持同一含义：

1. `subject_definitions`：定义 `<Subject N>`、`<Picture N>`、`<Video N>`、`<Audio N>`，每项一行，说明指代、角色和要保留的特征。
2. `summary`：一段英文，开头用任务类型前缀，如 `[reference generation]`、`[video editing + audio reuse]`。
3. `retention_analysis`：每个标签一行，用 `fully_preserved`、`partially_preserved`、`attribute_transfer`、`weak_reference`；音频用 `fully_copy`、`partially_copy`、`reference`、`weak_reference`。
4. `detailed_description`：按播放顺序写镜头、动作、运镜、声音、对白，生成任务通常 350-500 英文词。
5. `overall_soundscape`：环境声、动作声、非语言人声。
6. `non_diegetic_music`：只有观众能听到的配乐；没有就写 `N/A`。

标签一旦定义，不要在 summary 里新增；不要在 retention_analysis 里写 `(Sx)`；不要使用未定义的 `<Picture 3>`。

## 八、声音与对白

- `overall_soundscape` 用 1-4 句连续英文，写环境声、物理动作声、呼吸/笑声/喘息等非语言人声；不要重复对白和画面内音乐，只有全片静音才写 `N/A`。
- `non_diegetic_music` 用 1-3 句写乐器、速度、节奏和动态变化；不要写“悲伤”“温暖”这类抽象情绪词。
- 角色能听到的音乐（收音机、电视、手机、现场乐器）属于画面内声音，写进 multimodal description，不写进 non_diegetic_music。

## 九、首帧、尾帧与参考图约束

- I2VA：`<Picture 1>` 是 0.00 秒的真实首帧，属于 `[Shot 1]`；保持身份、服装、颜色、关键物体和空间关系。
- FL2VA：Picture 1 对齐 0.00 秒，Picture 2 对齐总时长的两位小数；中间不要插入第三张未定义的帧。
- L2VA：`<Picture 1>` 属于最后一个镜头，对齐 S.SS 秒；它不属于 Shot 1，不要把它当开头。
- Ref2VA：参考图只定义人物/场景时，不要单独建 `<Picture N>` 条目，把来源写进 `<Subject N>` 定义。

## 十、常见失败

| 现象 | 原因 | 修正 |
| --- | --- | --- |
| 时长对不上 | 切点超过总时长，或动作写太多 | 先定时长，再分配每个镜头 2-4 秒 |
| 首帧被忽略 | 正文重新设计人物/构图 | 首句锚定首帧外观、服装、位置和场景 |
| 尾帧没落到 | 只写“最后到达”，没有写状态收敛 | 最后 1-2 秒写清姿态、构图、光线如何对齐 |
| 参考标签漂移 | 同一标签在不同段指代不同内容 | 在 subject_definitions 一次定义，全文复用 |
| 镜头太多 | 10 秒塞 5 个切点 | 减到 2-3 个镜头，一个镜头一个动作 |
| 声音重复 | soundscape 复述对白 | soundscape 只写环境、动作、非语言人声 |

## 十一、检查清单

- [ ] 模式判断正确，关键帧指令放在第一行并空一行。
- [ ] 总时长 4-15 秒，所有切点小于等于总时长。
- [ ] `[Shot 1]` 无时间戳，后续切点严格递增。
- [ ] 对白在 `<d>` 内逐字保留，说话人 ID 稳定。
- [ ] soundscape 不重复对白，music 没有抽象情绪词。
- [ ] 首帧/尾帧/参考标签与指令完全一致。
- [ ] Ref2VA 六段齐全，retention 标记只用于对应标签。
