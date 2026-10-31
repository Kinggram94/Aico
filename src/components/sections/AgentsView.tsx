import { useEffect, useState } from "react";
import { Check, Plus } from "lucide-react";
import { AgentIcon } from "@/components/agents/AgentIcon";
import { Button } from "@/components/ui/button";
import { RoleDialog } from "@/components/settings/RoleDialog";
import { ALL_TOOLS } from "@/components/settings/RoleToolScope";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useChatStore } from "@/stores/chatStore";
import { useConfigStore } from "@/stores/configStore";
import type { Role, SkillMeta } from "@/types";
import { SectionShell } from "./SectionShell";

export function AgentsView() {
  const roles = useConfigStore((state) => state.roles);
  const deleteRole = useConfigStore((state) => state.deleteRole);
  const defaultRoleId = useConfigStore((state) => state.settings.chat.defaultRoleId);
  const setDefaultRole = useConfigStore((state) => state.setDefaultRole);
  const [skills, setSkills] = useState<SkillMeta[]>([]);
  const [editing, setEditing] = useState<{ open: boolean; role: Role | null }>({
    open: false,
    role: null,
  });
  const conversation = useChatStore(
    (state) =>
      state.conversations.find((item) => item.id === state.currentId) ?? null,
  );
  useEffect(() => {
    api
      .skillsList()
      .then(setSkills)
      .catch(() => undefined);
  }, []);

  const useForConversation = async (roleId: string) => {
    if (!conversation) return;
    try {
      await useChatStore.getState().updateConversation(conversation.id, { roleId });
      notify.success("已切换当前对话的 Agent");
    } catch (error) {
      notify.error("切换 Agent 失败", error);
    }
  };

  const makeDefault = async (roleId: string) => {
    try {
      await setDefaultRole(roleId);
      notify.success("已设为默认 Agent");
    } catch (error) {
      notify.error("设置默认 Agent 失败", error);
    }
  };

  return (
    <SectionShell
      title="Agent"
      description="Agent 决定系统提示词、可用工具与默认工作方式。对话里可以随时切换；每个 Agent 可以固定自己的技能，未固定时不会自动注入，仍可在会话里用 / 选择。"
      actions={
        <button
          type="button"
          onClick={() => setEditing({ open: true, role: null })}
          className="flex h-8 items-center gap-1.5 rounded-lg bg-foreground px-3 text-[12px] font-medium text-background hover:opacity-85"
        >
          <Plus className="size-3.5" strokeWidth={1.8} /> 新建 Agent
        </button>
      }
    >
      <div className="grid gap-3 sm:grid-cols-2">
        {roles.map((role) => {
          const boundSkills = role.skillIds
            .map((id) => skills.find((skill) => skill.id === id)?.name)
            .filter((name): name is string => Boolean(name));
          return (
          <div
            key={role.id}
            className="rounded-xl border border-border/70 bg-card/60 p-4"
          >
            <div className="flex items-start gap-3">
              <div className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-muted/60 text-muted-foreground">
                <AgentIcon role={role} />
              </div>
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-2">
                  <span className="text-[14px] font-medium">{role.name}</span>
                  {defaultRoleId === role.id ? (
                    <span className="rounded bg-muted px-1.5 py-0.5 text-[9.5px] text-muted-foreground">
                      默认
                    </span>
                  ) : null}
                </div>
                <p className="mt-1 line-clamp-3 text-[11.5px] leading-relaxed text-muted-foreground">
                  {role.systemPrompt}
                </p>
              </div>
            </div>
            <div className="mt-3 flex flex-wrap items-center gap-1 border-t border-border/50 pt-2 text-[10px] text-muted-foreground/70">
              <span className="mr-1">固定技能</span>
              {boundSkills.length ? (
                boundSkills.map((name) => (
                  <span key={name} className="rounded bg-muted/60 px-1.5 py-0.5 text-muted-foreground">
                    {name}
                  </span>
                ))
              ) : (
                <span>未固定：不自动注入</span>
              )}
              <span className="mx-1 text-border">·</span>
              <span className="mr-1">ComfyUI 工具</span>
              {role.toolIds == null ? (
                <span>跟随全局白名单</span>
              ) : role.toolIds.includes(ALL_TOOLS) ? (
                <span className="rounded bg-muted/60 px-1.5 py-0.5">全部</span>
              ) : role.toolIds.length === 0 ? (
                <span className="rounded bg-muted/60 px-1.5 py-0.5">不使用</span>
              ) : (
                <span className="rounded bg-muted/60 px-1.5 py-0.5">
                  自定义 {role.toolIds.length} 个
                </span>
              )}
            </div>
            <div className="mt-3 flex flex-wrap gap-2">
              {conversation ? (
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => void useForConversation(role.id)}
                >
                  用于当前对话
                </Button>
              ) : null}
              {defaultRoleId !== role.id ? (
                <Button size="sm" variant="ghost" onClick={() => void makeDefault(role.id)}>
                  设为默认
                </Button>
              ) : (
                <span className="inline-flex items-center gap-1 px-2 text-[11px] text-muted-foreground">
                  <Check className="size-3" /> 当前默认
                </span>
              )}
              <Button size="sm" variant="ghost" onClick={() => setEditing({ open: true, role })}>
                编辑
              </Button>
              <Button
                size="sm"
                variant="ghost"
                onClick={() => {
                  if (!window.confirm(`确定删除 Agent「${role.name}」吗？`)) return;
                  void deleteRole(role.id).catch((error) =>
                    notify.error("删除 Agent 失败", error),
                  );
                }}
              >
                删除
              </Button>
            </div>
          </div>
          );
        })}
      </div>
      <p className="mt-4 text-[11px] text-muted-foreground/70">
        输入框下方的「执行」开关决定本轮是否调用工具；每个 Agent 的固定技能可在卡片里点「编辑」修改。
      </p>
      <RoleDialog
        role={editing.role}
        open={editing.open}
        onClose={() => setEditing({ open: false, role: null })}
      />
    </SectionShell>
  );
}
