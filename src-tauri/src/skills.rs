use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::SkillDraft;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillMeta {
    pub id: String,
    /// 实际展示名：有别名时用别名。
    pub name: String,
    /// 技能原本的名称（内置名或文件里的 name），编辑/恢复时使用。
    pub base_name: String,
    pub description: String,
    pub kind: String,
    pub model: String,
    pub tags: Vec<String>,
    pub built_in: bool,
    pub overridden: bool,
    pub alias: String,
    /// 文件夹技能：目录内 SKILL.md + references/scripts/agents 整体注入。
    pub folder: bool,
    pub file_count: usize,
    pub files: Vec<String>,
    /// 技能库分类（导入时按父文件夹写入；空 = 未分类）。
    #[serde(default)]
    pub category: String,
}

/// 展示层覆盖：不改内置或文件夹原始内容。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct SkillOverride {
    #[serde(default)]
    alias: String,
    #[serde(default)]
    category: String,
}

/// 文件夹技能的面板元数据；与原始参考文件分开保存。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct FolderMeta {
    #[serde(default)]
    description: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    tags: Vec<String>,
}

const OVERRIDES_FILE: &str = "skill-overrides.json";
const FOLDER_META_FILE: &str = "aico-skill.json";
const LEGACY_FOLDER_META_FILE: &str = "auteur-skill.json";
const ALIAS_MAX_CHARS: usize = 40;
const BUNDLED_SEED_MARKER: &str = ".aico-bundled-skills-v1";
const LEGACY_BUILTIN_MARKER: &str = ".aico-legacy-builtins-removed-v1";
const BUILTIN_LIBRARY_MARKER: &str = ".aico-builtin-library.hash";
/// 内置库技能统一前缀，升级/卸载时据此识别，用户技能（custom-）不受影响。
const BUILTIN_ID_PREFIX: &str = "builtin-";
/// 卸载器“删除应用数据”之前备份技能的位置（在 BUNDLEID 目录之外）。
const PRESERVED_DIR: &str = "AicoPreserved";

/// 0.29.27 起不再随安装包分发内置技能；首次启动清掉旧版本落盘的六个技能。
const LEGACY_BUILTIN_SKILL_IDS: &[&str] = &[
    "prompt-krea2",
    "prompt-moss",
    "prompt-qwen-image",
    "prompt-h3-video",
    "pipeline-comfyui-image",
    "manju-dashi",
];

struct Builtin {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    kind: &'static str,
    model: &'static str,
    tags: &'static [&'static str],
    content: &'static str,
}

const BUILTINS: &[Builtin] = &[];

const KINDS: &[&str] = &["core", "style", "pipeline", "library", "custom"];
const MAX_SKILL_BYTES: usize = 512 * 1024;
const MAX_FOLDER_TEXT_BYTES: usize = 1024 * 1024;
const MAX_FOLDER_BYTES: u64 = 8 * 1024 * 1024;
const MAX_FOLDER_FILES: usize = 200;
const SKIPPED_DIRS: &[&str] = &["node_modules", "__pycache__", ".git", "target"];

fn builtin(id: &str) -> Option<&'static Builtin> {
    BUILTINS.iter().find(|skill| skill.id == id)
}

fn normalize_kind(value: &str, fallback: &str) -> String {
    let value = value.trim();
    if KINDS.contains(&value) {
        value.to_string()
    } else if KINDS.contains(&fallback) {
        fallback.to_string()
    } else {
        "custom".into()
    }
}

fn skill_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("skills")
}

/// 一次性把用户技能 Markdown 中的旧品牌名迁到 Aico；只改文档文本，不动脚本与 sidecar。
pub fn migrate_brand_text(data_dir: &Path) {
    fn walk(dir: &Path, depth: usize) {
        if depth > 8 {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            if file_type.is_dir() {
                walk(&path, depth + 1);
            } else if file_type.is_file()
                && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
            {
                let Ok(raw) = fs::read_to_string(&path) else {
                    continue;
                };
                let next = raw
                    .replace("Auteur", "Aico")
                    .replace("auteur_", "aico_")
                    .replace("auteur.", "aico.");
                if next != raw {
                    let _ = fs::write(&path, next);
                }
            }
        }
    }
    walk(&skill_dir(data_dir), 0);
}

/// 清掉旧版本落盘的六个内置技能，并同步移除它们的覆盖项和启用状态。
pub fn purge_legacy_builtins(data_dir: &Path) -> Vec<String> {
    let root = skill_dir(data_dir);
    let marker = root.join(LEGACY_BUILTIN_MARKER);
    if marker.is_file() {
        return Vec::new();
    }
    let _ = fs::create_dir_all(&root);
    let mut removed = Vec::new();
    for id in LEGACY_BUILTIN_SKILL_IDS {
        let folder = root.join(id);
        let file = root.join(format!("{id}.md"));
        let mut touched = false;
        if folder.is_dir() {
            let _ = fs::remove_dir_all(&folder);
            touched = true;
        }
        if file.is_file() {
            let _ = fs::remove_file(&file);
            touched = true;
        }
        if touched && !folder.exists() && !file.exists() {
            removed.push((*id).to_string());
        }
    }
    if !removed.is_empty() {
        let mut overrides = load_overrides(data_dir);
        for id in &removed {
            overrides.remove(id);
        }
        let _ = save_overrides(data_dir, &overrides);
    }
    let _ = fs::remove_file(root.join(BUNDLED_SEED_MARKER));
    let still_there = LEGACY_BUILTIN_SKILL_IDS
        .iter()
        .any(|id| root.join(id).exists() || root.join(format!("{id}.md")).exists());
    if !still_there {
        let _ = fs::write(marker, "1");
    }
    removed
}

#[derive(Debug, Default)]
pub struct PreservedRestore {
    pub skills: usize,
    pub active_ids: Vec<String>,
}

fn copy_tree_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree_all(&entry.path(), &target)?;
        } else if entry.file_type()?.is_file() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// 卸载时勾选“删除应用数据”会连同技能一起清空；安装器会先把技能备份到
/// BUNDLEID 目录之外的 AicoPreserved，首次启动在这里恢复缺失的技能与启用状态。
pub fn restore_preserved(data_dir: &Path) -> Option<PreservedRestore> {
    let preserved = data_dir.parent()?.join(PRESERVED_DIR);
    if !preserved.is_dir() {
        return None;
    }
    let target = skill_dir(data_dir);
    fs::create_dir_all(&target).ok()?;
    let mut restored = 0usize;
    if let Ok(entries) = fs::read_dir(preserved.join("skills")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name.starts_with(BUILTIN_ID_PREFIX) {
                continue;
            }
            let destination = target.join(entry.file_name());
            if destination.exists() {
                continue;
            }
            let path = entry.path();
            let copied = if path.is_dir() {
                copy_tree_all(&path, &destination).is_ok()
            } else {
                fs::copy(&path, &destination).is_ok()
            };
            if copied {
                restored += 1;
            }
        }
    }
    if let Ok(raw) = fs::read_to_string(preserved.join(OVERRIDES_FILE)) {
        if let Ok(saved) = serde_json::from_str::<BTreeMap<String, SkillOverride>>(&raw) {
            let mut overrides = load_overrides(data_dir);
            let mut changed = false;
            for (id, value) in saved {
                if id.starts_with(BUILTIN_ID_PREFIX) {
                    continue;
                }
                if !overrides.contains_key(&id) {
                    overrides.insert(id, value);
                    changed = true;
                }
            }
            if changed {
                let _ = save_overrides(data_dir, &overrides);
            }
        }
    }
    let active_ids = fs::read_to_string(preserved.join("config.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|value| {
            value
                .get("agent")?
                .get("activeSkillIds")?
                .as_array()
                .cloned()
        })
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .filter(|id| !id.starts_with(BUILTIN_ID_PREFIX))
                .collect()
        })
        .unwrap_or_default();
    let _ = fs::remove_dir_all(&preserved);
    Some(PreservedRestore {
        skills: restored,
        active_ids,
    })
}

