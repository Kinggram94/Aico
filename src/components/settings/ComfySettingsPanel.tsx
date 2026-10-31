import { useEffect, useState } from "react";
import { Copy } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { ComfyLocalSection } from "@/components/connectors/ComfyLocalSection";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import { PanelHeading } from "./SettingRow";
import { WorkflowDefaultsSection } from "./WorkflowDefaultsSection";

const LISTEN_FLAG = "--listen";
const LISTEN_VALUE = "0.0.0.0";

function unquote(token: string): string {
  return token.replace(/^["']|["']$/g, "");
}

function tokenizeArgs(raw: string): string[] {
  return raw.match(/"[^"]*"|'[^']*'|\S+/g) ?? [];
}

function hasLanListen(raw: string): boolean {
  const tokens = tokenizeArgs(raw);
  return tokens.some((token, index) =>
    token === LISTEN_FLAG
      ? unquote(tokens[index + 1] ?? "") === LISTEN_VALUE
      : token === `${LISTEN_FLAG}=${LISTEN_VALUE}`,
  );
}

function stripListen(raw: string): string[] {
  const tokens = tokenizeArgs(raw);
  const next: string[] = [];
  for (let index = 0; index < tokens.length; index += 1) {
    const token = tokens[index];
    if (token === LISTEN_FLAG) {
      const value = tokens[index + 1];
      // 连同紧随其后的监听地址一起移除，避免留下孤立的地址参数。
      if (value !== undefined && !value.startsWith("-")) index += 1;
      continue;
    }
    if (token.startsWith(`${LISTEN_FLAG}=`)) continue;
    next.push(token);
  }
  return next;
}

function withLanListen(raw: string, enabled: boolean): string {
  const tokens = stripListen(raw);
  if (enabled) tokens.push(LISTEN_FLAG, LISTEN_VALUE);
  return tokens.join(" ");
}

export function ComfySettingsPanel() {
  const launchArgs = useConfigStore((state) => state.settings.comfyui.launchArgs);
  const autoStart = useConfigStore((state) => state.settings.comfyui.autoStart);
  const update = useConfigStore((state) => state.updateSettings);
  const flush = useConfigStore((state) => state.flushSettings);
  const [args, setArgs] = useState(launchArgs);
  const [lanUrl, setLanUrl] = useState<string | null>(null);
  const [lanChecked, setLanChecked] = useState(false);
  const [lanBusy, setLanBusy] = useState(false);
  const lanEnabled = hasLanListen(args);

  useEffect(() => {
    setArgs(launchArgs);
  }, [launchArgs]);

  useEffect(() => {
    if (args.trim() === launchArgs) return;
    const timer = window.setTimeout(() => {
      update({ comfyui: { launchArgs: args.trim() } });
      void flush();
    }, 600);
    return () => window.clearTimeout(timer);
  }, [args, launchArgs, update, flush]);

  useEffect(() => {
    if (!lanEnabled) {
      setLanUrl(null);
      setLanChecked(false);
      return;
    }
    let cancelled = false;
    setLanChecked(false);
    api
      .comfyLanUrl()
      .then((value) => {
        if (!cancelled) setLanUrl(value?.trim() ? value : null);
      })
      .catch(() => {
        if (!cancelled) setLanUrl(null);
      })
      .finally(() => {
        if (!cancelled) setLanChecked(true);
      });
    return () => {
      cancelled = true;
    };
  }, [lanEnabled]);

  const commit = () => {
    const next = args.trim();
    if (next === launchArgs) return;
    update({ comfyui: { launchArgs: next } });
    void flush();
  };

  const toggleLan = async (enabled: boolean) => {
    if (lanBusy) return;
    const next = withLanListen(args, enabled);
    setArgs(next);
    update({ comfyui: { launchArgs: next } });
    setLanBusy(true);
    try {
      await flush();
      const status = await api.comfyLocalStatus();
      if (status.state === "running" || status.state === "starting") {
        await api.comfyLocalRestart();
        notify.success(
          enabled ? "局域网访问已开启" : "局域网访问已关闭",
          "ComfyUI 已重启，设置已生效",
        );
      } else if (status.state === "external") {
        notify.warning(
          "当前 ComfyUI 由外部程序启动",
          "请在它的启动命令中加入 --listen 0.0.0.0 后重启",
        );
      } else {
        notify.success(
          enabled ? "局域网访问已开启" : "局域网访问已关闭",
          "下次启动 ComfyUI 时生效",
        );
      }
    } catch (error) {
      notify.error("应用局域网设置失败", error);
    } finally {
      setLanBusy(false);
    }
  };

  const copyLanUrl = async () => {
    if (!lanUrl) return;
    try {
      await navigator.clipboard.writeText(lanUrl);
      notify.success("局域网地址已复制");
    } catch {
      notify.error("复制失败");
    }
  };

  return (
    <div className="pb-2">
      <PanelHeading title="画布" />

      <ComfyLocalSection
        beforeMaintenance={<WorkflowDefaultsSection />}
      />

      <section className="settings-group">
        <div className="settings-card divide-y divide-divider">
          <div className="flex items-start justify-between gap-4 px-5 py-4">
            <div className="min-w-0">
              <div className="text-[14px] leading-snug">随应用启动</div>
              <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
                打开后，启动 Aico 时自动启动本地 ComfyUI，并连接 ComfyUI MCP 工具；首次启动会稍慢一些。
              </p>
            </div>
            <Switch
              checked={autoStart}
              onCheckedChange={(value) => {
                update({ comfyui: { autoStart: value } });
                void flush();
              }}
            />
          </div>

          <div className="px-5 py-3">
            <p className="text-[11px] leading-relaxed text-muted-foreground">
              显存分时复用已合并到「设置 → 性能 → 本地资源调度」，默认关闭；开启后才会自动卸载、回收和让位。
            </p>
          </div>

          <div className="px-5 py-4">
            <div className="flex items-start justify-between gap-4">
              <div className="min-w-0">
                <div className="text-[14px] leading-snug">允许局域网访问</div>
                <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
                  启动时追加 --listen 0.0.0.0，同一局域网内的手机、平板可直接打开画布；手机 ComfyUI
                  模式也可直连。切换后会自动重启由 Aico 启动的 ComfyUI。
                </p>
                <p className="mt-1 text-[11px] leading-relaxed text-amber-600/90 dark:text-amber-500/90">
                  ComfyUI 没有登录鉴权，仅在可信局域网使用。
                </p>
              </div>
              <Switch
                checked={lanEnabled}
                disabled={lanBusy}
                onCheckedChange={(value) => void toggleLan(value)}
              />
            </div>
            {lanEnabled ? (
              <div className="mt-3 flex items-center gap-1.5">
                {lanUrl ? (
                  <>
                    <code className="min-w-0 flex-1 select-all break-all rounded-lg border border-border bg-muted/40 px-2.5 py-1.5 font-mono text-[11px] text-muted-foreground">
                      {lanUrl}
                    </code>
                    <Button
                      variant="ghost"
                      size="iconSm"
                      className="size-8 [&_svg]:size-3.5"
                      title="复制地址"
                      onClick={() => void copyLanUrl()}
                    >
                      <Copy />
                    </Button>
                  </>
                ) : (
                  <p className="text-[11px] leading-relaxed text-muted-foreground">
                    {lanChecked ? "未检测到局域网 IP" : "正在检测局域网 IP…"}
                  </p>
                )}
              </div>
            ) : null}
          </div>

          <div className="px-5 py-4">
            <div className="text-[14px] leading-snug">附加启动参数</div>
            <Input
              value={args}
              spellCheck={false}
              placeholder="--preview-method auto --lowvram"
              className="mt-3 font-mono text-[12px]"
              onChange={(event) => setArgs(event.target.value)}
              onBlur={commit}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  commit();
                }
              }}
            />
            <p className="mt-2 text-[11px] leading-relaxed text-muted-foreground">
              自动保存，下次启动画布生效。
            </p>
          </div>
        </div>
      </section>
    </div>
  );
}
