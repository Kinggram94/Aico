import { Switch } from "@/components/ui/switch";

export function ConnectorAutoStartRow({
  checked,
  onChange,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <div className="flex items-center justify-between gap-4 rounded-lg border border-border/60 px-3 py-2.5">
      <div>
        <div className="text-[12px] font-medium">随应用启动</div>
        <p className="mt-0.5 text-[10px] text-muted-foreground">
          打开 Aico 时自动尝试启动/连接这个连接器。
        </p>
      </div>
      <Switch checked={checked} onCheckedChange={onChange} />
    </div>
  );
}
