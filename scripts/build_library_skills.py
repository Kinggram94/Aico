# -*- coding: utf-8 -*-
"""从 CatChat 工作台目录 JSON 生成 Aico 内置「模块库」技能。

数据源：CatChat 仓库 public/studio/ 下的 catalog_index.json 与 bodies_{prompt,script,game,style}.json。
产物：
  1. src-tauri/skills/lib-*.md —— 每个分组一个内置技能文件，条目正文逐字保留；
  2. src-tauri/src/skills.rs —— 替换 // BEGIN studio-library / // END studio-library 之间的注册项；
  3. 删除旧版 style-catalog-{gp,anime,photo,vs}.md。

用法：
  python scripts/build_library_skills.py [cat-chat-studio目录]
默认源目录：../cat-chat-src/cat-chat-master/public/studio（相对本仓库根）。
"""

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_SOURCE = ROOT.parent / "cat-chat-src" / "cat-chat-master" / "public" / "studio"
SKILLS_DIR = ROOT / "src-tauri" / "skills"
SKILLS_RS = ROOT / "src-tauri" / "src" / "skills.rs"

TYPE_LABELS = {"template": "模板", "lexicon": "词库", "example": "示例", "rule": "规则"}

STYLE_USAGE = """使用规则：每条是一段完整的英文风格描述（Style 段）。为用户匹配画面风格时：
1. 按标题与关键词选择最贴合的一条，整段放入提示词的风格位，不要翻译成中文；
2. 一张图只用一个主风格，最多再叠一个质感词，禁止混搭冲突风格；
3. 用户点名的风格若不在目录中，选最接近的一条作基底再按用户关键词微调。"""

GENERAL_USAGE = """使用规则：按标题与关键词选择最贴合的条目，正文可整体作为提示词或改写指引。
模板里的【…】/ {…} 是变量位：用户给了取值就替换，没给就按题材合理补全或向用户确认。"""


def bodies_tag(module: str) -> str:
    if module in ("script", "game", "style"):
        return module
    return "prompt"


def strip_number(title: str) -> str:
    return re.sub(r"^\\d+\\s*\\.\\s*", "", title).strip()


def entry_markdown(item: dict, body: str, show_genre: bool) -> str:
    title = strip_number(item["title"])
    summary = (item.get("summary") or "").strip()
    if summary and summary.lower() != title.lower() and not title.startswith(summary):
        title = f"{title}（{summary}）"
    meta = [TYPE_LABELS.get(item["type"], item["type"])]
    if show_genre and item.get("genre"):
        meta.append(item["genre"])
    vars_ = item.get("vars") or []
    if vars_:
        keys = " / ".join(v.get("key") or v.get("label", "") for v in vars_)
        meta.append(f"变量：{keys}")
    lines = [
        f"### {title}",
        "",
        f"`{item['id']}` · " + " · ".join(meta),
        "",
        body.strip(),
        "",
    ]
    return "\n".join(lines)


def render_file(header_title: str, usage: str, items: list, body_of, show_genre: bool,
                group_by_genre: bool = False) -> str:
    parts = [f"# {header_title}", "", usage, ""]
    if group_by_genre:
        genres: list[str] = []
        for item in items:
            genre = item.get("genre") or "通用"
            if genre not in genres:
                genres.append(genre)
        for genre in genres:
            rows = [it for it in items if (it.get("genre") or "通用") == genre]
            parts.append(f"## {genre}（{len(rows)} 条）")
            parts.append("")
            for item in rows:
                parts.append(entry_markdown(item, body_of(item), show_genre=False))
    else:
        for item in items:
            parts.append(entry_markdown(item, body_of(item), show_genre))
    return "\n".join(parts).rstrip() + "\n"


