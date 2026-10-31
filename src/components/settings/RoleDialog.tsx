import { useEffect, useState } from "react";
import { AgentIcon } from "@/components/agents/AgentIcon";
import {
  AGENT_ICONS,
  AGENT_ICON_KEYS,
  DEFAULT_AGENT_ICON,
} from "@/components/agents/agentIcons";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { cn } from "@/lib/utils";
import { useConfigStore } from "@/stores/configStore";
import type { Role, SkillMeta } from "@/types";
import { RoleSkillPicker } from "./RoleSkillPicker";
import { RoleToolScope } from "./RoleToolScope";

interface RoleDialogProps {
  role: Role | null;
  open: boolean;
  onClose: () => void;
}

export function RoleDialog({ role, open, onClose }: RoleDialogProps) {
  const [name, setName] = useState("");
  const [emoji, setEmoji] = useState(DEFAULT_AGENT_ICON);
  const [iconOpen, setIconOpen] = useState(false);
  const [prompt, setPrompt] = useState("");
  const [skillIds, setSkillIds] = useState<string[]>([]);
  const [toolIds, setToolIds] = useState<string[] | null>(null);
  const [skills, setSkills] = useState<SkillMeta[]>([]);
  const [saving, setSaving] = useState(false);
  const upsert = useConfigStore((state) => state.upsertRole);

  useEffect(() => {
    if (!open) return;
    setName(role?.name ?? "");
    setEmoji(role?.emoji ?? DEFAULT_AGENT_ICON);
    setIconOpen(false);
    setPrompt(role?.systemPrompt ?? "");
    setSkillIds(role?.skillIds ?? []);
    setToolIds(role?.toolIds ?? null);
    api
      .skillsList()
      .then((items) => {
        setSkills(items);
        setSkillIds((ids) => ids.filter((id) => items.some((skill) => skill.id === id)));
      })
      .catch((error) => notify.error("加载技能失败", error));
  }, [open, role]);

  const toggleSkill = (id: string) => {
    setSkillIds((value) => {
      if (value.includes(id)) return value.filter((item) => item !== id);
      return [...value, id];
    });
  };

  const save = async () => {
    if (!name.trim() || !prompt.trim()) return;
    setSaving(true);
    try {
      await upsert({
        id: role?.id,
        name: name.trim(),
        emoji: emoji.trim() || DEFAULT_AGENT_ICON,
        systemPrompt: prompt.trim(),
        builtIn: role?.builtIn ?? false,
        skillIds,
        toolIds,
      });
      notify.success(role ? "Agent 已更新" : "Agent 已创建");
      onClose();
    } catch (error) {
      notify.error("保存 Agent 失败", error);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={(value) => !value && onClose()}>
      <DialogContent className="max-w-xl">
        <DialogHeader>
          <DialogTitle>{role ? "编辑 Agent" : "新建 Agent"}</DialogTitle>
        </DialogHeader>
        <div className="space-y-3">
          <div className="flex gap-2">
            <div className="w-20 space-y-1.5">
              <Label>图标</Label>
              {role && role.builtIn ? (
                <div className="flex h-9 items-center justify-center rounded-lg border border-input bg-muted/40 text-muted-foreground">
                  <AgentIcon role={role} />
                </div>
              ) : (
                <DropdownMenu open={iconOpen} onOpenChange={setIconOpen}>
                  <DropdownMenuTrigger asChild>
                    <button
                      type="button"
                      title="选择图标"
                      className="flex h-9 w-full items-center justify-center rounded-lg border border-input bg-background transition-colors hover:bg-muted/50"
                    >
                      {(() => {
                        const Icon = AGENT_ICONS[emoji];
                        return Icon ? (
                          <Icon className="size-4" strokeWidth={1.6} />
                        ) : (
                          <span className="text-base leading-none">
                            {emoji || "◈"}
                          </span>
                        );
                      })()}
                    </button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="start" className="w-60 p-2">
                    <div className="grid grid-cols-6 gap-1">
                      {AGENT_ICON_KEYS.map((key) => {
                        const Icon = AGENT_ICONS[key];
                        return (
                          <button
                            key={key}
                            type="button"
                            title={key}
                            onClick={() => {
                              setEmoji(key);
                              setIconOpen(false);
                            }}
                            className={cn(
                              "flex size-8 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-muted hover:text-foreground",
                              emoji === key && "bg-muted text-foreground",
                            )}
                          >
                            <Icon className="size-4" strokeWidth={1.6} />
                          </button>
                        );
                      })}
                    </div>
                  </DropdownMenuContent>
                </DropdownMenu>
              )}
            </div>
            <div className="flex-1 space-y-1.5">
              <Label>名称</Label>
              <Input
                value={name}
                onChange={(event) => setName(event.target.value)}
                maxLength={40}
                placeholder="例如：产品经理"
              />
            </div>
          </div>
          <div className="space-y-1.5">
            <Label>系统提示词</Label>
            <Textarea
              value={prompt}
              onChange={(event) => setPrompt(event.target.value)}
              className="min-h-[180px]"
              placeholder="描述这个 Agent 的身份、目标、工作方式和输出格式…"
            />
          </div>
          <div className="space-y-1.5">
            <div className="flex items-baseline justify-between gap-3">
              <Label>固定技能</Label>
              <span className="text-[10px] text-muted-foreground/70">
                已选 {skillIds.length} · 仅显示已开启技能；留空则不注入
              </span>
            </div>
            <RoleSkillPicker
              skills={skills}
              selected={skillIds}
              onToggle={toggleSkill}
            />
          </div>
          <RoleToolScope value={toolIds} onChange={setToolIds} />
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            取消
          </Button>
          <Button
            variant="gradient"
            disabled={saving || !name.trim() || !prompt.trim()}
            onClick={() => void save()}
          >
            保存
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
