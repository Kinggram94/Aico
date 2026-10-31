import { useEffect, useMemo, useState } from "react";
import { Check, Search } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { AGENT_DEFAULT_TOOL_NAMES } from "@/lib/connectors";
import { notify } from "@/lib/toast";
import { cn } from "@/lib/utils";
import type { ConnectorTool } from "@/types";

interface AgentToolPickerDialogProps {
  open: boolean;
  connectorName: string;
  tools: ConnectorTool[];
  selected: string[];
  onClose: () => void;
  onSave: (tools: string[]) => void | Promise<void>;
}

/** 工具集预设：参考 cat-chat TOOL_PRESETS，一键切换常用组合。 */
const TOOL_PRESETS: { id: string; label: string; names: string[] }[] = [
  {
    id: "readonly",
    label: "只读",
    names: [
      "get_system_stats",
      "get_workflow",
      "queue",
      "get_history",
      "get_image",
      "workspace",
    ],
  },
  {
    id: "standard",
    label: "标准",
    names: [...AGENT_DEFAULT_TOOL_NAMES],
  },
  {
    id: "comfyui",
    label: "ComfyUI 执行",
    names: [
      ...AGENT_DEFAULT_TOOL_NAMES,
      "list_local_models",
      "search_custom_nodes",
    ],
  },
  {
    id: "full",
    label: "全能",
    names: [], // 全部工具
  },
];

export function AgentToolPickerDialog({
  open,
  connectorName,
  tools,
  selected,
  onClose,
  onSave,
}: AgentToolPickerDialogProps) {
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [query, setQuery] = useState("");

  const defaults = useMemo(
    () => tools.filter((tool) => tool.agentDefault).map((tool) => tool.name),
    [tools],
  );

  useEffect(() => {
    if (!open) return;
    setQuery("");
    setPicked(new Set(selected.length ? selected : defaults));
  }, [open]);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return tools;
    return tools.filter((tool) =>
      `${tool.name} ${tool.description}`.toLowerCase().includes(needle),
    );
  }, [tools, query]);

  const toggle = (name: string) => {
    setPicked((current) => {
      const next = new Set(current);
      if (next.has(name)) next.delete(name);
      else next.add(name);
      return next;
    });
  };

  const save = async () => {
    const list = picked.size ? [...picked] : defaults;
    if (!list.length) {
      notify.warning("请至少保留一个工具");
      return;
    }
    await onSave(list);
    onClose();
  };

  return (
    <Dialog open={open} onOpenChange={(value) => !value && onClose()}>
      <DialogContent className="max-h-[84vh] max-w-2xl overflow-hidden">
        <DialogHeader>
          <DialogTitle>{connectorName} · Agent 工具白名单</DialogTitle>
          <DialogDescription>
            只允许这里勾选的底层工具被 Agent 调用。默认只开启核心工具；下载模型、安装节点、重启 ComfyUI 等需确认工具默认关闭。
          </DialogDescription>
        </DialogHeader>

        <div className="flex flex-wrap items-center gap-2">
          <div className="relative min-w-[180px] flex-1">
            <Search className="absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground" />
            <Input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="搜索工具…"
              className="h-8 pl-8 text-xs"
            />
          </div>
          {TOOL_PRESETS.map((preset) => (
            <Button
              key={preset.id}
              variant="ghost"
              size="sm"
              className="h-8 text-[11px]"
              title={`一键勾选：${preset.label}`}
              onClick={() =>
                setPicked(
                  new Set(
                    preset.names.length ? preset.names : tools.map((tool) => tool.name),
                  ),
                )
              }
            >
              {preset.label}
            </Button>
          ))}
          <span className="text-[10px] text-muted-foreground">
            已选 {picked.size} / {tools.length}
          </span>
        </div>

        <div className="max-h-[52vh] space-y-1 overflow-y-auto pr-1">
          {filtered.length ? (
            filtered.map((tool) => {
              const checked = picked.has(tool.name);
              return (
                <button
                  type="button"
                  key={tool.name}
                  role="checkbox"
                  aria-checked={checked}
                  onClick={() => toggle(tool.name)}
                  className={cn(
                    "flex w-full items-start gap-2.5 rounded-lg border px-3 py-2 text-left transition-colors",
                    checked
                      ? "border-accent/30 bg-accent/5"
                      : "border-border/60 bg-card/40 hover:bg-card",
                  )}
                >
                  <span
                    className={cn(
                      "mt-0.5 flex size-4 shrink-0 items-center justify-center rounded border",
                      checked
                        ? "border-accent bg-accent text-accent-foreground"
                        : "border-border bg-background",
                    )}
                  >
                    {checked ? <Check className="size-3" /> : null}
                  </span>
                  <span className="min-w-0 flex-1">
                    <span className="flex flex-wrap items-center gap-1.5">
                      <span className="font-mono text-[11px] font-medium">{tool.name}</span>
                      {tool.agentDefault ? (
                        <Badge variant="secondary" className="px-1.5 py-0 text-[9px]">
                          默认
                        </Badge>
                      ) : null}
                      {tool.recommended ? (
                        <Badge variant="outline" className="px-1.5 py-0 text-[9px]">
                          推荐
                        </Badge>
                      ) : null}
                      {tool.dangerous ? (
                        <Badge variant="outline" className="px-1.5 py-0 text-[9px]">
                          需确认
                        </Badge>
                      ) : null}
                    </span>
                    <span className="mt-0.5 line-clamp-1 block text-[9.5px] text-muted-foreground">
                      {tool.description}
                    </span>
                  </span>
                </button>
              );
            })
          ) : (
            <p className="rounded-lg border border-dashed border-border/70 px-3 py-8 text-center text-[11px] text-muted-foreground">
              没有匹配的工具
            </p>
          )}
        </div>

        <div className="flex justify-end gap-2">
          <Button variant="ghost" size="sm" onClick={onClose}>
            取消
          </Button>
          <Button size="sm" onClick={() => void save()}>
            保存
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
