import { useEffect, useState } from "react";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { AudioLocalSection } from "@/components/connectors/AudioLocalSection";
import { AudioCacheSection } from "./AudioCacheSection";
import { useConfigStore } from "@/stores/configStore";
import { PanelHeading } from "./SettingRow";

export function AudioSettingsPanel() {
  const autoStart = useConfigStore((state) => state.settings.audio.autoStart);
  const autoReadReplies = useConfigStore(
    (state) => state.settings.audio.autoReadReplies,
  );
  const idleUnloadMinutes = useConfigStore(
    (state) => state.settings.audio.idleUnloadMinutes,
  );
  const schedulingEnabled = useConfigStore(
    (state) => state.settings.vram.enabled,
  );
  const port = useConfigStore((state) => state.settings.audio.port);
  const launchArgs = useConfigStore((state) => state.settings.audio.launchArgs);
  const update = useConfigStore((state) => state.updateSettings);
  const flush = useConfigStore((state) => state.flushSettings);
  const [portText, setPortText] = useState(String(port));
  const [idleText, setIdleText] = useState(String(idleUnloadMinutes));
  const [args, setArgs] = useState(launchArgs);

  useEffect(() => {
    setPortText(String(port));
  }, [port]);

  useEffect(() => {
    setIdleText(String(idleUnloadMinutes));
  }, [idleUnloadMinutes]);

  useEffect(() => {
    setArgs(launchArgs);
  }, [launchArgs]);

  useEffect(() => {
    if (args.trim() === launchArgs) return;
    const timer = window.setTimeout(() => {
      update({ audio: { launchArgs: args.trim() } });
      void flush();
    }, 600);
    return () => window.clearTimeout(timer);
  }, [args, launchArgs, update, flush]);

  const commitPort = () => {
    const parsed = Number.parseInt(portText, 10);
    const next =
      Number.isFinite(parsed) && parsed >= 1024 && parsed <= 65535 ? parsed : port;
    setPortText(String(next));
    if (next !== port) {
      update({ audio: { port: next } });
      void flush();
    }
  };

  const commitIdle = () => {
    const parsed = Number.parseInt(idleText, 10);
    const next =
      Number.isFinite(parsed) && parsed >= 0 && parsed <= 240
        ? parsed
        : idleUnloadMinutes;
    setIdleText(String(next));
    if (next !== idleUnloadMinutes) {
      update({ audio: { idleUnloadMinutes: next } });
      void flush();
    }
  };

  const commitArgs = () => {
    const next = args.trim();
    if (next === launchArgs) return;
    update({ audio: { launchArgs: next } });
    void flush();
  };

  return (
    <div className="pb-2">
      <PanelHeading title="音坊" />

      <AudioLocalSection />

      <section className="settings-group">
        <div className="settings-card divide-y divide-divider">
          <div className="flex items-start justify-between gap-4 px-5 py-4">
            <div className="min-w-0">
              <div className="text-[14px] leading-snug">随应用启动</div>
              <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
                打开后，启动 Aico 时自动加载声音引擎；会常驻占用约 4 GB 显存。
              </p>
            </div>
            <Switch
              checked={autoStart}
              onCheckedChange={(value) => {
                update({ audio: { autoStart: value } });
                void flush();
              }}
            />
          </div>

          <div className="flex items-start justify-between gap-4 px-5 py-4">
            <div className="min-w-0">
              <div className="text-[14px] leading-snug">空闲自动卸载</div>
              <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
                连续多少分钟没有声音任务时停止引擎并释放显存；0 表示不自动卸载。开启「随应用启动」时不自动卸载。
                需先在「设置 → 性能 → 本地资源调度」开启资源调度优化。
              </p>
            </div>
            <Input
              value={idleText}
              inputMode="numeric"
              disabled={!schedulingEnabled}
              className="w-20 shrink-0 text-right tabular-nums"
              onChange={(event) => setIdleText(event.target.value)}
              onBlur={commitIdle}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  commitIdle();
                  event.currentTarget.blur();
                }
              }}
            />
          </div>

          <div className="flex items-start justify-between gap-4 px-5 py-4">
            <div className="min-w-0">
              <div className="text-[14px] leading-snug">自动朗读回复</div>
              <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
                新回复完成后用默认音色朗读；会启动并占用声音引擎显存。
              </p>
            </div>
            <Switch
              checked={autoReadReplies}
              onCheckedChange={(value) => {
                update({ audio: { autoReadReplies: value } });
                void flush();
              }}
            />
          </div>

          <div className="flex items-start justify-between gap-4 px-5 py-4">
            <div className="min-w-0">
              <div className="text-[14px] leading-snug">服务端口</div>
              <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
                默认 8630；被占用时改这里，下次启动生效。
              </p>
            </div>
            <Input
              value={portText}
              inputMode="numeric"
              className="w-24 shrink-0 text-right tabular-nums"
              onChange={(event) => setPortText(event.target.value)}
              onBlur={commitPort}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  commitPort();
                  event.currentTarget.blur();
                }
              }}
            />
          </div>

          <div className="px-5 py-4">
            <div className="text-[14px] leading-snug">附加启动参数</div>
            <Input
              value={args}
              spellCheck={false}
              placeholder="--chunk-max 40 --no-warmup"
              className="mt-3 font-mono text-[12px]"
              onChange={(event) => setArgs(event.target.value)}
              onBlur={commitArgs}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  commitArgs();
                }
              }}
            />
            <p className="mt-2 text-[11px] leading-relaxed text-muted-foreground">
              自动保存，下次启动音坊生效。
            </p>
          </div>
        </div>
      </section>

      <AudioCacheSection />
    </div>
  );
}
