/** 统一工具目录条目（tool_catalog 命令）：原生工具 + 连接器工具。 */
export interface ToolCatalogEntry {
  name: string;
  bareName: string;
  label: string;
  description: string;
  group: string;
  dangerous: boolean;
  source: "native" | "connector" | string;
  connectorId: string | null;
  connectorName: string | null;
}