fn skill_file_path(data_dir: &Path, id: &str) -> Option<PathBuf> {
    if !safe_id(id) {
        return None;
    }
    Some(skill_dir(data_dir).join(format!("{id}.md")))
}

fn skill_folder_path(data_dir: &Path, id: &str) -> Option<PathBuf> {
    if !safe_id(id) {
        return None;
    }
    Some(skill_dir(data_dir).join(id))
}

fn folder_primary_file(folder: &Path) -> Option<PathBuf> {
    let direct = folder.join("SKILL.md");
    if direct.is_file() {
        return Some(direct);
    }
    let entries = fs::read_dir(folder).ok()?;
    entries.flatten().find_map(|entry| {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        (path.is_file() && name.eq_ignore_ascii_case("skill.md")).then_some(path)
    })
}

fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

fn overrides_path(data_dir: &Path) -> PathBuf {
    data_dir.join(OVERRIDES_FILE)
}

fn load_overrides(data_dir: &Path) -> BTreeMap<String, SkillOverride> {
    let Ok(raw) = fs::read_to_string(overrides_path(data_dir)) else {
        return BTreeMap::new();
    };
    let Ok(mut map) = serde_json::from_str::<BTreeMap<String, SkillOverride>>(&raw) else {
        return BTreeMap::new();
    };
    map.retain(|id, item| safe_id(id) && !(item.alias.is_empty() && item.category.is_empty()));
    map
}

fn save_overrides(data_dir: &Path, map: &BTreeMap<String, SkillOverride>) -> AppResult<()> {
    fs::create_dir_all(data_dir)?;
    let text = serde_json::to_string_pretty(map)
        .map_err(|error| AppError::msg(format!("保存技能覆盖失败：{error}")))?;
    fs::write(overrides_path(data_dir), format!("{text}\n"))?;
    Ok(())
}

