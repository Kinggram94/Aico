import { useState } from "react";
import { Check, ChevronDown } from "lucide-react";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { Slider } from "@/components/ui/slider";
import { preferredProvider } from "@/lib/providers";
import { useChatStore } from "@/stores/chatStore";
import { useConfigStore } from "@/stores/configStore";
import { useUIStore } from "@/stores/uiStore";
import { notify } from "@/lib/toast";
import { cn } from "@/lib/utils";
import type { Provider, ReasoningEffort } from "@/types";

const EFFORTS: ReasoningEffort[] = ["auto", "off", "low", "medium", "high"];

const EFFORT_LABELS: Record<ReasoningEffort, string> = {
  auto: "Auto",
  off: "关闭",
  low: "低",
  medium: "中",
  high: "高",
};

export function ComposerModelPicker({
  value,
  onChange,
}: {
  value: ReasoningEffort;
  onChange: (value: ReasoningEffort) => void;
}) {
  const [open, setOpen] = useState(false);
  const providers = useConfigStore((state) => state.providers);
  const defaultProviderId = useConfigStore(
    (state) => state.settings.chat.defaultProviderId,
  );
  const conversation = useChatStore(
    (state) =>
      state.conversations.find((item) => item.id === state.currentId) ?? null,
  );
  const openSettings = useUIStore((state) => state.openSettings);

  const activeProvider = preferredProvider(
    providers,
    conversation?.providerId,
    defaultProviderId,
  );
  const activeModel = conversation?.model || activeProvider?.model || "";
  const effortIndex = Math.max(0, EFFORTS.indexOf(value));

  const select = async (provider: Provider) => {
    setOpen(false);
    try {
      if (conversation) {
        await useChatStore.getState().updateConversation(conversation.id, {
          providerId: provider.id,
          model: provider.model,
        });
      } else {
        await useConfigStore.getState().setDefaultProvider(provider.id);
      }
    } catch (error) {
      notify.error("切换模型失败", error);
    }
  };

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <button
          type="button"
          className="composer-chip flex h-7 max-w-[190px] items-center gap-1.5 text-[11.5px]"
        >
          <span className="max-w-[120px] truncate">
            {activeModel || activeProvider?.name || "选择模型"}
          </span>
          <span className="shrink-0 text-[10.5px] text-muted-foreground">
            {EFFORT_LABELS[value]}
          </span>
          <ChevronDown className="size-3 shrink-0 opacity-55" />
        </button>
      </PopoverTrigger>
      <PopoverContent
        side="top"
        align="end"
        sideOffset={8}
        className="w-[286px] p-2"
      >
        {providers.length === 0 ? (
          <div className="px-2 py-4 text-center text-[11px] text-muted-foreground">
            <p>还没有可用模型</p>
            <button
              type="button"
              onClick={() => {
                setOpen(false);
                openSettings("models");
              }}
              className="mt-2 text-foreground hover:underline"
            >
              去添加模型
            </button>
          </div>
        ) : (
          <div className="max-h-[260px] space-y-0.5 overflow-y-auto">
            {providers.map((provider) => {
              const selected = provider.id === activeProvider?.id;
              return (
                <button
                  type="button"
                  key={provider.id}
                  onClick={() => void select(provider)}
                  className={cn(
                    "flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left transition-colors",
                    selected
                      ? "bg-foreground/[0.06]"
                      : "hover:bg-foreground/[0.045]",
                  )}
                >
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[12px] text-foreground">
                      {provider.model || provider.name}
                    </span>
                    <span className="block truncate text-[9.5px] text-muted-foreground/70">
                      {provider.name}
                    </span>
                  </span>
                  {provider.supportsImages === true ? (
                    <span className="shrink-0 rounded-full border border-border/80 px-1.5 py-px text-[9px] text-muted-foreground">
                      视觉
                    </span>
                  ) : null}
                  {selected ? (
                    <Check className="size-3.5 shrink-0 text-foreground" />
                  ) : null}
                </button>
              );
            })}
          </div>
        )}

        <div className="my-2 h-px bg-border/70" />
        <div className="px-1">
          <div className="flex items-center justify-between">
            <span className="text-[11.5px] font-medium text-foreground">
              思考强度
            </span>
            <span className="text-[10.5px] text-muted-foreground">
              {EFFORT_LABELS[value]}
            </span>
          </div>
          <div className="pt-1.5">
            <Slider
              value={[effortIndex]}
              min={0}
              max={4}
              step={1}
              onValueChange={([index]) =>
                onChange(EFFORTS[index] ?? "auto")
              }
            />
          </div>
          <div className="mt-1 flex justify-between text-[8.5px] text-muted-foreground/70">
            {EFFORTS.map((effort) => (
              <span
                key={effort}
                className={cn(effort === value && "text-foreground")}
              >
                {EFFORT_LABELS[effort]}
              </span>
            ))}
          </div>
        </div>
      </PopoverContent>
    </Popover>
  );
}
