import { useEffect, useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { openPath, revealItemInDir } from "@tauri-apps/plugin-opener";
import {
  Check,
  ChevronDown,
  Download,
  ExternalLink,
  FolderOpen,
  ImageOff,
  Loader2,
  MoreHorizontal,
  Play,
  RefreshCw,
  Search,
  Video,
  Wand2,
} from "lucide-react";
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
import { Button } from "@/components/ui/button";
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
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { GalleryCompareDialog } from "@/components/gallery/GalleryCompareDialog";
import { GallerySelectionBar } from "@/components/gallery/GallerySelectionBar";
import { assetUrl } from "@/lib/assets";
import { api } from "@/lib/api";
import { errorText, notify } from "@/lib/toast";
import { cn, formatBytes, formatRelativeTime } from "@/lib/utils";
import { useConfigStore } from "@/stores/configStore";
import { useImageContinueStore } from "@/stores/imageContinueStore";
import type { GalleryItem, GalleryScan, Project } from "@/types";
import { SectionShell } from "./SectionShell";

type SortMode = "newest" | "oldest" | "name";
type RangeMode = "all" | "today" | "7d" | "30d";

const SORT_LABELS: Record<SortMode, string> = {
  newest: "最新",
  oldest: "最早",
  name: "名称",
};

const RANGE_LABELS: Record<RangeMode, string> = {
  all: "全部",
  today: "今天",
  "7d": "7 天",
  "30d": "30 天",
};

const PAGE_SIZE = 240;

function startOfDaysAgo(days: number) {
  const date = new Date();
  date.setHours(0, 0, 0, 0);
  date.setDate(date.getDate() - days);
  return date.getTime();
}

export function GalleryView() {
  const updateSettings = useConfigStore((state) => state.updateSettings);
  const flushSettings = useConfigStore((state) => state.flushSettings);
  const [scan, setScan] = useState<GalleryScan | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<SortMode>("newest");
  const [range, setRange] = useState<RangeMode>("all");
  const [preview, setPreview] = useState<GalleryItem | null>(null);
  const [busy, setBusy] = useState<"import" | "delete" | null>(null);
  const [selecting, setSelecting] = useState(false);
  const [selectedPaths, setSelectedPaths] = useState<Set<string>>(new Set());
  const [compareOpen, setCompareOpen] = useState(false);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const [projects, setProjects] = useState<Project[]>([]);
  const [targetProject, setTargetProject] = useState("");

  const load = async () => {
    setLoading(true);
    setError(null);
    setSelecting(false);
    setSelectedPaths(new Set());
    setCompareOpen(false);
    try {
      const data = await api.galleryScan(PAGE_SIZE, 0);
      setScan(data);
    } catch (err) {
      setScan(null);
      setError(errorText(err));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
  }, []);

  const loadMore = async () => {
    if (!scan || loadingMore || scan.nextOffset >= scan.total) return;
    setLoadingMore(true);
    try {
      const data = await api.galleryScan(PAGE_SIZE, scan.nextOffset);
      setScan((value) => {
        if (!value) return data;
        const seen = new Set(value.items.map((item) => item.path));
        return {
          ...value,
          items: [
            ...value.items,
            ...data.items.filter((item) => !seen.has(item.path)),
          ],
          total: data.total,
          nextOffset: data.nextOffset,
          truncated: data.truncated,
        };
      });
    } catch (err) {
      notify.error("加载更多失败", err);
    } finally {
      setLoadingMore(false);
    }
  };

  useEffect(() => {
    void api
      .listProjects()
      .then(setProjects)
      .catch((err) => notify.error("加载项目失败", err));
  }, []);

  useEffect(() => {
    if (
      targetProject &&
      projects.length > 0 &&
      !projects.some((project) => project.id === targetProject)
    ) {
      setTargetProject("");
    }
  }, [projects, targetProject]);

  const chooseDir = async () => {
    const selectedDir = await open({
      directory: true,
      multiple: false,
      title: "选择 ComfyUI output 目录",
    });
    if (!selectedDir || Array.isArray(selectedDir)) return;
    updateSettings({ gallery: { outputDir: selectedDir } });
    await flushSettings();
    await load();
  };

  const visible = useMemo(() => {
    if (!scan) return [];
    const keyword = query.trim().toLowerCase();
    const since =
      range === "today"
        ? startOfDaysAgo(0)
        : range === "7d"
          ? startOfDaysAgo(7)
          : range === "30d"
            ? startOfDaysAgo(30)
            : 0;
    const items = scan.items.filter((item) => {
      if (since && item.modifiedAt < since) return false;
      if (!keyword) return true;
      return [item.name, item.model, item.workflow, item.prompt].some((value) =>
        value.toLowerCase().includes(keyword),
      );
    });
    return [...items].sort((a, b) => {
      if (sort === "name") return a.name.localeCompare(b.name, "zh-Hans-CN");
      return sort === "oldest" ? a.modifiedAt - b.modifiedAt : b.modifiedAt - a.modifiedAt;
    });
  }, [scan, query, sort, range]);

  const targetLabel = targetProject
    ? (projects.find((project) => project.id === targetProject)?.name ?? "项目")
    : "未分组";
  const allVisibleSelected =
    visible.length > 0 && visible.every((item) => selectedPaths.has(item.path));
  const selectedItems = useMemo(() => {
    const items = scan?.items ?? [];
    return [...selectedPaths]
      .map((path) => items.find((item) => item.path === path))
      .filter((item): item is GalleryItem => Boolean(item));
  }, [scan, selectedPaths]);
  const canCompare =
    selectedItems.length === 2 &&
    selectedItems.every((item) => item.kind === "image");
  const selectedOrder = useMemo(
    () => new Map([...selectedPaths].map((path, index) => [path, index + 1])),
    [selectedPaths],
  );

  const toggleSelected = (path: string) => {
    setSelectedPaths((value) => {
      const next = new Set(value);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  };

  const exitSelection = () => {
    setSelecting(false);
    setSelectedPaths(new Set());
    setCompareOpen(false);
  };

  const toggleAllVisible = () => {
    setSelectedPaths((value) => {
      const next = new Set(value);
      if (visible.every((item) => next.has(item.path))) {
        visible.forEach((item) => next.delete(item.path));
      } else {
        visible.forEach((item) => next.add(item.path));
      }
      return next;
    });
  };

  const openOriginal = async (item: GalleryItem) => {
    try {
      await openPath(item.path);
    } catch (err) {
      notify.error("无法打开原图", err);
    }
  };

  const reveal = async (item: GalleryItem) => {
    try {
      await revealItemInDir(item.path);
    } catch (err) {
      notify.error("无法打开文件夹", err);
    }
  };

  const importItem = async (item: GalleryItem) => {
    if (busy) return;
    setBusy("import");
    try {
      const asset = await api.galleryImport(item.path, targetProject || null);
      const next = { ...item, imported: true };
      setScan((value) =>
        value
          ? {
              ...value,
              items: value.items.map((entry) =>
                entry.path === item.path ? next : entry,
              ),
            }
          : value,
      );
      setPreview((value) => (value?.path === item.path ? next : value));
      notify.success("已存入资产库", `${asset.name} · ${targetLabel}`);
    } catch (err) {
      notify.error("存入资产库失败", err);
    } finally {
      setBusy(null);
    }
  };

  const saveSelected = async () => {
    const paths = [...selectedPaths];
    if (!paths.length || busy) return;
    setBusy("import");
    try {
      const report = await api.galleryImportMany(paths, targetProject || null);
      const importedPaths = new Set(report.imported.map((entry) => entry.path));
      setScan((value) =>
        value
          ? {
              ...value,
              items: value.items.map((entry) =>
                importedPaths.has(entry.path) ? { ...entry, imported: true } : entry,
              ),
            }
          : value,
      );
      const failedPaths = new Set(report.failed.map((entry) => entry.path));
      setSelectedPaths(failedPaths);
      if (report.failed.length > 0) {
        notify.warning(
          `已存入 ${report.imported.length} 个，${report.failed.length} 个失败`,
          report.failed[0]?.error,
        );
      } else {
        notify.success(
          `已存入 ${report.imported.length} 个文件`,
          `目标：${targetLabel}`,
        );
        exitSelection();
      }
    } catch (err) {
      notify.error("批量存入失败", err);
    } finally {
      setBusy(null);
    }
  };

  const deleteSelected = async () => {
    const paths = [...selectedPaths];
    if (!paths.length || busy) return;
    setBusy("delete");
    try {
      const report = await api.galleryDeleteFiles(paths);
      const deleted = new Set(report.deleted);
      setScan((value) =>
        value
          ? {
              ...value,
              items: value.items.filter((entry) => !deleted.has(entry.path)),
              total: Math.max(0, value.total - deleted.size),
            }
          : value,
      );
      if (preview && deleted.has(preview.path)) setPreview(null);
      const failedPaths = new Set(report.failed.map((entry) => entry.path));
      setSelectedPaths(failedPaths);
      if (report.failed.length > 0) {
        notify.warning(
          `已删除 ${report.deleted.length} 个，${report.failed.length} 个失败`,
          report.failed[0]?.error,
        );
      } else {
        notify.success(`已从磁盘删除 ${report.deleted.length} 个文件`);
        exitSelection();
      }
    } catch (err) {
      notify.error("批量删除失败", err);
    } finally {
      setBusy(null);
    }
  };

  return (
    <SectionShell
      title="图库"
      description="索引 ComfyUI 的输出目录，浏览历史生成的图片与视频；可多选批量存入指定项目的资产库、从磁盘批量删除，或选择两张图片滑动对比。"
    >
      <div className="sticky top-0 z-30 py-2">
        <div className="flex flex-wrap items-center gap-2 rounded-xl border border-border/70 bg-card/60 px-4 py-2 shadow-[0_6px_20px_rgba(0,0,0,0.06)] backdrop-blur-xl">
        <div className="relative">
          <Search className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground/60" />
          <Input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="搜索文件名、提示词或工作流"
            className="h-8 w-64 pl-8 text-[11.5px]"
          />
        </div>
        <div className="flex items-center gap-0.5 rounded-lg bg-muted/45 p-0.5">
          {(Object.keys(RANGE_LABELS) as RangeMode[]).map((key) => (
            <button
              key={key}
              type="button"
              onClick={() => setRange(key)}
              className={cn(
                "rounded-md px-2 py-1 text-[10.5px] transition-colors",
                range === key
                  ? "bg-background text-foreground shadow-sm"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {RANGE_LABELS[key]}
            </button>
          ))}
        </div>
        <div className="ml-auto flex items-center gap-1.5">
          <Button
            size="sm"
            variant={selecting ? "secondary" : "ghost"}
            className="h-7 px-2 text-[10.5px]"
            disabled={!visible.length}
            onClick={() => {
              if (selecting) exitSelection();
              else {
                setSelecting(true);
                setSelectedPaths(new Set());
              }
            }}
          >
            <Check className="size-3" /> {selecting ? "完成" : "选择"}
          </Button>
          <div className="flex items-center gap-0.5 rounded-lg bg-muted/45 p-0.5">
            {(Object.keys(SORT_LABELS) as SortMode[]).map((key) => (
              <button
                key={key}
                type="button"
                onClick={() => setSort(key)}
                className={cn(
                  "rounded-md px-2 py-1 text-[10.5px] transition-colors",
                  sort === key
                    ? "bg-background text-foreground shadow-sm"
                    : "text-muted-foreground hover:text-foreground",
                )}
              >
                {SORT_LABELS[key]}
              </button>
            ))}
          </div>
          <Button
            size="iconSm"
            variant="ghost"
            title="刷新"
            disabled={loading}
            onClick={() => void load()}
          >
            {loading ? (
              <Loader2 className="size-3 animate-spin" />
            ) : (
              <RefreshCw className="size-3" />
            )}
          </Button>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button size="iconSm" variant="ghost" title="图库选项">
                <MoreHorizontal className="size-4" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-56">
              <DropdownMenuItem onSelect={() => void chooseDir()}>
                <FolderOpen /> 选择目录…
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuLabel className="text-[10px] font-normal text-muted-foreground">
                存入资产库到
              </DropdownMenuLabel>
              <DropdownMenuItem onSelect={() => setTargetProject("")}>
                <span className="flex-1">未分组</span>
                {!targetProject ? <Check className="size-3.5" /> : null}
              </DropdownMenuItem>
              {projects.length ? (
                projects.map((project) => (
                  <DropdownMenuItem
                    key={project.id}
                    onSelect={() => setTargetProject(project.id)}
                  >
                    <span className="min-w-0 flex-1 truncate">{project.name}</span>
                    <span className="text-[9.5px] text-muted-foreground/60">
                      {project.assetCount}
                    </span>
                    {targetProject === project.id ? (
                      <Check className="size-3.5" />
                    ) : null}
                  </DropdownMenuItem>
                ))
              ) : (
                <DropdownMenuLabel className="text-[10px] font-normal text-muted-foreground">
                  还没有项目
                </DropdownMenuLabel>
              )}
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
        </div>

        {selecting ? (
          <GallerySelectionBar
          count={selectedPaths.size}
          allVisibleSelected={allVisibleSelected}
          busy={busy}
          targetLabel={targetLabel}
          canCompare={canCompare}
          onToggleAll={toggleAllVisible}
          onClear={() => setSelectedPaths(new Set())}
          onSave={() => void saveSelected()}
          onDelete={() => setDeleteOpen(true)}
          onCompare={() => setCompareOpen(true)}
          />
        ) : null}
      </div>

      {loading ? (
        <div className="mt-8 flex items-center gap-2 text-[11.5px] text-muted-foreground">
          <Loader2 className="size-3.5 animate-spin" /> 正在扫描目录并生成缩略图…
        </div>
      ) : error ? (
        <div className="mt-6 flex flex-col items-center justify-center rounded-xl border border-dashed border-border/70 px-6 py-14 text-center">
          <div className="flex size-10 items-center justify-center rounded-lg bg-muted/50 text-muted-foreground">
            <FolderOpen className="size-4.5" strokeWidth={1.5} />
          </div>
          <p className="mt-3 text-[12px] font-medium">还没有可用的输出目录</p>
          <p className="mt-1 max-w-md text-[11px] leading-relaxed text-muted-foreground">
            {error}
          </p>
          <Button size="sm" variant="outline" className="mt-4" onClick={() => void chooseDir()}>
            <FolderOpen className="size-3.5" /> 选择 ComfyUI output 目录
          </Button>
        </div>
      ) : visible.length === 0 ? (
        <div className="mt-6 flex flex-col items-center justify-center rounded-xl border border-dashed border-border/70 px-6 py-14 text-center">
          <ImageOff className="size-5 text-muted-foreground/60" />
          <p className="mt-2 text-[12px] font-medium">没有匹配的图片或视频</p>
          <p className="mt-1 text-[11px] text-muted-foreground">
            换个关键词或时间范围试试。
          </p>
        </div>
      ) : (
        <>
        <div className="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5">
          {visible.map((item) => (
            <button
              key={item.path}
              type="button"
              aria-pressed={selecting ? selectedPaths.has(item.path) : undefined}
              onClick={() => (selecting ? toggleSelected(item.path) : setPreview(item))}
              className={cn(
                "group relative aspect-square overflow-hidden rounded-lg border bg-muted/40 text-left transition-colors",
                selectedPaths.has(item.path)
                  ? "border-foreground/60 ring-2 ring-foreground/20"
                  : "border-border/70",
              )}
            >
              {item.thumbPath ? (
                <img
                  src={assetUrl(item.thumbPath)}
                  alt={item.name}
                  loading="lazy"
                  className="size-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
                />
              ) : item.kind === "video" ? (
                <video
                  src={assetUrl(item.path)}
                  muted
                  playsInline
                  preload="metadata"
                  className="size-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
                />
              ) : (
                <span className="flex size-full items-center justify-center text-muted-foreground">
                  <ImageOff className="size-5" />
                </span>
              )}
              {item.kind === "video" ? (
                <span className="pointer-events-none absolute inset-0 flex items-center justify-center">
                  <span className="flex size-8 items-center justify-center rounded-full bg-black/45 text-white/90 backdrop-blur-sm">
                    <Play className="size-3.5 translate-x-px" fill="currentColor" />
                  </span>
                </span>
              ) : null}
              {selecting ? (
                <span
                  className={cn(
                    "pointer-events-none absolute left-1.5 top-1.5 flex size-5 items-center justify-center rounded-full border text-background",
                    selectedPaths.has(item.path)
                      ? "border-foreground bg-foreground"
                      : "border-white/70 bg-black/35 text-transparent",
                  )}
                >
                  {selectedPaths.has(item.path) ? (
                    <span className="text-[9px] font-medium">
                      {selectedOrder.get(item.path)}
                    </span>
                  ) : (
                    <Check className="size-3 text-transparent" strokeWidth={3} />
                  )}
                </span>
              ) : item.imported ? (
                <span className="absolute left-1.5 top-1.5 flex size-5 items-center justify-center rounded-full bg-foreground text-background">
                  <Check className="size-3" strokeWidth={3} />
                </span>
              ) : null}
              <div className="pointer-events-none absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/70 to-transparent px-2 pb-1.5 pt-8 text-[9.5px] text-white/85 opacity-0 transition-opacity group-hover:opacity-100">
                <div className="truncate">{item.name}</div>
                {item.model || item.workflow ? (
                  <div className="truncate text-[8.5px] text-white/60">
                    {item.model || item.workflow}
                  </div>
                ) : null}
              </div>
            </button>
          ))}
        </div>
        {scan && scan.nextOffset < scan.total ? (
          <div className="mt-4 flex justify-center">
            <Button
              size="sm"
              variant="outline"
              disabled={loadingMore}
              onClick={() => void loadMore()}
            >
              {loadingMore ? (
                <Loader2 className="size-3.5 animate-spin" />
              ) : (
                <ChevronDown className="size-3.5" />
              )}
              加载更多（已显示 {scan.items.length} / {scan.total}）
            </Button>
          </div>
        ) : null}
        </>
      )}

      <Dialog open={Boolean(preview)} onOpenChange={(value) => !value && setPreview(null)}>
        <DialogContent className="max-w-3xl gap-0 p-0">
          <DialogHeader className="border-b border-border/70 px-6 py-4 pr-14">
            <DialogTitle className="truncate text-[15px]">{preview?.name}</DialogTitle>
            <DialogDescription className="text-[10.5px]">
              {preview
                ? [
                    preview.width && preview.height
                      ? `${preview.width} × ${preview.height}`
                      : "",
                    formatBytes(preview.size),
                    formatRelativeTime(preview.modifiedAt),
                  ]
                    .filter(Boolean)
                    .join(" · ")
                : ""}
            </DialogDescription>
          </DialogHeader>
          <div className="max-h-[60vh] overflow-y-auto">
            <div className="flex items-center justify-center bg-black/20">
              {preview?.kind === "video" ? (
                <video
                  src={assetUrl(preview.path)}
                  controls
                  autoPlay
                  className="max-h-[46vh] w-full bg-black object-contain"
                />
              ) : preview?.thumbPath ? (
                <img
                  src={assetUrl(preview.thumbPath)}
                  alt={preview.name}
                  className="max-h-[46vh] w-auto object-contain"
                />
              ) : (
                <div className="flex h-52 items-center justify-center text-muted-foreground">
                  <ImageOff className="size-6" />
                </div>
              )}
            </div>
            <div className="space-y-3 px-6 py-4">
              <div className="flex flex-wrap gap-2 text-[10.5px] text-muted-foreground">
                {preview?.kind === "video" ? (
                  <span className="inline-flex items-center gap-1 rounded bg-muted/60 px-1.5 py-0.5">
                    <Video className="size-3" /> 视频
                  </span>
                ) : null}
                {preview?.model ? (
                  <span className="rounded bg-muted/60 px-1.5 py-0.5">
                    模型 · {preview.model}
                  </span>
                ) : null}
                {preview?.workflow ? (
                  <span className="rounded bg-muted/60 px-1.5 py-0.5">
                    工作流 · {preview.workflow}
                  </span>
                ) : null}
                <span className="truncate rounded bg-muted/60 px-1.5 py-0.5">
                  {preview?.path}
                </span>
              </div>
              {preview?.prompt ? (
                <div>
                  <div className="text-[10px] font-medium text-muted-foreground">
                    提示词
                  </div>
                  <p className="mt-1 max-h-32 overflow-y-auto whitespace-pre-wrap rounded-lg bg-muted/35 px-2.5 py-2 text-[10.5px] leading-relaxed text-muted-foreground">
                    {preview.prompt}
                  </p>
                </div>
              ) : (
                <p className="text-[10.5px] text-muted-foreground/60">
                  {preview?.kind === "video"
                    ? "视频文件没有可读取的提示词元数据。"
                    : "这个文件没有可读取的 PNG 提示词元数据。"}
                </p>
              )}
            </div>
          </div>
          <div className="flex flex-wrap items-center gap-1 border-t border-border/70 px-4 py-3">
            {preview?.kind === "image" ? (
              <Button
                size="sm"
                variant="ghost"
                onClick={() => {
                  if (!preview) return;
                  const item = preview;
                  setPreview(null);
                  useImageContinueStore.getState().open({
                    name: item.name,
                    path: item.path,
                    thumbPath: item.thumbPath,
                    prompt: item.prompt,
                    projectId: targetProject || null,
                  });
                }}
              >
                <Wand2 className="size-3.5" /> 继续创作
              </Button>
            ) : null}
            <Button
              size="sm"
              variant="ghost"
              onClick={() => preview && void openOriginal(preview)}
            >
              <ExternalLink className="size-3.5" /> 打开原文件
            </Button>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => preview && void reveal(preview)}
            >
              <FolderOpen className="size-3.5" /> 在文件夹中显示
            </Button>
            <span className="ml-auto text-[10px] text-muted-foreground/70">
              存入至 {targetLabel}
            </span>
            <Button
              size="sm"
              variant="outline"
              disabled={Boolean(busy)}
              onClick={() => preview && void importItem(preview)}
            >
              {busy === "import" ? (
                <Loader2 className="size-3.5 animate-spin" />
              ) : preview?.imported ? (
                <Check className="size-3.5" />
              ) : (
                <Download className="size-3.5" />
              )}
              {preview?.imported ? "再次存入" : "存入资产"}
            </Button>
          </div>
        </DialogContent>
      </Dialog>

      <GalleryCompareDialog
        open={compareOpen}
        base={selectedItems[0] ?? null}
        overlay={selectedItems[1] ?? null}
        onClose={() => setCompareOpen(false)}
      />

      <AlertDialog open={deleteOpen} onOpenChange={setDeleteOpen}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              从磁盘删除 {selectedPaths.size} 个文件？
            </AlertDialogTitle>
            <AlertDialogDescription>
              所选图片或视频会从 ComfyUI 输出目录永久删除，无法恢复。已存入资产库的副本仍然保留。
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction destructive onClick={() => void deleteSelected()}>
              删除
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </SectionShell>
  );
}
