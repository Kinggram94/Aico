import { FileText, Loader2, Play, Video, X } from "lucide-react";
import { assetUrl } from "@/lib/assets";
import { cn, formatBytes } from "@/lib/utils";
import type { Attachment } from "@/types";

interface AttachmentTrayProps {
  attachments: Attachment[];
  adding: boolean;
  onRemove: (id: string) => void;
}

export function AttachmentTray({ attachments, adding, onRemove }: AttachmentTrayProps) {
  if (!attachments.length && !adding) return null;
  const images = attachments.filter((item) => item.kind === "image");
  return (
    <div className="mb-2 flex flex-wrap gap-2">
      {attachments.map((item) => {
        return (
        <div
          key={item.id}
          className={cn(
            "group/attachment relative shrink-0 overflow-hidden rounded-lg border border-border/70 bg-muted/40",
            (item.kind === "image" || item.kind === "video") && "size-14",
          )}
        >
          {item.kind === "image" ? (
            <img
              src={assetUrl(item.thumbPath || item.path)}
              alt={item.name}
              className="size-14 object-cover"
            />
          ) : item.kind === "video" ? (
            item.missing ? (
              <div className="flex size-14 items-center justify-center text-muted-foreground">
                <Video className="size-4" />
              </div>
            ) : (
              <>
                {item.thumbPath ? (
                  <img
                    src={assetUrl(item.thumbPath)}
                    alt={item.name}
                    className="size-14 object-cover"
                  />
                ) : (
                  <video
                    src={assetUrl(item.path)}
                    muted
                    playsInline
                    preload="metadata"
                    className="size-14 object-cover"
                    onLoadedMetadata={(event) => {
                      try {
                        event.currentTarget.currentTime = 0.1;
                      } catch {
                        /* 帧预览不可用时保留黑底 */
                      }
                    }}
                  />
                )}
                <span className="pointer-events-none absolute inset-0 flex items-center justify-center bg-black/15 text-white">
                  <Play className="size-3.5 fill-current" />
                </span>
              </>
            )
          ) : (
            <div className="flex h-14 min-w-[120px] max-w-[200px] items-center gap-1.5 px-2.5">
              <FileText className="size-4 shrink-0 text-muted-foreground" />
              <span className="min-w-0">
                <span className="block truncate text-[11px]">{item.name}</span>
                <span className="block text-[9px] text-muted-foreground">
                  {formatBytes(item.size)}
                </span>
              </span>
            </div>
          )}
          {item.kind === "image" && images.length > 1 ? (
            <span className="pointer-events-none absolute left-1 top-1 rounded bg-black/60 px-1.5 py-0.5 text-[9px] font-medium text-white/90">
              图{images.length - images.findIndex((image) => image.id === item.id)}
            </span>
          ) : null}
          <button
            type="button"
            onClick={() => onRemove(item.id)}
            className="absolute right-0.5 top-0.5 rounded-full bg-black/55 p-0.5 text-white/80 opacity-0 transition-opacity hover:bg-black/75 hover:text-white group-hover/attachment:opacity-100"
            aria-label={`移除 ${item.name}`}
          >
            <X className="size-3" />
          </button>
        </div>
        );
      })}
      {adding ? (
        <div className="flex size-14 items-center justify-center rounded-lg border border-dashed border-border bg-muted/30">
          <Loader2 className="size-4 animate-spin text-muted-foreground" />
        </div>
      ) : null}
    </div>
  );
}
