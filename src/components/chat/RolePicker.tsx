import { Ban, Check, ChevronDown } from "lucide-react";
import { AgentIcon } from "@/components/agents/AgentIcon";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useChatStore } from "@/stores/chatStore";
import { useConfigStore } from "@/stores/configStore";
import { notify } from "@/lib/toast";
import { cn } from "@/lib/utils";

interface RolePickerProps {
  variant?: "default" | "bare" | "composer";
}

export function RolePicker({ variant = "default" }: RolePickerProps) {
  const roles = useConfigStore((state) => state.roles);
  const defaultRoleId = useConfigStore(
    (state) => state.settings.chat.defaultRoleId,
  );
  const conversation = useChatStore(
    (state) =>
      state.conversations.find((item) => item.id === state.currentId) ?? null,
  );
  // 旧会话可能仍保存 none：没有角色提示词与工具约束。
  const activeId = conversation?.roleId ?? defaultRoleId;
  const active = roles.find((item) => item.id === activeId);

  const select = async (roleId: string) => {
    try {
      if (conversation) {
        await useChatStore
          .getState()
          .updateConversation(conversation.id, { roleId });
      } else {
        await useConfigStore.getState().setDefaultRole(roleId);
      }
    } catch (error) {
      notify.error("切换 Agent 失败", error);
    }
  };

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className={cn(
            "items-center gap-1.5 text-xs transition-colors",
            variant === "composer"
              ? "composer-chip flex h-6 max-w-[96px] px-1.5 text-[11.5px]"
              : variant === "bare"
                ? "flex h-7 rounded-md bg-background/60 px-1.5 text-[12px] text-muted-foreground backdrop-blur-sm hover:bg-rowhover hover:text-foreground"
                : "hidden h-8 rounded-lg border border-border bg-card px-2.5 text-muted-foreground hover:border-borderhover hover:text-foreground sm:flex",
          )}
        >
          <span className="flex size-4 items-center justify-center text-muted-foreground">
            {active ? (
              <AgentIcon role={active} className="text-muted-foreground" />
            ) : (
              <Ban className="size-4" strokeWidth={1.6} />
            )}
          </span>
          <span className="max-w-[58px] truncate">
            {active?.name ?? "Agent"}
          </span>
          <ChevronDown className="size-3 opacity-60" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-44">
        <DropdownMenuLabel>当前 Agent</DropdownMenuLabel>
        {roles.map((role) => (
          <DropdownMenuItem key={role.id} onSelect={() => void select(role.id)}>
            <AgentIcon role={role} className="text-muted-foreground" />
            <span className="flex-1 truncate">{role.name}</span>
            {activeId === role.id ? <Check className="size-3.5 text-accent" /> : null}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
