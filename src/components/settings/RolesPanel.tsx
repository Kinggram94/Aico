import { useState } from "react";
import { Lock, Pencil, Plus, Star, Trash2 } from "lucide-react";
import { AgentIcon } from "@/components/agents/AgentIcon";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { notify } from "@/lib/toast";
import { cn } from "@/lib/utils";
import { useConfigStore } from "@/stores/configStore";
import type { Role } from "@/types";
import { RoleDialog } from "./RoleDialog";
import { PanelHeading } from "./SettingRow";

export function RolesPanel() {
  const roles = useConfigStore((state) => state.roles);
  const defaultId = useConfigStore((state) => state.settings.chat.defaultRoleId);
  const setDefault = useConfigStore((state) => state.setDefaultRole);
  const removeRole = useConfigStore((state) => state.deleteRole);
  const [editor, setEditor] = useState<{ open: boolean; role: Role | null }>({
    open: false,
    role: null,
  });
  const [deleteTarget, setDeleteTarget] = useState<Role | null>(null);

  return (
    <div>
      <div className="mb-5 flex items-end justify-between gap-4">
        <div className="min-w-0">
          <PanelHeading title="Agent" />
          <p className="max-w-2xl text-[11.5px] leading-relaxed text-muted-foreground">
            Agent 决定系统提示词、可用工具与默认工作方式。
          </p>
        </div>
        <Button
          variant="gradient"
          size="sm"
          onClick={() => setEditor({ open: true, role: null })}
        >
          <Plus /> 新建 Agent
        </Button>
      </div>

      <div className="grid gap-2.5 xl:grid-cols-2">
        {roles.map((role) => {
          const isDefault = role.id === defaultId;
          return (
            <div
              key={role.id}
              className={cn(
                "group rounded-xl border bg-card/50 p-3.5 transition-all hover:bg-card hover:shadow-soft",
                isDefault ? "border-accent/30" : "border-border/70",
              )}
            >
              <div className="flex items-start gap-2.5">
                <span className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-muted/70 text-muted-foreground">
                  <AgentIcon role={role} />
                </span>
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="text-[13px] font-medium">{role.name}</span>
                    {role.builtIn ? (
                      <Badge variant="outline" className="gap-0.5 px-1.5 py-0 text-[9px]">
                        <Lock className="size-2.5" /> 内置
                      </Badge>
                    ) : null}
                    {isDefault ? (
                      <Badge className="gap-0.5 px-1.5 py-0 text-[9px]">
                        <Star className="size-2.5 fill-current" /> 默认
                      </Badge>
                    ) : null}
                  </div>
                  <p className="mt-1 line-clamp-2 text-[10.5px] leading-relaxed text-muted-foreground">
                    {role.systemPrompt}
                  </p>
                </div>
              </div>
              <div className="mt-3 flex items-center gap-1 border-t border-border/50 pt-2">
                <Button
                  variant="ghost"
                  size="sm"
                  className="h-7 px-2 text-[11px]"
                  onClick={() => setEditor({ open: true, role })}
                >
                  <Pencil /> 编辑
                </Button>
                {!isDefault ? (
                  <Button
                    variant="ghost"
                    size="sm"
                    className="h-7 px-2 text-[11px]"
                    onClick={() =>
                      void setDefault(role.id).catch((error) =>
                        notify.error("设置默认角色失败", error),
                      )
                    }
                  >
                    设为默认
                  </Button>
                ) : null}
                <Button
                  variant="ghost"
                  size="iconSm"
                  className="ml-auto text-muted-foreground hover:text-destructive"
                  title={roles.length <= 1 ? "至少保留一个 Agent" : "删除 Agent"}
                  disabled={roles.length <= 1}
                  onClick={() => setDeleteTarget(role)}
                >
                  <Trash2 />
                </Button>
              </div>
            </div>
          );
        })}
      </div>

      <RoleDialog
        role={editor.role}
        open={editor.open}
        onClose={() => setEditor({ open: false, role: null })}
      />
      <AlertDialog
        open={Boolean(deleteTarget)}
        onOpenChange={(open) => !open && setDeleteTarget(null)}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>删除这个 Agent？</AlertDialogTitle>
            <AlertDialogDescription>
              「{deleteTarget?.name}」的系统提示词会从本机删除；已有对话仍保留。
              {deleteTarget?.builtIn ? "内置 Agent 删除后不会自动恢复。" : ""}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction
              destructive
              onClick={() => {
                if (deleteTarget) {
                  void removeRole(deleteTarget.id).catch((error) =>
                    notify.error("删除角色失败", error),
                  );
                }
                setDeleteTarget(null);
              }}
            >
              删除
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
