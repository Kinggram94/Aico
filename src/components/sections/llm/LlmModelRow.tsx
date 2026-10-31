import { useState } from "react";
import { Boxes, Play, Power } from "lucide-react";
import type { LlmConfig, LlmModel, LlmServerStatus } from "@/types";
import { LlmModelMenu } from "./LlmModelMenu";
import { profileChips } from "./profileSummary";
import { profilesForModel } from "./profileScope";
import type { LlmPhase } from "./LlmModelCard";

export function LlmModelRow({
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
  const chips = profileChips(modelProfiles.find((item) => item.id === profileId));
  const tags = [model.parameters, model.quantization].filter(Boolean);
  const sizeGb = `${(model.sizeBytes / 1024 ** 3).toFixed(1)} GB`;

  return (
    <div className="flex items-center gap-3 rounded-xl border border-border/70 bg-card/60 px-3.5 py-3">
      {batchMode ? (
        <input
          type="checkbox"
          checked={selected}
          onChange={onToggleSelect}
          className="size-4 shrink-0 accent-foreground"
        />
      ) : null}
      <div className="flex size-9 shrink-0 flex-col items-center justify-center rounded-lg bg-muted/70">
        <Boxes className="size-3.5 text-foreground/70" strokeWidth={1.6} />
        <span className="text-[6.5px] font-semibold tracking-wide text-muted-foreground">
          {isNinfer ? "NINFER" : "GGUF"}
        </span>
      </div>
      <div className="w-40 min-w-0 shrink-0">
        <p className="truncate text-[12.5px] font-medium" title={model.displayName || model.name}>
          {model.displayName || model.name}
        </p>
        <p className="truncate font-mono text-[9px] text-muted-foreground" title={model.name}>
          {model.name}
        </p>
      </div>
      <div className="flex w-28 shrink-0 flex-wrap gap-1">
        {tags.map((tag) => (
          <span
            key={tag}
            className="rounded border border-border/60 px-1 py-px text-[8.5px] text-muted-foreground"
          >
            {tag}
          </span>
        ))}
      </div>
      <span className="w-16 shrink-0 font-mono text-[11px] text-muted-foreground">{sizeGb}</span>
      <div className="hidden w-40 shrink-0 flex-wrap gap-1 xl:flex">
        {chips.map((chip) => (
          <span key={chip} className="rounded bg-muted px-1 py-px text-[8.5px] text-muted-foreground">
            {chip}
          </span>
        ))}
      </div>
      <div className="ml-auto flex shrink-0 items-center gap-0">
        {runningThis ? (
          <button
            type="button"
            onClick={onStop}
            className="flex h-8 items-center gap-1 rounded-l-lg border border-border/70 bg-background/70 px-3 text-[11.5px] font-medium text-foreground hover:bg-muted/60"
          >
            <Power className="size-3" strokeWidth={1.8} />
            {phase === "starting" ? "启动中…" : "停止"}
          </button>
        ) : (
          <button
            type="button"
            disabled={anyRunning}
            onClick={() => onStart(model.id, profileId)}
            className="flex h-8 items-center gap-1 rounded-l-lg bg-foreground px-3 text-[11.5px] font-medium text-background hover:opacity-85 disabled:opacity-40"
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
      <LlmModelMenu
        model={model}
        anyRunning={anyRunning}
        onSave={onSave}
        onEditProfile={onEditProfile}
        editProfileId={profileId}
      />
    </div>
  );
}
