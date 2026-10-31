import { useEffect, useMemo, useState } from "react";
import {
  Check,
  Clapperboard,
  Copy,
  Film,
  Image as ImageIcon,
  Play,
  Sparkles,
  Video,
  X,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { assetUrl } from "@/lib/assets";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { cn, formatRelativeTime } from "@/lib/utils";
import { parseStoryboard } from "@/types";
import type { Asset, StoryboardContent } from "@/types";
import { BatchGenerateDialog } from "./BatchGenerateDialog";

interface StoryboardDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  asset: Asset | null;
  projectId?: string | null;
  onUpdated: (asset: Asset) => void;
  onOpenChat?: () => void;
}

export function StoryboardDialog({
  open,
  onOpenChange,
  asset,
  projectId,
  onUpdated,
  onOpenChat,
}: StoryboardDialogProps) {
  const [content, setContent] = useState<StoryboardContent | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [batchOpen, setBatchOpen] = useState(false);
  const [assetProjectId, setAssetProjectId] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    const parsed = parseStoryboard(asset);
    setContent(parsed);
    setSelected(new Set(parsed?.shots.map((shot) => shot.id) ?? []));
    setBatchOpen(false);
  }, [open, asset?.id]);

  useEffect(() => {
    if (!open || !asset) return;
    if (projectId) {
      setAssetProjectId(projectId);
      return;
    }
    let cancelled = false;
    api
      .getAssetProject(asset.id)
      .then((value) => {
        if (!cancelled) setAssetProjectId(value);
      })
      .catch(() => {
        if (!cancelled) setAssetProjectId(null);
      });
    return () => {
      cancelled = true;
    };
  }, [open, asset?.id, projectId]);

  useEffect(() => {
    if (!open) return;
    setContent(parseStoryboard(asset));
  }, [open, asset?.content]);

  const selectedShots = useMemo(
    () => content?.shots.filter((shot) => selected.has(shot.id)) ?? [],
    [content, selected],
  );
  const doneCount =
    content?.shots.filter((shot) => shot.result?.status === "done").length ?? 0;

  const toggle = (id: string) => {
    setSelected((value) => {
      const next = new Set(value);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const toggleAll = () => {
    if (!content) return;
    if (selected.size === content.shots.length) setSelected(new Set());
    else setSelected(new Set(content.shots.map((shot) => shot.id)));
  };

  const copyAll = async () => {
    if (!content) return;
    try {
      await navigator.clipboard.writeText(
        content.shots.map((shot) => shot.prompt).join("\n\n"),
      );
      notify.success("已复制全部镜头提示词");
    } catch {
      notify.error("复制失败");
    }
  };

  return (
    <>
      <Dialog open={open} onOpenChange={onOpenChange}>
        <DialogContent className="max-w-4xl gap-0 p-0">
          <DialogHeader className="border-b border-border/70 px-6 py-4 pr-14">
            <DialogTitle className="flex items-center gap-2 truncate text-[15px]">
              <Clapperboard className="size-4 shrink-0" />
              {asset?.name ?? "分镜"}
            </DialogTitle>
            <DialogDescription className="text-[10.5px]">
              {content
                ? [
                    `${content.shots.length} 个镜头`,
                    content.mode === "video" ? "视频分镜" : "图片分镜",
                    content.aspectRatio,
                    content.scriptName ? `剧本 · ${content.scriptName}` : "",
                    asset ? formatRelativeTime(asset.createdAt) : "",
                  ]
                    .filter(Boolean)
                    .join(" · ")
                : "正在解析分镜…"}
            </DialogDescription>
          </DialogHeader>

          <div className="max-h-[66vh] overflow-y-auto px-5 py-4">
            {!content ? (
              <div className="rounded-xl border border-dashed border-border/70 px-5 py-12 text-center text-[11.5px] text-muted-foreground">
                分镜数据无法解析。请重新生成，或删除这条资产。
              </div>
            ) : (
              <>
                <div className="flex flex-wrap items-center gap-1.5">
                  <span className="rounded bg-muted/55 px-2 py-1 text-[10px] text-muted-foreground">
                    {content.style || "未指定视觉风格"}
                  </span>
                  <span className="rounded bg-muted/55 px-2 py-1 text-[10px] text-muted-foreground">
                    已生成 {doneCount}/{content.shots.length}
                  </span>
                  <Button
                    size="sm"
                    variant="ghost"
                    className="ml-auto h-7 px-2 text-[10.5px]"
                    onClick={() => void copyAll()}
                  >
                    <Copy className="size-3" /> 复制全部提示词
                  </Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    className="h-7 px-2 text-[10.5px]"
                    onClick={toggleAll}
                  >
                    <Check className="size-3" />
                    {selected.size === content.shots.length ? "取消全选" : "全选"}
                  </Button>
                </div>

                <div className="mt-3 space-y-2">
                  {content.shots.map((shot) => {
                    const active = selected.has(shot.id);
                    return (
                      <div
                        key={shot.id}
                        className={cn(
                          "rounded-xl border bg-card/35 px-4 py-3 transition-colors",
                          active
                            ? "border-foreground/35 ring-1 ring-foreground/10"
                            : "border-border/65",
                        )}
                      >
                        <div className="flex items-start gap-3">
                          <button
                            type="button"
                            onClick={() => toggle(shot.id)}
                            className={cn(
                              "mt-0.5 flex size-5 shrink-0 items-center justify-center rounded-full border text-background transition-colors",
                              active
                                ? "border-foreground bg-foreground"
                                : "border-border bg-muted/40 text-transparent",
                            )}
                            aria-label={active ? "取消选择" : "选择镜头"}
                          >
                            <Check className="size-3" strokeWidth={3} />
                          </button>
                          <div className="min-w-0 flex-1">
                            <div className="flex flex-wrap items-center gap-2">
                              <span className="font-mono text-[10px] text-muted-foreground/60">
                                #{String(shot.index).padStart(2, "0")}
                              </span>
                              <span className="text-[12.5px] font-medium">
                                {shot.scene || `镜头 ${shot.index}`}
                              </span>
                              {shot.shot ? (
                                <span className="rounded bg-muted/55 px-1.5 py-0.5 text-[9.5px] text-muted-foreground">
                                  {shot.shot}
                                </span>
                              ) : null}
                              {shot.camera ? (
                                <span className="inline-flex items-center gap-1 rounded bg-muted/55 px-1.5 py-0.5 text-[9.5px] text-muted-foreground">
                                  <Video className="size-2.5" /> {shot.camera}
                                </span>
                              ) : null}
                              {shot.duration > 0 ? (
                                <span className="text-[9.5px] text-muted-foreground/60">
                                  {shot.duration}s
                                </span>
                              ) : null}
                            </div>
                            {shot.description ? (
                              <p className="mt-1.5 text-[11.5px] leading-relaxed text-muted-foreground">
                                {shot.description}
                              </p>
                            ) : null}
                            <div className="group/prompt relative mt-2 rounded-lg bg-muted/35 px-2.5 py-2 pr-8">
                              <p className="whitespace-pre-wrap font-mono text-[10px] leading-relaxed text-foreground/75">
                                {shot.prompt}
                              </p>
                              <button
                                type="button"
                                className="absolute right-1.5 top-1.5 rounded p-1 text-muted-foreground/50 opacity-0 transition-opacity hover:bg-muted/60 hover:text-foreground group-hover/prompt:opacity-100"
                                onClick={() => {
                                  void navigator.clipboard
                                    .writeText(shot.prompt)
                                    .then(() => notify.success("已复制镜头提示词"))
                                    .catch(() => notify.error("复制失败"));
                                }}
                                aria-label="复制提示词"
                              >
                                <Copy className="size-3" />
                              </button>
                            </div>
                            {shot.negative ? (
                              <p className="mt-1.5 truncate text-[9.5px] text-muted-foreground/55">
                                负面：{shot.negative}
                              </p>
                            ) : null}
                            {shot.result ? (
                              <div className="mt-2 flex flex-wrap items-center gap-2">
                                {shot.result.status === "done" ? (
                                  (shot.result.attachments ?? []).map((item) =>
                                    item.kind === "image" ? (
                                      <img
                                        key={item.id}
                                        src={assetUrl(item.thumbPath || item.path)}
                                        alt={item.name}
                                        className="size-16 rounded-md border border-border/70 object-cover"
                                      />
                                    ) : (
                                      <span
                                        key={item.id}
                                        className="inline-flex h-16 w-16 items-center justify-center rounded-md border border-border/70 bg-black/50 text-white/80"
                                      >
                                        {item.kind === "video" ? (
                                          <Play className="size-4" fill="currentColor" />
                                        ) : (
                                          <Film className="size-4" />
                                        )}
                                      </span>
                                    ),
                                  )
                                ) : (
                                  <span className="inline-flex items-center gap-1 rounded bg-destructive/10 px-1.5 py-0.5 text-[9.5px] text-destructive">
                                    <X className="size-2.5" />
                                    {shot.result.error || "生成失败"}
                                  </span>
                                )}
                                {shot.result.status === "done" ? (
                                  <span className="inline-flex items-center gap-1 text-[9.5px] text-emerald-600 dark:text-emerald-400">
                                    <ImageIcon className="size-2.5" /> 已生成
                                  </span>
                                ) : null}
                              </div>
                            ) : null}
                          </div>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-1.5 border-t border-border/70 px-4 py-3">
            <Button
              size="sm"
              variant="outline"
              disabled={!content || selectedShots.length === 0}
              onClick={() => setBatchOpen(true)}
            >
              <Sparkles className="size-3.5" />
              批量生成 {selectedShots.length} 镜
            </Button>
            <span className="text-[10px] text-muted-foreground/60">
              {content
                ? `按顺序运行所选镜头，结果会回写到镜头表`
                : ""}
            </span>
            <Button
              size="sm"
              variant="ghost"
              className="ml-auto"
              onClick={() => onOpenChange(false)}
            >
              关闭
            </Button>
          </div>
        </DialogContent>
      </Dialog>

      {asset ? (
        <BatchGenerateDialog
          open={batchOpen}
          onOpenChange={setBatchOpen}
          asset={asset}
          shotIds={selectedShots.map((shot) => shot.id)}
          projectId={projectId || assetProjectId}
          onUpdated={onUpdated}
          onOpenChat={() => {
            setBatchOpen(false);
            onOpenChat?.();
          }}
        />
      ) : null}
    </>
  );
}
