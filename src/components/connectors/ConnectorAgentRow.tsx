import { Switch } from "@/components/ui/switch";

export function ConnectorAgentRow({
  checked,
  onChange,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <div className="flex items-center justify-between gap-4 rounded-lg border border-border/60 px-3 py-2.5">
      <div>
        <div className="text-[12px] font-medium">加入 Agent 工具集</div>
        <p className="mt-0.5 text-[10px] leading-relaxed text-muted-foreground">
          勾选后该连接器的工具会并入 Agent 可用工具；同时勾选多个时工具名会带连接器前缀。
        </p>
      </div>
      <Switch checked={checked} onCheckedChange={onChange} />
    </div>
  );
}
