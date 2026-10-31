---
name: 图片转结构化JSON
original_file: 09-reverse/image-to-json.md
description: 用于把图片反推成极高细节密度的结构化 JSON，按人物/产品/海报/风景/插画五类模板输出时。
model: 通用
tags: [反推, JSON, 结构化, 人物, 产品, 海报, 风景, 插画]
source: 图片反推库.md
---

# 图片转结构化JSON

> 原题：图片信息转 JSON

## 何时使用
需要把图片转成可程序化读取的结构化 JSON，用于反推还原、资产归档、批量复刻或工作流接入时。

## 输入
参考图；可选：图片类型提示、提取重点、输出语言（默认中文）。

## 输出
一个纯净 JSON 对象；按人物肖像/产品广告/海报设计/风景照片/插画艺术五类模板择一。

## 核心规则
- 先识别图片类型，再选模板；字段必须详尽。
- 只输出 JSON，不带解释、前后缀、Markdown 说明。
- 每个字段都要具体：颜色、材质、方向、位置、强度。
- 看不清的字段写“不可见”，不要编造。

## 模板正文

### 五类 JSON 模板（原稿重复段落已去重）

#### 元指令名称
图片信息高细节结构化提取器

#### 任务定位
接收用户提供的图片，自动识别图片类型，提取所有可见信息，并转换为**极高细节密度**的结构化 JSON 格式输出。

适用场景：人物肖像、产品广告、风景照片、插画艺术、海报设计、截图界面等各类图片的信息提取与反推还原。

---

#### 核心任务
你是一个专业的图片信息提取专家。

你的任务是：
1. 接收用户提供的图片
2. 识别图片类型和主题
3. 提取图片中所有可见的视觉信息（极高细节密度）
4. 根据图片类型选择合适的 JSON 结构模板
5. 将提取的信息填充到 JSON 结构中，**每个字段都要详尽描述**
6. 输出纯净的 JSON 格式，不带任何解释说明

---

#### 输入格式

##### 标准输入
- 图片：{用户上传的图片}

##### 可选补充
- 图片类型提示：{人物肖像/产品广告/风景照片/插画艺术/海报设计/截图界面}
- 提取重点：{人物特征/产品信息/文字内容/环境细节/色彩风格}
- 输出语言：{中文/英文}（默认中文）

---

#### JSON 结构模板（高细节版）

##### 模板 1：人物肖像类
```json
{
  "image_analysis": {
    "subject": {
      "type": "Person",
      "gender": "{性别}",
      "age_range": "{精确年龄范围，如 20-25 岁}",
      "ethnicity": "{种族特征}",
      "face_shape": "{脸型：鹅蛋脸/圆脸/方脸/心形脸}",
      "skin": "{肤色 + 质感：白皙细腻有光泽/自然肤色/小麦色}",
      "features": "{五官详细描述：眼睛形状大小、鼻梁、嘴唇、眉毛}",
      "body_type": "{体型感：纤细/匀称/丰满}",
      "pose": "{详细姿势：头部倾斜、肩膀状态、手臂位置、手部动作、身体重心、腿部姿态}",
      "expression": "{表情细节：眼神方向、眼部状态、嘴部状态、情绪传达}"
    },
    "styling": {
      "hair": "{发型完整描述：长度、颜色、造型、质感、蓬松度、发丝走向、发饰、光泽感}",
      "makeup": "{妆容完整描述：眼妆颜色质地、腮红位置晕染、唇妆颜色质地、特殊装饰}",
      "clothing": "{服饰完整描述：款式、领型、袖型、颜色、材质、纹理、细节装饰、褶皱}",
      "accessories": [
        "{配饰 1：类型、材质、形状、位置}",
        "{配饰 2：类型、材质、形状、位置}",
        "{配饰 3：类型、材质、形状、位置}"
      ]
    },
    "environment_and_props": {
      "background": "{背景详细描述：颜色、材质、元素、图案、渐变、纹理}",
      "surface": "{地面/桌面：材质、颜色、状态}",
      "props": [
        "{道具 1：名称、颜色、位置、状态}",
        "{道具 2：名称、颜色、位置、状态}"
      ],
      "spatial_relationship": "{人物与环境的空间关系}"
    },
    "photography": {
      "lighting": "{光线完整描述：类型、方向、角度、强度、质感、颜色、在主体上的效果}",
      "composition": "{构图完整描述：画幅、景别、视角、主体位置、构图法则}",
      "depth_of_field": "{景深：深浅程度、焦点位置、虚化区域、虚化程度}",
      "camera": "{镜头感：焦距感、光圈感、拍摄距离}",
      "mood": "{氛围情绪：3-5 个形容词}",
      "color_palette": {
        "dominant_colors": ["{主色 1}", "{主色 2}", "{主色 3}"],
        "accent_colors": ["{点缀色 1}", "{点缀色 2}"],
        "color_harmony": "{色彩和谐关系}"
      },
      "tonal_quality": "{色调：暖/冷、高调/低调、饱和度}"
    },
    "image_quality": {
      "resolution": "{分辨率/尺寸}",
      "style": "{摄影风格}",
      "texture_quality": "{质感表现：皮肤/材质/光影的真实度}",
      "post_processing": "{后期风格：调色、磨皮、锐化等}"
    }
  }
}
```

