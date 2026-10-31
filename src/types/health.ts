export interface HealthItem {
  id: string;
  level: "ok" | "warn" | "error";
  title: string;
  detail: string;
  fix?: string | null;
}
