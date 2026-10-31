import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  AudioLines,
  BookOpen,
  Check,
  ChevronDown,
  Clapperboard,
  Columns2,
  Copy,
  FolderKanban,
  FolderPlus,
  ImagePlus,
  Images,
  Loader2,
  MoreHorizontal,
  Pause,
  PenLine,
  Pencil,
  Play,
  Plus,
  Search,
  Trash2,
  Video,
  Wand2,
  X,
} from "lucide-react";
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
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { GalleryCompareDialog } from "@/components/gallery/GalleryCompareDialog";
import { assetUrl } from "@/lib/assets";
import { api } from "@/lib/api";
import { hasComparableLineage } from "@/lib/assetCompare";
import { assetContinueSources } from "@/lib/imageContinue";
import { notify } from "@/lib/toast";
import { cn, formatBytes, formatRelativeTime } from "@/lib/utils";
import { useImageContinueStore } from "@/stores/imageContinueStore";
import { useUIStore } from "@/stores/uiStore";
import type {
  Asset,
  AssetKind,
  AssetLineage,
  AssetSubtype,
  Attachment,
  Project,
} from "@/types";
import { SectionShell } from "./SectionShell";
import {
  StoryboardDialog,
} from "@/components/storyboard/StoryboardDialog";
import { StoryboardGenerateDialog } from "@/components/storyboard/StoryboardGenerateDialog";
import { parseStoryboard } from "@/types";

const ASSET_PAGE_SIZE = 80;

const TABS: { kind: AssetKind; label: string; icon: typeof Images }[] = [
  { kind: "prompt", label: "提示词", icon: PenLine },
  { kind: "script", label: "剧本", icon: BookOpen },
  { kind: "storyboard", label: "分镜", icon: Clapperboard },
  { kind: "image", label: "图片", icon: Images },
  { kind: "video", label: "视频", icon: Video },
  { kind: "audio", label: "音频", icon: AudioLines },
];

const SUBTYPES: { value: AssetSubtype; label: string }[] = [
  { value: "character", label: "角色" },
  { value: "scene", label: "场景" },
  { value: "wardrobe", label: "服装" },
  { value: "prop", label: "道具" },
  { value: "other", label: "其他" },
];

const IMAGE_EXTENSIONS = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];
const VIDEO_EXTENSIONS = ["mp4", "webm", "mov", "m4v"];
const AUDIO_EXTENSIONS = ["mp3", "wav", "ogg", "m4a", "flac", "aac"];

let activeAudio: HTMLAudioElement | null = null;

type AssetSort = "newest" | "oldest" | "name";

const SORT_LABELS: Record<AssetSort, string> = {
  newest: "最新优先",
  oldest: "最早优先",
  name: "按名称",
};

function formatTime(seconds: number) {
  if (!Number.isFinite(seconds) || seconds <= 0) return "0:00";
  const value = Math.floor(seconds);
  return `${Math.floor(value / 60)}:${String(value % 60).padStart(2, "0")}`;
}

function toAttachment(asset: Asset): Attachment {
  return {
    id: asset.id,
    name: asset.name,
    mime: asset.mime,
    kind: "image",
    size: asset.size,
    width: asset.width,
    height: asset.height,
    path: asset.path,
    thumbPath: asset.thumbPath,
    createdAt: asset.createdAt,
  };
}

function AudioRow({
  asset,
  onDelete,
  selecting = false,
  selected = false,
  onToggle,
}: {
  asset: Asset;
  onDelete: () => void;
  selecting?: boolean;
  selected?: boolean;
  onToggle?: () => void;
}) {
  const audioRef = useRef<HTMLAudioElement>(null);
  const [playing, setPlaying] = useState(false);
  const [current, setCurrent] = useState(0);
  const [duration, setDuration] = useState(0);

  const toggle = () => {
    const audio = audioRef.current;
    if (!audio) return;
    if (audio.paused) {
      void audio.play().catch((error) => {
        notify.error("无法播放这个音频", error);
        setPlaying(false);
      });
    } else {
      audio.pause();
    }
  };

  return (
    <div
      onClick={() => {
        if (selecting) onToggle?.();
      }}
      className={cn(
        "rounded-xl border bg-card/40 px-4 py-3 transition-colors",
        selected
          ? "border-foreground/60 ring-2 ring-foreground/20"
          : "border-border/70",
        selecting && "cursor-pointer hover:bg-card/70",
      )}
    >
      <audio
        ref={audioRef}
        src={assetUrl(asset.path)}
        preload="metadata"
        onPlay={() => {
          if (activeAudio && activeAudio !== audioRef.current) activeAudio.pause();
          activeAudio = audioRef.current;
          setPlaying(true);
        }}
        onPause={() => setPlaying(false)}
        onEnded={() => setPlaying(false)}
        onTimeUpdate={(event) => setCurrent(event.currentTarget.currentTime)}
        onLoadedMetadata={(event) => setDuration(event.currentTarget.duration)}
      />
      <div className="flex items-center gap-3">
        <button
          type="button"
          onClick={(event) => {
            if (selecting) {
              event.stopPropagation();
              onToggle?.();
              return;
            }
            toggle();
          }}
          className={cn(
            "flex size-9 shrink-0 items-center justify-center rounded-full transition-colors",
            selecting
              ? selected
                ? "bg-foreground text-background"
                : "border border-border bg-muted/60 text-transparent"
              : "bg-muted/60 text-foreground/80 hover:bg-muted",
          )}
          aria-label={selecting ? (selected ? "取消选择" : "选择") : playing ? "暂停" : "播放"}
        >
          {selecting ? (
            <Check className="size-4" strokeWidth={3} />
          ) : playing ? (
            <Pause className="size-4" />
          ) : (
            <Play className="size-4 translate-x-px" />
          )}
        </button>
        <div className="min-w-0 flex-1">
          <div className="truncate text-[12.5px] font-medium">{asset.name}</div>
          <div className="mt-0.5 text-[10.5px] text-muted-foreground/70">
            {formatBytes(asset.size)} · {formatRelativeTime(asset.createdAt)}
          </div>
        </div>
        {!selecting ? (
          <Button
            size="iconSm"
            variant="ghost"
            className="text-muted-foreground/60 hover:text-destructive"
            onClick={(event) => {
              event.stopPropagation();
              onDelete();
            }}
            aria-label="删除音频"
          >
            <Trash2 className="size-3.5" />
          </Button>
        ) : null}
      </div>
      <div className="mt-2.5 flex items-center gap-2 pl-12">
        <div className="h-1 flex-1 overflow-hidden rounded-full bg-muted">
          <div
            className="h-full rounded-full bg-foreground/45 transition-[width] duration-150"
            style={{ width: duration > 0 ? `${Math.min(100, (current / duration) * 100)}%` : "0%" }}
          />
        </div>
        <span className="shrink-0 font-mono text-[9.5px] tabular-nums text-muted-foreground/60">
          {formatTime(current)} / {formatTime(duration)}
        </span>
      </div>
    </div>
  );
}

