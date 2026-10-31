import { getCurrentWindow } from "@tauri-apps/api/window";

type ResizeDirection =
  | "East"
  | "North"
  | "NorthEast"
  | "NorthWest"
  | "South"
  | "SouthEast"
  | "SouthWest"
  | "West";
import { cn } from "@/lib/utils";

const appWindow = getCurrentWindow();

const HANDLES: Array<{ direction: ResizeDirection; className: string }> = [
  { direction: "North", className: "left-3 right-3 top-0 h-1 cursor-ns-resize" },
  { direction: "South", className: "bottom-0 left-3 right-3 h-1 cursor-ns-resize" },
  { direction: "West", className: "bottom-3 left-0 top-3 w-1 cursor-ew-resize" },
  { direction: "East", className: "bottom-3 right-0 top-3 w-1 cursor-ew-resize" },
  { direction: "NorthWest", className: "left-0 top-0 size-3 cursor-nwse-resize" },
  { direction: "NorthEast", className: "right-0 top-0 size-3 cursor-nesw-resize" },
  { direction: "SouthWest", className: "bottom-0 left-0 size-3 cursor-nesw-resize" },
  { direction: "SouthEast", className: "bottom-0 right-0 size-3 cursor-nwse-resize" },
];

export function ResizeHandles() {
  return (
    <div className="pointer-events-none fixed inset-0 z-[70]">
      {HANDLES.map((handle) => (
        <div
          key={handle.direction}
          className={cn("pointer-events-auto fixed", handle.className)}
          onPointerDown={(event) => {
            if (event.button !== 0) return;
            event.preventDefault();
            void appWindow.startResizeDragging(handle.direction);
          }}
        />
      ))}
    </div>
  );
}
