import { useCallback, useEffect, useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  FileUp,
  FolderUp,
  LibraryBig,
  Loader2,
  Pencil,
  Plus,
  RotateCcw,
  Search,
  Trash2,
} from "lucide-react";
import { MarkdownContent } from "@/components/chat/MarkdownContent";
import { Button } from "@/components/ui/button";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { SkillCard } from "@/components/skills/SkillCard";
import { SkillRenameDialog } from "@/components/skills/SkillRenameDialog";
import { groupOf } from "@/components/skills/skillGroups";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { cn } from "@/lib/utils";
import { useConfigStore } from "@/stores/configStore";
import type { SkillDraft, SkillKind, SkillMeta } from "@/types";
import { SectionShell } from "./SectionShell";

const KIND_OPTIONS: { value: SkillKind; label: string }[] = [
  { value: "custom", label: "自定义" },
  { value: "core", label: "基础" },
  { value: "style", label: "风格" },
  { value: "library", label: "模块库" },
  { value: "pipeline", label: "流程" },
];

const emptyDraft = (): SkillDraft => ({
  id: null,
  name: "",
  description: "",
  kind: "custom",
  model: "通用",
  tags: [],
  content: "",
});

const categoryKeyOf = (skill: SkillMeta) =>
  skill.category?.trim() || groupOf(skill);

const categoryLabelOf = (key: string) =>
  key.replace(/^\d+\s*[-_.、]\s*/, "").trim() || key;

const categoryRankOf = (key: string) => {
  const match = /^(\d+)/.exec(key);
  return match ? Number(match[1]) : 999;
};

const primaryFileOf = (skill: SkillMeta) =>
  skill.files?.find((name) => name.toLowerCase() === "skill.md") ?? "SKILL.md";