export function AssetsView() {
  const openLightbox = useUIStore((state) => state.openLightbox);
  const setPendingDraft = useUIStore((state) => state.setPendingDraft);
  const setView = useUIStore((state) => state.setView);
  const [tab, setTab] = useState<AssetKind>("prompt");
  const [subtype, setSubtype] = useState<AssetSubtype | "all">("all");
  const [projectFilter, setProjectFilter] = useState("all");
  const [assets, setAssets] = useState<Asset[]>([]);
  const [assetTotal, setAssetTotal] = useState(0);
  const [loadingMore, setLoadingMore] = useState(false);
  const [loading, setLoading] = useState(true);
  const [importing, setImporting] = useState(false);
  const [preview, setPreview] = useState<Asset | null>(null);
  const [deleting, setDeleting] = useState<Asset | null>(null);
  const [creating, setCreating] = useState(false);
  const [saving, setSaving] = useState(false);
  const [draft, setDraft] = useState({ title: "", model: "", content: "" });
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<AssetSort>("newest");
  const [editing, setEditing] = useState<Asset | null>(null);
  const [editDraft, setEditDraft] = useState({ name: "", model: "", content: "" });
  const [storyboardScript, setStoryboardScript] = useState<Asset | null>(null);
  const [storyboard, setStoryboard] = useState<Asset | null>(null);
  const [selecting, setSelecting] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [batchOpen, setBatchOpen] = useState(false);
  const [batchAssignOpen, setBatchAssignOpen] = useState(false);
  const [batchAssigning, setBatchAssigning] = useState(false);
  const [projects, setProjects] = useState<Project[]>([]);
  const [assignTarget, setAssignTarget] = useState<Asset | null>(null);
  const [assigning, setAssigning] = useState(false);
  const [compare, setCompare] = useState<{
    base: AssetLineage;
    overlay: Asset;
  } | null>(null);

  const activeProjectId =
    projectFilter !== "all" && projectFilter !== "unassigned"
      ? projectFilter
      : null;
  const projectLabel =
    projectFilter === "all"
      ? "全部项目"
      : projectFilter === "unassigned"
        ? "未分组"
        : projects.find((project) => project.id === projectFilter)?.name ??
          "项目";

  const refresh = useCallback(
    async (
      kind = tab,
      filter = subtype,
      project = projectFilter,
      queryText = query,
      sortMode = sort,
    ) => {
      setLoading(true);
      try {
        const unassigned = project === "unassigned";
        const projectId =
          project !== "all" && project !== "unassigned" ? project : null;
        if (kind === "image") {
          const page = await api.listAssetsPage(
            kind,
            filter !== "all" ? filter : null,
            projectId,
            unassigned,
            queryText,
            sortMode,
            ASSET_PAGE_SIZE,
            0,
          );
          setAssets(page.items);
          setAssetTotal(page.total);
        } else {
          const items = await api.listAssets(
            kind,
            null,
            projectId,
            unassigned,
          );
          setAssets(items);
          setAssetTotal(items.length);
        }
        void api.listProjects().then(setProjects).catch(() => undefined);
      } catch (error) {
        notify.error("加载资产失败", error);
      } finally {
        setLoading(false);
      }
    },
    [tab, subtype, projectFilter, query, sort],
  );

  const loadMore = async () => {
    if (tab !== "image" || loadingMore || assets.length >= assetTotal) return;
    setLoadingMore(true);
    try {
      const unassigned = projectFilter === "unassigned";
      const projectId =
        projectFilter !== "all" && projectFilter !== "unassigned"
          ? projectFilter
          : null;
      const page = await api.listAssetsPage(
        tab,
        subtype !== "all" ? subtype : null,
        projectId,
        unassigned,
        query,
        sort,
        ASSET_PAGE_SIZE,
        assets.length,
      );
      setAssets((items) => {
        const seen = new Set(items.map((item) => item.id));
        return [...items, ...page.items.filter((item) => !seen.has(item.id))];
      });
      setAssetTotal(page.total);
    } catch (error) {
      notify.error("加载更多资产失败", error);
    } finally {
      setLoadingMore(false);
    }
  };

  useEffect(() => {
    void api
      .listProjects()
      .then(setProjects)
      .catch((error) => notify.error("加载项目失败", error));
  }, []);

  useEffect(() => {
    if (
      projectFilter !== "all" &&
      projectFilter !== "unassigned" &&
      projects.length > 0 &&
      !projects.some((project) => project.id === projectFilter)
    ) {
      setProjectFilter("all");
    }
  }, [projects, projectFilter]);

  useEffect(() => {
    void refresh();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab, subtype, projectFilter]);

  useEffect(() => {
    if (tab !== "image") return;
    const timer = window.setTimeout(() => {
      void refresh();
    }, 280);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [query, sort, tab]);

  const selectProject = (value: string) => {
    setProjectFilter(value);
    setSubtype("all");
    setSelecting(false);
    setSelected(new Set());
  };

  const switchTab = (kind: AssetKind) => {
    setTab(kind);
    setSubtype("all");
    setSelecting(false);
    setSelected(new Set());
  };

  const importFiles = async () => {
    const isImage = tab === "image" || tab === "storyboard";
    const isVideo = tab === "video";
    const label = isImage ? "图片" : isVideo ? "视频" : "音频";
    const extensions = isImage
      ? IMAGE_EXTENSIONS
      : isVideo
        ? VIDEO_EXTENSIONS
        : AUDIO_EXTENSIONS;
    const selected = await open({
      multiple: true,
      filters: [{ name: label, extensions }],
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    if (!paths.length) return;
    setImporting(true);
    let imported = 0;
    for (const path of paths) {
      try {
        await api.importAsset(
          path,
          tab,
          tab === "image" && subtype !== "all" ? subtype : "other",
          activeProjectId,
        );
        imported += 1;
      } catch (error) {
        notify.error("导入失败", error);
      }
    }
    setImporting(false);
    if (imported > 0) {
      notify.success(`已导入 ${imported} 个${label}资产`);
      await refresh(tab, subtype);
    }
  };

  const createText = async () => {
    if (!draft.title.trim() || !draft.content.trim() || saving) return;
    if (tab !== "prompt" && tab !== "script") return;
    setSaving(true);
    try {
      await api.createTextAsset(
        tab,
        {
          title: draft.title.trim(),
          content: draft.content.trim(),
          model: draft.model.trim(),
          tags: draft.model.trim() ? [draft.model.trim()] : [],
        },
        activeProjectId,
      );
      setCreating(false);
      setDraft({ title: "", model: "", content: "" });
      notify.success(tab === "script" ? "剧本已保存" : "提示词已保存");
      await refresh();
    } catch (error) {
      notify.error("保存失败", error);
    } finally {
      setSaving(false);
    }
  };

  const updateSubtype = async (asset: Asset, next: AssetSubtype) => {
    if (asset.subtype === next) return;
    try {
      await api.updateAssetSubtype(asset.id, next);
      notify.success("已更新分类");
      await refresh(tab, subtype);
    } catch (error) {
      notify.error("更新分类失败", error);
    }
  };

  const startEditing = (asset: Asset) => {
    setEditing(asset);
    setEditDraft({ name: asset.name, model: asset.model, content: asset.content });
  };

  const saveEditing = async () => {
    if (!editing) return;
    const name = editDraft.name.trim();
    if (!name) return;
    if (
      (editing.kind === "prompt" || editing.kind === "script") &&
      !editDraft.content.trim()
    ) {
      return;
    }
    setSaving(true);
    try {
      const updated = await api.updateAsset(editing.id, {
        name,
        ...(editing.kind === "prompt" || editing.kind === "script"
          ? { content: editDraft.content, model: editDraft.model }
          : {}),
      });
      setAssets((items) => items.map((item) => (item.id === updated.id ? updated : item)));
      setPreview((item) => (item?.id === updated.id ? updated : item));
      setEditing(null);
      notify.success("资产已更新");
    } catch (error) {
      notify.error("更新失败", error);
    } finally {
      setSaving(false);
    }
  };

  const toggleSelected = (id: string) => {
    setSelected((value) => {
      const next = new Set(value);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const deleteSelected = async () => {
    setBatchOpen(false);
    const ids = [...selected];
    if (!ids.length) return;
    try {
      for (const id of ids) await api.deleteAsset(id);
      setAssets((items) => items.filter((item) => !selected.has(item.id)));
      setSelected(new Set());
      setSelecting(false);
      notify.success(`已删除 ${ids.length} 个资产`);
    } catch (error) {
      notify.error("批量删除失败", error);
      await refresh(tab, subtype);
    }
  };

  const openAssign = (asset: Asset) => {
    setAssignTarget(asset);
    api
      .listProjects()
      .then(setProjects)
      .catch((error) => notify.error("加载项目失败", error));
  };

  const assignToProject = async (project: Project) => {
    if (!assignTarget || assigning) return;
    setAssigning(true);
    try {
      await api.setAssetProject(assignTarget.id, project.id);
      notify.success("已归档到项目", project.name);
      setAssignTarget(null);
      await refresh();
    } catch (error) {
      notify.error("归档失败", error);
    } finally {
      setAssigning(false);
    }
  };

  const assignSelected = async (project: Project) => {
    if (batchAssigning || selected.size === 0) return;
    setBatchAssigning(true);
    const ids = [...selected];
    let failed = 0;
    for (const id of ids) {
      try {
        await api.setAssetProject(id, project.id);
      } catch {
        failed += 1;
      }
    }
    setBatchAssigning(false);
    setBatchAssignOpen(false);
    setSelected(new Set());
    setSelecting(false);
    if (failed > 0) {
      notify.error(`${failed} 个资产归档失败`);
    } else {
      notify.success(`已归档 ${ids.length} 个资产`, project.name);
    }
    await refresh();
  };

  const removeSelectedFromProject = async () => {
    if (batchAssigning || selected.size === 0 || !activeProjectId) return;
    setBatchAssigning(true);
    const ids = [...selected];
    let failed = 0;
    for (const id of ids) {
      try {
        await api.setAssetProject(id, null);
      } catch {
        failed += 1;
      }
    }
    setBatchAssigning(false);
    setSelected(new Set());
    setSelecting(false);
    if (failed > 0) {
      notify.error(`${failed} 个资产移出失败`);
    } else {
      notify.success(`已移出 ${ids.length} 个资产`, "可在「未分组」里找到");
    }
    await refresh();
  };

  const confirmDelete = async () => {
    if (!deleting) return;
    const asset = deleting;
    setDeleting(null);
    setPreview(null);
    try {
      await api.deleteAsset(asset.id);
      setAssets((items) => items.filter((item) => item.id !== asset.id));
      notify.success("资产已删除");
    } catch (error) {
      notify.error("删除失败", error);
    }
  };

  const copyPrompt = async (content: string) => {
    try {
      await navigator.clipboard.writeText(content);
      notify.success("内容已复制");
    } catch {
      notify.error("复制失败");
    }
  };

  const usePrompt = (content: string) => {
    setPendingDraft(content);
    setView("chat");
    notify.success("已填入输入框");
  };

  const openCompare = async (asset: Asset) => {
    try {
      const source = await api.assetLineage(asset.id);
      if (!source) {
        notify.info("没有找到可对比的原图");
        return;
      }
      setCompare({ base: source, overlay: asset });
    } catch (error) {
      notify.error("读取对比原图失败", error);
    }
  };

  const openSelectedCompare = () => {
    const picked = [...selected]
      .map((id) => assets.find((asset) => asset.id === id))
      .filter((asset): asset is Asset => Boolean(asset));
    if (picked.length !== 2) return;
    setCompare({ base: picked[0], overlay: picked[1] });
  };


  const visibleAssets = useMemo(() => {
    const keyword = query.trim().toLowerCase();
    const filtered = keyword
      ? assets.filter((asset) =>
          [asset.name, asset.content, asset.model, asset.tags.join(" ")]
            .filter(Boolean)
            .some((value) => value.toLowerCase().includes(keyword)),
        )
      : assets;
    return [...filtered].sort((a, b) => {
      if (sort === "name") return a.name.localeCompare(b.name, "zh-Hans-CN");
      return sort === "oldest" ? a.createdAt - b.createdAt : b.createdAt - a.createdAt;
    });
  }, [assets, query, sort]);

  const images = visibleAssets.filter((asset) => asset.kind === "image");

  return (
    <SectionShell
      title="资产"
      description="剧本、分镜、提示词、图片、视频与音频统一收在这里，并按项目分开管理。工作流结果会自动进入资产库，普通附件可右键保存。"
    >
      <div className="flex flex-wrap items-center gap-2.5">
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button
              size="sm"
              variant="outline"
              className="h-8 max-w-[220px] gap-1.5 px-2.5 text-[11px]"
            >
              <FolderKanban className="size-3.5 shrink-0 text-muted-foreground" />
              <span className="min-w-0 truncate">{projectLabel}</span>
              <ChevronDown className="size-3 shrink-0 text-muted-foreground" />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start" className="w-56">
            <DropdownMenuItem onSelect={() => selectProject("all")}>
              <span className="flex-1">全部项目</span>
              {projectFilter === "all" ? <Check className="size-3.5" /> : null}
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => selectProject("unassigned")}>
              <span className="flex-1">未分组</span>
              {projectFilter === "unassigned" ? (
                <Check className="size-3.5" />
              ) : null}
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            {projects.length ? (
              projects.map((project) => (
                <DropdownMenuItem
                  key={project.id}
                  onSelect={() => selectProject(project.id)}
                >
                  <span className="min-w-0 flex-1 truncate">{project.name}</span>
                  <span className="text-[9.5px] text-muted-foreground/60">
                    {project.assetCount}
                  </span>
                  {projectFilter === project.id ? (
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

        <div className="flex min-w-0 flex-wrap items-center gap-0.5 rounded-lg bg-muted/45 p-0.5">
          {TABS.map((item) => {
            const Icon = item.icon;
            return (
              <button
                key={item.kind}
                type="button"
                onClick={() => switchTab(item.kind)}
                className={cn(
                  "flex items-center gap-1.5 rounded-md px-2.5 py-1.5 text-[11.5px] transition-colors",
                  tab === item.kind
                    ? "bg-background text-foreground shadow-sm"
                    : "text-muted-foreground hover:text-foreground",
                )}
              >
                <Icon className="size-3.5" strokeWidth={1.6} /> {item.label}
              </button>
            );
          })}
        </div>

      </div>

      <div className="mt-3 flex flex-wrap items-center gap-2">
        <div className="relative">
          <Search className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground/60" />
          <Input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="搜索名称、内容或模型"
            className="h-8 w-60 pl-8 text-[11.5px]"
          />
        </div>
        {query ? (
          <Button size="sm" variant="ghost" className="h-7 px-2 text-[10.5px]" onClick={() => setQuery("")}>
            <X className="size-3" /> 清除
          </Button>
        ) : null}
        <div className="ml-auto flex items-center gap-1.5">
          <Button
            size="sm"
            variant={selecting ? "secondary" : "ghost"}
            className="h-7 px-2 text-[10.5px]"
            disabled={visibleAssets.length === 0}
            onClick={() => {
              setSelecting((value) => !value);
              setSelected(new Set());
            }}
          >
            <Check className="size-3" /> {selecting ? "完成" : "选择"}
          </Button>
          {selecting && selected.size > 0 ? (
            <>
              <span className="text-[10px] text-muted-foreground">
                已选 {selected.size}
              </span>
              {tab === "image" && selected.size === 2 ? (
                <Button
                  size="sm"
                  variant="ghost"
                  className="h-7 px-2 text-[10.5px]"
                  onClick={openSelectedCompare}
                >
                  <Columns2 className="size-3" /> 对比
                </Button>
              ) : null}
              <Button
                size="sm"
                variant="ghost"
                className="h-7 px-2 text-[10.5px]"
                disabled={batchAssigning}
                onClick={() => setBatchAssignOpen(true)}
              >
                <FolderPlus className="size-3" /> 归档
              </Button>
              {activeProjectId ? (
                <Button
                  size="sm"
                  variant="ghost"
                  className="h-7 px-2 text-[10.5px]"
                  disabled={batchAssigning}
                  onClick={() => void removeSelectedFromProject()}
                >
                  移出项目
                </Button>
              ) : null}
              <Button
                size="sm"
                variant="ghost"
                className="h-7 px-2 text-[10.5px] text-destructive hover:text-destructive"
                onClick={() => setBatchOpen(true)}
              >
                <Trash2 className="size-3" /> 删除
              </Button>
            </>
          ) : null}
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button size="sm" variant="ghost" className="h-7 px-2 text-[10.5px]">
                排序 · {SORT_LABELS[sort]}
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuLabel>排序</DropdownMenuLabel>
              {(Object.keys(SORT_LABELS) as AssetSort[]).map((key) => (
                <DropdownMenuItem key={key} onSelect={() => setSort(key)}>
                  <span className="flex-1">{SORT_LABELS[key]}</span>
                  {sort === key ? <Check className="size-3.5" /> : null}
                </DropdownMenuItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenu>
          {tab === "storyboard" ? (
            <button type="button" disabled={importing} onClick={() => void importFiles()}
              className="flex h-8 items-center gap-1.5 rounded-lg bg-foreground px-3 text-[12px] font-medium text-background hover:opacity-85 disabled:opacity-40">
              {importing ? <Loader2 className="size-3.5 animate-spin" />
                : <ImagePlus className="size-3.5" strokeWidth={1.6} />}
              添加分镜
            </button>
          ) : tab === "prompt" || tab === "script" ? (
            <button type="button" onClick={() => setCreating(true)}
              className="flex h-8 items-center gap-1.5 rounded-lg bg-foreground px-3 text-[12px] font-medium text-background hover:opacity-85">
              <Plus className="size-3.5" strokeWidth={1.8} />
              {tab === "script" ? "新建剧本" : "新建提示词"}
            </button>
          ) : (
            <button type="button" disabled={importing} onClick={() => void importFiles()}
              className="flex h-8 items-center gap-1.5 rounded-lg bg-foreground px-3 text-[12px] font-medium text-background hover:opacity-85 disabled:opacity-40">
              {importing ? <Loader2 className="size-3.5 animate-spin" />
                : tab === "video" ? <Video className="size-3.5" strokeWidth={1.6} />
                : <ImagePlus className="size-3.5" strokeWidth={1.6} />}
              {tab === "image" ? "导入图片" : tab === "video" ? "导入视频" : "导入音频"}
            </button>
          )}
        </div>
      </div>

      {tab === "image" ? (
        <div className="mt-3 flex flex-wrap items-center gap-1">
          {[{ value: "all" as const, label: "全部" }, ...SUBTYPES].map((item) => (
            <button
              key={item.value}
              type="button"
              onClick={() => setSubtype(item.value)}
              className={cn(
                "rounded-md px-2.5 py-1 text-[11px] transition-colors",
                subtype === item.value
                  ? "bg-muted text-foreground"
                  : "text-muted-foreground hover:bg-muted/60 hover:text-foreground",
              )}
            >
              {item.label}
            </button>
          ))}
        </div>
      ) : null}

      <div className="mt-5">
        {loading ? (
          <div className="flex items-center gap-2 py-10 text-[11.5px] text-muted-foreground">
            <Loader2 className="size-3.5 animate-spin" /> 正在加载资产…
          </div>
        ) : visibleAssets.length === 0 ? (
          <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-border/70 px-6 py-14 text-center">
            <div className="flex size-10 items-center justify-center rounded-lg bg-muted/50 text-muted-foreground">
              {tab === "image" ? (
                <Images className="size-4.5" strokeWidth={1.5} />
              ) : tab === "video" ? (
                <Video className="size-4.5" strokeWidth={1.5} />
              ) : tab === "audio" ? (
                <AudioLines className="size-4.5" strokeWidth={1.5} />
              ) : tab === "script" ? (
                <BookOpen className="size-4.5" strokeWidth={1.5} />
              ) : tab === "storyboard" ? (
                <Clapperboard className="size-4.5" strokeWidth={1.5} />
              ) : (
                <PenLine className="size-4.5" strokeWidth={1.5} />
              )}
            </div>
            <p className="mt-3 text-[12px] font-medium">
              {query
                ? "没有匹配的资产"
                : tab === "prompt"
                  ? "还没有提示词"
                  : tab === "script"
                    ? "还没有剧本"
                    : tab === "storyboard"
                      ? "还没有分镜"
                    : tab === "image"
                      ? "还没有图片资产"
                      : tab === "video"
                        ? "还没有视频资产"
                        : "还没有音频资产"}
            </p>
            <p className="mt-1 max-w-sm text-[11px] leading-relaxed text-muted-foreground">
              {query
                ? "换个关键词试试，或清除搜索条件。"
                : tab === "prompt"
                  ? "让提示词 Agent 生成提示词卡，或手动新建一条。"
                  : tab === "script"
                    ? "把剧本存到当前项目，或新建一段剧本。"
                    : tab === "storyboard"
                      ? "打开一个剧本，点击「生成分镜」，AI 会拆成可批量生成的镜头表。"
                    : tab === "image"
                      ? "在对话里右键图片存入当前项目，或导入本地图片。"
                      : tab === "video"
                        ? "在对话里保存视频到当前项目，或导入本地视频。"
                        : "后续接入音频生成后，产物会出现在这里；现在也可以导入本地音频。"}
            </p>
          </div>
        ) : tab === "storyboard" ? (
          <div className="grid gap-2 sm:grid-cols-2">
            {visibleAssets.map((asset) => {
              const board = parseStoryboard(asset);
              const done =
                board?.shots.filter((shot) => shot.result?.status === "done").length ?? 0;
              return (
                <div
                  key={asset.id}
                  onClick={() =>
                    selecting ? toggleSelected(asset.id) : setStoryboard(asset)
                  }
                  className={cn(
                    "group flex cursor-pointer flex-col rounded-xl border bg-card/40 p-4 transition-colors hover:bg-card/70",
                    selected.has(asset.id)
                      ? "border-foreground/60 ring-2 ring-foreground/20"
                      : "border-border/70",
                  )}
                >
                  <div className="flex items-start gap-2">
                    {selecting ? (
                      <span
                        className={cn(
                          "mt-0.5 flex size-4 shrink-0 items-center justify-center rounded-full border text-background",
                          selected.has(asset.id)
                            ? "border-foreground bg-foreground"
                            : "border-border bg-muted/40 text-transparent",
                        )}
                      >
                        <Check className="size-2.5" strokeWidth={3} />
                      </span>
                    ) : (
                      <Clapperboard className="mt-0.5 size-4 shrink-0 text-muted-foreground/60" />
                    )}
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-[13px] font-medium">
                        {asset.name}
                      </div>
                      <div className="mt-1 flex flex-wrap items-center gap-1.5 text-[9.5px] text-muted-foreground/65">
                        <span>{board?.shots.length ?? 0} 镜</span>
                        <span>·</span>
                        <span>{board?.mode === "video" ? "视频" : "图片"}</span>
                        <span>·</span>
                        <span>{board?.aspectRatio ?? "9:16"}</span>
                        {done > 0 ? (
                          <span className="text-emerald-600 dark:text-emerald-400">
                            · 已生成 {done}
                          </span>
                        ) : null}
                      </div>
                    </div>
                    {asset.model ? (
                      <span className="shrink-0 rounded bg-muted/60 px-1.5 py-0.5 font-mono text-[9px] text-muted-foreground">
                        {asset.model}
                      </span>
                    ) : null}
                  </div>
                  {board ? (
                    <div className="mt-2.5 space-y-1">
                      {board.shots.slice(0, 3).map((shot) => (
                        <div
                          key={shot.id}
                          className="flex min-w-0 items-center gap-2 text-[10px] text-muted-foreground"
                        >
                          <span className="w-5 shrink-0 font-mono text-[9px] text-muted-foreground/55">
                            #{String(shot.index).padStart(2, "0")}
                          </span>
                          <span className="truncate">
                            {shot.scene || shot.description || shot.prompt}
                          </span>
                        </div>
                      ))}
                      {board.shots.length > 3 ? (
                        <div className="pl-7 text-[9px] text-muted-foreground/50">
                          还有 {board.shots.length - 3} 镜…
                        </div>
                      ) : null}
                    </div>
                  ) : (
                    <p className="mt-2 line-clamp-3 whitespace-pre-wrap text-[10.5px] leading-relaxed text-muted-foreground">
                      {asset.content}
                    </p>
                  )}
                  <div className="mt-3 flex items-center gap-1 border-t border-border/50 pt-2 text-[9.5px] text-muted-foreground/55">
                    <span>{formatRelativeTime(asset.createdAt)}</span>
                    <span className="ml-auto inline-flex items-center gap-1">
                      <Clapperboard className="size-2.5" /> 打开镜头表
                    </span>
                  </div>
                </div>
              );
            })}
          </div>
        ) : tab === "prompt" || tab === "script" ? (
          <div className="grid gap-2 sm:grid-cols-2">
            {visibleAssets.map((asset) => (
              <div
                key={asset.id}
                className={cn(
                  "group flex cursor-pointer flex-col rounded-xl border bg-card/40 p-4 transition-colors hover:bg-card/70",
                  selected.has(asset.id)
                    ? "border-foreground/60 ring-2 ring-foreground/20"
                    : "border-border/70",
                )}
                onClick={() =>
                  selecting ? toggleSelected(asset.id) : setPreview(asset)
                }
              >
                <div className="flex items-start gap-2">
                  {selecting ? (
                    <span
                      className={cn(
                        "mt-0.5 flex size-4 shrink-0 items-center justify-center rounded-full border text-background",
                        selected.has(asset.id)
                          ? "border-foreground bg-foreground"
                          : "border-border bg-muted/40 text-transparent",
                      )}
                    >
                      <Check className="size-2.5" strokeWidth={3} />
                    </span>
                  ) : null}
                  <div className="min-w-0 flex-1 truncate text-[13px] font-medium">
                    {asset.name}
                  </div>
                  {asset.model ? (
                    <span className="shrink-0 rounded bg-muted/60 px-1.5 py-0.5 font-mono text-[9.5px] text-muted-foreground">
                      {asset.model}
                    </span>
                  ) : null}
                </div>
                <p className="mt-2 line-clamp-4 whitespace-pre-wrap text-[11.5px] leading-[1.75] text-muted-foreground">
                  {asset.content}
                </p>
                <div className="mt-3 flex items-center gap-0.5 border-t border-border/50 pt-2">
                  <Button
                    size="sm"
                    variant="ghost"
                    className="h-7 px-1.5 text-[10.5px]"
                    onClick={(event) => {
                      event.stopPropagation();
                      void copyPrompt(asset.content);
                    }}
                  >
                    <Copy className="size-3" /> 复制
                  </Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    className="h-7 px-1.5 text-[10.5px]"
                    onClick={(event) => {
                      event.stopPropagation();
                      usePrompt(asset.content);
                    }}
                  >
                    <PenLine className="size-3" /> 使用
                  </Button>
                  {asset.kind === "script" ? (
                    <Button
                      size="sm"
                      variant="ghost"
                      className="h-7 px-1.5 text-[10.5px]"
                      onClick={(event) => {
                        event.stopPropagation();
                        setStoryboardScript(asset);
                      }}
                    >
                      <Clapperboard className="size-3" /> 分镜
                    </Button>
                  ) : null}
                  <span className="ml-auto text-[9.5px] text-muted-foreground/55">
                    {formatRelativeTime(asset.createdAt)}
                  </span>
                </div>
              </div>
            ))}
          </div>
        ) : tab === "image" ? (
          <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-4">
            {images.map((asset, index) => {
              const src = assetUrl(asset.thumbPath || asset.path);
              return (
                <div
                  key={asset.id}
                  className={cn(
                    "group relative aspect-square overflow-hidden rounded-lg border bg-muted/40 transition-colors",
                    selected.has(asset.id)
                      ? "border-foreground/60 ring-2 ring-foreground/20"
                      : "border-border/70",
                  )}
                >
                  <button
                    type="button"
                    onClick={() =>
                      selecting
                        ? toggleSelected(asset.id)
                        : openLightbox(
                            images.map(toAttachment),
                            index,
                            assetContinueSources(
                              images,
                              projectFilter !== "all" && projectFilter !== "unassigned"
                                ? projectFilter
                                : null,
                            ),
                          )
                    }
                    className="size-full"
                  >
                    {src ? (
                      <img
                        src={src}
                        alt={asset.name}
                        loading="lazy"
                        className="size-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
                      />
                    ) : (
                      <span className="flex size-full items-center justify-center text-muted-foreground">
                        <Images className="size-5" />
                      </span>
                    )}
                  </button>
                  {selecting ? (
                    <div
                      className={cn(
                        "pointer-events-none absolute left-1.5 top-1.5 flex size-5 items-center justify-center rounded-full border text-background",
                        selected.has(asset.id)
                          ? "border-foreground bg-foreground"
                          : "border-white/70 bg-black/35 text-transparent",
                      )}
                    >
                      <Check className="size-3" strokeWidth={3} />
                    </div>
                  ) : null}
                  <div className="pointer-events-none absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/65 to-transparent px-2 pb-1.5 pt-6 text-[9.5px] text-white/85 opacity-0 transition-opacity group-hover:opacity-100">
                    <div className="truncate">{asset.name}</div>
                  </div>
                  {!selecting ? (
                    <div
                      className="absolute right-1.5 top-1.5 opacity-0 transition-opacity group-hover:opacity-100"
                      onClick={(event) => event.stopPropagation()}
                    >
                      <DropdownMenu>
                        <DropdownMenuTrigger asChild>
                          <Button
                            size="iconSm"
                            variant="ghost"
                            className="size-7 bg-black/45 text-white/85 backdrop-blur-sm hover:bg-black/65 hover:text-white"
                            aria-label="更多操作"
                          >
                            <MoreHorizontal className="size-3.5" />
                          </Button>
                        </DropdownMenuTrigger>
                        <DropdownMenuContent align="end">
                          <DropdownMenuItem onSelect={() => startEditing(asset)}>
                            <PenLine /> 重命名
                          </DropdownMenuItem>
                          {hasComparableLineage(asset.tags) ? (
                            <DropdownMenuItem onSelect={() => void openCompare(asset)}>
                              <Columns2 /> 对比原图
                            </DropdownMenuItem>
                          ) : null}
                          <DropdownMenuItem onSelect={() => openAssign(asset)}>
                            <FolderPlus /> 归档到项目
                          </DropdownMenuItem>
                          <DropdownMenuSeparator />
                          <DropdownMenuLabel>分类</DropdownMenuLabel>
                          {SUBTYPES.map((item) => (
                            <DropdownMenuCheckboxItem
                              key={item.value}
                              checked={asset.subtype === item.value}
                              onCheckedChange={() => void updateSubtype(asset, item.value)}
                            >
                              {item.label}
                            </DropdownMenuCheckboxItem>
                          ))}
                          <DropdownMenuSeparator />
                          <DropdownMenuItem
                            destructive
                            onSelect={() => setDeleting(asset)}
                          >
                            <Trash2 /> 删除
                          </DropdownMenuItem>
                        </DropdownMenuContent>
                      </DropdownMenu>
                    </div>
                  ) : null}
                </div>
              );
            })}
          </div>
        ) : tab === "video" ? (
          <div className="grid gap-2 sm:grid-cols-2">
            {visibleAssets.map((asset) => (
              <div
                key={asset.id}
                onClick={() => {
                  if (selecting) toggleSelected(asset.id);
                }}
                className={cn(
                  "relative overflow-hidden rounded-xl border bg-card/40 transition-colors",
                  selected.has(asset.id)
                    ? "border-foreground/60 ring-2 ring-foreground/20"
                    : "border-border/70",
                  selecting && "cursor-pointer",
                )}
              >
                <video
                  src={assetUrl(asset.path)}
                  controls={!selecting}
                  preload="metadata"
                  className={cn("max-h-72 w-full bg-black", selecting && "pointer-events-none")}
                />
                {selecting ? (
                  <span
                    className={cn(
                      "pointer-events-none absolute left-2 top-2 flex size-5 items-center justify-center rounded-full border text-background",
                      selected.has(asset.id)
                        ? "border-foreground bg-foreground"
                        : "border-white/70 bg-black/45 text-transparent",
                    )}
                  >
                    <Check className="size-3" strokeWidth={3} />
                  </span>
                ) : null}
                <div className="flex items-center gap-2 px-3 py-2">
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-[12px] font-medium">{asset.name}</div>
                    <div className="mt-0.5 text-[9.5px] text-muted-foreground/60">
                      {formatBytes(asset.size)} · {formatRelativeTime(asset.createdAt)}
                    </div>
                  </div>
                  {!selecting ? (
                    <Button
                      size="iconSm"
                      variant="ghost"
                      className="text-muted-foreground/60 hover:text-destructive"
                      onClick={() => setDeleting(asset)}
                      aria-label="删除视频"
                    >
                      <Trash2 className="size-3.5" />
                    </Button>
                  ) : null}
                </div>
              </div>
            ))}
          </div>
        ) : (
          <div className="space-y-2">
            {visibleAssets.map((asset) => (
              <AudioRow
                key={asset.id}
                asset={asset}
                selecting={selecting}
                selected={selected.has(asset.id)}
                onToggle={() => toggleSelected(asset.id)}
                onDelete={() => setDeleting(asset)}
              />
            ))}
          </div>
        )}
      </div>

      {tab === "image" && assets.length < assetTotal ? (
        <div className="mt-3 flex justify-center">
          <Button
            variant="outline"
            size="sm"
            disabled={loadingMore}
            onClick={() => void loadMore()}
          >
            {loadingMore ? <Loader2 className="size-3.5 animate-spin" /> : null}
            加载更多（已显示 {assets.length} / {assetTotal}）
          </Button>
        </div>
      ) : null}

      <Dialog open={creating} onOpenChange={setCreating}>
        <DialogContent className="max-w-lg">
          <DialogHeader>
            <DialogTitle className="text-[15px]">
              {tab === "script" ? "新建剧本" : "新建提示词"}
            </DialogTitle>
          </DialogHeader>
          <div className="space-y-3">
            <Input
              placeholder={
                tab === "script"
                  ? "剧本标题，例如：第一集 · 雨夜入城"
                  : "标题，例如：雨夜霓虹人像"
              }
              value={draft.title}
              onChange={(event) =>
                setDraft((value) => ({ ...value, title: event.target.value }))
              }
            />
            <Input
              placeholder={
                tab === "script"
                  ? "项目/用途（可选），例如：短剧第一集"
                  : "适用模型（可选），例如 Krea2"
              }
              value={draft.model}
              onChange={(event) =>
                setDraft((value) => ({ ...value, model: event.target.value }))
              }
            />
            <Textarea
              rows={tab === "script" ? 12 : 7}
              placeholder={tab === "script" ? "剧本正文" : "提示词正文"}
              value={draft.content}
              onChange={(event) =>
                setDraft((value) => ({ ...value, content: event.target.value }))
              }
            />
          </div>
          <div className="flex justify-end gap-2">
            <Button variant="ghost" onClick={() => setCreating(false)}>
              取消
            </Button>
            <Button
              disabled={!draft.title.trim() || !draft.content.trim() || saving}
              onClick={() => void createText()}
            >
              {saving ? <Loader2 className="size-3.5 animate-spin" /> : null}
              保存
            </Button>
          </div>
        </DialogContent>
      </Dialog>

      <Dialog open={Boolean(preview)} onOpenChange={(value) => !value && setPreview(null)}>
        <DialogContent className="max-w-xl gap-0 p-0">
          <DialogHeader className="border-b border-border/70 px-6 py-4 pr-14">
            <DialogTitle className="text-[15px]">{preview?.name}</DialogTitle>
            <div className="text-[10.5px] text-muted-foreground">
              {preview
                ? [preview.model, formatRelativeTime(preview.createdAt)]
                    .filter(Boolean)
                    .join(" · ")
                : ""}
            </div>
          </DialogHeader>
          <div className="max-h-[55vh] overflow-y-auto px-6 py-5">
            <p className="whitespace-pre-wrap text-[12.5px] leading-[1.8]">
              {preview?.content}
            </p>
          </div>
          <div className="flex items-center gap-1 border-t border-border/70 px-4 py-3">
            <Button
              size="sm"
              variant="ghost"
              onClick={() => preview && void copyPrompt(preview.content)}
            >
              <Copy className="size-3.5" /> 复制
            </Button>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => preview && usePrompt(preview.content)}
            >
              <PenLine className="size-3.5" /> 使用
            </Button>
            {preview?.kind === "image" ? (
              <Button
                size="sm"
                variant="ghost"
                onClick={() => {
                  if (!preview) return;
                  const asset = preview;
                  setPreview(null);
                  useImageContinueStore.getState().open({
                    name: asset.name,
                    path: asset.path,
                    thumbPath: asset.thumbPath,
                    prompt: asset.content,
                    assetId: asset.id,
                    projectId:
                      projectFilter !== "all" && projectFilter !== "unassigned"
                        ? projectFilter
                        : null,
                  });
                }}
              >
                <Wand2 className="size-3.5" /> 继续创作
              </Button>
            ) : null}
            <Button
              size="sm"
              variant="ghost"
              onClick={() => preview && startEditing(preview)}
            >
              <Pencil className="size-3.5" /> 编辑
            </Button>
            {preview?.kind === "script" ? (
              <Button
                size="sm"
                variant="ghost"
                onClick={() => {
                  if (!preview) return;
                  const script = preview;
                  setPreview(null);
                  setStoryboardScript(script);
                }}
              >
                <Clapperboard className="size-3.5" /> 生成分镜
              </Button>
            ) : null}
            <Button
              size="sm"
              variant="ghost"
              onClick={() => preview && openAssign(preview)}
            >
              <FolderPlus className="size-3.5" /> 归档到项目
            </Button>
            <Button
              size="sm"
              variant="ghost"
              className="ml-auto text-muted-foreground hover:text-destructive"
              onClick={() => preview && setDeleting(preview)}
            >
              <Trash2 className="size-3.5" /> 删除
            </Button>
          </div>
        </DialogContent>
      </Dialog>

      <Dialog open={Boolean(assignTarget)} onOpenChange={(value) => !value && setAssignTarget(null)}>
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle className="text-[15px]">归档到项目</DialogTitle>
            <DialogDescription className="text-[11.5px]">
              {assignTarget?.name} 会出现在所选项目的资产列表里。
            </DialogDescription>
          </DialogHeader>
          {projects.length === 0 ? (
            <p className="py-3 text-[11.5px] text-muted-foreground">
              还没有项目。先到「项目」页新建一个，再回来归档。
            </p>
          ) : (
            <div className="max-h-64 space-y-1 overflow-y-auto">
              {projects.map((project) => (
                <button
                  key={project.id}
                  type="button"
                  disabled={assigning}
                  onClick={() => void assignToProject(project)}
                  className="flex w-full items-center gap-2 rounded-lg border border-border/60 px-3 py-2 text-left transition-colors hover:bg-muted/50 disabled:opacity-50"
                >
                  <FolderPlus className="size-3.5 shrink-0 text-muted-foreground/70" />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[11.5px]">{project.name}</span>
                    <span className="block text-[9.5px] text-muted-foreground/60">
                      {project.conversationCount} 个对话 · {project.assetCount} 个资产
                    </span>
                  </span>
                </button>
              ))}
            </div>
          )}
          <div className="flex justify-end">
            <Button variant="ghost" onClick={() => setAssignTarget(null)}>
              取消
            </Button>
          </div>
        </DialogContent>
      </Dialog>

      <Dialog open={batchAssignOpen} onOpenChange={setBatchAssignOpen}>
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle className="text-[15px]">
              归档 {selected.size} 个资产
            </DialogTitle>
            <DialogDescription className="text-[11.5px]">
              所选资产会移到目标项目的资产列表；一个资产只归属一个项目。
            </DialogDescription>
          </DialogHeader>
          {projects.length === 0 ? (
            <p className="py-3 text-[11.5px] text-muted-foreground">
              还没有项目。先到「项目」页新建一个，再回来归档。
            </p>
          ) : (
            <div className="max-h-64 space-y-1 overflow-y-auto">
              {projects.map((project) => (
                <button
                  key={project.id}
                  type="button"
                  disabled={batchAssigning}
                  onClick={() => void assignSelected(project)}
                  className="flex w-full items-center gap-2 rounded-lg border border-border/60 px-3 py-2 text-left transition-colors hover:bg-muted/50 disabled:opacity-50"
                >
                  <FolderPlus className="size-3.5 shrink-0 text-muted-foreground/70" />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[11.5px]">{project.name}</span>
                    <span className="block text-[9.5px] text-muted-foreground/60">
                      {project.assetCount} 个资产
                    </span>
                  </span>
                </button>
              ))}
            </div>
          )}
          <div className="flex justify-end">
            <Button variant="ghost" onClick={() => setBatchAssignOpen(false)}>
              取消
            </Button>
          </div>
        </DialogContent>
      </Dialog>

      <Dialog open={Boolean(editing)} onOpenChange={(value) => !value && setEditing(null)}>
        <DialogContent className="max-w-lg">
          <DialogHeader>
            <DialogTitle className="text-[15px]">
              {editing?.kind === "script"
                ? "编辑剧本"
                : editing?.kind === "prompt"
                  ? "编辑提示词"
                  : "重命名资产"}
            </DialogTitle>
          </DialogHeader>
          <div className="space-y-3">
            <Input
              placeholder="名称"
              value={editDraft.name}
              maxLength={120}
              onChange={(event) =>
                setEditDraft((value) => ({ ...value, name: event.target.value }))
              }
            />
            {editing?.kind === "prompt" || editing?.kind === "script" ? (
              <>
                <Input
                  placeholder={
                    editing?.kind === "script"
                      ? "项目/用途（可选）"
                      : "适用模型（可选）"
                  }
                  value={editDraft.model}
                  onChange={(event) =>
                    setEditDraft((value) => ({ ...value, model: event.target.value }))
                  }
                />
                <Textarea
                  rows={editing?.kind === "script" ? 12 : 8}
                  placeholder={
                    editing?.kind === "script" ? "剧本正文" : "提示词正文"
                  }
                  value={editDraft.content}
                  onChange={(event) =>
                    setEditDraft((value) => ({ ...value, content: event.target.value }))
                  }
                />
              </>
            ) : null}
          </div>
          <div className="flex justify-end gap-2">
            <Button variant="ghost" onClick={() => setEditing(null)}>
              取消
            </Button>
            <Button
              disabled={
                saving ||
                !editDraft.name.trim() ||
                ((editing?.kind === "prompt" || editing?.kind === "script") &&
                  !editDraft.content.trim())
              }
              onClick={() => void saveEditing()}
            >
              {saving ? <Loader2 className="size-3.5 animate-spin" /> : null}
              保存
            </Button>
          </div>
        </DialogContent>
      </Dialog>

      <GalleryCompareDialog
        open={Boolean(compare)}
        base={compare?.base ?? null}
        overlay={compare?.overlay ?? null}
        onClose={() => setCompare(null)}
      />

      <AlertDialog open={batchOpen} onOpenChange={setBatchOpen}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>删除选中的 {selected.size} 个资产？</AlertDialogTitle>
            <AlertDialogDescription>
              这些资产将从资产库移除，此操作无法撤销。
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

      <AlertDialog open={Boolean(deleting)} onOpenChange={(value) => !value && setDeleting(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>删除这个资产？</AlertDialogTitle>
            <AlertDialogDescription>
              {deleting?.name} 将从资产库移除，此操作无法撤销。
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction destructive onClick={() => void confirmDelete()}>
              删除
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
      <StoryboardGenerateDialog
        open={Boolean(storyboardScript)}
        script={storyboardScript}
        onOpenChange={(value) => !value && setStoryboardScript(null)}
        onCreated={(created) => {
          setStoryboardScript(null);
          switchTab("storyboard");
          setStoryboard(created);
        }}
      />

      <StoryboardDialog
        open={Boolean(storyboard)}
        asset={storyboard}
        projectId={activeProjectId}
        onOpenChange={(value) => !value && setStoryboard(null)}
        onUpdated={(updated) => {
          setStoryboard(updated);
          setAssets((items) =>
            items.map((item) => (item.id === updated.id ? updated : item)),
          );
        }}
        onOpenChat={() => setStoryboard(null)}
      />
    </SectionShell>
  );
}
