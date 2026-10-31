import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import type { ProviderDraft } from "@/types";

interface ProviderAdvancedFieldsProps {
  draft: ProviderDraft;
  onChange: (patch: Partial<ProviderDraft>) => void;
}

export function ProviderAdvancedFields({
  draft,
  onChange,
}: ProviderAdvancedFieldsProps) {
  return (
    <>
      <div className="grid gap-3 sm:grid-cols-3">
        <div className="space-y-1.5">
          <Label>上下文窗口</Label>
          <Input
            type="number"
            min={1}
            max={1048576}
            value={draft.contextWindow ?? ""}
            onChange={(event) =>
              onChange({
                contextWindow: event.target.value ? Number(event.target.value) : null,
              })
            }
            placeholder="8192"
          />
        </div>
        <div className="space-y-1.5">
          <Label>最大输出</Label>
          <Input
            type="number"
            min={1}
            max={1048576}
            value={draft.maxOutputTokens ?? ""}
            onChange={(event) =>
              onChange({
                maxOutputTokens: event.target.value
                  ? Number(event.target.value)
                  : null,
              })
            }
            placeholder="4096"
          />
        </div>
        <div className="space-y-1.5">
          <Label>温度</Label>
          <Input
            type="number"
            min={0}
            max={2}
            step={0.1}
            value={draft.temperature ?? ""}
            onChange={(event) =>
              onChange({
                temperature: event.target.value ? Number(event.target.value) : null,
              })
            }
            placeholder="默认"
          />
        </div>
      </div>

      <div className="grid gap-3 sm:grid-cols-2">
        <div className="space-y-1.5">
          <Label>思考强度</Label>
          <select
            value={draft.reasoningEffort}
            onChange={(event) =>
              onChange({
                reasoningEffort: event.target.value as ProviderDraft["reasoningEffort"],
              })
            }
            className="h-9 w-full rounded-lg border border-input bg-background px-3 text-sm outline-none focus:border-accent/50"
          >
            <option value="auto">自动</option>
            <option value="off">关闭</option>
            <option value="low">低</option>
            <option value="medium">中</option>
            <option value="high">高</option>
          </select>
        </div>
        <div className="space-y-1.5">
          <Label>图片输入</Label>
          <select
            value={
              draft.supportsImages === null || draft.supportsImages === undefined
                ? "auto"
                : String(draft.supportsImages)
            }
            onChange={(event) =>
              onChange({
                supportsImages:
                  event.target.value === "auto" ? null : event.target.value === "true",
              })
            }
            className="h-9 w-full rounded-lg border border-input bg-background px-3 text-sm outline-none focus:border-accent/50"
          >
            <option value="auto">自动</option>
            <option value="true">支持图片</option>
            <option value="false">纯文本</option>
          </select>
        </div>
      </div>
    </>
  );
}
