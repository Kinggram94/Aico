import { useEffect, useState } from "react";
import {
  Copy,
  Download,
  Eye,
  EyeOff,
  Loader2,
  QrCode,
  RefreshCw,
  RotateCcw,
  ShieldOff,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { RemotePairDialog } from "@/components/remote/RemotePairDialog";
import { useRemoteStatus } from "@/hooks/useRemoteStatus";
import { api } from "@/lib/api";
import { errorText, notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import type { RemoteSettings, RemoteStatus } from "@/types";
import { PanelHeading } from "./SettingRow";

const TUNNEL_LABELS: Record<string, string> = {
  off: "未开启",
  starting: "隧道启动中",
  running: "隧道运行中",
  stopped: "隧道已停止",
  error: "隧道启动失败",
};

export function RemoteAccessPanel() {
  const remote = useConfigStore((state) => state.settings.remote);
  const update = useConfigStore((state) => state.updateSettings);
  const flush = useConfigStore((state) => state.flushSettings);
  const { status, setStatus } = useRemoteStatus();
  const [busy, setBusy] = useState(false);
  const [downloading, setDownloading] = useState(false);
  const [showToken, setShowToken] = useState(false);
  const [pairOpen, setPairOpen] = useState(false);
  const [confirmRevoke, setConfirmRevoke] = useState(false);
  const [clock, setClock] = useState(() => Date.now());
  const [port, setPort] = useState(String(remote.port));
  const [cloudflaredPath, setCloudflaredPath] = useState(
    remote.cloudflaredPath,
  );

  useEffect(() => {
    setPort(String(remote.port));
    setCloudflaredPath(remote.cloudflaredPath);
  }, [remote.port, remote.cloudflaredPath]);

  useEffect(() => {
    const timer = window.setInterval(() => setClock(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, []);

  const saveRemote = async (patch: Partial<RemoteSettings>) => {
    update({ remote: patch });
    await flush();
  };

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
      await applyStatus(await api.remoteStart());
      notify.success("远程访问已启动");
    } catch (error) {
      notify.error("启动远程访问失败", errorText(error));
    } finally {
      setBusy(false);
    }
  };

  const stop = async () => {
    setBusy(true);
    try {
      const next = await api.remoteStop();
      setStatus(next);
      update({
        remote: { enabled: false, accessToken: next.accessToken },
      });
      await flush();
    } catch (error) {
      notify.error("停止远程访问失败", errorText(error));
    } finally {
      setBusy(false);
    }
  };

  const restart = async () => {
    setBusy(true);
    try {
      await api.remoteStop();
      await applyStatus(await api.remoteStart());
    } catch (error) {
      notify.error("重启远程访问失败", errorText(error));
    } finally {
      setBusy(false);
    }
  };

  const lanHost = (() => {
    if (!status?.lanUrl) return "";
    try {
      return new URL(status.lanUrl).hostname;
    } catch {
      return "";
    }
  })();

  const setLan = async (enabled: boolean) => {
    const bindHost = enabled
      ? remote.publicTunnel
        ? ""
        : lanHost || remote.bindHost
      : remote.bindHost;
    await saveRemote({ lanEnabled: enabled, bindHost });
    if (enabled) {
      if (status?.running) await restart();
      else await start();
      return;
    }
    if (!remote.publicTunnel) await stop();
    else if (status?.running) await restart();
  };

  const setPublic = async (enabled: boolean) => {
    if (
      enabled &&
      remote.tunnelMode === "named" &&
      (!remote.cloudflareToken.trim() || !remote.cloudflareHostname.trim())
    ) {
      notify.warning("具名隧道需要先填写 Tunnel Token 和公网域名");
      return;
    }
    const bindHost = enabled
      ? ""
      : remote.lanEnabled
        ? lanHost || remote.bindHost
        : remote.bindHost;
    await saveRemote({ publicTunnel: enabled, bindHost });
    if (enabled) {
      if (status?.running) await restart();
      else await start();
      return;
    }
    if (!remote.lanEnabled) await stop();
    else if (status?.running) await restart();
  };

  const setTunnelMode = async (mode: "quick" | "named") => {
    if (mode === remote.tunnelMode) return;
    await saveRemote({ tunnelMode: mode });
    if (status?.running && remote.publicTunnel) await restart();
  };

  const commitBindHost = async (value: string) => {
    if (value === remote.bindHost) return;
    await saveRemote({ bindHost: value });
    if (status?.running && remote.lanEnabled) await restart();
  };

  const commitPort = async () => {
    const value = Number(port);
    if (!Number.isFinite(value) || value < 1024 || value > 65535) {
      notify.warning("端口需在 1024–65535 之间");
      setPort(String(remote.port));
      return;
    }
    if (value === remote.port) return;
    await saveRemote({ port: value });
    if (status?.running) await restart();
  };

  const commitCloudflaredPath = async () => {
    if (cloudflaredPath === remote.cloudflaredPath) return;
    await saveRemote({ cloudflaredPath });
    if (status?.tunnelState === "running") {
      notify.info("路径已保存，重启隧道后生效");
    }
  };

  const downloadCloudflared = async () => {
    setDownloading(true);
    try {
      const saved = await api.remoteDownloadCloudflared();
      setCloudflaredPath(saved);
      await saveRemote({ cloudflaredPath: saved });
      notify.success("cloudflared 已下载");
    } catch (error) {
      notify.error("下载 cloudflared 失败", errorText(error));
    } finally {
      setDownloading(false);
    }
  };

  const rotateToken = async () => {
    setBusy(true);
    try {
      await applyStatus(await api.remoteRotateToken());
      notify.success("永久访问码已重置", "旧码立即失效；已配对设备不受影响");
    } catch (error) {
      notify.error("重置永久访问码失败", errorText(error));
    } finally {
      setBusy(false);
    }
  };

  const revokePairs = async () => {
    if (!confirmRevoke) {
      setConfirmRevoke(true);
      return;
    }
    setBusy(true);
    try {
      await applyStatus(await api.remoteRevokePairs());
      setConfirmRevoke(false);
      notify.success("已撤销全部设备配对");
    } catch (error) {
      notify.error("撤销配对失败", errorText(error));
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

  const copy = async (value: string, label: string) => {
    if (!value) return;
    try {
      await navigator.clipboard.writeText(value);
      notify.success(`${label}已复制`);
    } catch {
      notify.error("复制失败");
    }
  };

  const token = status?.accessToken || remote.accessToken;
  const remaining = Math.max(0, (status?.pairCodeExpiresAt ?? 0) - clock);
  const countdown = `${String(Math.floor(remaining / 60000)).padStart(2, "0")}:${String(
    Math.floor((remaining % 60000) / 1000),
  ).padStart(2, "0")}`;
  const running = Boolean(status?.running);

  return (
    <div className="pb-8">
      <PanelHeading title="远程" />

      <section className="settings-group">
        <div className="flex items-start justify-between gap-4">
          <div className="min-w-0">
            <h3 className="settings-group-title mb-0">局域网</h3>
            <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
              打开后同一网络的设备可访问本机；关闭时不监听局域网。
            </p>
          </div>
          <Switch
            checked={remote.lanEnabled}
            disabled={busy}
            onCheckedChange={(checked) => void setLan(checked)}
            aria-label="局域网访问"
          />
        </div>
        <div className="settings-card mt-2 divide-y divide-divider">
          <div className="settings-row">
            <div className="min-w-0">
              <div className="text-[14px] leading-snug">监听地址</div>
              <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
                公网模式自动监听全部网卡；局域网模式优先使用当前局域网 IP。
              </p>
            </div>
            <select
              value={remote.bindHost}
              disabled={!remote.lanEnabled || remote.publicTunnel || busy}
              onChange={(event) => void commitBindHost(event.target.value)}
              className="settings-select max-w-[240px] text-[12px]"
            >
              {lanHost ? (
                <option value={lanHost}>{lanHost} · 局域网（推荐）</option>
              ) : null}
              {remote.bindHost && remote.bindHost !== lanHost ? (
                <option value={remote.bindHost}>{remote.bindHost}</option>
              ) : null}
              <option value="">全部网卡（0.0.0.0）</option>
            </select>
          </div>
          <div className="settings-row">
            <div className="min-w-0">
              <div className="text-[14px] leading-snug">网关端口</div>
              <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
                手机和公网隧道都使用这个端口。
              </p>
            </div>
            <Input
              value={port}
              inputMode="numeric"
              disabled={busy}
              onChange={(event) => setPort(event.target.value)}
              onBlur={() => void commitPort()}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  void commitPort();
                }
              }}
              className="w-24 font-mono text-[12px]"
            />
          </div>
        </div>
      </section>

      <section className="settings-group">
        <div className="flex items-start justify-between gap-4">
          <div className="min-w-0">
            <h3 className="settings-group-title mb-0">公网隧道</h3>
            <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
              把本机通过 Cloudflare 隧道开放到公网，外网设备凭链接或配对码访问。公网模式会自动监听全部网卡；关闭局域网后只监听 127.0.0.1，仅隧道可访问。
            </p>
          </div>
          <Switch
            checked={remote.publicTunnel}
            disabled={busy}
            onCheckedChange={(checked) => void setPublic(checked)}
            aria-label="公网隧道"
          />
        </div>
        <div className="settings-card mt-2 divide-y divide-divider">
          <div className="settings-row">
            <div className="min-w-0">
              <div className="text-[14px] leading-snug">隧道模式</div>
              <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
                免账号模式分配随机域名；具名模式用账号 Token 绑定自己的域名。
              </p>
            </div>
            <div className="settings-segmented">
              <button
                type="button"
                disabled={busy}
                data-active={remote.tunnelMode === "quick"}
                onClick={() => void setTunnelMode("quick")}
                className="settings-segmented-item"
              >
                Quick（免账号）
              </button>
              <button
                type="button"
                disabled={busy}
                data-active={remote.tunnelMode === "named"}
                onClick={() => void setTunnelMode("named")}
                className="settings-segmented-item"
              >
                具名（Token）
              </button>
            </div>
          </div>

          {remote.tunnelMode === "named" ? (
            <div className="space-y-2 px-5 py-4">
              <Input
                type="password"
                value={remote.cloudflareToken}
                placeholder="Cloudflare Tunnel Token"
                spellCheck={false}
                onChange={(event) =>
                  update({
                    remote: { cloudflareToken: event.target.value },
                  })
                }
                onBlur={() => void flush()}
                className="font-mono text-[12px]"
              />
              <Input
                value={remote.cloudflareHostname}
                placeholder="img.example.com"
                spellCheck={false}
                onChange={(event) =>
                  update({
                    remote: { cloudflareHostname: event.target.value },
                  })
                }
                onBlur={() => void flush()}
                className="font-mono text-[12px]"
              />
              <p className="text-[11px] leading-relaxed text-muted-foreground">
                Token 只保存在本机配置；Cloudflare 控制台请把该域名路由到
                http://127.0.0.1:{remote.port}。
              </p>
            </div>
          ) : null}

          <div className="settings-row">
            <div className="min-w-0">
              <div className="text-[14px] leading-snug">隧道状态</div>
              <p className="mt-1 truncate text-[12px] leading-relaxed text-muted-foreground">
                {TUNNEL_LABELS[status?.tunnelState ?? "off"] ??
                  status?.tunnelState}
                {status?.publicUrl ? ` · ${status.publicUrl}` : ""}
                {status?.error ? ` · ${status.error}` : ""}
              </p>
            </div>
            <div className="flex items-center gap-1.5">
              <Button
                variant="ghost"
                size="sm"
                className="h-8 px-2.5 text-xs"
                disabled={busy || !remote.publicTunnel}
                onClick={() => void setPublic(false)}
              >
                停止隧道
              </Button>
              <Button
                variant="outline"
                size="sm"
                className="h-8 px-2.5 text-xs"
                disabled={busy || remote.publicTunnel}
                onClick={() => void setPublic(true)}
              >
                启动隧道
              </Button>
            </div>
          </div>

          <div className="settings-row">
            <div className="min-w-0">
              <div className="text-[14px] leading-snug">cloudflared</div>
              <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
                留空则使用 PATH 或下载到 Aico 数据目录。
              </p>
            </div>
            <div className="flex min-w-[240px] items-center gap-1.5">
              <Input
                value={cloudflaredPath}
                placeholder="cloudflared 路径"
                spellCheck={false}
                onChange={(event) => setCloudflaredPath(event.target.value)}
                onBlur={() => void commitCloudflaredPath()}
                className="font-mono text-[11px]"
              />
              <Button
                variant="outline"
                size="sm"
                className="h-8 shrink-0 px-2.5 text-xs [&_svg]:size-3.5"
                disabled={downloading}
                onClick={() => void downloadCloudflared()}
              >
                {downloading ? (
                  <Loader2 className="animate-spin" />
                ) : (
                  <Download />
                )}
                下载
              </Button>
            </div>
          </div>
        </div>
      </section>

      <section className="settings-group">
        <div className="flex items-start justify-between gap-4">
          <div className="min-w-0">
            <h3 className="settings-group-title mb-0">访问控制</h3>
            <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
              配对后设备长期记住授权。撤销会清除全部设备授权、会话和访问码，所有设备需要重新配对。
              {status?.pairedCount ? `当前 ${status.pairedCount} 台设备。` : ""}
            </p>
          </div>
          <Button
            variant="ghost"
            size="sm"
            className="h-8 shrink-0 px-2.5 text-xs text-destructive hover:bg-destructive/8 hover:text-destructive [&_svg]:size-3.5"
            disabled={busy}
            onClick={() => void revokePairs()}
            onBlur={() => setConfirmRevoke(false)}
          >
            <ShieldOff />
            {confirmRevoke ? "再次点击确认撤销" : "撤销配对授权"}
          </Button>
        </div>

        <div className="settings-card mt-2 divide-y divide-divider">
          <div className="px-5 py-4">
            <div className="flex items-center justify-between text-[12px] text-muted-foreground">
              <span>临时配对码</span>
              <span className={remaining === 0 ? "text-destructive" : ""}>
                {running
                  ? remaining > 0
                    ? `${countdown} 后过期`
                    : "已过期"
                  : "启动后生成"}
              </span>
            </div>
            <div className="mt-2 flex items-center justify-between gap-2">
              <span className="font-mono text-[18px] tracking-[0.18em]">
                {status?.pairCode || "—"}
              </span>
              <Button
                variant="ghost"
                size="sm"
                className="h-8 px-2.5 text-xs [&_svg]:size-3.5"
                disabled={busy || !running}
                onClick={() => void refreshCode()}
              >
                <RefreshCw />
                换一个
              </Button>
            </div>
            <p className="mt-1.5 text-[11px] leading-relaxed text-muted-foreground">
              设备输入配对连接，5 分钟内有效。
            </p>
          </div>

          <div className="px-5 py-4">
            <div className="flex items-center justify-between gap-2">
              <div>
                <div className="text-[14px] leading-snug">永久访问码</div>
                <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
                  长期不变；泄露后可重新生成，旧码立即失效。
                </p>
              </div>
              <Button
                variant="ghost"
                size="sm"
                className="h-8 px-2.5 text-xs [&_svg]:size-3.5"
                onClick={() => setShowToken((value) => !value)}
              >
                {showToken ? <EyeOff /> : <Eye />}
                {showToken ? "隐藏" : "显示"}
              </Button>
            </div>
            <div className="mt-2.5 flex items-center gap-1.5">
              <code className="min-w-0 flex-1 break-all rounded-lg border border-border bg-muted/40 px-2.5 py-1.5 font-mono text-[11px] text-muted-foreground">
                {token ? (showToken ? token : "••••••••••••••••") : "启动后生成"}
              </code>
              <Button
                variant="ghost"
                size="iconSm"
                className="size-8 [&_svg]:size-3.5"
                disabled={!token}
                onClick={() => void copy(token, "永久访问码")}
              >
                <Copy />
              </Button>
              <Button
                variant="ghost"
                size="sm"
                className="h-8 px-2.5 text-xs [&_svg]:size-3.5"
                disabled={busy}
                onClick={() => void rotateToken()}
              >
                <RotateCcw />
                重新生成
              </Button>
            </div>
          </div>

          <div className="flex items-center justify-between gap-4 px-5 py-3.5">
            <p className="text-[11px] leading-relaxed text-muted-foreground">
              手机扫码后会自动打开 Aico Remote；也可复制链接或输入临时配对码。
            </p>
            <Button
              variant="outline"
              size="sm"
              className="h-8 shrink-0 px-2.5 text-xs [&_svg]:size-3.5"
              onClick={() => setPairOpen(true)}
            >
              <QrCode />
              手机扫码配对
            </Button>
          </div>
        </div>
      </section>

      <RemotePairDialog open={pairOpen} onOpenChange={setPairOpen} />
    </div>
  );
}
