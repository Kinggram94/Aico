import { useEffect, useState } from "react";
import { Copy, Plus, Trash2, X } from "lucide-react";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { Switch } from "@/components/ui/switch";
import { LlmPresetCustomArgs } from "./LlmPresetCustomArgs";
import { LlmPresetInfo } from "./LlmPresetInfo";
import { LlmPresetLlama } from "./LlmPresetLlama";
import { LlmPresetNinfer } from "./LlmPresetNinfer";
import { templateForEngine } from "./profileTemplates";
import type { LlmConfig, LlmProfile } from "@/types";

const iconBtn =
  "flex size-7 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-muted/60 hover:text-foreground";

export function LlmPresetDialog({
  open,
  onOpenChange,
  config,
  initialProfileId,
  onSave,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  config: LlmConfig;
  initialProfileId?: string | null;
  onSave: (mutate: (draft: LlmConfig) => LlmConfig) => Promise<void>;
}) {
  const [activeId, setActiveId] = useState(initialProfileId ?? config.profiles[0]?.id ?? "");
  const activeProfile = config.profiles.find((item) => item.id === activeId);
  const modelId = activeProfile?.modelId ?? null;
  const visibleProfiles = modelId
    ? config.profiles.filter((item) => item.modelId === modelId)
    : config.profiles;
  const profile =
    visibleProfiles.find((item) => item.id === activeId) ?? visibleProfiles[0];
  const [nameDraft, setNameDraft] = useState(profile?.name ?? "");

  useEffect(() => {
    if (open && initialProfileId) setActiveId(initialProfileId);
  }, [open, initialProfileId]);

  useEffect(() => {
    setNameDraft(profile?.name ?? "");
  }, [profile?.id, open]);

  const engineType = (() => {
    const engineId = profile?.engineId || config.activeEngineId;
    const engine = config.engines.find((item) => item.id === engineId);
    return engine?.engineType ?? "llamacpp";
  })();

  const patch = (updates: Partial<LlmProfile>) => {
    if (!profile) return;
    void onSave((draft) => ({
      ...draft,
      profiles: draft.profiles.map((item) =>
        item.id === profile.id ? { ...item, ...updates } : item,
      ),
    }));
  };

  const create = () => {
    const id = crypto.randomUUID();
    const seed = templateForEngine(engineType);
    void onSave((draft) => ({
      ...draft,
      profiles: [
        ...draft.profiles,
        { ...seed, id, modelId: profile?.modelId ?? null },
      ],
    }));
    setActiveId(id);
  };

  const copy = () => {
    if (!profile) return;
    const id = crypto.randomUUID();
    void onSave((draft) => ({
      ...draft,
      profiles: [
        ...draft.profiles,
        {
          ...profile,
          id,
          modelId: profile.modelId ?? null,
          name: `${profile.name || "未命名预设"} 副本`,
        },
      ],
    }));
    setActiveId(id);
  };

  const remove = () => {
    if (!profile || visibleProfiles.length <= 1) return;
    const remaining = visibleProfiles.filter((item) => item.id !== profile.id);
    void onSave((draft) => ({
      ...draft,
      profiles: draft.profiles.filter((item) => item.id !== profile.id),
    }));
    setActiveId(remaining[0]?.id ?? "");
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent showClose={false} className="max-h-[88vh] max-w-4xl overflow-y-auto">
        <div className="flex h-8 items-center gap-2">
          <DialogTitle className="text-[15px] font-medium">编辑运行预设</DialogTitle>
          <div className="ml-auto flex items-center gap-2">
            <label className="flex items-center gap-1.5 text-[11.5px] text-muted-foreground">
              实验模式
              <Switch
                checked={profile?.experimental ?? false}
                disabled={!profile}
                onCheckedChange={(value) => patch({ experimental: value })}
              />
            </label>
            <span className="h-4 w-px bg-border" />
            <select
              value={profile?.id ?? ""}
              onChange={(event) => setActiveId(event.target.value)}
              className="h-8 rounded-lg border border-border/70 bg-background/70 px-2 text-[12px] outline-none"
            >
              {visibleProfiles.map((item) => (
                <option key={item.id} value={item.id}>
                  {item.name || "未命名预设"}
                </option>
              ))}
            </select>
            <button type="button" title="新建预设" onClick={create} className={iconBtn}>
              <Plus className="size-4" strokeWidth={1.6} />
            </button>
            <button type="button" title="复制预设" onClick={copy} className={iconBtn}>
              <Copy className="size-4" strokeWidth={1.6} />
            </button>
            <button
              type="button"
              title="删除预设"
              onClick={remove}
              disabled={visibleProfiles.length <= 1}
              className={`${iconBtn} hover:text-red-500 disabled:opacity-30`}
            >
              <Trash2 className="size-4" strokeWidth={1.6} />
            </button>
            <span className="mx-1 h-4 w-px bg-border" />
            <button
              type="button"
              title="关闭"
              onClick={() => onOpenChange(false)}
              className={iconBtn}
            >
              <X className="size-4" strokeWidth={1.6} />
            </button>
          </div>
        </div>

        {profile ? (
          <div>
            <LlmPresetInfo
              profile={profile}
              patch={patch}
              engines={config.engines}
              nameDraft={nameDraft}
              onNameChange={setNameDraft}
            />
            {profile.experimental ? (
              <LlmPresetCustomArgs no="02" profile={profile} patch={patch} />
            ) : (
              <>
                {engineType === "llamacpp" ? (
                  <LlmPresetLlama profile={profile} patch={patch} />
                ) : (
                  <LlmPresetNinfer
                    profile={profile}
                    patch={patch}
                    kvmem={engineType === "ninfer_kvmem"}
                  />
                )}
                <LlmPresetCustomArgs
                  no={engineType === "llamacpp" ? "05" : "08"}
                  profile={profile}
                  patch={patch}
                />
              </>
            )}
          </div>
        ) : null}
      </DialogContent>
    </Dialog>
  );
}
