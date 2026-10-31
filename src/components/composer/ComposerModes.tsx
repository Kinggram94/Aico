import { Check, ChevronDown, Hand } from "lucide-react";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useConfigStore } from "@/stores/configStore";
import type { AgentApprovalMode } from "@/types";

const triggerClass =
  "composer-chip flex h-7 items-center gap-1.5 text-[11.5px]";

const APPROVAL_ORDER: AgentApprovalMode[] = ["step", "plan", "auto"];

const APPROVAL_LABELS: Record<AgentApprovalMode, string> = {
  step: "每次询问",
  plan: "自动执行",
  auto: "完全访问",
};

const APPROVAL_DESCRIPTIONS: Record<AgentApprovalMode, string> = {
  step: "每次工具调用都先征求你的同意",
  plan: "常规生成直接执行，仅高影响操作（下载/安装/后台命令等）需确认",
  auto: "不再询问，直接执行所有操作",
};

export function PermissionPicker() {
  const mode = useConfigStore((state) => state.settings.agent.approvalMode);
  const update = useConfigStore((state) => state.updateSettings);

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className={triggerClass}
          title={APPROVAL_DESCRIPTIONS[mode]}
        >
          <Hand className="size-3.5" strokeWidth={1.6} />
          {APPROVAL_LABELS[mode]}
          <ChevronDown className="size-3 opacity-60" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-60">
        {APPROVAL_ORDER.map((value) => (
          <DropdownMenuItem
            key={value}
            onSelect={() => update({ agent: { approvalMode: value } })}
          >
            <span className="min-w-0 flex-1">
              <span className="block">{APPROVAL_LABELS[value]}</span>
              <span className="mt-0.5 block text-[9.5px] leading-4 text-muted-foreground/70">
                {APPROVAL_DESCRIPTIONS[value]}
              </span>
            </span>
            {mode === value ? <Check className="size-3.5" /> : null}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
