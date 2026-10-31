import { useState } from "react";
import { Loader2, Settings2, Wrench } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { api } from "@/lib/api";
import { CONNECTOR_KIND_LABELS, CONNECTOR_STATE_LABELS, connectorStatusDot } from "@/lib/connectors";
import { notify } from "@/lib/toast";
import { cn } from "@/lib/utils";
import { useConfigStore } from "@/stores/configStore";
import type { ConnectorView } from "@/types";
import { AgentToolPickerDialog } from "./AgentToolPickerDialog";

interface AgentMcpSectionProps {
  connector: ConnectorView | null;
  loading: boolean;
  onRefresh: () => Promise<void> | void;
}

export function AgentMcpSection({ connector, loading, onRefresh }: AgentMcpSectionProps) {
  const settings = useConfigStore((state) => state.settings);
  const update = useConfigStore((state) => state.updateSettings);
  const flush = useConfigStore((state) => state.flushSettings);
  const [busy, setBusy] = useState(false);
  const [pickerOpen, setPickerOpen] = useState(false);

  const tools = connector?.runtime.tools ?? [];
  const defaults = tools.filter((tool) => tool.agentDefault).map((tool) => tool.name);
  const stored = settings.agent.connectorTools;
  const allowed = stored.length ? stored : defaults;
  const running = connector?.runtime.state === "running";
  const starting = connector?.runtime.state === "starting";

  const toggle = async (start: boolean) => {
    if (!connector) return;
    setBusy(true);
    try {
      if (start) await api.connectorStart(connector.config.id);
      else await api.connectorStop(connector.config.id);
      await onRefresh();
    } catch (reason) {
      notify.error(start ? "启动连接器失败" : "停止连接器失败", reason);
      await onRefresh();
    } finally {
      setBusy(false);
    }
  };

  const saveTools = async (list: string[]) => {
    update({ agent: { connectorTools: list } });
    await flush();
    notify.success(`已保存 ${list.length} 个 Agent 工具`);
  };
  return (
    <div className="settings-card mt-4 p-5">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="flex items-start gap-3">
          <div className="flex size-9 items-center justify-center rounded-lg bg-muted/60">
            <Wrench className="size-4 text-muted-foreground" strokeWidth={1.6} />
          </div>
          <div>
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="text-[13.5px] font-medium">
                {connector?.config.name ?? "MCP 连接器"}
              </span>
              {connector ? (
                <Badge variant="outline" className="px-1.5 py-0 text-[9px]">
                  {CONNECTOR_KIND_LABELS[connector.config.kind] ?? connector.config.kind}
                </Badge>
              ) : null}
              <span
                className={cn(
                  "inline-flex h-5 items-center gap-1.5 rounded-[5px] px-1.5 text-[10px] font-medium",
                  connector?.runtime.state === "running"
                    ? "bg-emerald-500/10 text-emerald-600 dark:text-emerald-400"
                    : connector?.runtime.state === "error"
                      ? "bg-destructive/8 text-destructive"
                      : "bg-muted text-muted-foreground",
                )}
              >
                <span
                  className={cn(
                    "size-1.5 rounded-full",
                    connector ? connectorStatusDot(connector.runtime.state) : "bg-muted-foreground/40",
                  )}
                />
                {connector ? CONNECTOR_STATE_LABELS[connector.runtime.state] : loading ? "读取中" : "不可用"}
              </span>
            </div>
          </div>
        </div>
        <div className="flex items-center gap-2">
          {busy ? (
            <Loader2 className="size-3.5 animate-spin text-muted-foreground" />
          ) : null}
          <Switch
            checked={running || starting}
            disabled={!connector || busy}
            onCheckedChange={(checked) => void toggle(checked)}
            aria-label={running ? "停止连接器" : "启动连接器"}
          />
        </div>
      </div>

      {connector?.runtime.detail ? (
        <p className="mt-2 text-[11.5px] leading-relaxed text-muted-foreground">{connector.runtime.detail}</p>
      ) : null}

      <div className="mt-4 border-t border-divider pt-3.5">
        <div className="flex min-h-[44px] flex-wrap items-center justify-between gap-2">
          <div>
            <div className="flex items-center gap-1.5 text-[13.5px] font-medium">
              <Settings2 className="size-3.5 text-muted-foreground" /> Agent 工具白名单
            </div>
            <p className="mt-0.5 text-[11.5px] leading-relaxed text-muted-foreground">
              下载模型、安装节点、重启 ComfyUI 等工具默认关闭。
            </p>
          </div>
          <Button
            variant="outline"
            size="sm"
            className="h-8 px-2.5 text-xs"
            disabled={!tools.length}
            onClick={() => setPickerOpen(true)}
          >
            配置
            <span className="font-mono text-[10px] text-muted-foreground">
              {stored.length ? stored.length : defaults.length} / {tools.length || "—"}
            </span>
          </Button>
        </div>
      </div>

      {starting ? (
        <p className="mt-2 text-[11px] text-muted-foreground">
          连接器启动中；首次运行可能需要几分钟，可在「画布」页查看日志。
        </p>
      ) : null}

      <AgentToolPickerDialog
        open={pickerOpen}
        connectorName={connector?.config.name ?? "MCP"}
        tools={tools}
        selected={allowed}
        onClose={() => setPickerOpen(false)}
        onSave={saveTools}
      />
    </div>
  );
}
