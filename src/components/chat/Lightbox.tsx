import { useEffect } from "react";
import { createPortal } from "react-dom";
import { ChevronLeft, ChevronRight, Wand2, X } from "lucide-react";
import { assetUrl } from "@/lib/assets";
import { useImageContinueStore } from "@/stores/imageContinueStore";
import { useUIStore } from "@/stores/uiStore";

export function Lightbox() {
  const lightbox = useUIStore((state) => state.lightbox);
  const close = useUIStore((state) => state.closeLightbox);
  const setIndex = useUIStore((state) => state.setLightboxIndex);

  useEffect(() => {
    if (!lightbox) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") close();
      if (event.key === "ArrowLeft") setIndex(lightbox.index - 1);
      if (event.key === "ArrowRight") setIndex(lightbox.index + 1);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [lightbox, close, setIndex]);

  if (!lightbox) return null;
  const image = lightbox.images[lightbox.index];
  if (!image) return null;

  return createPortal(
    <div
      className="fixed inset-0 z-[100] flex items-center justify-center bg-black/80 p-6 backdrop-blur-md"
      onClick={close}
    >
      <button
        type="button"
        onClick={close}
        className="absolute right-5 top-5 rounded-lg bg-white/10 p-2 text-white/80 transition-colors hover:bg-white/20 hover:text-white"
        aria-label="关闭"
      >
        <X className="size-5" />
      </button>
      {lightbox.index > 0 && (
        <button
          type="button"
          onClick={(event) => {
            event.stopPropagation();
            setIndex(lightbox.index - 1);
          }}
          className="absolute left-5 rounded-full bg-white/10 p-2.5 text-white/80 transition-colors hover:bg-white/20 hover:text-white"
          aria-label="上一张"
        >
          <ChevronLeft className="size-5" />
        </button>
      )}
      <img
        src={assetUrl(image.path)}
        alt={image.name}
        className="max-h-[86vh] max-w-[90vw] rounded-xl object-contain shadow-lift"
        onClick={(event) => event.stopPropagation()}
      />
      {lightbox.index < lightbox.images.length - 1 && (
        <button
          type="button"
          onClick={(event) => {
            event.stopPropagation();
            setIndex(lightbox.index + 1);
          }}
          className="absolute right-5 rounded-full bg-white/10 p-2.5 text-white/80 transition-colors hover:bg-white/20 hover:text-white"
          aria-label="下一张"
        >
          <ChevronRight className="size-5" />
        </button>
      )}
      <div className="absolute bottom-5 left-1/2 -translate-x-1/2 rounded-full bg-black/40 px-3 py-1 text-xs text-white/70">
        {image.name} · {lightbox.index + 1}/{lightbox.images.length}
      </div>
      {lightbox.sources?.[image.id] ? (
        <button
          type="button"
          onClick={(event) => {
            event.stopPropagation();
            const source = lightbox.sources?.[image.id];
            close();
            if (source) useImageContinueStore.getState().open(source);
          }}
          className="absolute bottom-5 right-5 inline-flex items-center gap-1.5 rounded-full bg-white/10 px-3 py-1.5 text-[11px] text-white/85 backdrop-blur-sm transition-colors hover:bg-white/20 hover:text-white"
        >
          <Wand2 className="size-3.5" /> 继续创作
        </button>
      ) : null}
    </div>,
    document.body,
  );
}
