import { useState } from "react";
import { Boxes, HardDrive, Layers, Pencil, Play, Power } from "lucide-react";
import type { LlmConfig, LlmModel, LlmServerStatus } from "@/types";
import { LlmModelMenu } from "./LlmModelMenu";
import { profileChips } from "./profileSummary";
import { profilesForModel } from "./profileScope";

export type LlmPhase = "idle" | "starting" | "running" | "failed";

function formatSize(bytes: number): string {
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
  if (bytes >= 1024 ** 2) return `${(bytes / 1024 ** 2).toFixed(0)} MB`;
  return `${(bytes / 1024).toFixed(0)} KB`;
}

export function LlmModelCard({
  model,
  config,
  status,
  phase,
  batchMode,
  selected,
  onToggleSelect,
  onSave,
  onStart,
  onStop,
  onEditProfile,
}: {
  model: LlmModel;
  config: LlmConfig;
  status: LlmServerStatus | null;
  phase: LlmPhase;
  batchMode: boolean;
  selected: boolean;
  onToggleSelect: () => void;
  onSave: (mutate: (draft: LlmConfig) => LlmConfig) => Promise<void>;
  onStart: (modelId: string, profileId: string) => void;
  onStop: () => void;
  onEditProfile: (profileId: string) => void;
}) {
  const isNinfer = model.path.toLowerCase().endsWith(".ninfer");
  const runningThis = phase !== "idle" && status?.modelId === model.id;
  const anyRunning = phase === "running" || phase === "starting";
  const modelProfiles = profilesForModel(config, model.id);
  const fallbackId =
    model.defaultProfileId &&
    modelProfiles.some((item) => item.id === model.defaultProfileId)
      ? model.defaultProfileId
      : modelProfiles[0]?.id ?? "";
  const [pickedId, setPickedId] = useState(fallbackId);
  const profileId = modelProfiles.some((item) => item.id === pickedId)
    ? pickedId
    : fallbackId;
  const profile = modelProfiles.find((item) => item.id === profileId);
  const chips = profileChips(profile);
  const tags = [model.parameters, model.quantization].filter(Boolean);

  return (
    <div className="flex h-full flex-col rounded-xl border border-border/70 bg-card/60 p-3">
      <div className="flex items-start gap-2.5">
        {batchMode ? (
          <input
            type="checkbox"
            checked={selected}
            onChange={onToggleSelect}
            className="mt-2.5 size-4 shrink-0 accent-foreground"
          />
        ) : null}
        <div className="flex size-9 shrink-0 flex-col items-center justify-center rounded-lg bg-muted/70">
          <Boxes className="size-3.5 text-foreground/70" strokeWidth={1.6} />
          <span className="text-[6.5px] font-semibold tracking-wide text-muted-foreground">
            {isNinfer ? "NINFER" : "GGUF"}
          </span>
        </div>
        <div className="min-w-0 flex-1">
          <p
            className="truncate text-[13px] font-medium leading-tight"
            title={model.displayName || model.name}
          >
            {model.displayName || model.name}
          </p>
          <div className="mt-1.5 flex flex-wrap gap-1">
            {tags.length ? (
              tags.map((tag) => (
                <span
                  key={tag}
                  className="rounded bg-muted/80 px-1.5 py-0.5 text-[9px] font-medium text-foreground/75"
                >
                  {tag}
                </span>
              ))
            ) : (
              <span className="font-mono text-[9px] text-muted-foreground/70" title={model.name}>
                {model.name}
              </span>
            )}
          </div>
        </div>
        <LlmModelMenu model={model} anyRunning={anyRunning} onSave={onSave} />
      </div>

      <div className="mt-2.5 grid grid-cols-2 gap-2">
        <div className="rounded-lg border border-border px-2.5 py-1.5">
          <div className="flex items-center gap-1 text-[9.5px] text-muted-foreground">
            <HardDrive className="size-3" strokeWidth={1.6} /> 文件大小
          </div>
          <div className="mt-0.5 font-mono text-[12.5px] font-medium tabular-nums">
            {formatSize(model.sizeBytes)}
          </div>
        </div>
        <div className="rounded-lg border border-border px-2.5 py-1.5">
          <div className="flex items-center gap-1 text-[9.5px] text-muted-foreground">
            <Layers className="size-3" strokeWidth={1.6} /> 可用预设
          </div>
          <div className="mt-0.5 font-mono text-[12.5px] font-medium tabular-nums">
            {modelProfiles.length} 组
          </div>
        </div>
      </div>

      <div className="mt-2 rounded-lg border border-border/50 px-2.5 py-2">
        <div className="flex items-center justify-between">
          <span className="text-[10px] text-muted-foreground">启动预设</span>
          <button
            type="button"
            onClick={() => onEditProfile(profileId)}
            className="flex items-center gap-1 text-[10.5px] text-foreground/70 hover:text-foreground"
          >
            <Pencil className="size-2.5" strokeWidth={1.6} /> 编辑参数
          </button>
        </div>
        <div className="mt-1.5 flex flex-wrap gap-1">
          {chips.length > 0 ? (
            chips.map((chip) => (
              <span
                key={chip as string}
                className="rounded border border-border/50 bg-muted/50 px-1.5 py-0.5 text-[9px] text-foreground/75"
              >
                {chip}
              </span>
            ))
          ) : (
            <span className="text-[9px] text-muted-foreground">未选择预设</span>
          )}
        </div>
      </div>

      <div className="mt-auto flex items-stretch gap-0 pt-2">
        {runningThis ? (
          <button
            type="button"
            onClick={onStop}
            className="flex h-8 flex-1 items-center justify-center gap-1 rounded-l-lg border border-border/70 bg-background/70 text-[11.5px] font-medium text-foreground transition-colors hover:bg-muted/60"
          >
            <Power className="size-3" strokeWidth={1.8} />
            {phase === "starting" ? "启动中…" : "停止服务"}
          </button>
        ) : (
          <button
            type="button"
            disabled={anyRunning}
            onClick={() => onStart(model.id, profileId)}
            className="flex h-8 flex-1 items-center justify-center gap-1 rounded-l-lg bg-foreground text-[11.5px] font-medium text-background transition-opacity hover:opacity-85 disabled:opacity-40"
          >
            <Play className="size-3" strokeWidth={1.8} /> 启动服务
          </button>
        )}
        <select
          value={profileId}
          disabled={runningThis}
          onChange={(event) => setPickedId(event.target.value)}
          className="h-8 w-24 rounded-r-lg border border-l-0 border-border/70 bg-background/70 px-1.5 text-[10.5px] outline-none"
        >
          {modelProfiles.map((item) => (
            <option key={item.id} value={item.id}>
              {item.name}
            </option>
          ))}
        </select>
      </div>
    </div>
  );
}
