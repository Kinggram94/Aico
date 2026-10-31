import { useEffect, useMemo, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { toDataURL } from "qrcode";
import {
  AlertCircle,
  Copy,
  ExternalLink,
  Loader2,
  RefreshCw,
  Settings2,
  Smartphone,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { useRemoteStatus } from "@/hooks/useRemoteStatus";
import { api } from "@/lib/api";
import { errorText, notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import { useUIStore } from "@/stores/uiStore";
import type { RemoteStatus } from "@/types";

interface RemotePairDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function RemotePairDialog({ open, onOpenChange }: RemotePairDialogProps) {
  const { status, setStatus } = useRemoteStatus(open);
  const update = useConfigStore((state) => state.updateSettings);
  const flush = useConfigStore((state) => state.flushSettings);
  const [tab, setTab] = useState<"lan" | "public">("lan");
  const [busy, setBusy] = useState(false);
  const [qr, setQr] = useState("");
  const [clock, setClock] = useState(() => Date.now());

  useEffect(() => {
    if (!open) return;
    const timer = window.setInterval(() => setClock(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [open]);

  useEffect(() => {
    if (!open || !status) return;
    if (tab === "lan" && !status.lanUrl && status.publicUrl) setTab("public");
  }, [open, status, tab]);

  const baseUrl = tab === "lan" ? status?.lanUrl : status?.publicUrl;
  const pairUrl = useMemo(() => {
    if (!baseUrl || !status?.pairCode) return "";
    const url = new URL(baseUrl);
    url.searchParams.set("token", status.pairCode);
    url.searchParams.set("v", "2");
    url.searchParams.set("cap", "chat,comfy");
    if (status.deviceName) url.searchParams.set("name", status.deviceName);
    if (tab === "public" && status.publicUrl) {
      url.searchParams.set("comfy", `${status.publicUrl.replace(/\/$/, "")}/api/comfy/proxy`);
    }
    return url.toString();
  }, [baseUrl, status?.pairCode, status?.deviceName, tab]);

  useEffect(() => {
    let alive = true;
    if (!pairUrl) {
      setQr("");
      return;
    }
    void toDataURL(pairUrl, {
      margin: 1,
      width: 240,
      color: { dark: "#000000", light: "#ffffff" },
    })
      .then((value) => {
        if (alive) setQr(value);
      })
      .catch(() => {
        if (alive) setQr("");
      });
    return () => {
      alive = false;
    };
  }, [pairUrl]);

  const remaining = Math.max(0, (status?.pairCodeExpiresAt ?? 0) - clock);
  const countdown = `${String(Math.floor(remaining / 60000)).padStart(2, "0")}:${String(
    Math.floor((remaining % 60000) / 1000),
  ).padStart(2, "0")}`;

  const applyStatus = async (next: RemoteStatus) => {
    setStatus(next);
    update({
      remote: {
        enabled: next.running,
        accessToken: next.accessToken,
        lanEnabled: next.lanEnabled,
        bindHost: next.bindHost,
      },
    });
    await flush();
  };

  const start = async () => {
    setBusy(true);
    try {
      const current = useConfigStore.getState().settings.remote;
      update({
        remote: {
          enabled: true,
          lanEnabled: true,
          publicTunnel: false,
          bindHost: current.bindHost,
        },
      });
      await flush();
      await applyStatus(await api.remoteStart());
      notify.success("远程访问已启动");
    } catch (error) {
      notify.error("启动远程访问失败", errorText(error));
    } finally {
      setBusy(false);
    }
  };

  const beginPublic = async () => {
    if (!status) return;
    setTab("public");
    if (status.publicUrl || status.tunnelState === "starting") return;
    const current = useConfigStore.getState().settings.remote;
    if (
      current.tunnelMode === "named" &&
      (!current.cloudflareToken.trim() || !current.cloudflareHostname.trim())
    ) {
      notify.warning(
        "具名隧道需要先填写 Tunnel Token 和公网域名",
        "可在远程设置中切换为免费快速隧道",
      );
      return;
    }
    setBusy(true);
    try {
      update({
        remote: {
          publicTunnel: true,
          lanEnabled: current.lanEnabled,
          bindHost: "",
        },
      });
      await flush();
      if (status.running) await api.remoteStop();
      const next = await api.remoteStart();
      await applyStatus(next);
      if (next.tunnelState === "error") {
        notify.error(
          "公网隧道启动失败",
          next.error ?? "请到远程设置检查 cloudflared 配置",
        );
      } else if (!next.publicUrl) {
        notify.success("公网隧道启动中", "获取公网地址后会自动生成二维码");
      }
    } catch (error) {
      notify.error("启动公网隧道失败", errorText(error));
    } finally {
      setBusy(false);
    }
  };

  const refreshCode = async () => {
    setBusy(true);
    try {
      await applyStatus(await api.remoteRefreshPairCode());
    } catch (error) {
      notify.error("刷新配对码失败", errorText(error));
    } finally {
      setBusy(false);
    }
  };

  const copy = async () => {
    if (!pairUrl) return;
    try {
      await navigator.clipboard.writeText(pairUrl);
      notify.success("配对链接已复制");
    } catch {
      notify.error("复制失败");
    }
  };

  const openSettings = () => {
    useUIStore.getState().openSettings("remote");
    onOpenChange(false);
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        className="gap-0 overflow-y-auto p-0"
        style={{
          width: "min(390px, calc(100vw - 2rem))",
          maxWidth: "390px",
          maxHeight: "calc(100vh - 2rem)",
        }}
        showClose
      >
        <DialogHeader className="min-w-0 border-b border-border/70 px-5 py-3.5 pr-16">
          <div className="flex items-center justify-between gap-2">
            <DialogTitle className="text-[13px] font-medium">远程</DialogTitle>
            <button
              type="button"
              onClick={openSettings}
              className="rounded-md p-1 text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
              title="远程设置"
            >
              <Settings2 className="size-4" />
            </button>
          </div>
          <DialogDescription className="sr-only">
            手机扫码或输入临时配对码连接这台电脑
          </DialogDescription>
        </DialogHeader>

        <div className="min-w-0 space-y-3 p-4">
          {!status ? (
            <div className="flex items-center justify-center gap-2 py-12 text-[11px] text-muted-foreground">
              <Loader2 className="size-4 animate-spin" /> 正在读取远程状态…
            </div>
          ) : !status.running ? (
            <div className="rounded-xl border border-border/70 bg-muted/20 p-4">
              <div className="flex items-center gap-3">
                <div className="flex size-9 items-center justify-center rounded-lg bg-muted/60">
                  <Smartphone className="size-4" strokeWidth={1.6} />
                </div>
                <div>
                  <div className="text-[12px] font-medium">Aico Remote</div>
                  <p className="mt-0.5 text-[10px] leading-relaxed text-muted-foreground">
                    启动后生成二维码，手机扫码即可继续使用电脑上的会话与产物。
                  </p>
                </div>
              </div>
              <div className="mt-3 flex rounded-lg border border-border/70 bg-muted/30 p-0.5">
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => setTab("lan")}
                  className={`flex-1 rounded-md px-3 py-1.5 text-[11px] transition-colors ${
                    tab === "lan"
                      ? "bg-background font-medium text-foreground shadow-sm"
                      : "text-muted-foreground hover:text-foreground disabled:opacity-40"
                  }`}
                >
                  局域网
                </button>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void beginPublic()}
                  className={`inline-flex flex-1 items-center justify-center gap-1.5 rounded-md px-3 py-1.5 text-[11px] transition-colors ${
                    tab === "public"
                      ? "bg-background font-medium text-foreground shadow-sm"
                      : "text-muted-foreground hover:text-foreground disabled:opacity-40"
                  }`}
                >
                  {busy && tab === "public" ? (
                    <Loader2 className="size-3 animate-spin" />
                  ) : null}
                  公网隧道
                </button>
              </div>
              <Button
                className="mt-2 w-full"
                disabled={busy}
                onClick={() =>
                  tab === "public" ? void beginPublic() : void start()
                }
              >
                {busy ? <Loader2 className="animate-spin" /> : <Smartphone />}
                {tab === "public" ? "启动公网隧道" : "启动局域网访问"}
              </Button>
              <p className="mt-2 text-center text-[9.5px] text-muted-foreground/70">
                公网隧道无需公网 IP，需要本机可用的 cloudflared。
              </p>
            </div>
          ) : (
            <>
              <div className="rounded-xl border border-border/70 bg-muted/20 px-4 py-3">
                <div className="flex items-center gap-3">
                  <div className="flex size-8 items-center justify-center rounded-lg bg-muted/60">
                    <Smartphone className="size-3.5" strokeWidth={1.6} />
                  </div>
                  <div className="min-w-0 flex-1">
                    <div className="text-[12px] font-medium">Aico Remote</div>
                    <p className="mt-0.5 text-[10px] text-muted-foreground">
                      在手机上连接并使用电脑上的 Aico。
                    </p>
                  </div>
                  <Button
                    variant="ghost"
                    size="iconSm"
                    disabled={!pairUrl}
                    title="打开远程页面"
                    onClick={() => {
                      if (pairUrl) void openUrl(pairUrl).catch(() => undefined);
                    }}
                  >
                    <ExternalLink />
                  </Button>
                </div>
              </div>

              <div className="flex rounded-xl border border-border/70 bg-muted/30 p-1">
                <button
                  type="button"
                  disabled={!status.lanUrl}
                  onClick={() => setTab("lan")}
                  className={`flex-1 rounded-lg px-3 py-1.5 text-[11px] transition-colors ${
                    tab === "lan"
                      ? "bg-background font-medium text-foreground shadow-sm"
                      : "text-muted-foreground hover:text-foreground disabled:opacity-40"
                  }`}
                >
                  局域网
                </button>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void beginPublic()}
                  className={`inline-flex flex-1 items-center justify-center gap-1.5 rounded-lg px-3 py-1.5 text-[11px] transition-colors ${
                    tab === "public"
                      ? "bg-background font-medium text-foreground shadow-sm"
                      : "text-muted-foreground hover:text-foreground disabled:opacity-40"
                  }`}
                >
                  {busy && tab === "public" && !status.publicUrl ? (
                    <Loader2 className="size-3 animate-spin" />
                  ) : null}
                  公网隧道
                </button>
              </div>

              <div className="flex min-w-0 items-center gap-2 overflow-hidden rounded-xl border border-border/70 bg-muted/20 px-3 py-2.5">
                <code className="min-w-0 flex-1 truncate text-[10px] text-muted-foreground">
                  {pairUrl ||
                    (tab === "public"
                      ? "公网隧道启动中，取得地址后显示链接"
                      : "局域网入口未开启")}
                </code>
                <Button
                  variant="ghost"
                  size="iconSm"
                  disabled={!pairUrl}
                  onClick={() => void copy()}
                >
                  <Copy />
                </Button>
              </div>

              {tab === "public" ? (
                <p className="text-center text-[9.5px] leading-relaxed text-muted-foreground/70">
                  公网 Comfy 工作台通过 Aico 配对会话鉴权，不再直接暴露未受保护的 ComfyUI 隧道。
                </p>
              ) : null}

              <div className="flex min-h-[230px] min-w-0 items-center justify-center overflow-hidden rounded-xl border border-border/70 bg-muted/20 p-4">
                {qr ? (
                  <img
                    src={qr}
                    alt="Aico 远程配对二维码"
                    className="h-auto w-full max-w-[200px] rounded-xl bg-white p-2"
                  />
                ) : tab === "public" && status.tunnelState === "error" ? (
                  <div className="flex flex-col items-center gap-2 text-center text-[10px] leading-relaxed text-muted-foreground">
                    <AlertCircle className="size-4 text-destructive" />
                    <span className="text-destructive">公网隧道启动失败</span>
                    {status.error ? (
                      <span className="max-w-[240px] break-all text-[9.5px]">
                        {status.error}
                      </span>
                    ) : null}
                    <Button
                      size="sm"
                      variant="outline"
                      className="mt-1 h-7 text-[10px]"
                      disabled={busy}
                      onClick={() => void beginPublic()}
                    >
                      <RefreshCw /> 重试
                    </Button>
                  </div>
                ) : tab === "public" && !status.publicUrl ? (
                  <div className="flex flex-col items-center gap-2 text-center text-[10px] leading-relaxed text-muted-foreground">
                    <Loader2 className="size-4 animate-spin" />
                    公网隧道启动中，取得地址后自动生成二维码…
                  </div>
                ) : (
                  <div className="text-center text-[10px] leading-relaxed text-muted-foreground">
                    {pairUrl
                      ? "二维码生成中…"
                      : tab === "public"
                        ? "点击上方公网隧道启动"
                        : "开启局域网后生成二维码"}
                  </div>
                )}
              </div>

              <div className="rounded-xl border border-border/70 px-4 py-3">
                <div className="flex items-center justify-between text-[10px] text-muted-foreground">
                  <span>临时配对码</span>
                  <span className={remaining === 0 ? "text-destructive" : ""}>
                    {remaining > 0 ? `${countdown} 后过期` : "已过期"}
                  </span>
                </div>
                <div className="mt-1 flex min-w-0 items-center justify-between gap-2">
                  <span className="min-w-0 truncate font-mono text-[18px] tracking-[0.18em]">
                    {status.pairCode || "—"}
                  </span>
                  <Button
                    variant="ghost"
                    size="sm"
                    className="h-7 px-2 text-[10px]"
                    disabled={busy}
                    onClick={() => void refreshCode()}
                  >
                    {busy ? (
                      <Loader2 className="animate-spin" />
                    ) : (
                      <RefreshCw />
                    )}
                    换一个
                  </Button>
                </div>
                <p className="mt-1 text-[9.5px] leading-relaxed text-muted-foreground/70">
                  设备输入配对连接，5 分钟内有效。也可在设置中查看永久访问码。
                </p>
              </div>

              {!status.lanUrl && !status.publicUrl ? (
                <button
                  type="button"
                  onClick={openSettings}
                  className="w-full rounded-lg border border-dashed border-border/70 px-3 py-2 text-[10px] text-muted-foreground transition-colors hover:border-foreground/20 hover:text-foreground"
                >
                  当前未开启任何入口，去设置检查远程配置
                </button>
              ) : null}
            </>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
