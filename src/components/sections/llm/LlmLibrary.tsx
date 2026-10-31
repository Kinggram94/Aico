import { useMemo, useState } from "react";
import { notify } from "@/lib/toast";
import { useUIStore } from "@/stores/uiStore";
import type { LlmServerStatus, LlmConfig } from "@/types";
import { LlmModelCard } from "./LlmModelCard";
import type { LlmPhase } from "./LlmModelCard";
import { LlmModelRow } from "./LlmModelRow";
import { LlmTopbar } from "./LlmTopbar";
import { importModelFiles } from "./importModels";

export function LlmLibrary({
  config,
  onSave,
  phase,
  status,
  onStart,
  onStop,
  onEditProfile,
  logsOpen,
  onToggleLogs,
}: {
  config: LlmConfig;
  onSave: (mutate: (draft: LlmConfig) => LlmConfig) => Promise<void>;
  phase: LlmPhase;
  status: LlmServerStatus | null;
  onStart: (modelId: string, profileId: string) => void;
  onStop: () => void;
  onEditProfile: (profileId: string) => void;
  logsOpen: boolean;
  onToggleLogs: () => void;
}) {

  const [importing, setImporting] = useState(false);
  const [viewMode, setViewMode] = useState<"card" | "list">("card");
  const [batchMode, setBatchMode] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());

  const filtered = useMemo(() => {
    const key = "";
    if (!key) return config.models;
    return config.models.filter((model) =>
      `${model.name} ${model.displayName ?? ""} ${model.architecture} ${model.quantization}`
        .toLowerCase()
        .includes(key),
    );
  }, [config.models]);

  const busy = phase === "running" || phase === "starting";

  const toggleSelect = (id: string) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const deleteSelected = () => {
    const ids = Array.from(selected);
    if (ids.length === 0) return;
    if (!window.confirm(`确定删除所选 ${ids.length} 个模型吗？（仅移出仓库，不删文件）`)) return;
    void onSave((draft) => {
      const profiles = draft.profiles.filter(
        (profile) => !ids.includes(profile.modelId ?? ""),
      );
      return {
        ...draft,
        models: draft.models.filter((model) => !ids.includes(model.id)),
        profiles,
        preferredModelId: ids.includes(draft.preferredModelId ?? "")
          ? null
          : draft.preferredModelId,
        preferredProfileId: profiles.some(
          (profile) => profile.id === draft.preferredProfileId,
        )
          ? draft.preferredProfileId
          : null,
      };
    });
    setSelected(new Set());
    setBatchMode(false);
  };

  const importFiles = async () => {
    if (!config.engines.length) {
      notify.warning(
        "请先添加推理框架",
        "已打开引擎设置：选择 llama-server / ninfer-serve 所在目录即可，添加后两边即时同步。",
      );
      useUIStore.getState().openSettings("models");
      return;
    }
    setImporting(true);
    try {
      await importModelFiles(onSave);
    } catch (error) {
      notify.error("导入失败", error);
    } finally {
      setImporting(false);
    }
  };

  const shared = {
    config,
    status,
    phase,
    onSave,
    onStart,
    onStop,
    onEditProfile,
  };

  return (
    <div>
      <LlmTopbar
        viewMode={viewMode}
        onViewMode={setViewMode}
        batchMode={batchMode}
        onToggleBatch={() => {
          setBatchMode((prev) => !prev);
          setSelected(new Set());
        }}
        selectedCount={selected.size}
        onDeleteSelected={deleteSelected}
        busy={busy}
        importing={importing}
        onImport={() => void importFiles()}
        logsOpen={logsOpen}
        onToggleLogs={onToggleLogs}
      />

      {filtered.length === 0 ? (
        <div className="mt-6 rounded-xl border border-dashed border-border/70 px-6 py-14 text-center">
          <p className="text-[13px] font-medium">
            {config.models.length === 0 ? "还没有模型" : "没有匹配的模型"}
          </p>
          <p className="mt-1 text-[11.5px] text-muted-foreground">
            {config.models.length === 0
              ? "导入 .gguf 或 .ninfer 模型文件后，即可在这里一键启动本地服务。"
              : "换个关键词试试。"}
          </p>
        </div>
      ) : viewMode === "card" ? (
        <div className="mt-4 grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-3">
          {filtered.map((model) => (
            <LlmModelCard
              key={model.id}
              model={model}
              batchMode={batchMode}
              selected={selected.has(model.id)}
              onToggleSelect={() => toggleSelect(model.id)}
              {...shared}
            />
          ))}
        </div>
      ) : (
        <div className="mt-4 space-y-2">
          {filtered.map((model) => (
            <LlmModelRow
              key={model.id}
              model={model}
              batchMode={batchMode}
              selected={selected.has(model.id)}
              onToggleSelect={() => toggleSelect(model.id)}
              {...shared}
            />
          ))}
        </div>
      )}
    </div>
  );
}
