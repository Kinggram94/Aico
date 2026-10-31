import { useCallback, useEffect, useState } from "react";
import {
  ArrowUpRight,
  Clapperboard,
  FolderPlus,
  ImageIcon,
  Loader2,
  MessageSquare,
  MoreHorizontal,
  Pencil,
  Plus,
  Trash2,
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
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { ProjectEditorDialog } from "@/components/projects/ProjectEditorDialog";
import { assetUrl } from "@/lib/assets";
import { api } from "@/lib/api";
import { assetContinueSources } from "@/lib/imageContinue";
import { notify } from "@/lib/toast";
import { formatBytes, formatRelativeTime } from "@/lib/utils";
import { useChatStore } from "@/stores/chatStore";
import { useProjectStore } from "@/stores/projectStore";
import { useUIStore } from "@/stores/uiStore";
import { parseStoryboard } from "@/types";
import type { Asset, Attachment, Project, ProjectDetail } from "@/types";
import { SectionShell } from "./SectionShell";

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

export function ProjectsView() {
  const currentId = useChatStore((state) => state.currentId);
  const selectConversation = useChatStore((state) => state.selectConversation);
  const setView = useUIStore((state) => state.setView);
  const openLightbox = useUIStore((state) => state.openLightbox);
  const focusProjectId = useUIStore((state) => state.focusProjectId);
  const setFocusProjectId = useUIStore((state) => state.setFocusProjectId);
  const projects = useProjectStore((state) => state.projects);
  const loading = useProjectStore(
    (state) => !state.initialized || (state.loading && state.projects.length === 0),
  );
  const refresh = useProjectStore((state) => state.refresh);
  const removeProject = useProjectStore((state) => state.remove);
  const [editorOpen, setEditorOpen] = useState(false);
  const [editing, setEditing] = useState<Project | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<Project | null>(null);
  const [detail, setDetail] = useState<ProjectDetail | null>(null);
  const [detailOpen, setDetailOpen] = useState(false);
  const [detailLoading, setDetailLoading] = useState(false);

  useEffect(() => {
    void refresh().catch((error) => notify.error("加载项目失败", error));
  }, [refresh]);

  const openDetail = useCallback(async (project: Project) => {
    setDetailOpen(true);
    setDetailLoading(true);
    try {
      const data = await api.getProjectDetail(project.id);
      setDetail(data);
    } catch (error) {
      notify.error("加载项目详情失败", error);
      setDetailOpen(false);
    } finally {
      setDetailLoading(false);
    }
  }, []);

  useEffect(() => {
    if (!focusProjectId) return;
    const target = projects.find((project) => project.id === focusProjectId);
    if (!target) {
      if (!loading) setFocusProjectId(null);
      return;
    }
    setFocusProjectId(null);
    void openDetail(target);
  }, [focusProjectId, loading, openDetail, projects, setFocusProjectId]);

  useEffect(() => {
    if (detail && !projects.some((project) => project.id === detail.project.id)) {
      setDetailOpen(false);
      setDetail(null);
    }
  }, [detail, projects]);

  const reloadDetail = async () => {
    if (!detail) return;
    try {
      const data = await api.getProjectDetail(detail.project.id);
      setDetail(data);
      await refresh();
    } catch (error) {
      notify.error("刷新项目失败", error);
    }
  };

  const openEditor = (project: Project | null) => {
    setEditing(project);
    setEditorOpen(true);
  };

  const deleteProject = async () => {
    if (!deleteTarget) return;
    try {
      await removeProject(deleteTarget.id);
      if (detail?.project.id === deleteTarget.id) {
        setDetailOpen(false);
        setDetail(null);
      }
      setDeleteTarget(null);
      await useChatStore.getState().loadConversations();
      notify.success("项目已删除");
    } catch (error) {
      notify.error("删除项目失败", error);
    }
  };

  const archiveCurrent = async () => {
    if (!detail) return;
    if (!currentId) {
      notify.warning("还没有当前对话");
      return;
    }
    try {
      await api.setConversationProject(currentId, detail.project.id);
      await useChatStore.getState().loadConversations();
      notify.success("当前对话已归档到项目");
      await reloadDetail();
    } catch (error) {
      notify.error("归档对话失败", error);
    }
  };

  const removeConversation = async (conversationId: string) => {
    if (!detail) return;
    try {
      await api.setConversationProject(conversationId, null);
      await useChatStore.getState().loadConversations();
      await reloadDetail();
    } catch (error) {
      notify.error("移出项目失败", error);
    }
  };

  const removeAsset = async (assetId: string) => {
    if (!detail) return;
    try {
      await api.setAssetProject(assetId, null);
      await reloadDetail();
    } catch (error) {
      notify.error("移出项目失败", error);
    }
  };

  const images = detail?.assets.filter((asset) => asset.kind === "image") ?? [];

  return (
    <SectionShell
      title="项目"
      description="把一部短剧、一个系列或一组商单的对话、提示词、素材与产出收进同一个创作案。"
    >
      <div className="flex items-center justify-between gap-3">
        {projects.length ? (
          <>
            <span className="text-[11px] text-muted-foreground">{projects.length} 个项目</span>
            <button type="button" onClick={() => openEditor(null)}
              className="flex h-8 items-center gap-1.5 rounded-lg bg-foreground px-3 text-[12px] font-medium text-background hover:opacity-85">
              <Plus className="size-3.5" strokeWidth={1.8} /> 新建项目
            </button>
          </>
        ) : (
          <span />
        )}
      </div>

      {loading ? (
        <div className="mt-6 flex items-center gap-2 text-[11.5px] text-muted-foreground">
          <Loader2 className="size-3.5 animate-spin" /> 正在加载项目…
        </div>
      ) : projects.length === 0 ? (
        <div className="mt-6 flex flex-col items-center justify-center rounded-xl border border-dashed border-border/70 px-6 py-14 text-center">
          <div className="flex size-10 items-center justify-center rounded-lg bg-muted/50 text-muted-foreground">
            <FolderPlus className="size-4.5" strokeWidth={1.5} />
          </div>
          <button type="button" onClick={() => openEditor(null)}
            className="mt-4 flex h-8 items-center gap-1.5 rounded-lg bg-foreground px-3 text-[12px] font-medium text-background hover:opacity-85">
            <Plus className="size-3.5" strokeWidth={1.8} /> 新建第一个项目
          </button>
        </div>
      ) : (
        <div className="mt-4 grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
          {projects.map((project) => (
            <div
              key={project.id}
              className="group cursor-pointer overflow-hidden rounded-xl border border-border/70 bg-card/50 transition-colors hover:bg-card/80"
              onClick={() => void openDetail(project)}
            >
              <div className="relative h-28 overflow-hidden bg-muted/40">
                {project.coverThumb ? (
                  <img
                    src={assetUrl(project.coverThumb)}
                    alt={project.name}
                    className="size-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
                  />
                ) : (
                  <div className="flex size-full items-center justify-center text-muted-foreground/50">
                    <FolderPlus className="size-6" strokeWidth={1.4} />
                  </div>
                )}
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
                        aria-label="项目操作"
                      >
                        <MoreHorizontal className="size-3.5" />
                      </Button>
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="end">
                      <DropdownMenuItem onSelect={() => openEditor(project)}>
                        <Pencil /> 编辑
                      </DropdownMenuItem>
                      <DropdownMenuItem destructive onSelect={() => setDeleteTarget(project)}>
                        <Trash2 /> 删除
                      </DropdownMenuItem>
                    </DropdownMenuContent>
                  </DropdownMenu>
                </div>
              </div>
              <div className="px-3.5 py-3">
                <div className="truncate text-[13px] font-medium">{project.name}</div>
                <p className="mt-1 line-clamp-2 min-h-[2.4em] text-[11px] leading-relaxed text-muted-foreground">
                  {project.description || "没有描述"}
                </p>
                <div className="mt-2 flex items-center gap-3 text-[10px] text-muted-foreground/65">
                  <span className="inline-flex items-center gap-1">
                    <MessageSquare className="size-3" /> {project.conversationCount}
                  </span>
                  <span className="inline-flex items-center gap-1">
                    <ImageIcon className="size-3" /> {project.assetCount}
                  </span>
                  <span className="ml-auto">{formatRelativeTime(project.updatedAt)}</span>
                </div>
              </div>
            </div>
          ))}
        </div>
      )}

      <ProjectEditorDialog
        open={editorOpen}
        project={editing}
        onClose={() => setEditorOpen(false)}
        onSaved={(saved) => {
          if (detail?.project.id === saved.id) void reloadDetail();
        }}
      />

      <Dialog open={detailOpen} onOpenChange={(value) => !value && setDetailOpen(false)}>
        <DialogContent className="max-w-3xl gap-0 p-0">
          <DialogHeader className="border-b border-border/70 px-6 py-4 pr-14">
            <DialogTitle className="text-[15px]">{detail?.project.name ?? "项目"}</DialogTitle>
            <DialogDescription className="text-[11.5px]">
              {detail ? detail.project.description || "没有描述" : "正在加载…"}
            </DialogDescription>
          </DialogHeader>
          {detailLoading || !detail ? (
            <div className="flex items-center gap-2 px-6 py-12 text-[11.5px] text-muted-foreground">
              <Loader2 className="size-3.5 animate-spin" /> 正在加载项目…
            </div>
          ) : (
            <div className="max-h-[66vh] overflow-y-auto px-6 py-5">
              <div className="flex flex-wrap items-center gap-2">
                <Button size="sm" variant="outline" onClick={() => void archiveCurrent()}>
                  <Plus className="size-3.5" /> 归档当前对话
                </Button>
                <Button size="sm" variant="ghost" onClick={() => openEditor(detail.project)}>
                  <Pencil className="size-3.5" /> 编辑项目
                </Button>
                <span className="ml-auto text-[10px] text-muted-foreground/60">
                  {detail.project.conversationCount} 个对话 · {detail.project.assetCount} 个资产
                </span>
              </div>

              <section className="mt-5">
                <h3 className="text-[12px] font-medium">对话</h3>
                {detail.conversations.length === 0 ? (
                  <p className="mt-2 text-[11px] text-muted-foreground">
                    还没有对话。把当前对话归档进来，方便后续继续写。
                  </p>
                ) : (
                  <div className="mt-2 space-y-1.5">
                    {detail.conversations.map((conversation) => (
                      <div
                        key={conversation.id}
                        className="flex items-center gap-2 rounded-lg border border-border/60 px-3 py-2"
                      >
                        <MessageSquare className="size-3.5 shrink-0 text-muted-foreground/60" />
                        <div className="min-w-0 flex-1">
                          <div className="truncate text-[11.5px]">{conversation.title}</div>
                          <div className="truncate text-[9.5px] text-muted-foreground/60">
                            {conversation.messageCount} 条消息 · {formatRelativeTime(conversation.updatedAt)}
                          </div>
                        </div>
                        <Button
                          size="sm"
                          variant="ghost"
                          className="h-7 px-2 text-[10px]"
                          onClick={() => {
                            void selectConversation(conversation.id);
                            setView("chat");
                            setDetailOpen(false);
                          }}
                        >
                          <ArrowUpRight className="size-3" /> 打开
                        </Button>
                        <Button
                          size="iconSm"
                          variant="ghost"
                          className="text-muted-foreground/60 hover:text-destructive"
                          onClick={() => void removeConversation(conversation.id)}
                          aria-label="移出项目"
                        >
                          <X className="size-3" />
                        </Button>
                      </div>
                    ))}
                  </div>
                )}
              </section>

              <section className="mt-6">
                <h3 className="text-[12px] font-medium">资产</h3>
                {detail.assets.length === 0 ? (
                  <p className="mt-2 text-[11px] text-muted-foreground">
                    还没有资产。到「资产」页把图片或提示词归档到这个项目。
                  </p>
                ) : (
                  <div className="mt-2 grid grid-cols-2 gap-2 sm:grid-cols-3">
                    {detail.assets.map((asset) => {
                      const imageIndex = images.findIndex((item) => item.id === asset.id);
                      return (
                        <div
                          key={asset.id}
                          className="group relative overflow-hidden rounded-lg border border-border/60 bg-card/40"
                        >
                          {asset.kind === "image" ? (
                            <button
                              type="button"
                              className="block aspect-[4/3] w-full"
                              onClick={() =>
                                imageIndex >= 0 &&
                                openLightbox(
                                  images.map(toAttachment),
                                  imageIndex,
                                  assetContinueSources(images, detail.project.id),
                                )
                              }
                            >
                              <img
                                src={assetUrl(asset.thumbPath || asset.path)}
                                alt={asset.name}
                                className="size-full object-cover"
                              />
                            </button>
                          ) : asset.kind === "storyboard" ? (
                            <button
                              type="button"
                              className="flex aspect-[4/3] w-full flex-col items-center justify-center gap-1 bg-muted/30 text-muted-foreground transition-colors hover:bg-muted/50"
                              onClick={() => {
                                setView("assets");
                                setDetailOpen(false);
                              }}
                            >
                              <Clapperboard className="size-5" strokeWidth={1.5} />
                              <span className="text-[9.5px]">
                                {parseStoryboard(asset)?.shots.length ?? 0} 镜 · 打开资产页
                              </span>
                            </button>
                          ) : (
                            <div className="line-clamp-4 px-3 py-3 text-[10.5px] leading-relaxed text-muted-foreground">
                              {asset.content || asset.name}
                            </div>
                          )}
                          <div className="flex items-center gap-1 border-t border-border/50 px-2 py-1">
                            <span className="min-w-0 flex-1 truncate text-[9.5px]">
                              {asset.name}
                            </span>
                            {asset.size > 0 ? (
                              <span className="text-[8.5px] text-muted-foreground/60">
                                {formatBytes(asset.size)}
                              </span>
                            ) : null}
                            <button
                              type="button"
                              className="rounded p-0.5 text-muted-foreground/60 hover:text-destructive"
                              onClick={() => void removeAsset(asset.id)}
                              aria-label="移出项目"
                            >
                              <X className="size-2.5" />
                            </button>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </section>
            </div>
          )}
        </DialogContent>
      </Dialog>

      <AlertDialog open={Boolean(deleteTarget)} onOpenChange={(value) => !value && setDeleteTarget(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>删除这个项目？</AlertDialogTitle>
            <AlertDialogDescription>
              「{deleteTarget?.name}」会从本机删除，对话与资产本身不会删除，只会解除归档。
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction destructive onClick={() => void deleteProject()}>
              删除
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </SectionShell>
  );
}
