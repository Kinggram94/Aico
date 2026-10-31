import { useEffect, useState, type SyntheticEvent } from "react";
import { ChevronsLeftRight } from "lucide-react";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { assetUrl } from "@/lib/assets";

export interface CompareImage {
  name: string;
  path: string;
  thumbPath?: string | null;
}

interface GalleryCompareDialogProps {
  open: boolean;
  base: CompareImage | null;
  overlay: CompareImage | null;
  onClose: () => void;
}

export function GalleryCompareDialog({
  open,
  base,
  overlay,
  onClose,
}: GalleryCompareDialogProps) {
  const [split, setSplit] = useState(100);

  useEffect(() => {
    if (open) setSplit(100);
  }, [open, base?.path, overlay?.path]);

  if (!open || !base || !overlay) return null;

  const handleLeft = Math.min(split, 99.5);
  const fallbackToThumb = (
    event: SyntheticEvent<HTMLImageElement>,
    thumbPath?: string | null,
  ) => {
    const image = event.currentTarget;
    if (thumbPath && image.dataset.fallback !== "1") {
      image.dataset.fallback = "1";
      image.src = assetUrl(thumbPath);
    }
  };

  return (
    <Dialog open={open} onOpenChange={(value) => !value && onClose()}>
      <DialogContent className="max-w-[min(1100px,calc(100vw-3rem))] gap-0 p-0">
        <DialogHeader className="border-b border-border/70 px-6 py-4 pr-14">
          <DialogTitle className="text-[15px]">对比图片</DialogTitle>
          <DialogDescription className="text-[10.5px]">
            第一张为默认底图；在画面上向左移动鼠标，右侧显示第二张。
          </DialogDescription>
        </DialogHeader>
        <div className="p-4">
          <div
            className="relative h-[58vh] min-h-[260px] w-full cursor-ew-resize touch-none select-none overflow-hidden rounded-lg bg-black"
            onPointerMove={(event) => {
              const rect = event.currentTarget.getBoundingClientRect();
              if (rect.width <= 0) return;
              const x = Math.min(
                Math.max(event.clientX - rect.left, 0),
                rect.width,
              );
              setSplit((x / rect.width) * 100);
            }}
          >
            <img
              src={assetUrl(base.path)}
              alt={base.name}
              draggable={false}
              onError={(event) => fallbackToThumb(event, base.thumbPath)}
              className="absolute inset-0 size-full object-contain"
            />
            <img
              src={assetUrl(overlay.path)}
              alt={overlay.name}
              draggable={false}
              onError={(event) => fallbackToThumb(event, overlay.thumbPath)}
              className="absolute inset-0 size-full object-contain"
              style={{ clipPath: `inset(0 0 0 ${split}%)` }}
            />
            <div
              className="pointer-events-none absolute inset-y-0 w-px bg-white/80"
              style={{ left: `${split}%` }}
            />
            <div
              className="pointer-events-none absolute top-1/2 flex size-7 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border border-white/50 bg-black/55 text-white shadow-lg backdrop-blur-sm"
              style={{ left: `${handleLeft}%` }}
            >
              <ChevronsLeftRight className="size-3.5" />
            </div>
            <span className="pointer-events-none absolute left-3 top-3 max-w-[44%] truncate rounded bg-black/55 px-2 py-1 text-[10px] text-white/85">
              A · {base.name}
            </span>
            <span className="pointer-events-none absolute right-3 top-3 max-w-[44%] truncate rounded bg-black/55 px-2 py-1 text-[10px] text-white/85">
              B · {overlay.name}
            </span>
            <span className="pointer-events-none absolute inset-x-0 bottom-3 text-center text-[10px] text-white/65">
              第一张为默认底图 · 向左滑动显示第二张
            </span>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
}
