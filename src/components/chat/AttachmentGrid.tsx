import { useEffect, useState } from "react";
import { FileText, FolderPlus, ImageOff, Loader2 } from "lucide-react";
import { assetUrl } from "@/lib/assets";
import { api } from "@/lib/api";
import { errorText, notify } from "@/lib/toast";
import { cn, formatBytes } from "@/lib/utils";
import { useChatStore } from "@/stores/chatStore";
import { useImageContinueStore } from "@/stores/imageContinueStore";
import { useUIStore } from "@/stores/uiStore";
import type { Attachment } from "@/types";
import { AttachmentImageMenu } from "./AttachmentImageMenu";

interface AttachmentGridProps {
  attachments: Attachment[];
  compact?: boolean;
}

export function AttachmentGrid({ attachments, compact = false }: AttachmentGridProps) {
  const openLightbox = useUIStore((state) => state.openLightbox);
  const projectId = useChatStore(
    (state) =>
      state.conversations.find((item) => item.id === state.currentId)?.projectId ??
      null,
  );
  const [menu, setMenu] = useState<{
    x: number;
    y: number;
    image: Attachment;
  } | null>(null);
  const [savingId, setSavingId] = useState<string | null>(null);
  const latestMediaAttachments = useChatStore((state) => {
    const messages = state.currentId ? state.messages[state.currentId] ?? [] : [];
    for (let index = messages.length - 1; index >= 0; index -= 1) {
      const items = messages[index].metadata.attachments ?? [];
      if (items.length) return items;
    }
    return [];
  });
  const images = attachments.filter((item) => item.kind === "image");
  const showImageNumbers =
    images.length > 1 &&
    images.every((image) =>
      latestMediaAttachments.some((item) => item.id === image.id),
    );
  const videos = attachments.filter((item) => item.kind === "video");
  const files = attachments.filter(
    (item) => item.kind !== "image" && item.kind !== "video",
  );

  useEffect(() => {
    if (!menu) return;
    const close = () => setMenu(null);
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setMenu(null);
    };
    window.addEventListener("resize", close);
    window.addEventListener("scroll", close, true);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("resize", close);
      window.removeEventListener("scroll", close, true);
      window.removeEventListener("keydown", onKey);
    };
  }, [menu]);

  if (!attachments.length) return null;

  const buildSource = (image: Attachment) => {
    const { currentId, messages, conversations } = useChatStore.getState();
    const owner = (currentId ? (messages[currentId] ?? []) : []).find((message) =>
      (message.metadata.attachments ?? []).some((item) => item.id === image.id),
    );
    const run = owner?.metadata.workflowRun;
    return {
      name: image.name,
      path: image.path,
      thumbPath: image.thumbPath,
      prompt: run?.prompt || owner?.content || "",
      negativePrompt: run?.negativePrompt ?? undefined,
      workflowFilename: run?.filename,
      attachmentId: image.id,
      projectId:
        conversations.find((item) => item.id === currentId)?.projectId ?? null,
    };
  };

  const continueImage = (image: Attachment) => {
    useImageContinueStore.getState().open(buildSource(image));
    setMenu(null);
  };

  const saveAttachment = async (item: Attachment) => {
    setSavingId(item.id);
    try {
      const asset = await api.saveAttachmentAsset(item.id, projectId);
      notify.success(
        projectId ? "已加入当前项目资产库" : "已存入未分组资产",
        asset.name,
      );
      setMenu(null);
    } catch (error) {
      notify.error("保存失败", errorText(error));
    } finally {
      setSavingId(null);
    }
  };

  return (
    <div className={cn("space-y-2", compact ? "mt-2" : "mb-3")}>
      {images.length > 0 && (
        <div
          className={cn(
            "grid gap-2",
            images.length === 1
              ? "grid-cols-1"
              : images.length === 2
                ? "grid-cols-2"
                : "grid-cols-2 sm:grid-cols-3",
          )}
        >
          {images.map((image, index) => {
            const src = assetUrl(image.thumbPath || image.path);
            return (
              <button
                type="button"
                key={image.id}
                onClick={() =>
                  openLightbox(
                    images,
                    index,
                    Object.fromEntries(images.map((item) => [item.id, buildSource(item)])),
                  )
                }
                onContextMenu={(event) => {
                  event.preventDefault();
                  event.stopPropagation();
                  if (image.missing) return;
                  setMenu({
                    x: Math.min(event.clientX, window.innerWidth - 230),
                    y: Math.min(event.clientY, window.innerHeight - 150),
                    image,
                  });
                }}
                className={cn(
                  "group/image relative overflow-hidden rounded-lg border border-border/70 bg-muted/40",
                  images.length === 1 ? "max-h-72" : "aspect-square",
                )}
              >
                {src && !image.missing ? (
                  <img
                    src={src}
                    alt={image.name}
                    loading="lazy"
                    className="size-full object-cover transition-transform duration-300 group-hover/image:scale-[1.03]"
                  />
                ) : (
                  <span className="flex size-full items-center justify-center text-muted-foreground">
                    <ImageOff className="size-5" />
                  </span>
                )}
                {showImageNumbers ? (
                  <span className="absolute left-1.5 top-1.5 rounded bg-black/60 px-1.5 py-0.5 text-[9px] font-medium text-white/90">
                    图{images.length - index}
                  </span>
                ) : null}
                <span className="absolute inset-x-0 bottom-0 truncate bg-gradient-to-t from-black/60 to-transparent px-2 pb-1.5 pt-4 text-left text-[10px] text-white/90 opacity-0 transition-opacity group-hover/image:opacity-100">
                  {image.name}
                </span>
              </button>
            );
          })}
        </div>
      )}
      {videos.length > 0 && (
        <div className="space-y-2">
          {videos.map((video) => (
            <div
              key={video.id}
              className="overflow-hidden rounded-lg border border-border/70 bg-black/20"
            >
              <video
                src={assetUrl(video.path)}
                controls
                preload="metadata"
                className="max-h-72 w-full bg-black"
              />
              <div className="flex items-center gap-1 px-2.5 py-1.5">
                <span className="min-w-0 flex-1 truncate text-[10px] text-muted-foreground">
                  {video.name}
                </span>
                <button
                  type="button"
                  disabled={savingId === video.id || video.missing}
                  onClick={() => void saveAttachment(video)}
                  title={projectId ? "加入当前项目资产库" : "保存到资产库（未分组）"}
                  aria-label="存入资产库"
                  className="inline-flex shrink-0 items-center gap-1 rounded-md px-1.5 py-0.5 text-[9.5px] text-muted-foreground/70 transition-colors hover:bg-muted/60 hover:text-foreground disabled:opacity-50"
                >
                  {savingId === video.id ? (
                    <Loader2 className="size-3 animate-spin" />
                  ) : (
                    <FolderPlus className="size-3" />
                  )}
                  存入资产
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
      {files.length > 0 && (
        <div className="flex flex-wrap gap-2">
          {files.map((file) => (
            <span
              key={file.id}
              className="inline-flex max-w-full items-center gap-2 rounded-lg border border-border/70 bg-muted/40 px-2.5 py-1.5 text-xs text-muted-foreground"
            >
              <FileText className="size-3.5 shrink-0" />
              <span className="truncate">{file.name}</span>
              <span className="shrink-0 text-[10px] opacity-70">
                {file.size > 0 ? formatBytes(file.size) : "已丢失"}
              </span>
            </span>
          ))}
        </div>
      )}

      {menu ? (
        <AttachmentImageMenu
          menu={menu}
          saving={savingId === menu.image.id}
          projectId={projectId}
          onClose={() => setMenu(null)}
          onContinue={() => continueImage(menu.image)}
          onSave={() => void saveAttachment(menu.image)}
        />
      ) : null}
    </div>
  );
}
