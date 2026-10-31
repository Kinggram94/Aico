import { useEffect, useState } from "react";
import { Loader2, Wand2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import type { ScheduleOptimization } from "@/types";

const gb = (mb: number) => `${(mb / 1024).toFixed(1)} GB`;

export function LlmRuntimeSection() {
  const vram = useConfigStore((state) => state.settings.vram);
  const schedulingEnabled = useConfigStore(
    (state) => state.settings.vram.enabled,
  );
  const idleUnloadMinutes = useConfigStore(
    (state) => state.settings.llm.idleUnloadMinutes,
  );
  const update = useConfigStore((state) => state.updateSettings);
  const flush = useConfigStore((state) => state.flushSettings);
  const reload = useConfigStore((state) => state.load);
  const [idleText, setIdleText] = useState(String(idleUnloadMinutes));
  const [optimizing, setOptimizing] = useState(false);
  const [result, setResult] = useState<ScheduleOptimization | null>(null);

  useEffect(() => {
    setIdleText(String(idleUnloadMinutes));
  }, [idleUnloadMinutes]);

  const commitIdle = () => {
    const parsed = Number.parseInt(idleText, 10);
    const next =
      Number.isFinite(parsed) && parsed >= 0 && parsed <= 240
        ? parsed
        : idleUnloadMinutes;
    setIdleText(String(next));
    if (next !== idleUnloadMinutes) {
      update({ llm: { idleUnloadMinutes: next } });
      void flush();
    }
  };

  const optimize = async () => {
    if (!schedulingEnabled) return;
    setOptimizing(true);
    try {
      // 开关刚打开时先落盘，避免后端仍读到关闭状态而拒绝优化。
      await flush();
      const next = await api.optimizeLocalSchedule();
      setResult(next);
      await reload();
      if (next.changes.length > 0) {
        notify.success(
          "已按本机硬件更新调度",
          `${next.changes.length} 项设置已调整`,
        );
      } else {
        notify.info("无需调整", next.notes[0] ?? "当前调度已适合本机");
      }
    } catch (error) {
      notify.error("一键优化失败", error);
    } finally {
      setOptimizing(false);
    }
  };

  return (
    <section className="settings-group">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h3 className="settings-group-title mb-0">本地资源调度</h3>
        <Button
          variant="outline"
          size="sm"
          disabled={!schedulingEnabled || optimizing}
          onClick={() => void optimize()}
        >
          {optimizing ? <Loader2 className="animate-spin" /> : <Wand2 />}
          一键优化
        </Button>
      </div>
      <div className="settings-card divide-y divide-divider">
        <div className="flex items-start justify-between gap-4 px-5 py-4">
          <div className="min-w-0">
            <div className="text-[14px] leading-snug">资源调度优化</div>
            <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
              默认关闭。开启后按固定优先级调度：ComfyUI 生成 &gt; 本地大模型 &gt; 音坊。
              ComfyUI 生成前强制卸载音坊并全卸大模型，结束后尽快复位大模型；启动大模型时清理音坊并卸载
              ComfyUI 模型；音坊不会抢占前两者。
            </p>
          </div>
          <Switch
            checked={schedulingEnabled}
            onCheckedChange={(value) => {
              update({ vram: { enabled: value } });
              void flush();
            }}
          />
        </div>

        <div className="px-5 py-4">
          <p className="text-[12px] leading-relaxed text-muted-foreground">
            预算用于显存告警与音坊准入，实际让位按优先级执行。一键优化会按本机显存、内存和首选模型体积更新参考预算、空闲卸载与安全启动参数；不改模型预设。
          </p>
          <p className="mt-2 text-[11px] tabular-nums text-muted-foreground">
            当前预算：生图 {gb(vram.imageBudgetMb)} · 视频 {gb(vram.videoBudgetMb)} ·
            音坊 {gb(vram.audioBudgetMb)} · 余量 {gb(vram.safetyMarginMb)}
          </p>
          {!schedulingEnabled ? (
            <p className="mt-2 text-[11px] text-muted-foreground">
              开启后可使用一键优化；当前参数不会生效。
            </p>
          ) : null}
        </div>

        <div className="flex items-start justify-between gap-4 px-5 py-4">
          <div className="min-w-0">
            <div className="text-[14px] leading-snug">空闲自动卸载</div>
            <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
              连续多少分钟没有聊天或 Agent 请求时卸载本地模型并释放显存；0 表示不自动卸载。
              卸载后发送消息会按上次的模型与预设自动拉起。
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

        {result ? (
          <div className="px-5 py-4 text-[11.5px] leading-relaxed">
            <div className="text-muted-foreground">
              {result.gpuName ?? "未检测到 NVIDIA 显卡"}
              {result.vramTotalMb
                ? ` · 显存 ${(result.vramTotalMb / 1024).toFixed(1)} GB`
                : ""}
              {result.systemRamMb
                ? ` · 内存 ${(result.systemRamMb / 1024).toFixed(0)} GB`
                : ""}
              {result.llmModelMb
                ? ` · 模型 ${(result.llmModelMb / 1024).toFixed(1)} GB`
                : ""}
              {result.audioModelMb
                ? ` · 音坊模型 ${(result.audioModelMb / 1024).toFixed(1)} GB`
                : ""}
            </div>
            {result.changes.length > 0 ? (
              <ul className="mt-2 space-y-1">
                {result.changes.map((change) => (
                  <li key={change.label} className="flex flex-wrap gap-x-1.5">
                    <span>{change.label}</span>
                    <span className="text-muted-foreground line-through">
                      {change.before}
                    </span>
                    <span className="text-muted-foreground">→</span>
                    <span className="font-medium">{change.after}</span>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="mt-2 text-muted-foreground">当前设置已适合本机。</p>
            )}
            {result.notes.map((note) => (
              <p key={note} className="mt-2 text-amber-600 dark:text-amber-400">
                {note}
              </p>
            ))}
          </div>
        ) : null}
      </div>
    </section>
  );
}