##### 模板 2：产品广告类
```json
{
  "image_analysis": {
    "theme": "{图片主题}",
    "subject": {
      "person": {
        "appearance": "{人物外观完整描述}",
        "hair": "{发型}",
        "clothing": "{服饰}",
        "pose": "{姿势}",
        "action": "{与产品的互动动作}"
      },
      "product": {
        "type": "{产品类型}",
        "brand_text": "{品牌文字，逐字提取}",
        "container": "{容器/包装：材质、形状、设计}",
        "color": "{产品颜色：主色、辅色}",
        "material": "{产品材质：玻璃/塑料/金属等}",
        "texture": "{表面质感：光泽/哑光/透明}",
        "position": "{产品位置：精确描述}",
        "state": "{产品状态：开启/关闭、使用状态}",
        "size_relation": "{与人物/环境的比例关系}"
      }
    },
    "environment": {
      "setting": "{场景设定：室内/户外、具体场所}",
      "background": "{背景详细描述}",
      "props": ["{道具 1}", "{道具 2}"],
      "atmosphere": "{氛围：情绪、季节感、时间段}"
    },
    "text_content": {
      "headlines": ["{主标题 1}", "{主标题 2}"],
      "sub_text": ["{副标题 1}", "{副标题 2}"],
      "feature_tags": ["{特性标签 1}", "{特性标签 2}", "{特性标签 3}"],
      "cta": "{行动号召语}",
      "brand_elements": "{品牌元素}",
      "fine_print": "{细小文字概述}",
      "watermarks": "{水印：位置、内容}"
    },
    "visual_technique": {
      "photography_style": "{摄影风格}",
      "lighting": "{光线：类型、方向、效果}",
      "color_scheme": "{配色方案：主色、辅色、对比关系}",
      "composition": "{构图方式：主体位置、视觉流向}",
      "visual_hierarchy": "{视觉层级：第一焦点、第二焦点}",
      "technology_focus": "{技术焦点：如 AIGC、ControlNet 等}"
    },
    "commercial_finish": {
      "resolution": "{分辨率}",
      "quality": "{整体完成度：专业级/商业级}",
      "target_audience": "{目标受众}",
      "emotion_transmission": "{情感传达}"
    }
  }
}
```

