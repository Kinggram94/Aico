import { createPortal } from "react-dom";
import { FolderPlus, Loader2, Wand2 } from "lucide-react";
import type { Attachment } from "@/types";

interface AttachmentImageMenuProps {
  menu: { x: number; y: number; image: Attachment };
  saving: boolean;
  projectId: string | null;
  onClose: () => void;
  onContinue: () => void;
  onSave: () => void;
}

export function AttachmentImageMenu({
  menu,
  saving,
  projectId,
  onClose,
  onContinue,
  onSave,
}: AttachmentImageMenuProps) {
  return createPortal(
    <>
      <div
        className="fixed inset-0 z-[90]"
        onMouseDown={onClose}
        onContextMenu={(event) => {
          event.preventDefault();
          onClose();
        }}
      />
      <div
        className="fixed z-[91] w-56 rounded-lg border border-border/80 bg-popover/95 p-1 shadow-lift backdrop-blur-xl"
        style={{ left: menu.x, top: menu.y }}
      >
        <button
          type="button"
          onClick={onContinue}
          className="flex w-full items-start gap-2 rounded-md px-2.5 py-2 text-left transition-colors hover:bg-muted/60"
        >
          <Wand2 className="mt-0.5 size-3.5 shrink-0 text-muted-foreground" />
          <span className="min-w-0 flex-1">
            <span className="block text-[11px]">继续创作</span>
            <span className="mt-0.5 block truncate text-[9px] text-muted-foreground/60">
              变体、编辑或放大这张图
            </span>
          </span>
        </button>
        <div className="my-1 h-px bg-border/70" />
        <button
          type="button"
          disabled={saving}
          onClick={onSave}
          className="flex w-full items-start gap-2 rounded-md px-2.5 py-2 text-left transition-colors hover:bg-muted/60 disabled:opacity-60"
        >
          {saving ? (
            <Loader2 className="mt-0.5 size-3.5 shrink-0 animate-spin text-muted-foreground" />
          ) : (
            <FolderPlus className="mt-0.5 size-3.5 shrink-0 text-muted-foreground" />
          )}
          <span className="min-w-0 flex-1">
            <span className="block text-[11px]">
              {projectId ? "加入当前项目资产库" : "保存到资产库（未分组）"}
            </span>
            <span className="mt-0.5 block truncate text-[9px] text-muted-foreground/60">
              {menu.image.name}
            </span>
          </span>
        </button>
      </div>
    </>,
    document.body,
  );
}
