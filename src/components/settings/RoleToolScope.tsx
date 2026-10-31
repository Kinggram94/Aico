import { useEffect, useMemo, useState } from "react";
import { Check } from "lucide-react";
import { Label } from "@/components/ui/label";
import { AGENT_DEFAULT_TOOL_NAMES } from "@/lib/connectors";
import { api } from "@/lib/api";
import { cn } from "@/lib/utils";
import { useConfigStore } from "@/stores/configStore";
import type { ToolCatalogEntry } from "@/types";

type ToolScopeMode = "global" | "all" | "off" | "custom";

const MODES: { id: ToolScopeMode; label: string; hint: string }[] = [
  { id: "global", label: "跟随全局", hint: "使用「设置 → 连接器」里的全局工具白名单" },
  { id: "all", label: "全部", hint: "开放 ComfyUI MCP 的全部工具，含自定义节点工具" },
  { id: "off", label: "不使用 ComfyUI", hint: "本 Agent 只有 Aico 原生工具，不会连接 MCP" },
  { id: "custom", label: "自定义", hint: "只允许本 Agent 使用勾选的 ComfyUI 工具" },
];

export const ALL_TOOLS = "*";

export const toolScopeMode = (value: string[] | null): ToolScopeMode =>
  value == null
    ? "global"
    : value.includes(ALL_TOOLS)
      ? "all"
      : value.length === 0
        ? "off"
        : "custom";

interface RoleToolScopeProps {
  value: string[] | null;
  onChange: (value: string[] | null) => void;
}

interface CatalogItem {
  name: string;
  connectorName: string;
  description: string;
  dangerous: boolean;
}

export function RoleToolScope({ value, onChange }: RoleToolScopeProps) {
  const settings = useConfigStore((state) => state.settings);
  const [entries, setEntries] = useState<ToolCatalogEntry[]>([]);
  const mode = toolScopeMode(value);

  useEffect(() => {
    let cancelled = false;
    api
      .toolCatalog()
      .then((list) => {
        if (!cancelled) setEntries(list);
      })
      .catch(() => {
        if (!cancelled) setEntries([]);
      });
    return () => {
      cancelled = true;
    };
  }, [settings.agent.connectorId]);

  const multi = entries.some(
    (entry) => entry.source === "connector" && entry.name !== entry.bareName,
  );

  const catalog = useMemo(() => {
    const items: CatalogItem[] = entries
      .filter((entry) => entry.source === "connector")
      .map((entry) => ({
        name: entry.name,
        connectorName: entry.connectorName ?? "",
        description: entry.description || entry.bareName,
        dangerous: entry.dangerous,
      }));
    const seen = new Set(items.map((item) => item.name));
    const addName = (name: string) => {
      if (!name || name === ALL_TOOLS || seen.has(name)) return;
      seen.add(name);
      items.push({ name, connectorName: "", description: "", dangerous: false });
    };
    // 连接器未启动时目录里没有 MCP 工具，用已知名单兜底。
    AGENT_DEFAULT_TOOL_NAMES.forEach(addName);
    settings.agent.connectorTools.forEach(addName);
    (value ?? []).forEach(addName);
    return items.sort((a, b) => a.name.localeCompare(b.name));
  }, [entries, settings.agent.connectorTools, value]);

  const toggleTool = (name: string) => {
    if (mode !== "custom") return;
    const next = value?.includes(name)
      ? (value ?? []).filter((item) => item !== name)
      : [...(value ?? []), name];
    // 自定义模式下清空等价于「不使用 ComfyUI」。
    onChange(next.length ? next : []);
  };

  const applyMode = (next: ToolScopeMode) => {
    if (next === "global") onChange(null);
    else if (next === "all") onChange([ALL_TOOLS]);
    else if (next === "off") onChange([]);
    else
      onChange(
        mode === "all" && catalog.length
          ? catalog.map((item) => item.name)
          : settings.agent.connectorTools.length
            ? [...settings.agent.connectorTools]
            : [...AGENT_DEFAULT_TOOL_NAMES],
      );
  };

  return (
    <div className="space-y-1.5">
      <div className="flex items-baseline justify-between gap-3">
        <Label>ComfyUI 工具</Label>
        <span className="text-[10px] text-muted-foreground/70">
          {mode === "global"
            ? "跟随全局白名单"
            : mode === "all"
              ? "全部 ComfyUI MCP 工具"
              : mode === "off"
                ? "仅 Aico 原生工具（资产/提示词卡/技能/文件/后台命令）"
                : `已选 ${value?.length ?? 0} 个工具`}
        </span>
      </div>
      <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-4">
        {MODES.map((item) => (
          <button
            key={item.id}
            type="button"
            title={item.hint}
            onClick={() => applyMode(item.id)}
            className={cn(
              "rounded-lg border px-2 py-1.5 text-[11px] transition-colors",
              mode === item.id
                ? "border-foreground/60 bg-muted text-foreground"
                : "border-border/70 text-muted-foreground hover:bg-muted/50",
            )}
          >
            {item.label}
          </button>
        ))}
      </div>
      {mode === "custom" ? (
        <div className="grid max-h-36 gap-1 overflow-y-auto rounded-lg border border-border/70 p-1.5 sm:grid-cols-2">
          {catalog.length === 0 ? (
            <span className="px-2 py-1.5 text-[10.5px] text-muted-foreground">
              没有可用连接器；先到「连接器」页添加并加入 Agent。
            </span>
          ) : null}
          {catalog.map((tool) => {
            const selected = value?.includes(tool.name) ?? false;
            return (
              <button
                key={tool.name}
                type="button"
                title={`${tool.connectorName ? tool.connectorName + " · " : ""}${tool.description || tool.name}`}
                onClick={() => toggleTool(tool.name)}
                className={cn(
                  "flex items-center gap-1.5 rounded-md px-2 py-1.5 text-left text-[10.5px] transition-colors",
                  selected
                    ? "bg-muted text-foreground"
                    : "text-muted-foreground hover:bg-muted/50",
                  tool.dangerous ? "opacity-80" : "",
                )}
              >
                <span
                  className={cn(
                    "flex size-3.5 shrink-0 items-center justify-center rounded border",
                    selected
                      ? "border-foreground bg-foreground text-background"
                      : "border-border",
                  )}
                >
                  {selected ? <Check className="size-2.5" strokeWidth={3} /> : null}
                </span>
                <span className="min-w-0 flex-1 truncate font-mono">{tool.name}</span>
                {tool.dangerous ? (
                  <span className="shrink-0 rounded bg-destructive/15 px-1 text-[8.5px] text-destructive">
                    需确认
                  </span>
                ) : null}
              </button>
            );
          })}
        </div>
      ) : null}
      {multi ? (
        <p className="text-[10px] leading-relaxed text-muted-foreground/70">
          多个连接器已加入 Agent，工具名带「连接器id__」前缀以区分来源。
        </p>
      ) : null}
    </div>
  );
}