export function SkillsView() {
  const activeSkillIds = useConfigStore(
    (state) => state.settings.agent.activeSkillIds,
  );
  const updateSettings = useConfigStore((state) => state.updateSettings);
  const [skills, setSkills] = useState<SkillMeta[]>([]);
  const [loading, setLoading] = useState(true);
  const [importing, setImporting] = useState(false);
  const [query, setQuery] = useState("");
  const [selectedCategory, setSelectedCategory] = useState<string | null>(null);
  const [preview, setPreview] = useState<SkillMeta | null>(null);
  const [selectedFile, setSelectedFile] = useState("");
  const [content, setContent] = useState("");
  const [contentLoading, setContentLoading] = useState(false);
  const [editorOpen, setEditorOpen] = useState(false);
  const [editorSkill, setEditorSkill] = useState<SkillMeta | null>(null);
  const [form, setForm] = useState<SkillDraft>(emptyDraft);
  const [tagText, setTagText] = useState("");
  const [formLoading, setFormLoading] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<SkillMeta | null>(null);
  const [saving, setSaving] = useState(false);
  const [renameTarget, setRenameTarget] = useState<SkillMeta | null>(null);

  const refresh = useCallback(async () => {
    const items = await api.skillsAdminList();
    setSkills(items);
    setPreview((current) =>
      current ? items.find((item) => item.id === current.id) ?? null : null,
    );
    return items;
  }, []);

  useEffect(() => {
    let cancelled = false;
    api
      .skillsAdminList()
      .then((items) => {
        if (!cancelled) setSkills(items);
      })
      .catch((error) => {
        if (!cancelled) notify.error("加载技能失败", error);
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!preview?.folder) return;
    if (selectedFile && preview.files?.includes(selectedFile)) return;
    setSelectedFile(preview.files?.[0] ?? "SKILL.md");
  }, [preview, selectedFile]);

  const previewFile = preview?.folder
    ? selectedFile || preview.files?.[0] || "SKILL.md"
    : "";

  useEffect(() => {
    if (!preview) return;
    let cancelled = false;
    setContent("");
    setContentLoading(true);
    const request =
      preview.folder && previewFile
        ? api.skillReadFile(preview.id, previewFile)
        : api.skillRead(preview.id);
    request
      .then((text) => {
        if (!cancelled) setContent(text);
      })
      .catch((error) => {
        if (!cancelled) notify.error("读取技能失败", error);
      })
      .finally(() => {
        if (!cancelled) setContentLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [preview?.id, preview?.folder, previewFile]);

  const active = useMemo(
    () => activeSkillIds.filter((id) => skills.some((skill) => skill.id === id)),
    [activeSkillIds, skills],
  );

  const filtered = useMemo(() => {
    const keyword = query.trim().toLowerCase();
    if (!keyword) return skills;
    return skills.filter((skill) =>
      [skill.name, skill.description, skill.model, ...skill.tags].some(
        (value) => value.toLowerCase().includes(keyword),
      ),
    );
  }, [skills, query]);

  const categories = useMemo(() => {
    const map = new Map<string, SkillMeta[]>();
    for (const skill of filtered) {
      const key = categoryKeyOf(skill);
      const items = map.get(key);
      if (items) items.push(skill);
      else map.set(key, [skill]);
    }
    return [...map.entries()]
      .map(([key, items]) => ({
        key,
        label: categoryLabelOf(key),
        items: items.sort((a, b) => a.name.localeCompare(b.name, "zh")),
        enabled: items.filter((skill) => active.includes(skill.id)).length,
      }))
      .sort(
        (a, b) =>
          categoryRankOf(a.key) - categoryRankOf(b.key) ||
          a.key.localeCompare(b.key, "zh", { numeric: true }),
      );
  }, [filtered, active]);

  const selected =
    categories.find((item) => item.key === selectedCategory) ??
    categories[0] ??
    null;

  useEffect(() => {
    if (!categories.some((item) => item.key === selectedCategory)) {
      setSelectedCategory(categories[0]?.key ?? null);
    }
  }, [categories, selectedCategory]);

  const toggle = (id: string) => {
    if (active.includes(id)) {
      updateSettings({
        agent: { activeSkillIds: active.filter((item) => item !== id) },
      });
      return;
    }
    updateSettings({ agent: { activeSkillIds: [...active, id] } });
  };

  const copyContent = async () => {
    try {
      await navigator.clipboard.writeText(content);
      notify.success("技能内容已复制");
    } catch {
      notify.error("复制失败");
    }
  };

  const openPreview = (skill: SkillMeta) => {
    setPreview(skill);
    setSelectedFile(skill.folder ? skill.files?.[0] ?? "SKILL.md" : "");
  };

  const openEditor = (skill: SkillMeta | null) => {
    setEditorSkill(skill);
    setEditorOpen(true);
    if (!skill) {
      setForm(emptyDraft());
      setTagText("");
      setFormLoading(false);
      return;
    }
    setForm({
      id: skill.id,
      name: skill.folder ? skill.name : skill.baseName || skill.name,
      description: skill.description,
      kind: skill.kind,
      model: skill.model,
      tags: skill.tags,
      content: "",
    });
    setTagText(skill.tags.join(", "));
    setFormLoading(true);
    const request = skill.folder
      ? api.skillReadFile(skill.id, primaryFileOf(skill))
      : api.skillRead(skill.id);
    request
      .then((text) => {
        setForm((value) => ({ ...value, content: text }));
      })
      .catch((error) => notify.error("读取技能失败", error))
      .finally(() => setFormLoading(false));
  };

  const saveEditor = async () => {
    if (!form.name.trim() || saving) return;
    if (!editorSkill?.folder && !form.content.trim()) return;
    setSaving(true);
    try {
      const tags = tagText
        .split(/[,，]/)
        .map((tag) => tag.trim())
        .filter(Boolean);
      const saved = editorSkill?.folder
        ? await api.skillUpdateFolderMeta(editorSkill.id, {
            name: form.name,
            description: form.description,
            kind: form.kind,
            model: form.model,
            tags,
            content: form.content,
          })
        : await api.skillSave({ ...form, tags });
      await refresh();
      setEditorOpen(false);
      setPreview(saved);
      setSelectedFile(saved.folder ? saved.files?.[0] ?? "SKILL.md" : "");
      notify.success("技能已保存");
    } catch (error) {
      notify.error("保存技能失败", error);
    } finally {
      setSaving(false);
    }
  };

  const importSkill = async (folder: boolean) => {
    const selected = folder
      ? await open({ directory: true, multiple: false, title: "选择技能文件夹" })
      : await open({
          multiple: false,
          filters: [{ name: "技能文件", extensions: ["md", "markdown", "txt"] }],
        });
    if (!selected || Array.isArray(selected)) return;
    setImporting(true);
    try {
      const imported = folder
        ? await api.skillImportFolder(selected)
        : await api.skillImport(selected);
      await refresh();
      openEditor(imported);
      notify.success(
        folder ? "技能文件夹已导入" : "技能已导入",
        "设置名称和标签后保存",
      );
    } catch (error) {
      notify.error("导入技能失败", error);
    } finally {
      setImporting(false);
    }
  };

  const importLibrary = async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "选择技能库根目录（每个子文件夹为一个分类）",
    });
    if (!selected || Array.isArray(selected)) return;
    setImporting(true);
    try {
      const result = await api.skillImportLibrary(selected);
      await refresh();
      setSelectedCategory(null);
      notify.success(
        `已导入 ${result.imported} 个技能`,
        `${result.categories} 个分类${result.skipped ? `，跳过 ${result.skipped} 个重复` : ""}`,
      );
    } catch (error) {
      notify.error("导入技能库失败", error);
    } finally {
      setImporting(false);
    }
  };

  const deleteSkill = async () => {
    if (!deleteTarget) return;
    try {
      await api.skillDelete(deleteTarget.id);
      updateSettings({
        agent: {
          activeSkillIds: activeSkillIds.filter((id) => id !== deleteTarget.id),
        },
      });
      setDeleteTarget(null);
      setPreview(null);
      await refresh();
      notify.success("技能已删除");
    } catch (error) {
      notify.error("删除技能失败", error);
    }
  };

  const resetSkill = async () => {
    if (!preview) return;
    try {
      const reset = await api.skillReset(preview.id);
      await refresh();
      setPreview(reset);
      notify.success("已恢复内置版本");
    } catch (error) {
      notify.error("恢复失败", error);
    }
  };

  return (
    <SectionShell
      title="技能"
      description="按技能库文件夹分类展示，点击分类卡片查看其下技能。开关只决定技能能否被调用，可同时开启任意数量；真正注入只来自会话窗口的 / 选择和 Agent 固定技能，两边重复时只注入一次。"
    >
      <div className="flex flex-wrap items-center gap-2">
        <div className="relative w-full max-w-[280px]">
          <Search className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground/60" />
          <Input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="搜索名称、标签或模型"
            className="h-8 pl-8 text-[12px]"
          />
        </div>
        <div className="ml-auto flex items-center gap-2">
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <button
                type="button"
                disabled={importing}
                className="flex h-8 items-center gap-1.5 rounded-lg border border-border/70 px-3 text-[12px] text-foreground/80 hover:bg-muted/60 disabled:opacity-40"
              >
                {importing ? (
                  <Loader2 className="size-3.5 animate-spin" strokeWidth={1.6} />
                ) : (
                  <FileUp className="size-3.5" strokeWidth={1.6} />
                )}
                导入
              </button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuItem onSelect={() => void importLibrary()}>
                <LibraryBig /> 导入技能库（按文件夹分类）
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => void importSkill(false)}>
                <FileUp /> 导入技能文件
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => void importSkill(true)}>
                <FolderUp /> 导入技能文件夹
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
          <button
            type="button"
            onClick={() => openEditor(null)}
            className="flex h-8 items-center gap-1.5 rounded-lg bg-foreground px-3 text-[12px] font-medium text-background hover:opacity-85"
          >
            <Plus className="size-3.5" strokeWidth={1.8} /> 新建技能
          </button>
        </div>
      </div>

      <SkillRenameDialog
        skill={renameTarget}
        onClose={() => setRenameTarget(null)}
        onSaved={() => void refresh()}
      />

      {loading ? (
        <div className="mt-6 flex items-center gap-2 text-[11.5px] text-muted-foreground">
          <Loader2 className="size-3.5 animate-spin" /> 正在加载技能…
        </div>
      ) : categories.length === 0 ? (
        <p className="mt-8 rounded-xl border border-dashed border-border/70 px-4 py-10 text-center text-[11.5px] text-muted-foreground">
          {skills.length === 0
            ? "还没有技能。导入技能库或单个技能文件开始。"
            : "没有匹配的技能，换个关键词试试。"}
        </p>
      ) : (
        <>
          <div className="mt-6 grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
            {categories.map((category) => {
              const isSelected = selected?.key === category.key;
              const prefix = /^(\d+)/.exec(category.key)?.[1] ?? "";
              const ratio = category.items.length
                ? category.enabled / category.items.length
                : 0;
              return (
                <button
                  key={category.key}
                  type="button"
                  aria-pressed={isSelected}
                  onClick={() => setSelectedCategory(category.key)}
                  className={cn(
                    "rounded-xl border px-3.5 py-2.5 text-left transition-colors",
                    isSelected
                      ? "border-foreground/25 bg-muted/50"
                      : "border-border/60 bg-card/30 hover:border-border hover:bg-card/60",
                  )}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="flex min-w-0 items-baseline gap-2">
                      {prefix ? (
                        <span className="font-mono text-[10px] text-muted-foreground/45">
                          {prefix}
                        </span>
                      ) : null}
                      <span className="truncate text-[12.5px] font-medium">
                        {category.label}
                      </span>
                    </span>
                    <span className="shrink-0 text-[10px] text-muted-foreground/55">
                      {category.items.length}
                    </span>
                  </div>
                  <div className="mt-2 flex items-center gap-2">
                    <div className="h-0.5 flex-1 overflow-hidden rounded-full bg-border/60">
                      <div
                        className="h-full rounded-full bg-foreground/45 transition-[width]"
                        style={{ width: `${Math.round(ratio * 100)}%` }}
                      />
                    </div>
                    <span className="shrink-0 text-[9.5px] text-muted-foreground/55">
                      已启用 {category.enabled}
                    </span>
                  </div>
                </button>
              );
            })}
          </div>
          {selected ? (
            <section className="mt-7">
              <div className="flex items-baseline justify-between gap-3">
                <h2 className="text-[13px] font-medium">{selected.label}</h2>
                <span className="text-[10.5px] text-muted-foreground/65">
                  已启用 {selected.enabled} / {selected.items.length}
                </span>
              </div>
              <div className="mt-3 grid gap-2 sm:grid-cols-2">
                {selected.items.map((skill) => (
                  <SkillCard
                    key={skill.id}
                    skill={skill}
                    active={active.includes(skill.id)}
                    onToggle={() => toggle(skill.id)}
                    onPreview={() => openPreview(skill)}
                    onEdit={() =>
                      skill.builtIn ? setRenameTarget(skill) : openEditor(skill)
                    }
                    onDelete={() => setDeleteTarget(skill)}
                  />
                ))}
              </div>
            </section>
          ) : null}
        </>
      )}

      <Dialog open={Boolean(preview)} onOpenChange={(value) => !value && setPreview(null)}>
        <DialogContent className="max-w-2xl gap-0 p-0">
          <DialogHeader className="border-b border-border/70 px-6 py-4 pr-14">
            <DialogTitle className="flex flex-wrap items-center gap-2 text-[15px]">
              {preview?.name}
              {preview?.folder ? (
                <span className="rounded bg-muted px-1.5 py-0.5 text-[9px] font-normal text-muted-foreground">
                  文件夹 · {preview.fileCount ?? 0} 文件
                </span>
              ) : preview && !preview.builtIn ? (
                <span className="rounded bg-muted px-1.5 py-0.5 text-[9px] font-normal text-muted-foreground">
                  自定义
                </span>
              ) : preview?.overridden ? (
                <span className="rounded bg-muted px-1.5 py-0.5 text-[9px] font-normal text-muted-foreground">
                  已修改内置
                </span>
              ) : preview?.alias ? (
                <span className="rounded bg-muted px-1.5 py-0.5 text-[9px] font-normal text-muted-foreground">
                  已重命名
                </span>
              ) : null}
            </DialogTitle>
            <DialogDescription className="text-[11.5px]">
              {preview ? `${preview.model} · ${preview.description}` : ""}
            </DialogDescription>
          </DialogHeader>
          <div className="max-h-[58vh] min-h-[160px] overflow-y-auto px-6 py-5">
            {preview?.folder && preview.files?.length ? (
              <div className="mb-4 flex flex-wrap gap-1">
                {preview.files.map((file) => (
                  <button
                    key={file}
                    type="button"
                    title={file}
                    onClick={() => setSelectedFile(file)}
                    className={cn(
                      "max-w-full truncate rounded border px-2 py-1 text-left text-[10px] transition-colors",
                      selectedFile === file
                        ? "border-foreground/20 bg-muted text-foreground"
                        : "border-border/60 text-muted-foreground hover:bg-muted/50",
                    )}
                  >
                    {file}
                  </button>
                ))}
              </div>
            ) : null}
            {contentLoading ? (
              <div className="flex items-center gap-2 text-[11.5px] text-muted-foreground">
                <Loader2 className="size-3.5 animate-spin" /> 正在读取…
              </div>
            ) : content ? (
              <MarkdownContent content={content} />
            ) : (
              <p className="text-[11.5px] text-muted-foreground">技能内容为空。</p>
            )}
          </div>
          <div className="flex flex-wrap items-center gap-1 border-t border-border/70 px-4 py-3">
            <Button size="sm" variant="ghost" onClick={() => void copyContent()}>
              复制内容
            </Button>
            {preview ? (
              <Button size="sm" variant="ghost" onClick={() => openEditor(preview)}>
                <Pencil className="size-3.5" /> 编辑
              </Button>
            ) : null}
            {preview && !preview.builtIn ? (
              <Button
                size="sm"
                variant="ghost"
                className="text-muted-foreground hover:text-destructive"
                onClick={() => setDeleteTarget(preview)}
              >
                <Trash2 className="size-3.5" /> 删除
              </Button>
            ) : preview?.overridden || preview?.alias ? (
              <Button size="sm" variant="ghost" onClick={() => void resetSkill()}>
                <RotateCcw className="size-3.5" /> 恢复默认
              </Button>
            ) : null}
          </div>
        </DialogContent>
      </Dialog>

      <Dialog open={editorOpen} onOpenChange={(value) => !value && setEditorOpen(false)}>
        <DialogContent className="max-w-2xl">
          <DialogHeader>
            <DialogTitle className="text-[15px]">
              {editorSkill ? `编辑 · ${editorSkill.name}` : "新建技能"}
            </DialogTitle>
            <DialogDescription className="text-[11.5px]">
              {editorSkill?.folder
                ? "文件夹技能：可编辑面板信息与 SKILL.md 正文；references / scripts 等参考文件请直接编辑文件夹内的文件。"
                : editorSkill?.builtIn
                  ? "保存后会覆盖内置版本，原始内容仍可通过「恢复默认」找回。第一个标签决定分组。"
                  : "技能正文使用 Markdown。第一个标签决定技能页分组。"}
            </DialogDescription>
          </DialogHeader>
          {formLoading ? (
            <div className="flex items-center gap-2 py-6 text-[11.5px] text-muted-foreground">
              <Loader2 className="size-3.5 animate-spin" /> 正在读取技能内容…
            </div>
          ) : (
            <div className="space-y-3">
              <div className="grid grid-cols-2 gap-2">
                <div className="space-y-1">
                  <Label>名称</Label>
                  <Input
                    value={form.name}
                    maxLength={editorSkill?.folder ? 40 : 80}
                    onChange={(event) =>
                      setForm((value) => ({ ...value, name: event.target.value }))
                    }
                    placeholder="例如：Krea2提示词优化"
                  />
                </div>
                <div className="space-y-1">
                  <Label>类型</Label>
                  <select
                    value={form.kind}
                    onChange={(event) =>
                      setForm((value) => ({
                        ...value,
                        kind: event.target.value as SkillKind,
                      }))
                    }
                    className="h-9 w-full rounded-lg border border-input bg-background px-2.5 text-[12px] outline-none"
                  >
                    {KIND_OPTIONS.map((item) => (
                      <option key={item.value} value={item.value}>
                        {item.label}
                      </option>
                    ))}
                  </select>
                </div>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <div className="space-y-1">
                  <Label>适用模型</Label>
                  <Input
                    value={form.model}
                    onChange={(event) =>
                      setForm((value) => ({ ...value, model: event.target.value }))
                    }
                    placeholder="通用 / Krea2 / Qwen…"
                  />
                </div>
                <div className="space-y-1">
                  <Label>标签（逗号分隔，第一个决定分组）</Label>
                  <Input
                    value={tagText}
                    onChange={(event) => setTagText(event.target.value)}
                    placeholder="基础, Krea2, 提示词优化"
                  />
                </div>
              </div>
              <div className="space-y-1">
                <Label>简介</Label>
                <Input
                  value={form.description}
                  maxLength={180}
                  onChange={(event) =>
                    setForm((value) => ({
                      ...value,
                      description: event.target.value,
                    }))
                  }
                  placeholder="一句话说明这个技能解决什么问题"
                />
              </div>
              <div className="space-y-1">
                <Label>
                  {editorSkill?.folder ? "正文（SKILL.md）" : "正文（Markdown）"}
                </Label>
                <Textarea
                  rows={14}
                  value={form.content}
                  onChange={(event) =>
                    setForm((value) => ({
                      ...value,
                      content: event.target.value,
                    }))
                  }
                  placeholder={
                    editorSkill?.folder
                      ? "# 技能说明&#10;&#10;保存后会写回文件夹内的 SKILL.md…"
                      : "# 技能标题&#10;&#10;写下可执行的步骤、参数范围与示例…"
                  }
                  className="font-mono text-[11.5px] leading-relaxed"
                />
              </div>
              {editorSkill?.folder ? (
                <div className="rounded-lg border border-border/60 bg-muted/30 px-3 py-2 text-[10.5px] leading-relaxed text-muted-foreground">
                  这个技能包含 {editorSkill.fileCount ?? 0}{" "}
                  个文件；保存时只写回 SKILL.md，references / scripts 等参考文件不会被改动。
                </div>
              ) : null}
            </div>
          )}
          <div className="flex justify-end gap-2">
            <Button variant="ghost" onClick={() => setEditorOpen(false)}>
              取消
            </Button>
            <Button
              disabled={
                saving ||
                formLoading ||
                !form.name.trim() ||
                (!editorSkill?.folder && !form.content.trim())
              }
              onClick={() => void saveEditor()}
            >
              {saving ? <Loader2 className="size-3.5 animate-spin" /> : null}
              保存技能
            </Button>
          </div>
        </DialogContent>
      </Dialog>

      <AlertDialog
        open={Boolean(deleteTarget)}
        onOpenChange={(value) => !value && setDeleteTarget(null)}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>删除这个技能？</AlertDialogTitle>
            <AlertDialogDescription>
              「{deleteTarget?.name}」会从本机永久删除，无法撤销
              {deleteTarget?.folder ? "，文件夹内的参考文件也会一起删除" : ""}。
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction destructive onClick={() => void deleteSkill()}>
              删除
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </SectionShell>
  );
}
