import { useCallback, useEffect, useState } from "react";
import { AlertCircle, Plus } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ConnectorDialog } from "@/components/connectors/ConnectorDialog";
import { api } from "@/lib/api";
import { errorText } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import type { ConnectorView } from "@/types";
import { AgentMcpSection } from "./AgentMcpSection";
import { PanelHeading } from "./SettingRow";

export function AgentPanel() {
  const settings = useConfigStore((state) => state.settings);
  const [connectors, setConnectors] = useState<ConnectorView[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [addOpen, setAddOpen] = useState(false);

  const refresh = useCallback(async () => {
    try {
      setConnectors(await api.connectorsList());
      setError(null);
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const hasStarting = connectors.some((item) => item.runtime.state === "starting");
  useEffect(() => {
    if (!hasStarting) return;
    const timer = setInterval(() => void refresh(), 2500);
    return () => clearInterval(timer);
  }, [hasStarting, refresh]);

  const primaryId = settings.agent.connectorId || "comfyui-mcp";
  const selectedConnector =
    connectors.find((item) => item.config.id === primaryId) ??
    connectors.find((item) => item.config.id === "comfyui-mcp") ??
    connectors[0] ??
    null;

  return (
    <div className="pb-2">
      <div className="flex items-start justify-between gap-4">
        <PanelHeading title="MCP" />
        <Button
          size="sm"
          className="shrink-0"
          onClick={() => setAddOpen(true)}
        >
          <Plus /> 添加 MCP
        </Button>
      </div>

      {error ? (
        <div className="mt-3 flex gap-2 rounded-lg border border-dangerborder bg-dangersoft px-3.5 py-2.5 text-[12px] leading-relaxed text-destructive">
          <AlertCircle className="mt-0.5 size-3.5 shrink-0" />
          <span className="break-all">{error}</span>
        </div>
      ) : null}

      <AgentMcpSection
        connector={selectedConnector}
        loading={loading}
        onRefresh={refresh}
      />
      <ConnectorDialog
        open={addOpen}
        connector={null}
        onClose={() => setAddOpen(false)}
        onSaved={() => {
          setAddOpen(false);
          void refresh();
        }}
      />
    </div>
  );
}