fn normalize_alias(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn write_alias(data_dir: &Path, id: &str, alias: &str) -> AppResult<()> {
    let alias = normalize_alias(alias);
    if alias.chars().count() > ALIAS_MAX_CHARS {
        return Err(AppError::msg(format!(
            "显示名称不能超过 {ALIAS_MAX_CHARS} 个字符"
        )));
    }
    if alias.contains('/') {
        return Err(AppError::msg("显示名称不能包含 /"));
    }
    let mut overrides = load_overrides(data_dir);
    if alias.is_empty() {
        let empty_after_clear = overrides.get_mut(id).is_some_and(|entry| {
            entry.alias.clear();
            entry.category.is_empty()
        });
        if empty_after_clear {
            overrides.remove(id);
        }
    } else {
        let entry = overrides.entry(id.to_string()).or_default();
        entry.alias = alias;
    }
    save_overrides(data_dir, &overrides)
}

fn skill_exists(data_dir: &Path, id: &str) -> bool {
    builtin(id).is_some()
        || skill_file_path(data_dir, id).is_some_and(|path| path.is_file())
        || skill_folder_path(data_dir, id).is_some_and(|path| folder_primary_file(&path).is_some())
}

fn find_meta(data_dir: &Path, id: &str) -> Option<SkillMeta> {
    list_all(data_dir).into_iter().find(|item| item.id == id)
}

/// 只改显示名；内置、单文件、文件夹技能都写入同一份侧车覆盖层。
pub fn set_alias(data_dir: &Path, id: &str, alias: String) -> AppResult<SkillMeta> {
    if !skill_exists(data_dir, id) {
        return Err(AppError::msg("技能不存在"));
    }
    write_alias(data_dir, id, &alias)?;
    find_meta(data_dir, id).ok_or_else(|| AppError::msg("读取技能失败"))
}

fn one_line(value: &str) -> String {
    value
        .replace(['\r', '\n'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn take_chars(value: &str, max: usize) -> String {
    value.trim().chars().take(max).collect()
}

struct Parsed {
    name: Option<String>,
    description: Option<String>,
    kind: Option<String>,
    model: Option<String>,
    tags: Vec<String>,
    content: String,
}

fn parse(raw: &str) -> Parsed {
    let normalized = raw.replace("\r\n", "\n");
    let mut parsed = Parsed {
        name: None,
        description: None,
        kind: None,
        model: None,
        tags: Vec::new(),
        content: normalized.clone(),
    };
    let without_bom = normalized.strip_prefix('\u{feff}').unwrap_or(&normalized);
    let Some(rest) = without_bom.strip_prefix("---\n") else {
        return parsed;
    };
    let Some(end) = rest.find("\n---") else {
        return parsed;
    };
    let head = &rest[..end];
    parsed.content = rest[end + 4..].trim_start_matches('\n').to_string();
    for line in head.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim().trim_matches('"').trim();
        if value.is_empty() {
            continue;
        }
        match key.trim().to_ascii_lowercase().as_str() {
            "name" => parsed.name = Some(value.to_string()),
            "description" => parsed.description = Some(value.to_string()),
            "kind" => parsed.kind = Some(value.to_string()),
            "model" => parsed.model = Some(value.to_string()),
            "tags" => {
                parsed.tags = value
                    .split([',', '，'])
                    .map(str::trim)
                    .filter(|tag| !tag.is_empty())
                    .take(8)
                    .map(str::to_string)
                    .collect()
            }
            _ => {}
        }
    }
    parsed
}

fn serialize(
    name: &str,
    description: &str,
    kind: &str,
    model: &str,
    tags: &[String],
    content: &str,
) -> String {
    format!(
        "---\nname: {}\ndescription: {}\nkind: {}\nmodel: {}\ntags: {}\n---\n\n{}\n",
        one_line(name),
        one_line(description),
        one_line(kind),
        one_line(model),
        tags.join(", "),
        content.trim_end()
    )
}

fn meta_for(
    id: &str,
    parsed: Option<&Parsed>,
    builtin_meta: Option<&Builtin>,
    overridden: bool,
    alias: &str,
    folder: bool,
    files: Vec<String>,
) -> SkillMeta {
    let fallback_name = builtin_meta
        .map(|item| item.name.to_string())
        .unwrap_or_else(|| id.to_string());
    let base_name = parsed
        .and_then(|item| item.name.clone())
        .unwrap_or(fallback_name);
    let name = if alias.is_empty() {
        base_name.clone()
    } else {
        alias.to_string()
    };
    let fallback_description = builtin_meta
        .map(|item| item.description.to_string())
        .unwrap_or_default();
    let fallback_kind = builtin_meta.map(|item| item.kind).unwrap_or("custom");
    let fallback_model = builtin_meta
        .map(|item| item.model.to_string())
        .unwrap_or_else(|| "通用".into());
    let fallback_tags: Vec<String> = builtin_meta
        .map(|item| item.tags.iter().map(|tag| tag.to_string()).collect())
        .unwrap_or_default();
    SkillMeta {
        category: String::new(),
        id: id.to_string(),
        name,
        base_name,
        description: parsed
            .and_then(|item| item.description.clone())
            .unwrap_or(fallback_description),
        kind: normalize_kind(
            parsed.and_then(|item| item.kind.as_deref()).unwrap_or(""),
            fallback_kind,
        ),
        model: parsed
            .and_then(|item| item.model.clone())
            .unwrap_or(fallback_model),
        tags: parsed
            .map(|item| item.tags.clone())
            .filter(|tags| !tags.is_empty())
            .unwrap_or(fallback_tags),
        built_in: builtin_meta.is_some(),
        overridden,
        alias: alias.to_string(),
        folder,
        file_count: files.len(),
        files,
    }
}

fn read_file(data_dir: &Path, id: &str) -> Option<String> {
    let path = skill_file_path(data_dir, id)?;
    fs::read_to_string(path).ok()
}

fn collect_folder_files(root: &Path, dir: &Path, depth: usize, files: &mut Vec<String>) {
    if depth > 8 || files.len() >= MAX_FOLDER_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if files.len() >= MAX_FOLDER_FILES {
            break;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if is_folder_meta_file(&name) || name.starts_with('.') {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            if !SKIPPED_DIRS.iter().any(|skip| name.eq_ignore_ascii_case(skip)) {
                collect_folder_files(root, &path, depth + 1, files);
            }
        } else if file_type.is_file() && fs::read_to_string(&path).is_ok() {
            if let Ok(relative) = path.strip_prefix(root) {
                files.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

fn folder_file_rank(path: &str) -> u8 {
    if path.starts_with("references/") {
        0
    } else if !path.contains('/') {
        1
    } else if path.starts_with("agents/") {
        2
    } else if path.starts_with("scripts/") {
        3
    } else {
        4
    }
}

fn folder_text_files(folder: &Path) -> Vec<String> {
    let mut files = Vec::new();
    collect_folder_files(folder, folder, 0, &mut files);
    files.sort_by(|a, b| {
        folder_file_rank(a)
            .cmp(&folder_file_rank(b))
            .then_with(|| a.to_lowercase().cmp(&b.to_lowercase()))
    });
    files.dedup();
    let primary = folder_primary_file(folder).and_then(|path| {
        path.strip_prefix(folder)
            .ok()
            .map(|relative| relative.to_string_lossy().replace('\\', "/"))
    });
    if let Some(primary) = primary {
        if let Some(index) = files.iter().position(|item| item == &primary) {
            let item = files.remove(index);
            files.insert(0, item);
        }
    }
    files
}

fn is_folder_meta_file(name: &str) -> bool {
    name == FOLDER_META_FILE || name == LEGACY_FOLDER_META_FILE
}

fn read_folder_meta(folder: &Path) -> FolderMeta {
    [FOLDER_META_FILE, LEGACY_FOLDER_META_FILE]
        .iter()
        .find_map(|name| fs::read_to_string(folder.join(name)).ok())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_folder_meta(folder: &Path, meta: &FolderMeta) -> AppResult<()> {
    let text = serde_json::to_string_pretty(meta)
        .map_err(|error| AppError::msg(format!("保存技能文件夹元数据失败：{error}")))?;
    fs::write(folder.join(FOLDER_META_FILE), format!("{text}\n"))?;
    Ok(())
}

fn folder_meta_for(id: &str, folder: &Path, alias: &str) -> Option<SkillMeta> {
    let primary = folder_primary_file(folder)?;
    let raw = fs::read_to_string(primary).ok()?;
    let mut parsed = parse(&raw);
    let meta = read_folder_meta(folder);
    if !meta.description.trim().is_empty() {
        parsed.description = Some(meta.description.clone());
    }
    if !meta.kind.trim().is_empty() {
        parsed.kind = Some(meta.kind.clone());
    }
    if !meta.model.trim().is_empty() {
        parsed.model = Some(meta.model.clone());
    }
    if !meta.tags.is_empty() {
        parsed.tags = meta.tags.clone();
    }
    if parsed
        .description
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
    {
        parsed.description = Some(format!("文件夹技能：{id}"));
    }
    let files = folder_text_files(folder);
    Some(meta_for(id, Some(&parsed), None, false, alias, true, files))
}

/// 全部技能：内置 + 单文件自定义 + 文件夹技能。
pub fn list_all(data_dir: &Path) -> Vec<SkillMeta> {
    let overrides = load_overrides(data_dir);
    let builtin_count = BUILTINS.len();
    let mut items: Vec<SkillMeta> = BUILTINS
        .iter()
        .map(|item| {
            let raw = read_file(data_dir, item.id);
            let parsed = raw.as_deref().map(parse);
            meta_for(
                item.id,
                parsed.as_ref(),
                Some(item),
                parsed.is_some(),
                overrides
                    .get(item.id)
                    .map(|value| value.alias.as_str())
                    .unwrap_or(""),
                false,
                Vec::new(),
            )
        })
        .collect();
    let mut seen: HashSet<String> = BUILTINS.iter().map(|item| item.id.to_string()).collect();
    let mut file_skills: Vec<(String, String)> = Vec::new();
    let mut folder_skills: Vec<(String, PathBuf)> = Vec::new();
    if let Ok(entries) = fs::read_dir(skill_dir(data_dir)) {
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if file_type.is_dir() {
                let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                    continue;
                };
                if safe_id(&name) && folder_primary_file(&path).is_some() {
                    folder_skills.push((name, path));
                }
                continue;
            }
            if !file_type.is_file()
                || path.extension().and_then(|value| value.to_str()) != Some("md")
            {
                continue;
            }
            let Some(id) = path.file_stem().and_then(|value| value.to_str()) else {
                continue;
            };
            if !safe_id(id) || seen.contains(id) {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&path) {
                file_skills.push((id.to_string(), raw));
            }
        }
    }
    file_skills.sort_by(|a, b| a.0.cmp(&b.0));
    for (id, raw) in file_skills {
        if !seen.insert(id.clone()) {
            continue;
        }
        let parsed = parse(&raw);
        let alias = overrides
            .get(&id)
            .map(|value| value.alias.as_str())
            .unwrap_or("");
        items.push(meta_for(&id, Some(&parsed), None, false, alias, false, Vec::new()));
    }
    folder_skills.sort_by(|a, b| a.0.cmp(&b.0));
    for (id, path) in folder_skills {
        if !seen.insert(id.clone()) {
            continue;
        }
        let alias = overrides
            .get(&id)
            .map(|value| value.alias.as_str())
            .unwrap_or("");
        if let Some(meta) = folder_meta_for(&id, &path, alias) {
            items.push(meta);
        }
    }
    items[builtin_count..].sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    for item in &mut items {
        if let Some(over) = overrides.get(&item.id) {
            if !over.category.is_empty() {
                item.category = over.category.clone();
            }
        }
    }
    items
}

/// 写入技能分类（覆盖式）。
pub fn set_category(data_dir: &Path, id: &str, category: &str) -> AppResult<()> {
    let mut overrides = load_overrides(data_dir);
    overrides
        .entry(id.to_string())
        .or_default()
        .category = category.to_string();
    save_overrides(data_dir, &overrides)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryImportResult {
    pub imported: u32,
    pub skipped: u32,
    pub categories: u32,
}

/// 批量导入技能库：根目录下每个子文件夹 = 一个分类，
/// 分类里的 .md 文件与含 SKILL.md 的子文件夹各导入为一个技能。
/// 同名技能已存在时跳过，避免重复导入。
pub fn import_library(data_dir: &Path, root: &Path) -> AppResult<LibraryImportResult> {
    let (result, _) = import_library_inner(data_dir, root)?;
    Ok(result)
}

/// 安装包内置技能库：内容哈希变化时清掉旧内置技能并重新导入，用户技能不受影响。
/// 播种的技能默认关闭，由用户手动开启。
pub struct BuiltinSeedOutcome {
    pub imported: usize,
    pub removed: Vec<String>,
}

pub fn seed_builtin_library(data_dir: &Path, source: &Path) -> AppResult<BuiltinSeedOutcome> {
    if !source.is_dir() {
        return Err(AppError::msg(format!(
            "内置技能库资源不存在：{}",
            source.display()
        )));
    }
    let root = skill_dir(data_dir);
    fs::create_dir_all(&root)?;
    let hash = library_hash(source)?;
    let marker = root.join(BUILTIN_LIBRARY_MARKER);
    if fs::read_to_string(&marker)
        .ok()
        .is_some_and(|value| value.trim() == hash)
    {
        return Ok(BuiltinSeedOutcome {
            imported: 0,
            removed: Vec::new(),
        });
    }
    let removed = remove_builtin_skills(data_dir);
    let mut existing: HashSet<String> = list_all(data_dir)
        .into_iter()
        .map(|item| item.name)
        .collect();
    let mut imported = 0usize;
    let mut categories: Vec<PathBuf> = fs::read_dir(source)
        .map_err(|error| AppError::msg(format!("读取内置技能库失败：{error}")))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    categories.sort();
    for category_dir in categories {
        let Some(category) = category_dir.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let mut children: Vec<PathBuf> = fs::read_dir(&category_dir)
            .map_err(|error| AppError::msg(format!("读取内置分类失败：{error}")))?
            .flatten()
            .map(|entry| entry.path())
            .collect();
        children.sort();
        for child in children {
            if !child.is_file()
                || !child
                    .extension()
                    .and_then(|value| value.to_str())
                    .is_some_and(|value| matches!(value.to_lowercase().as_str(), "md" | "markdown" | "txt"))
            {
                continue;
            }
            let Some(file_name) = child.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let id = builtin_skill_id(category, file_name);
            let Ok(meta) = import_as(data_dir, &child, Some(id)) else {
                continue;
            };
            if existing.contains(&meta.name) {
                // 用户已有同名技能：不覆盖，也不计入内置库。
                let _ = delete(data_dir, &meta.id);
                continue;
            }
            existing.insert(meta.name.clone());
            set_category(data_dir, &meta.id, category)?;
            imported += 1;
        }
    }
    fs::write(marker, &hash)?;
    Ok(BuiltinSeedOutcome { imported, removed })
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn library_hash(source: &Path) -> AppResult<String> {
    fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> AppResult<()> {
        for entry in fs::read_dir(dir)?.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            if path.is_dir() {
                collect(&path, files)?;
            } else if path.is_file() {
                files.push(path);
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    collect(source, &mut files)?;
    files.sort_by_key(|path| {
        path.strip_prefix(source)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    });
    let mut hash = 0xcbf29ce484222325u64;
    for path in files {
        let relative = path
            .strip_prefix(source)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        hash = fnv1a_update(hash, relative.as_bytes());
        hash = fnv1a_update(hash, &[0]);
        if let Ok(bytes) = fs::read(&path) {
            hash = fnv1a_update(hash, &bytes);
        }
    }
    Ok(format!("{hash:016x}"))
}

fn builtin_skill_id(category: &str, file_name: &str) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    hash = fnv1a_update(hash, category.as_bytes());
    hash = fnv1a_update(hash, b"/");
    hash = fnv1a_update(hash, file_name.as_bytes());
    format!("{}{hash:016x}", BUILTIN_ID_PREFIX)
}

fn remove_builtin_skills(data_dir: &Path) -> Vec<String> {
    let root = skill_dir(data_dir);
    let Ok(entries) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut removed = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
        let id = if is_dir {
            name.clone()
        } else {
            name.strip_suffix(".md").unwrap_or(&name).to_string()
        };
        if !id.starts_with(BUILTIN_ID_PREFIX) {
            continue;
        }
        let path = entry.path();
        let ok = if is_dir {
            fs::remove_dir_all(&path).is_ok()
        } else {
            fs::remove_file(&path).is_ok()
        };
        if ok {
            removed.push(id);
        }
    }
    if !removed.is_empty() {
        let mut overrides = load_overrides(data_dir);
        let before = overrides.len();
        for id in &removed {
            overrides.remove(id);
        }
        if overrides.len() != before {
            let _ = save_overrides(data_dir, &overrides);
        }
    }
    let _ = fs::remove_file(root.join(".aico-builtin-library-v1"));
    removed
}

fn import_library_inner(
    data_dir: &Path,
    root: &Path,
) -> AppResult<(LibraryImportResult, Vec<String>)> {
    if !root.is_dir() {
        return Err(AppError::msg("请选择技能库根目录"));
    }
    let mut existing: HashSet<String> = list_all(data_dir)
        .into_iter()
        .map(|item| item.name)
        .collect();
    let mut result = LibraryImportResult {
        imported: 0,
        skipped: 0,
        categories: 0,
    };
    let mut imported_ids: Vec<String> = Vec::new();
    let mut categories: Vec<String> = Vec::new();
    let mut entries: Vec<PathBuf> = fs::read_dir(root)
        .map_err(|error| AppError::msg(format!("读取目录失败：{error}")))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    entries.sort();
    for category_dir in entries {
        let Some(category) = category_dir.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let mut saw_skill = false;
        let mut children: Vec<PathBuf> = fs::read_dir(&category_dir)
            .map_err(|error| AppError::msg(format!("读取分类失败：{error}")))?
            .flatten()
            .map(|entry| entry.path())
            .collect();
        children.sort();
        for child in children {
            let imported_meta = if child.is_dir() {
                if folder_primary_file(&child).is_none() {
                    continue;
                }
                import_folder(data_dir, &child).ok()
            } else if child.extension().and_then(|value| value.to_str())
                .is_some_and(|value| matches!(value.to_lowercase().as_str(), "md" | "markdown" | "txt"))
            {
                let stem = child
                    .file_stem()
                    .and_then(|value| value.to_str())
                    .unwrap_or("")
                    .to_string();
                if existing.contains(&stem) {
                    result.skipped += 1;
                    saw_skill = true;
                    continue;
                }
                import(data_dir, &child).ok()
            } else {
                None
            };
            if let Some(meta) = imported_meta {
                if existing.contains(&meta.name) {
                    // 重复导入：删除刚建的副本
                    let _ = delete(data_dir, &meta.id);
                    result.skipped += 1;
                    saw_skill = true;
                    continue;
                }
                existing.insert(meta.name.clone());
                set_category(data_dir, &meta.id, category)?;
                imported_ids.push(meta.id.clone());
                result.imported += 1;
                saw_skill = true;
            }
        }
        if saw_skill {
            categories.push(category.to_string());
        }
    }
    result.categories = categories.len() as u32;
    Ok((result, imported_ids))
}


/// 只返回设置里已开启的技能，顺序与 active_skill_ids 一致。
pub fn list_active(data_dir: &Path, ids: &[String]) -> Vec<SkillMeta> {
    let all = list_all(data_dir);
    let mut seen = HashSet::new();
    ids.iter()
        .filter(|id| seen.insert((*id).clone()))
        .filter_map(|id| {
            all.iter()
                .find(|item| &item.id == id)
                .cloned()
        })
        .collect()
}

pub fn read(data_dir: &Path, id: &str) -> Option<String> {
    if let Some(raw) = read_file(data_dir, id) {
        return Some(parse(&raw).content);
    }
    if let Some(item) = builtin(id) {
        return Some(item.content.to_string());
    }
    let folder = skill_folder_path(data_dir, id)?;
    let primary = folder_primary_file(&folder)?;
    fs::read_to_string(primary)
        .ok()
        .map(|raw| parse(&raw).content)
}

pub fn read_folder_file(data_dir: &Path, id: &str, relative: &str) -> AppResult<String> {
    let folder = skill_folder_path(data_dir, id).ok_or_else(|| AppError::msg("技能 ID 无效"))?;
    if folder_primary_file(&folder).is_none() {
        return Err(AppError::msg("技能文件夹不存在"));
    }
    let relative = relative.trim().trim_start_matches("./").replace('\\', "/");
    if relative.is_empty()
        || Path::new(&relative).is_absolute()
        || relative.split('/').any(|part| part == "..")
        || relative.split('/').last().is_some_and(is_folder_meta_file)
    {
        return Err(AppError::msg("文件路径无效"));
    }
    let target = folder.join(&relative);
    let folder_root = fs::canonicalize(&folder)
        .map_err(|_| AppError::msg("技能文件夹不存在"))?;
    let file = fs::canonicalize(&target).map_err(|_| AppError::msg("文件不存在"))?;
    if !file.starts_with(&folder_root) {
        return Err(AppError::msg("文件路径无效"));
    }
    let metadata = fs::metadata(&file)?;
    if metadata.len() > MAX_SKILL_BYTES as u64 {
        return Err(AppError::msg("技能文件不能超过 512KB"));
    }
    let text =
        fs::read_to_string(&file).map_err(|_| AppError::msg("技能文件必须是 UTF-8 文本"))?;
    let is_primary = folder_primary_file(&folder)
        .and_then(|path| fs::canonicalize(path).ok())
        .is_some_and(|primary| primary == file);
    Ok(if is_primary {
        parse(&text).content
    } else {
        text
    })
}

fn folder_content(folder: &Path) -> Option<String> {
    let primary = folder_primary_file(folder)?;
    let primary_relative = primary
        .strip_prefix(folder)
        .ok()?
        .to_string_lossy()
        .replace('\\', "/");
    let mut parts = Vec::new();
    let mut total = 0usize;
    let mut truncated = false;
    for relative in folder_text_files(folder) {
        let Ok(raw) = fs::read_to_string(folder.join(&relative)) else {
            continue;
        };
        let text = if relative == primary_relative {
            parse(&raw).content
        } else {
            raw
        };
        if text.trim().is_empty() {
            continue;
        }
        let block = format!("### 文件：{relative}\n\n{}\n", text.trim());
        if total + block.len() > MAX_SKILL_BYTES {
            truncated = true;
            break;
        }
        total += block.len();
        parts.push(block);
    }
    if parts.is_empty() {
        return None;
    }
    let mut output = parts.join("\n");
    if truncated {
        output.push_str("\n（技能文件夹超过 512KB，剩余文件未注入）\n");
    }
    Some(output)
}

pub fn combined_content(data_dir: &Path, ids: &[String]) -> String {
    let all = list_all(data_dir);
    let mut parts = Vec::new();
    for id in ids {
        let Some(meta) = all.iter().find(|item| &item.id == id) else {
            continue;
        };
        let content = if meta.folder {
            skill_folder_path(data_dir, id)
                .and_then(|folder| folder_content(&folder))
        } else {
            read(data_dir, id)
        };
        if let Some(content) = content.filter(|value| !value.trim().is_empty()) {
            parts.push(format!("## 技能：{}\n\n{}", meta.name, content.trim()));
        }
    }
    parts.join("\n\n---\n\n")
}

fn clean_tags(tags: Vec<String>) -> Vec<String> {
    let mut output = Vec::new();
    for tag in tags {
        let tag = take_chars(&tag, 32);
        if !tag.is_empty() && !output.contains(&tag) && output.len() < 8 {
            output.push(tag);
        }
    }
    output
}

pub fn save(data_dir: &Path, draft: SkillDraft) -> AppResult<SkillMeta> {
    let name = take_chars(&draft.name, 80);
    if name.is_empty() {
        return Err(AppError::msg("技能名称不能为空"));
    }
    let content = draft.content.trim();
    if content.is_empty() {
        return Err(AppError::msg("技能正文不能为空"));
    }
    if content.len() > MAX_SKILL_BYTES {
        return Err(AppError::msg("技能正文不能超过 512KB"));
    }
    let builtin_meta = draft.id.as_deref().and_then(builtin);
    let id = match draft.id.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => {
            if !safe_id(value) {
                return Err(AppError::msg("技能 ID 无效"));
            }
            value.to_string()
        }
        None => format!("custom-{}", &Uuid::new_v4().simple().to_string()[..8]),
    };
    if skill_folder_path(data_dir, &id)
        .is_some_and(|folder| folder_primary_file(&folder).is_some())
    {
        return Err(AppError::msg("文件夹技能不能在正文编辑器里保存"));
    }
    let kind = normalize_kind(
        &draft.kind,
        builtin_meta.map(|item| item.kind).unwrap_or("custom"),
    );
    let description = if draft.description.trim().is_empty() {
        builtin_meta
            .map(|item| item.description.to_string())
            .unwrap_or_default()
    } else {
        take_chars(&draft.description, 180)
    };
    let model = if draft.model.trim().is_empty() {
        builtin_meta
            .map(|item| item.model.to_string())
            .unwrap_or_else(|| "通用".into())
    } else {
        take_chars(&draft.model, 80)
    };
    let mut tags = clean_tags(draft.tags);
    if tags.is_empty() {
        if let Some(item) = builtin_meta {
            tags = item.tags.iter().map(|tag| tag.to_string()).collect();
        }
    }
    let path = skill_file_path(data_dir, &id).ok_or_else(|| AppError::msg("技能 ID 无效"))?;
    fs::create_dir_all(skill_dir(data_dir))?;
    fs::write(
        &path,
        serialize(&name, &description, &kind, &model, &tags, content),
    )?;
    let parsed = parse(&fs::read_to_string(&path)?);
    let alias = load_overrides(data_dir)
        .get(&id)
        .map(|value| value.alias.clone())
        .unwrap_or_default();
    Ok(meta_for(
        &id,
        Some(&parsed),
        builtin_meta,
        builtin_meta.is_some(),
        &alias,
        false,
        Vec::new(),
    ))
}

pub fn import(data_dir: &Path, path: &Path) -> AppResult<SkillMeta> {
    import_as(data_dir, path, None)
}

fn import_as(data_dir: &Path, path: &Path, id: Option<String>) -> AppResult<SkillMeta> {
    let metadata = fs::metadata(path).map_err(|_| AppError::msg("文件不存在或无法读取"))?;
    if !metadata.is_file() {
        return Err(AppError::msg("只能导入单个文件"));
    }
    if metadata.len() > MAX_SKILL_BYTES as u64 {
        return Err(AppError::msg("技能文件不能超过 512KB"));
    }
    let raw = fs::read_to_string(path).map_err(|_| AppError::msg("技能文件必须是 UTF-8 文本"))?;
    let parsed = parse(&raw);
    let fallback_name = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("导入的技能");
    let name = parsed.name.clone().unwrap_or_else(|| fallback_name.to_string());
    save(
        data_dir,
        SkillDraft {
            id,
            name,
            description: parsed
                .description
                .clone()
                .unwrap_or_else(|| format!("从 {fallback_name} 导入的自定义技能")),
            kind: parsed.kind.clone().unwrap_or_else(|| "custom".into()),
            model: parsed.model.clone().unwrap_or_else(|| "通用".into()),
            tags: parsed.tags,
            content: parsed.content,
        },
    )
}

fn inspect_folder(
    dir: &Path,
    depth: usize,
    files: &mut usize,
    bytes: &mut u64,
    text_bytes: &mut u64,
) -> AppResult<()> {
    if depth > 8 {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if is_folder_meta_file(&name) || name.starts_with('.') {
            continue;
        }
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            return Err(AppError::msg("技能文件夹不能包含符号链接"));
        }
        let path = entry.path();
        if file_type.is_dir() {
            if !SKIPPED_DIRS.iter().any(|skip| name.eq_ignore_ascii_case(skip)) {
                inspect_folder(&path, depth + 1, files, bytes, text_bytes)?;
            }
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        *files += 1;
        if *files > MAX_FOLDER_FILES {
            return Err(AppError::msg(format!(
                "技能文件夹不能超过 {MAX_FOLDER_FILES} 个文件"
            )));
        }
        let size = entry.metadata()?.len();
        *bytes += size;
        if *bytes > MAX_FOLDER_BYTES {
            return Err(AppError::msg("技能文件夹不能超过 8MB"));
        }
        if fs::read_to_string(&path).is_ok() {
            *text_bytes += size;
            if *text_bytes > MAX_FOLDER_TEXT_BYTES as u64 {
                return Err(AppError::msg("技能文件夹的文本内容不能超过 1MB"));
            }
        }
    }
    Ok(())
}

fn copy_folder_tree(src: &Path, dst: &Path) -> AppResult<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if is_folder_meta_file(&name) || name.starts_with('.') {
            continue;
        }
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            return Err(AppError::msg("技能文件夹不能包含符号链接"));
        }
        let target = dst.join(&name);
        if file_type.is_dir() {
            if SKIPPED_DIRS.iter().any(|skip| name.eq_ignore_ascii_case(skip)) {
                continue;
            }
            copy_folder_tree(&entry.path(), &target)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn folder_skill_id(data_dir: &Path, path: &Path) -> String {
    let mut slug = folder_slug(path);
    if slug.starts_with(BUILTIN_ID_PREFIX) {
        slug = format!("custom-{slug}");
    }
    available_skill_id(data_dir, &slug)
}

fn folder_slug(path: &Path) -> String {
    let raw = path
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut slug = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if ch == '-' || ch == '_' {
            slug.push(ch);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug
        .trim_matches('-')
        .chars()
        .take(60)
        .collect::<String>();
    if slug.is_empty() {
        format!("folder-{}", &Uuid::new_v4().simple().to_string()[..8])
    } else {
        slug
    }
}

fn available_skill_id(data_dir: &Path, base: &str) -> String {
    let taken = |id: &str| {
        builtin(id).is_some()
            || skill_file_path(data_dir, id).is_some_and(|path| path.exists())
            || skill_folder_path(data_dir, id).is_some_and(|path| path.exists())
    };
    if !taken(base) {
        return base.to_string();
    }
    loop {
        let id = format!("{base}-{}", &Uuid::new_v4().simple().to_string()[..6]);
        if !taken(&id) {
            return id;
        }
    }
}

pub fn import_folder(data_dir: &Path, path: &Path) -> AppResult<SkillMeta> {
    if !path.is_dir() {
        return Err(AppError::msg("只能导入技能文件夹"));
    }
    let primary = folder_primary_file(path)
        .ok_or_else(|| AppError::msg("技能文件夹里缺少 SKILL.md"))?;
    let mut files = 0usize;
    let mut bytes = 0u64;
    let mut text_bytes = 0u64;
    inspect_folder(path, 0, &mut files, &mut bytes, &mut text_bytes)?;
    let raw = fs::read_to_string(primary).map_err(|_| AppError::msg("SKILL.md 必须是 UTF-8 文本"))?;
    let parsed = parse(&raw);
    let source_meta = read_folder_meta(path);
    let id = folder_skill_id(data_dir, path);
    let destination = skill_folder_path(data_dir, &id)
        .ok_or_else(|| AppError::msg("技能 ID 无效"))?;
    fs::create_dir_all(skill_dir(data_dir))?;
    if let Err(error) = copy_folder_tree(path, &destination) {
        let _ = fs::remove_dir_all(&destination);
        return Err(error);
    }
    let kind_fallback = parsed.kind.as_deref().unwrap_or("");
    let meta = FolderMeta {
        description: if !source_meta.description.trim().is_empty() {
            take_chars(&source_meta.description, 180)
        } else {
            parsed
                .description
                .as_deref()
                .map(|value| take_chars(value, 180))
                .unwrap_or_else(|| format!("从文件夹「{id}」导入"))
        },
        kind: normalize_kind(
            if source_meta.kind.trim().is_empty() {
                kind_fallback
            } else {
                &source_meta.kind
            },
            "custom",
        ),
        model: if source_meta.model.trim().is_empty() {
            parsed
                .model
                .clone()
                .unwrap_or_else(|| "通用".into())
        } else {
            take_chars(&source_meta.model, 80)
        },
        tags: if source_meta.tags.is_empty() {
            clean_tags(parsed.tags.clone())
        } else {
            clean_tags(source_meta.tags.clone())
        },
    };
    if let Err(error) = save_folder_meta(&destination, &meta) {
        let _ = fs::remove_dir_all(&destination);
        return Err(error);
    }
    folder_meta_for(&id, &destination, "")
        .ok_or_else(|| AppError::msg("导入后读取技能失败"))
}

pub fn update_folder_meta(
    data_dir: &Path,
    id: &str,
    draft: crate::models::SkillFolderDraft,
) -> AppResult<SkillMeta> {
    let folder = skill_folder_path(data_dir, id).ok_or_else(|| AppError::msg("技能 ID 无效"))?;
    if folder_primary_file(&folder).is_none() {
        return Err(AppError::msg("技能文件夹不存在"));
    }
    let current = find_meta(data_dir, id).ok_or_else(|| AppError::msg("技能不存在"))?;
    let name = take_chars(&draft.name, 80);
    if name.is_empty() {
        return Err(AppError::msg("技能名称不能为空"));
    }
    let alias = if name == current.base_name {
        ""
    } else {
        name.as_str()
    };
    write_alias(data_dir, id, alias)?;
    let meta = FolderMeta {
        description: if draft.description.trim().is_empty() {
            current.description.clone()
        } else {
            take_chars(&draft.description, 180)
        },
        kind: normalize_kind(&draft.kind, &current.kind),
        model: if draft.model.trim().is_empty() {
            current.model.clone()
        } else {
            take_chars(&draft.model, 80)
        },
        tags: clean_tags(draft.tags),
    };
    let content = if draft.content.trim().is_empty() {
        None
    } else {
        if draft.content.len() > MAX_SKILL_BYTES {
            return Err(AppError::msg("技能正文不能超过 512KB"));
        }
        Some(draft.content.as_str())
    };
    save_folder_meta(&folder, &meta)?;
    if let Some(content) = content {
        let primary = folder_primary_file(&folder)
            .ok_or_else(|| AppError::msg("技能文件夹缺少 SKILL.md"))?;
        fs::write(primary, content)?;
    }
    find_meta(data_dir, id).ok_or_else(|| AppError::msg("读取技能失败"))
}

pub fn delete(data_dir: &Path, id: &str) -> AppResult<()> {
    if builtin(id).is_some() {
        return Err(AppError::msg("内置技能不能删除，只能关闭开关"));
    }
    let folder = skill_folder_path(data_dir, id).ok_or_else(|| AppError::msg("技能 ID 无效"))?;
    let file = skill_file_path(data_dir, id).ok_or_else(|| AppError::msg("技能 ID 无效"))?;
    let mut removed = false;
    if folder.exists() {
        let metadata = fs::symlink_metadata(&folder)?;
        if metadata.file_type().is_symlink() {
            fs::remove_file(&folder)?;
        } else {
            fs::remove_dir_all(&folder)?;
        }
        removed = true;
    }
    if file.exists() {
        fs::remove_file(&file)?;
        removed = true;
    }
    if !removed {
        return Err(AppError::msg("技能不存在"));
    }
    let mut overrides = load_overrides(data_dir);
    if overrides.remove(id).is_some() {
        save_overrides(data_dir, &overrides)?;
    }
    Ok(())
}

pub fn reset(data_dir: &Path, id: &str) -> AppResult<SkillMeta> {
    if builtin(id).is_none() {
        return Err(AppError::msg("只有内置技能可以恢复默认"));
    }
    let path = skill_file_path(data_dir, id).ok_or_else(|| AppError::msg("技能 ID 无效"))?;
    if path.exists() {
        fs::remove_file(path)?;
    }
    let mut overrides = load_overrides(data_dir);
    if overrides.remove(id).is_some() {
        save_overrides(data_dir, &overrides)?;
    }
    find_meta(data_dir, id).ok_or_else(|| AppError::msg("读取技能失败"))
}

#[cfg(test)]
mod skill_tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aico-skill-{label}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn folder_import_injects_references_and_alias_roundtrip() {
        let dir = temp_dir("folder");
        let source = temp_dir("folder-src");
        fs::write(
            source.join("SKILL.md"),
            "---
name: Folder Skill
description: Folder description
kind: core
model: TestModel
tags: 基础, 测试
---

# 用法

读取 references/notes.md。",
        )
        .unwrap();
        fs::create_dir_all(source.join("references")).unwrap();
        fs::write(source.join("references/notes.md"), "REFERENCE BODY").unwrap();
        fs::create_dir_all(source.join("scripts")).unwrap();
        fs::write(source.join("scripts/tool.py"), "print('tool')").unwrap();

        let imported = import_folder(&dir, &source).unwrap();
        assert!(imported.folder);
        assert_eq!(imported.file_count, 3);
        assert!(imported.files.contains(&"references/notes.md".to_string()));
        assert_eq!(imported.kind, "core");
        assert_eq!(imported.tags[0], "基础");
        assert!(read(&dir, &imported.id).unwrap().contains("读取 references"));
        let primary = read_folder_file(&dir, &imported.id, "SKILL.md").unwrap();
        assert!(primary.contains("读取 references"));
        assert!(!primary.contains("name: Folder Skill"));
        assert_eq!(
            read_folder_file(&dir, &imported.id, "references/notes.md").unwrap(),
            "REFERENCE BODY"
        );
        assert!(read_folder_file(&dir, &imported.id, "../chat.db").is_err());

        let content = combined_content(&dir, &[imported.id.clone()]);
        assert!(content.contains("## 技能：Folder Skill"));
        assert!(content.contains("### 文件：references/notes.md"));
        assert!(content.contains("REFERENCE BODY"));
        assert!(content.contains("print('tool')"));

        let renamed = set_alias(&dir, &imported.id, "文件夹别名".into()).unwrap();
        assert_eq!(renamed.name, "文件夹别名");
        let content = combined_content(&dir, &[imported.id.clone()]);
        assert!(content.contains("## 技能：文件夹别名"));

        delete(&dir, &imported.id).unwrap();
        assert!(list_all(&dir).iter().all(|item| item.id != imported.id));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&source);
    }

    #[test]
    fn folder_meta_controls_tags_and_display_name() {
        let dir = temp_dir("meta");
        let source = temp_dir("meta-src");
        fs::write(source.join("SKILL.md"), "---
name: Raw Name
---

Body").unwrap();
        let imported = import_folder(&dir, &source).unwrap();
        let updated = update_folder_meta(
            &dir,
            &imported.id,
            crate::models::SkillFolderDraft {
                name: "界面名称".into(),
                description: "面板简介".into(),
                kind: "core".into(),
                model: "Krea2".into(),
                tags: vec!["基础".into(), "Krea2".into()],
                content: "---\nname: Raw Name\n---\n\n新正文".into(),
            },
        )
        .unwrap();
        assert_eq!(updated.name, "界面名称");
        assert_eq!(updated.description, "面板简介");
        assert_eq!(updated.kind, "core");
        assert_eq!(updated.tags, vec!["基础".to_string(), "Krea2".to_string()]);
        assert!(read_folder_file(&dir, &imported.id, "SKILL.md")
            .unwrap()
            .contains("新正文"));
        let content = combined_content(&dir, &[imported.id.clone()]);
        assert!(content.contains("## 技能：界面名称"));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&source);
    }

    #[test]
    fn reads_legacy_folder_meta_sidecar() {
        let dir = temp_dir("legacy-meta");
        let source = temp_dir("legacy-meta-src");
        fs::write(source.join("SKILL.md"), "---\nname: Legacy\n---\n\nBody").unwrap();
        let imported = import_folder(&dir, &source).unwrap();
        let folder = skill_folder_path(&dir, &imported.id).unwrap();
        let _ = fs::remove_file(folder.join(FOLDER_META_FILE));
        fs::write(
            folder.join(LEGACY_FOLDER_META_FILE),
            r#"{"description":"旧简介","kind":"style","model":"Krea2","tags":["视频"]}"#,
        )
        .unwrap();
        let meta = read_folder_meta(&folder);
        assert_eq!(meta.description, "旧简介");
        assert_eq!(meta.tags, vec!["视频".to_string()]);
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&source);
    }

    #[test]
    fn custom_alias_roundtrip_without_disable_state() {
        let dir = temp_dir("alias");
        let saved = save(
            &dir,
            SkillDraft {
                id: None,
                name: "电影感".into(),
                description: "测试".into(),
                kind: "style".into(),
                model: "通用".into(),
                tags: vec!["风格".into()],
                content: "正文".into(),
            },
        )
        .unwrap();
        let updated = set_alias(&dir, &saved.id, "我的电影感".into()).unwrap();
        assert_eq!(updated.name, "我的电影感");
        assert_eq!(updated.base_name, "电影感");
        let active = list_active(&dir, &[saved.id.clone()]);
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].name, "我的电影感");
        assert!(list_active(&dir, &[]).is_empty());
        let injected = combined_content(&dir, &[saved.id.clone()]);
        assert!(injected.contains("## 技能：我的电影感"));
        assert!(set_alias(&dir, &saved.id, "a/b".into()).is_err());
        assert!(set_alias(
            &dir,
            &saved.id,
            "长".repeat(ALIAS_MAX_CHARS + 1)
        )
        .is_err());
        assert!(set_alias(&dir, "custom-missing", "x".into()).is_err());
        assert!(reset(&dir, &saved.id).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn purge_legacy_builtins_removes_seeded_skills_and_overrides() {
        let dir = temp_dir("purge-builtins");
        for id in LEGACY_BUILTIN_SKILL_IDS {
            let folder = skill_dir(&dir).join(id);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("SKILL.md"), "# Legacy\n").unwrap();
        }
        fs::create_dir_all(skill_dir(&dir)).unwrap();
        fs::write(skill_dir(&dir).join("prompt-moss.md"), "legacy file").unwrap();
        let user_folder = skill_dir(&dir).join("my-skill");
        fs::create_dir_all(&user_folder).unwrap();
        fs::write(user_folder.join("SKILL.md"), "# Mine\n").unwrap();
        let mut overrides = BTreeMap::new();
        overrides.insert(
            "prompt-krea2".to_string(),
            SkillOverride {
                alias: "Krea2".into(),
                category: String::new(),
            },
        );
        overrides.insert(
            "my-skill".to_string(),
            SkillOverride {
                alias: "我的".into(),
                category: "02-摄影".into(),
            },
        );
        save_overrides(&dir, &overrides).unwrap();

        let removed = purge_legacy_builtins(&dir);
        assert_eq!(removed.len(), 6);
        assert!(!skill_dir(&dir).join("prompt-krea2").exists());
        assert!(!skill_dir(&dir).join("prompt-moss.md").exists());
        assert!(skill_dir(&dir).join("my-skill/SKILL.md").is_file());
        let saved = load_overrides(&dir);
        assert!(!saved.contains_key("prompt-krea2"));
        assert_eq!(saved.get("my-skill").unwrap().category, "02-摄影");
        assert!(skill_dir(&dir).join(LEGACY_BUILTIN_MARKER).is_file());
        assert!(purge_legacy_builtins(&dir).is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn edits_file_skill_content_roundtrip() {
        let dir = temp_dir("edit-content");
        let created = save(
            &dir,
            crate::models::SkillDraft {
                id: None,
                name: "Editable".into(),
                description: "desc".into(),
                kind: "custom".into(),
                model: "通用".into(),
                tags: vec!["基础".into()],
                content: "old body".into(),
            },
        )
        .unwrap();
        let updated = save(
            &dir,
            crate::models::SkillDraft {
                id: Some(created.id.clone()),
                name: "Editable".into(),
                description: "desc".into(),
                kind: "custom".into(),
                model: "通用".into(),
                tags: vec!["基础".into()],
                content: "new body".into(),
            },
        )
        .unwrap();
        assert_eq!(updated.id, created.id);
        let raw = read(&dir, &created.id).unwrap();
        assert!(raw.contains("new body"));
        assert!(!raw.contains("old body"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn seeds_builtin_library_once_and_replaces_on_change() {
        let dir = temp_dir("builtin-library");
        let source = temp_dir("builtin-library-src");
        fs::create_dir_all(source.join("01-核心提示词")).unwrap();
        fs::write(
            source.join("01-核心提示词/alpha.md"),
            "---\nname: Alpha Skill\n---\n\nAlpha body",
        )
        .unwrap();
        fs::create_dir_all(source.join("02-摄影与人像")).unwrap();
        fs::write(
            source.join("02-摄影与人像/gamma.md"),
            "---\nname: Gamma Skill\n---\n\nGamma body",
        )
        .unwrap();

        let first = seed_builtin_library(&dir, &source).unwrap();
        assert_eq!(first.imported, 2);
        assert!(first.removed.is_empty());
        let items = list_all(&dir);
        assert_eq!(items.len(), 2);
        assert!(items
            .iter()
            .all(|item| item.id.starts_with(BUILTIN_ID_PREFIX)));
        assert_eq!(load_overrides(&dir).len(), 2);
        assert!(skill_dir(&dir).join(BUILTIN_LIBRARY_MARKER).is_file());

        let again = seed_builtin_library(&dir, &source).unwrap();
        assert_eq!(again.imported, 0);
        assert!(again.removed.is_empty());

        save(
            &dir,
            crate::models::SkillDraft {
                id: Some("custom-user".into()),
                name: "User Skill".into(),
                description: "mine".into(),
                kind: "custom".into(),
                model: "通用".into(),
                tags: Vec::new(),
                content: "mine".into(),
            },
        )
        .unwrap();

        fs::write(
            source.join("02-摄影与人像/delta.md"),
            "---\nname: Delta Skill\n---\n\nDelta body",
        )
        .unwrap();
        let updated = seed_builtin_library(&dir, &source).unwrap();
        assert_eq!(updated.imported, 3);
        assert_eq!(updated.removed.len(), 2);
        let items = list_all(&dir);
        assert_eq!(items.len(), 4);
        assert!(items.iter().any(|item| item.id == "custom-user"));
        assert!(items.iter().any(|item| item.name == "Delta Skill"));

        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&source);
    }

    #[test]
    fn bundled_library_resources_are_complete() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/builtin-skills");
        let categories: Vec<PathBuf> = fs::read_dir(&source)
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        assert_eq!(categories.len(), 13);
        let mut total = 0;
        for category in categories {
            total += fs::read_dir(&category)
                .unwrap()
                .flatten()
                .filter(|entry| {
                    entry
                        .path()
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
                })
                .count();
        }
        assert_eq!(total, 88);
    }

    #[test]
    fn restore_preserved_recovers_skills_after_data_wipe() {
        let parent = temp_dir("restore-parent");
        let dir = parent.join("com.aico.desktop");
        fs::create_dir_all(&dir).unwrap();
        let preserved = parent.join(PRESERVED_DIR);
        fs::create_dir_all(preserved.join("skills/my-skill/references")).unwrap();
        fs::write(preserved.join("skills/my-skill/SKILL.md"), "# Mine\n").unwrap();
        fs::write(
            preserved.join("skills/my-skill/references/notes.md"),
            "notes",
        )
        .unwrap();
        fs::write(preserved.join("skills/builtin-abc.md"), "# Builtin\n").unwrap();
        fs::write(
            preserved.join("skills").join(BUILTIN_LIBRARY_MARKER),
            "deadbeef",
        )
        .unwrap();
        fs::write(
            preserved.join(OVERRIDES_FILE),
            r#"{"my-skill":{"alias":"我的","category":"02-摄影"},"builtin-abc":{"alias":"","category":"01-核心"}}"#,
        )
        .unwrap();
        fs::write(
            preserved.join("config.json"),
            r#"{"agent":{"activeSkillIds":["my-skill","gone","builtin-abc"]}}"#,
        )
        .unwrap();

        let restore = restore_preserved(&dir).unwrap();
        assert_eq!(restore.skills, 1);
        assert_eq!(restore.active_ids, vec!["my-skill", "gone"]);
        assert!(skill_dir(&dir).join("my-skill/SKILL.md").is_file());
        assert!(skill_dir(&dir)
            .join("my-skill/references/notes.md")
            .is_file());
        assert!(!skill_dir(&dir).join("builtin-abc.md").exists());
        assert!(!skill_dir(&dir).join(BUILTIN_LIBRARY_MARKER).exists());
        let overrides = load_overrides(&dir);
        assert_eq!(overrides.get("my-skill").unwrap().category, "02-摄影");
        assert!(!overrides.contains_key("builtin-abc"));
        assert!(!preserved.exists());
        assert!(restore_preserved(&dir).is_none());

        let _ = fs::remove_dir_all(&parent);
    }

    #[test]
    fn folder_import_never_uses_reserved_builtin_prefix() {
        let dir = temp_dir("reserved-prefix");
        let parent = temp_dir("reserved-prefix-src");
        let folder = parent.join("builtin-demo");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("SKILL.md"), "---\nname: Reserved\n---\n\nBody").unwrap();
        let imported = import_folder(&dir, &folder).unwrap();
        assert!(imported.id.starts_with("custom-"));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&parent);
    }

    #[test]
    fn import_folder_rejects_missing_skill_md_and_traversal() {
        let dir = temp_dir("reject");
        let source = temp_dir("reject-src");
        assert!(import_folder(&dir, &source).is_err());
        fs::write(source.join("SKILL.md"), "Body").unwrap();
        let imported = import_folder(&dir, &source).unwrap();
        assert!(read_folder_file(&dir, &imported.id, "../chat.db").is_err());
        assert!(read_folder_file(&dir, &imported.id, FOLDER_META_FILE).is_err());
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&source);
    }

    #[test]
    fn import_library_groups_by_folder_and_skips_duplicates() {
        let dir = temp_dir("library");
        let root = temp_dir("library-src");
        let first = root.join("01-核心提示词");
        fs::create_dir_all(&first).unwrap();
        fs::write(first.join("alpha.md"), "---\nname: Alpha Skill\n---\n\nAlpha body").unwrap();
        fs::write(first.join("beta.md"), "---\nname: Beta Skill\n---\n\nBeta body").unwrap();
        let second = root.join("02-摄影与人像");
        fs::create_dir_all(&second).unwrap();
        fs::write(second.join("gamma.md"), "---\nname: Gamma Skill\n---\n\nGamma body").unwrap();
        let sub = second.join("sub-skill");
        fs::create_dir_all(&sub).unwrap();
        fs::write(sub.join("SKILL.md"), "---\nname: Sub Skill\n---\n\nSub body").unwrap();
        let empty = root.join("03-空分类");
        fs::create_dir_all(&empty).unwrap();
        fs::write(empty.join("cover.png"), "not a skill").unwrap();

        let result = import_library(&dir, &root).unwrap();
        assert_eq!(result.imported, 4);
        assert_eq!(result.skipped, 0);
        assert_eq!(result.categories, 2);

        let items = list_all(&dir);
        let category_of = |name: &str| {
            items
                .iter()
                .find(|item| item.name == name)
                .map(|item| item.category.clone())
                .unwrap()
        };
        assert_eq!(category_of("Alpha Skill"), "01-核心提示词");
        assert_eq!(category_of("Beta Skill"), "01-核心提示词");
        assert_eq!(category_of("Gamma Skill"), "02-摄影与人像");
        assert_eq!(category_of("Sub Skill"), "02-摄影与人像");

        let again = import_library(&dir, &root).unwrap();
        assert_eq!(again.imported, 0);
        assert_eq!(again.skipped, 4);
        assert_eq!(list_all(&dir).len(), items.len());

        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&root);
    }
}
