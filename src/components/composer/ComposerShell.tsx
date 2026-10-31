import type { ReactNode } from "react";
import { cn } from "@/lib/utils";
import { ComposerContextBar } from "./ComposerContextBar";

export function ComposerShell({
  home,
  dragging,
  children,
}: {
  home: boolean;
  dragging: boolean;
  children: ReactNode;
}) {
  return (
    <div
      className={cn(
        "composer-glass relative w-full",
        home && "composer-glass-home",
        dragging && "ring-2 ring-foreground/15",
      )}
    >
      {home ? (
        <div className="flex h-6 items-center gap-1 px-2.5">
          <ComposerContextBar />
        </div>
      ) : null}
      <div
        className={cn(
          "composer-field relative flex flex-col transition-all duration-[180ms]",
          home && "mt-0.5",
        )}
      >
        {children}
      </div>
      {dragging ? (
        <div className="pointer-events-none absolute inset-0 z-20 flex items-center justify-center rounded-[16px] border-2 border-dashed border-foreground/25 bg-background/60 backdrop-blur-sm">
          <span className="text-xs font-medium text-foreground">
            松开以添加图片或文本文件
          </span>
        </div>
      ) : null}
    </div>
  );
}
