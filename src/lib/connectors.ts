import type { ConnectorState } from "@/types";

export const CONNECTOR_KIND_LABELS: Record<string, string> = {
  managed_http: "托管 HTTP",
  remote_http: "远程 HTTP",
};

export const CONNECTOR_STATE_LABELS: Record<ConnectorState, string> = {
  stopped: "未启动",
  starting: "启动中",
  running: "已连接",
  error: "错误",
};

/** 与 Rust connectors.rs AGENT_DEFAULT_TOOLS 一致；连接器未启动时的兜底工具清单。 */
export const AGENT_DEFAULT_TOOL_NAMES: string[] = [
  "get_system_stats",
  "generate_image",
  "create_workflow",
  "enqueue_workflow",
  "queue",
  "get_history",
  "get_image",
  "upload_image",
  "get_workflow",
  "workspace",
];

export function connectorStatusDot(state: ConnectorState): string {
  switch (state) {
    case "running":
      return "bg-emerald-500";
    case "starting":
      return "bg-foreground/50 animate-pulse";
    case "error":
      return "bg-destructive";
    default:
      return "bg-muted-foreground/40";
  }
}