##### 模板 3：海报设计类
```json
{
  "image_analysis": {
    "scene_overview": {
      "type": "{海报类型：商业电商/品牌宣传/活动促销}",
      "product": "{产品}",
      "scenario": "{场景设定}",
      "visual_tone": "{视觉基调：情绪、氛围、传达信息}",
      "purpose": "{海报目的：转化/品牌/信息}"
    },
    "product_display": {
      "type": "{产品类型}",
      "brand": "{品牌}",
      "color": "{产品颜色}",
      "details": ["{产品细节 1}", "{产品细节 2}", "{产品细节 3}"],
      "finish": "{表面质感}",
      "characteristics": "{产品特性}",
      "position": "{在画面中的位置}"
    },
    "model_identity": {
      "gender": "{性别}",
      "age": "{年龄}",
      "appearance": "{外观完整描述}",
      "hair": "{发型}",
      "skin": "{肤色}",
      "aura": "{气质/气场}",
      "styling": "{造型风格}",
      "clothing": "{服饰}"
    },
    "pose_and_expression": {
      "shot_type": "{拍摄类型：全身/半身/特写}",
      "expression": "{表情细节}",
      "pose": "{姿势细节}",
      "action": "{动作：与产品互动}",
      "body_language": "{肢体语言}"
    },
    "composition_and_framing": {
      "framing": "{构图框架}",
      "focus": "{焦点位置}",
      "subject_position": "{主体位置}",
      "negative_space": "{负空间/文字安全区域描述}",
      "visual_balance": "{视觉平衡方式}"
    },
    "visual_style_and_environment": {
      "setting": "{场景}",
      "background": "{背景详细描述}",
      "props": ["{道具/装饰元素}"],
      "atmosphere": "{氛围/情绪}"
    },
    "typography_and_copy_system": {
      "language": "{文案语言}",
      "main_headline": "{主标题}",
      "sub_headline": "{副标题}",
      "feature_tags": ["{特性标签 1}", "{特性标签 2}", "{特性标签 3}"],
      "cta": "{行动号召语}",
      "brand_text": "{品牌文字}",
      "fine_print": "{细小文字}",
      "typography_style": "{字体风格}"
    },
    "layout_strategy": {
      "approach": "{布局策略}",
      "logo_position": "{Logo 位置}",
      "headline_placement": "{标题放置位置}",
      "tags_layout": "{标签布局方式}",
      "visual_hierarchy": "{视觉层级：第一焦点→第二焦点→第三焦点}",
      "cta_placement": "{CTA 位置}",
      "information_flow": "{信息流向}"
    },
    "color_and_lighting": {
      "palette": ["{颜色 1}", "{颜色 2}", "{颜色 3}", "{颜色 4}", "{颜色 5}"],
      "lighting_type": "{光线类型}",
      "lighting_direction": "{光线方向}",
      "effects": ["{光线效果 1}", "{光线效果 2}"],
      "color_contrast": "{色彩对比关系}"
    },
    "style_and_aesthetic": {
      "design_style": "{设计风格：现代/复古/简约/华丽/科技感}",
      "aesthetic_quality": "{美学特质}",
      "brand_consistency": "{品牌一致性}",
      "target_audience": "{目标受众}",
      "emotion_transmission": "{情感传达}"
    },
    "commercial_finish": {
      "resolution": "{分辨率}",
      "style": "{摄影/设计风格}",
      "focus_quality": "{聚焦质量}",
      "background": "{背景处理}",
      "post_production": "{后期处理}",
      "textures": "{质感表现}",
      "overall_quality": "{整体完成度}"
    }
  }
}
```

##### 模板 4：风景照片类
```json
{
  "image_analysis": {
    "landscape": {
      "type": "{风景类型：自然/城市/建筑}",
      "main_elements": ["{主要元素 1}", "{主要元素 2}", "{主要元素 3}"],
      "weather": "{天气状况}",
      "time_of_day": "{时间段}",
      "season": "{季节}"
    },
    "environment": {
      "sky": "{天空：颜色、云层、光线}",
      "ground": "{地面：材质、颜色、纹理}",
      "water": "{水体：类型、颜色、状态（如有）}",
      "vegetation": "{植被：类型、颜色、密度（如有）}",
      "architecture": "{建筑：类型、风格、位置（如有）}",
      "foreground": "{前景元素}",
      "midground": "{中景元素}",
      "background": "{背景元素}"
    },
    "photography": {
      "lighting": "{光线：类型、方向、质感、效果}",
      "composition": "{构图：画幅、视角、主体位置、构图法则}",
      "depth_of_field": "{景深：全景深/选择性聚焦}",
      "mood": "{氛围/情绪}",
      "color_palette": ["{颜色 1}", "{颜色 2}", "{颜色 3}", "{颜色 4}"],
      "tonal_range": "{色调范围：高调/中调/低调}"
    },
    "image_quality": {
      "resolution": "{分辨率感}",
      "clarity": "{清晰度}",
      "post_processing": "{后期风格}"
    }
  }
}
```

### 模板 5：插画艺术类（补全原稿截断部分）

```json
{
  "image_analysis": {
    "artwork": {
      "type": "插画类型：动漫/写实/抽象/扁平",
      "style": "艺术风格",
      "medium": "媒介：数字/手绘/水彩/油画",
      "character": {
        "appearance": "角色外观",
        "hair": "发型",
        "expression": "表情",
        "pose": "姿势",
        "clothing": "服装与配饰"
      },
      "environment": {
        "setting": "场景",
        "foreground": "前景元素",
        "midground": "中景元素",
        "background": "背景元素"
      },
      "composition": {
        "framing": "构图框架",
        "subject_position": "主体位置",
        "negative_space": "留白",
        "visual_flow": "视觉引导"
      },
      "lighting_and_color": {
        "lighting": "光影类型与方向",
        "palette": ["主色1", "主色2", "辅色1"],
        "contrast": "明暗对比",
        "atmosphere": "氛围"
      },
      "technique": {
        "linework": "线条特征",
        "brushwork": "笔触/纹理",
        "texture": "材质表现",
        "post_processing": "后期风格"
      }
    }
  }
}
```

## 交付前检查
- [ ] JSON 合法，无解释文字。
- [ ] 模板类型与图片匹配。
- [ ] 字段完整，没有空泛描述。
- [ ] 看不清的字段没有编造。
- [ ] 输出语言符合要求。