def main() -> None:
    source = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_SOURCE
    index = json.loads((source / "catalog_index.json").read_text(encoding="utf-8"))
    bodies = {
        tag: json.loads((source / f"bodies_{tag}.json").read_text(encoding="utf-8"))
        for tag in ("prompt", "script", "game", "style")
    }
    items = index["items"]
    by_module: dict[str, list] = {}
    for item in items:
        by_module.setdefault(item["module"], []).append(item)
    for rows in by_module.values():
        rows.sort(key=lambda it: it.get("order", 0))

    def body_of(item: dict) -> str:
        return bodies[bodies_tag(item["module"])][item["id"]]

    groups: list[dict] = []

    # —— 风格目录：396 条按官方流派分 10 个文件 ——
    style_rows = by_module["style"]
    style_genres: list[str] = []
    for it in style_rows:
        if it["genre"] not in style_genres:
            style_genres.append(it["genre"])
    genre_ids = {
        "3D渲染": "3d", "设计": "design", "动漫": "anime", "卡通": "cartoon",
        "漫画": "manga", "摄影": "photo", "封面艺术": "cover", "数字绘画": "digital",
        "素描": "sketch", "绘画": "painting",
    }
    for genre in style_genres:
        rows = [it for it in style_rows if it["genre"] == genre]
        groups.append({
            "id": f"lib-style-{genre_ids[genre]}",
            "file": f"lib-style-{genre_ids[genre]}.md",
            "name": f"风格库 · {genre}",
            "description": f"CatChat 工作台风格目录（{genre}）：{len(rows)} 段英文风格描述，直接用作提示词 Style 段。",
            "model": "通用",
            "tags": ["风格", "目录", genre],
            "content": render_file(f"风格库 · {genre}（{len(rows)} 条）", STYLE_USAGE, rows,
                                   lambda it, b=bodies["style"]: b[it["id"]], show_genre=True),
        })

    # —— 文生图 vs：按题材分 7 个文件 ——
    vs_rows = by_module["vs"]
    vs_genres = [
        ("tool", "方法与指令", "文生图方法库：指令模板、美学模板、艺术总监流程等，用来把想法扩写成高质量提示词。"),
        ("xuanhuan", "古风玄幻", "古风/玄幻人像写真提示词模板，含定妆照、国风、尺素版等。"),
        ("qihuan", "奇幻插画", "奇幻插画类模板：二次元 coser、吉卜力、金政基、Moebius、OVA 复古等。"),
        ("dushi", "都市写真", "都市人像/时尚写真模板：糖水片、ins 四宫格、左右分屏等。"),
        ("xuanyi", "悬疑质感", "悬疑质感大片模板：暗黑哥特、黑色电影、历史写实、水墨意境等。"),
        ("kehuan", "科幻巨构", "Krea2 巨构与硁核风格提示词生成器与扩写规则。"),
        ("", "成品合集", "成品提示词合集示例，只做灵感参考，不直接注入。"),
    ]
    for genre, label, desc in vs_genres:
        rows = [it for it in vs_rows if (it.get("genre") or "") == genre]
        if not rows:
            continue
        suffix = genre or "gallery"
        groups.append({
            "id": f"lib-t2i-{suffix}",
            "file": f"lib-t2i-{suffix}.md",
            "name": f"文生图库 · {label}",
            "description": desc,
            "model": "通用",
            "tags": ["文生图", label],
            "content": render_file(f"文生图库 · {label}（{len(rows)} 条）", GENERAL_USAGE, rows,
                                   body_of, show_genre=False),
        })

    # —— 视频 h3：分镜运镜 / 视频提示词 / Wan 指南 ——
    storyboard_ids = {
        "h3-001-manga4grid", "h3-002-cam38", "h3-003-cam42", "h3-008-grid25",
        "h3-009-grid9-banana", "h3-010-grid9-doubao", "h3-111-story6",
        "h3-112-story3", "h3-113-story8",
    }
    h3_rows = by_module["h3"]
    sb_rows = [it for it in h3_rows if it["id"] in storyboard_ids]
    wan_rows = [it for it in h3_rows if it["id"] == "h3-124-i2v-wan-guide"]
    vp_rows = [it for it in h3_rows if it not in sb_rows and it not in wan_rows]
    groups.append({
        "id": "lib-storyboard",
        "file": "lib-storyboard.md",
        "name": "分镜运镜库",
        "description": "分镜与运镜目录：38 种运镜技巧、四宫格/九宫格/25 宫格分镜、电影级多镜头叙事模板。",
        "model": "通用",
        "tags": ["分镜", "运镜", "导演", "视频"],
        "content": render_file(f"分镜运镜库（{len(sb_rows)} 条）", GENERAL_USAGE, sb_rows,
                               body_of, show_genre=True),
    })
    groups.append({
        "id": "lib-video-prompt",
        "file": "lib-video-prompt.md",
        "name": "视频提示词库",
        "description": "图生视频/首尾帧/LTX/H3 视频反推的提示词工程模板。",
        "model": "MiniMax H3 / LTX / Wan",
        "tags": ["视频", "图生视频", "首尾帧"],
        "content": render_file(f"视频提示词库（{len(vp_rows)} 条）", GENERAL_USAGE, vp_rows,
                               body_of, show_genre=True),
    })
    groups.append({
        "id": "lib-wan-guide",
        "file": "lib-wan-guide.md",
        "name": "Wan2.2 提示词指南",
        "description": "Wan2.2 官方提示词指南全文：书写规范、镜头语言与示例。",
        "model": "Wan2.2",
        "tags": ["视频", "Wan", "指南"],
        "content": render_file("Wan2.2 提示词指南", GENERAL_USAGE, wan_rows, body_of, show_genre=False),
    })

    # —— 反推 ——
    vi_rows = by_module["vi"]
    groups.append({
        "id": "lib-reverse",
        "file": "lib-reverse.md",
        "name": "图片反推库",
        "description": "从图片反推提示词的模板：人像分镜反推、人设反推、四维反推、转 JSON 元指令等。",
        "model": "通用",
        "tags": ["反推", "图生文"],
        "content": render_file(f"图片反推库（{len(vi_rows)} 条）", GENERAL_USAGE, vi_rows,
                               body_of, show_genre=False),
    })

    # —— 剧本 ——
    script_rows = by_module["script"]
    groups.append({
        "id": "lib-script",
        "file": "lib-script.md",
        "name": "剧本灵感库",
        "description": f"短剧/小说题材灵感库：{len(script_rows)} 条按题材分组的故事内核模板，用来起剧本、大纲与角色设定。",
        "model": "通用",
        "tags": ["剧本", "创意", "题材"],
        "content": render_file(
            f"剧本灵感库（{len(script_rows)} 条）",
            "使用规则：按题材选择条目作为故事内核，结合用户设定扩写成梗概、分集大纲、场景剧本或角色小传；"
            "不要逐字照抄，保留戏剧冲突与代价设定。",
            script_rows, body_of, show_genre=True, group_by_genre=True),
    })

    # —— 游戏原画 ——
    game_rows = by_module["game"]
    groups.append({
        "id": "lib-gameart",
        "file": "lib-gameart.md",
        "name": "游戏原画库",
        "description": "游戏美术模板：角色原画、怪物 BOSS、场景概念、UI 图标、载具机械等，正文 {theme}/{desc} 为输入位。",
        "model": "通用",
        "tags": ["游戏", "原画", "模板"],
        "content": render_file(f"游戏原画库（{len(game_rows)} 条）", GENERAL_USAGE, game_rows,
                               body_of, show_genre=True, group_by_genre=True),
    })

    # —— 电商 + 通用规则 ——
    util_rows = by_module["ec"] + by_module["global"]
    groups.append({
        "id": "lib-global",
        "file": "lib-global.md",
        "name": "电商与通用规则",
        "description": "电商写真模板、杂志级产品摄影、Seedance 提示词审核规则与 Suno 歌词模板。",
        "model": "通用",
        "tags": ["电商", "产品", "规则", "音乐"],
        "content": render_file(f"电商与通用规则（{len(util_rows)} 条）", GENERAL_USAGE, util_rows,
                               body_of, show_genre=True),
    })

    # 校验：条目不重不漏
    expect_ids = {it["id"] for it in items}
    seen_ids: set[str] = set()
    for group in groups:
        for match in re.finditer(r"^`([\w'-]+)` · ", group["content"], re.M):
            if match.group(1) in seen_ids:
                raise SystemExit(f"条目重复：{match.group(1)}")
            seen_ids.add(match.group(1))
    missing = expect_ids - seen_ids
    extra = seen_ids - expect_ids
    if missing or extra:
        raise SystemExit(f"条目覆盖校验失败 missing={sorted(missing)} extra={sorted(extra)}")

    # 写文件；删除旧版生成文件
    SKILLS_DIR.mkdir(exist_ok=True)
    for group in groups:
        (SKILLS_DIR / group["file"]).write_text(group["content"], encoding="utf-8", newline="\n")
    for old in ("style-catalog-gp.md", "style-catalog-anime.md", "style-catalog-photo.md", "style-catalog-vs.md"):
        path = SKILLS_DIR / old
        if path.exists():
            path.unlink()

    # 生成 Rust 注册项并替换 skills.rs 标记区间
    rust_rows = []
    for group in groups:
        name = group["name"].replace('"', "'")
        desc = group["description"].replace('"', "'")
        tags = ", ".join(f'"{tag}"' for tag in group["tags"])
        rust_rows.append(
            "    Builtin {\n"
            f"        id: \"{group['id']}\",\n"
            f"        name: \"{name}\",\n"
            f"        description: \"{desc}\",\n"
            "        kind: \"library\",\n"
            f"        model: \"{group['model']}\",\n"
            f"        tags: &[{tags}],\n"
            f"        content: include_str!(\"../skills/{group['file']}\"),\n"
            "    },"
        )
    block = (
        "    // BEGIN studio-library（由 scripts/build_library_skills.py 生成，勿手改）\n"
        + "\n".join(rust_rows)
        + "\n    // END studio-library"
    )
    text = SKILLS_RS.read_text(encoding="utf-8")
    new_text, count = re.subn(
        r"    // BEGIN studio-library.*?// END studio-library",
        lambda _: block,
        text,
        flags=re.S,
    )
    if count != 1:
        raise SystemExit(f"skills.rs 标记区间替换失败：找到 {count} 处")
    SKILLS_RS.write_text(new_text, encoding="utf-8", newline="\n")

    total_entries = sum(group["content"].count("\n### ") for group in groups)
    print(f"生成 {len(groups)} 个模块库技能，共 {total_entries} 条，覆盖 {len(seen_ids)} 个条目。")


if __name__ == "__main__":
    main()
