export type ConnectorKind = "managed_http" | "remote_http";
export type ConnectorState = "stopped" | "starting" | "running" | "error";

export interface ConnectorConfig {
  id: string;
  name: string;
  description: string;
  kind: ConnectorKind;
  url: string;
  command: string;
  args: string[];
  env: Record<string, string>;
  port: number;
  autoStart: boolean;
  /** 是否把该连接器的工具并入 Agent 工具集（多 MCP 聚合） */
  agentEnabled: boolean;
  builtIn: boolean;
  createdAt: number;
  updatedAt: number;
}

export interface ConnectorTool {
  name: string;
  description: string;
  recommended: boolean;
  dangerous: boolean;
  agentDefault: boolean;
}

export interface ConnectorRuntime {
  state: ConnectorState;
  endpoint: string;
  pid: number | null;
  detail: string;
  toolCount: number;
  tools: ConnectorTool[];
  lastError: string | null;
  startedAt: number | null;
  checkedAt: number | null;
}

export interface ConnectorView {
  config: ConnectorConfig;
  runtime: ConnectorRuntime;
  isDefault: boolean;
}

export type ComfyLocalState =
  | "stopped"
  | "starting"
  | "stopping"
  | "running"
  | "error"
  | "external";

export interface ComfyLocalStatus {
  state: ComfyLocalState;
  detail: string;
  pid: number | null;
  root: string;
  port: number;
  startedAt: number | null;
  logs: string[];
}

export type ComfyMaintenanceState =
  | "idle"
  | "starting"
  | "running"
  | "done"
  | "error"
  | "cancelled";

export type ComfyUpdateKind = "core" | "nodes";

export interface ComfyMaintenanceStatus {
  kind: string;
  state: ComfyMaintenanceState;
  message: string;
  total: number;
  done: number;
  restartRequired: boolean;
  startedAt: number | null;
  finishedAt: number | null;
}

export interface ComfyNodeView {
  id: string;
  name: string;
  enabled: boolean;
  hasGit: boolean;
}

export interface ComfyNodeUpdateView {
  id: string;
  hasUpdate: boolean;
  behind: number;
  error: string | null;
}

export interface ConnectorDraft {
  id?: string | null;
  name: string;
  kind: ConnectorKind;
  url: string;
  command: string;
  args: string[];
  env: Record<string, string>;
  port: number;
  autoStart: boolean;
  /** None=保留原值（编辑时）；新建默认 false */
  agentEnabled?: boolean | null;
}
