import { MoreHorizontal, Trash2 } from "lucide-react";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { notify } from "@/lib/toast";
import type { LlmConfig, LlmModel } from "@/types";

export function LlmModelMenu({
  model,
  anyRunning,
  onSave,
  onEditProfile,
  editProfileId,
}: {
  model: LlmModel;
  anyRunning: boolean;
  onSave: (mutate: (draft: LlmConfig) => LlmConfig) => Promise<void>;
  onEditProfile?: (profileId: string) => void;
  editProfileId?: string;
}) {
  const displayName = model.displayName || model.name;

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="rounded p-1.5 text-muted-foreground hover:bg-muted/60 hover:text-foreground"
        >
          <MoreHorizontal className="size-4" strokeWidth={1.6} />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        {onEditProfile && editProfileId ? (
          <DropdownMenuItem onClick={() => onEditProfile(editProfileId)}>
            编辑参数
          </DropdownMenuItem>
        ) : null}
        <DropdownMenuItem
          onClick={() =>
            void navigator.clipboard
              .writeText(model.path)
              .then(() => notify.info("路径已复制", model.path))
              .catch(() => notify.error("复制失败"))
          }
        >
          复制模型路径
        </DropdownMenuItem>
        <DropdownMenuItem
          onClick={() =>
            void onSave((draft) => ({
              ...draft,
              preferredModelId: model.id,
            }))
          }
        >
          设为默认模型
        </DropdownMenuItem>
        <DropdownMenuItem
          onClick={() => {
            const next = window.prompt("模型显示名", displayName);
            if (next === null) return;
            void onSave((draft) => ({
              ...draft,
              models: draft.models.map((item) =>
                item.id === model.id ? { ...item, displayName: next.trim() || null } : item,
              ),
            }));
          }}
        >
          重命名
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem
          disabled={anyRunning}
          className="text-red-500 focus:text-red-500"
          onClick={() =>
            void onSave((draft) => {
              const profiles = draft.profiles.filter(
                (profile) => profile.modelId !== model.id,
              );
              return {
                ...draft,
                models: draft.models.filter((item) => item.id !== model.id),
                profiles,
                preferredModelId:
                  draft.preferredModelId === model.id
                    ? null
                    : draft.preferredModelId,
                preferredProfileId: profiles.some(
                  (profile) => profile.id === draft.preferredProfileId,
                )
                  ? draft.preferredProfileId
                  : null,
              };
            })
          }
        >
          <Trash2 className="size-3.5" strokeWidth={1.6} /> 删除
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
