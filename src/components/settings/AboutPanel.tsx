import { useState } from "react";
import { Sparkles } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { useConfigStore } from "@/stores/configStore";

const DONATE_QR = "/donate/qr.png";

export function AboutPanel() {
  const version = useConfigStore((state) => state.version);
  const versionLabel = (version || "1.5.0").replace(/\.0$/, "");
  const [supportOpen, setSupportOpen] = useState(false);
  const [qrLarge, setQrLarge] = useState(false);

  return (
    <div className="mx-auto w-full max-w-[420px] pb-2">
      <div className="flex flex-col items-center rounded-lg border border-border bg-card px-6 py-8 text-center">
        <div className="relative mb-4">
          <div className="absolute inset-0 rounded-2xl bg-accent/10 blur-2xl" />
          <img
            src="/aico-mark.png"
            alt="Aico"
            className="relative size-16 rounded-2xl shadow-[0_8px_24px_rgba(0,0,0,0.14)]"
          />
        </div>
        <h2 className="text-[18px] font-semibold tracking-[-0.01em]">Aico</h2>
        <p className="mt-1.5 text-[12px] text-muted-foreground">本地 AI 创作工作台</p>
        <div className="mt-3.5 flex items-center gap-2">
          <Badge variant="secondary" className="font-mono text-[10px]">
            v{versionLabel}
          </Badge>
          <Badge variant="outline" className="gap-1 text-[10px]">
            <Sparkles className="size-2.5" /> Tauri 2
          </Badge>
          <Badge variant="outline" className="text-[10px]">
            Kinggram
          </Badge>
        </div>
        <p className="mt-3 text-[10px] text-muted-foreground">
          中文字体由 HarmonyOS Sans 提供
        </p>
      </div>

      <button
        type="button"
        onClick={() => setSupportOpen(true)}
        title="支持 Aico"
        aria-label="支持 Aico"
        className="group mt-6 flex w-full items-center justify-center px-6 py-3 transition-opacity duration-[180ms] hover:opacity-85"
      >
        <img
          src="/donate/fish.webp"
          alt=""
          className="h-[76px] w-auto object-contain transition-transform duration-[180ms] group-hover:-translate-y-0.5"
        />
      </button>
      <p className="-mt-1 pb-1 text-center text-[11px] text-muted-foreground">
        交流学习群@1130548062
      </p>

      <Dialog
        open={supportOpen}
        onOpenChange={(open) => {
          setSupportOpen(open);
          if (!open) setQrLarge(false);
        }}
      >
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle className="text-center text-[15px]">
              请小鱼干一碗大米饭
            </DialogTitle>
          </DialogHeader>
          <div className="flex flex-col items-center gap-2 py-1">
            <button
              type="button"
              title={qrLarge ? "点击缩小收款码" : "点击放大收款码"}
              aria-label={qrLarge ? "缩小收款码" : "放大收款码"}
              onClick={() => setQrLarge((value) => !value)}
              className="cursor-zoom-in bg-transparent p-0 transition-opacity hover:opacity-85"
            >
              <img
                src={DONATE_QR}
                alt="收款码"
                className={`${qrLarge ? "w-[280px]" : "w-[80px]"} object-contain`}
              />
            </button>
          </div>
        </DialogContent>
      </Dialog>
    </div>
  );
}
