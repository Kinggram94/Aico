import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Copy, Minus, Smartphone, Square, X } from "lucide-react";
import { RemotePairDialog } from "@/components/remote/RemotePairDialog";
import { cn } from "@/lib/utils";
import { useUIStore } from "@/stores/uiStore";

const appWindow = getCurrentWindow();

function ControlButton({
  label,
  onClick,
  danger,
  children,
}: {
  label: string;
  onClick: () => void;
  danger?: boolean;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      title={label}
      aria-label={label}
      onClick={onClick}
      className={cn(
        "no-drag flex h-11 w-11 items-center justify-center text-muted-foreground transition-colors",
        danger
          ? "hover:bg-[#e81123] hover:text-white"
          : "hover:bg-muted/70 hover:text-foreground",
      )}
    >
      {children}
    </button>
  );
}

export function WindowControls() {
  const [maximized, setMaximized] = useState(false);
  const pairOpen = useUIStore((state) => state.remotePairOpen);
  const setPairOpen = useUIStore((state) => state.setRemotePairOpen);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void appWindow.isMaximized().then((value) => {
      if (!disposed) setMaximized(value);
    });
    void appWindow.onResized(() => {
      void appWindow.isMaximized().then(setMaximized);
    }).then((callback) => {
      unlisten = callback;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  return (
    <div className="no-drag ml-1 flex h-11 items-stretch">
      <ControlButton label="手机连接" onClick={() => setPairOpen(true)}>
        <Smartphone className="size-4" strokeWidth={1.7} />
      </ControlButton>
      <ControlButton label="最小化" onClick={() => void appWindow.minimize()}>
        <Minus className="size-4" strokeWidth={1.7} />
      </ControlButton>
      <ControlButton
        label={maximized ? "还原" : "最大化"}
        onClick={() => void appWindow.toggleMaximize()}
      >
        {maximized ? (
          <Copy className="size-3.5 -scale-x-100" strokeWidth={1.7} />
        ) : (
          <Square className="size-3.5" strokeWidth={1.7} />
        )}
      </ControlButton>
      <ControlButton label="关闭" danger onClick={() => void appWindow.close()}>
        <X className="size-4" strokeWidth={1.7} />
      </ControlButton>
      <RemotePairDialog open={pairOpen} onOpenChange={setPairOpen} />
    </div>
  );
}
