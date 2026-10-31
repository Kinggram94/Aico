import { Loader2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";

interface ProviderDialogFooterProps {
  makeDefault: boolean;
  onMakeDefault: (value: boolean) => void;
  testing: boolean;
  saving: boolean;
  onTest: () => void;
  onSave: () => void;
  onClose: () => void;
}

export function ProviderDialogFooter({
  makeDefault,
  onMakeDefault,
  testing,
  saving,
  onTest,
  onSave,
  onClose,
}: ProviderDialogFooterProps) {
  return (
    <>
      <div className="flex items-center justify-between rounded-lg border border-border/60 bg-muted/20 px-3 py-2">
        <div>
          <div className="text-xs font-medium">设为默认模型</div>
          <div className="text-[10px] text-muted-foreground">新对话会优先使用它</div>
        </div>
        <Switch checked={makeDefault} onCheckedChange={onMakeDefault} />
      </div>
      <div className="flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
        <Button variant="ghost" onClick={onClose}>
          取消
        </Button>
        <Button variant="outline" disabled={testing} onClick={onTest}>
          {testing ? <Loader2 className="animate-spin" /> : null}
          测试连接
        </Button>
        <Button variant="gradient" disabled={saving} onClick={onSave}>
          {saving ? <Loader2 className="animate-spin" /> : null}
          保存
        </Button>
      </div>
    </>
  );
}
