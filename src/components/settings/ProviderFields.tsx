import { useState } from "react";
import { Eye, EyeOff, Loader2, RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { FORMAT_LABELS, isLocalFormat } from "@/lib/providers";
import { cn } from "@/lib/utils";
import type { ProviderDraft, RequestFormat } from "@/types";
import { ProviderAdvancedFields } from "./ProviderAdvancedFields";

interface ProviderFieldsProps {
  draft: ProviderDraft;
  onChange: (patch: Partial<ProviderDraft>) => void;
  models: string[];
  fetching: boolean;
  onFetchModels: () => void;
}

const FORMATS = Object.keys(FORMAT_LABELS) as RequestFormat[];

export function ProviderFields({
  draft,
  onChange,
  models,
  fetching,
  onFetchModels,
}: ProviderFieldsProps) {
  const [showKey, setShowKey] = useState(false);
  const local = isLocalFormat(draft.requestFormat);

  return (
    <div className="space-y-4">
      <div className="grid gap-3 sm:grid-cols-2">
        <div className="space-y-1.5">
          <Label>供应商名称</Label>
          <Input
            value={draft.name}
            onChange={(event) => onChange({ name: event.target.value })}
            placeholder="例如 OpenAI / 本机 Ollama"
          />
        </div>
        <div className="space-y-1.5">
          <Label>类型</Label>
          <div className="flex h-9 items-center rounded-lg border border-border/70 bg-muted/30 px-3 text-xs text-muted-foreground">
            {local ? "本地模型服务" : "在线 API"}
          </div>
        </div>
      </div>

      <div className="space-y-1.5">
        <Label>API URL</Label>
        <Input
          value={draft.baseUrl}
          onChange={(event) => onChange({ baseUrl: event.target.value })}
          placeholder={
            local ? "http://127.0.0.1:11434" : "https://api.example.com/v1"
          }
          spellCheck={false}
        />
      </div>

      <div className="space-y-1.5">
        <Label>API Key</Label>
        <div className="relative">
          <Input
            type={showKey ? "text" : "password"}
            value={draft.apiKey ?? ""}
            onChange={(event) => onChange({ apiKey: event.target.value })}
            placeholder={
              draft.id ? "留空则保留已保存的 API Key" : "粘贴 API Key（本地服务通常可留空）"
            }
            className="pr-10 font-mono text-xs"
            autoComplete="new-password"
          />
          <button
            type="button"
            onClick={() => setShowKey((value) => !value)}
            className="absolute right-2 top-1/2 -translate-y-1/2 rounded p-1 text-muted-foreground hover:text-foreground"
            title={showKey ? "隐藏" : "显示"}
          >
            {showKey ? <EyeOff className="size-3.5" /> : <Eye className="size-3.5" />}
          </button>
        </div>
      </div>

      <div className="space-y-1.5">
        <Label>请求格式</Label>
        <select
          value={draft.requestFormat}
          onChange={(event) => {
            const format = event.target.value as RequestFormat;
            onChange({
              requestFormat: format,
              kind: isLocalFormat(format) ? "local" : "online",
            });
          }}
          className="h-9 w-full rounded-lg border border-input bg-background px-3 text-sm outline-none focus:border-accent/50"
        >
          <optgroup label="在线 API">
            {FORMATS.filter((format) => !isLocalFormat(format)).map((format) => (
              <option key={format} value={format}>
                {FORMAT_LABELS[format]}
              </option>
            ))}
          </optgroup>
          <optgroup label="本地服务">
            {FORMATS.filter((format) => isLocalFormat(format)).map((format) => (
              <option key={format} value={format}>
                {FORMAT_LABELS[format]}
              </option>
            ))}
          </optgroup>
        </select>
      </div>

      <div className="space-y-1.5">
        <div className="flex items-end gap-2">
          <div className="min-w-0 flex-1">
            <Label>模型名称</Label>
            <Input
              value={draft.model}
              onChange={(event) => onChange({ model: event.target.value })}
              placeholder="例如 deepseek-chat"
              className="mt-1.5 font-mono text-xs"
              spellCheck={false}
            />
          </div>
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="h-9 shrink-0"
            disabled={fetching}
            onClick={onFetchModels}
          >
            {fetching ? <Loader2 className="animate-spin" /> : <RefreshCw />}
            获取模型
          </Button>
        </div>
        {models.length > 0 ? (
          <div className="mt-1 flex max-h-24 flex-wrap gap-1 overflow-y-auto rounded-md border border-border/60 bg-muted/20 p-1.5">
            {models.map((model) => {
              const looksLikeAlias = model !== model.toLowerCase();
              return (
                <button
                  key={model}
                  type="button"
                  onClick={() => {
                    // 中转面板常见：列表里同时有展示名（含大写）和真实 ID。
                    // 选到含大写的候选时，若列表恰好有全小写版本则自动落到 ID。
                    if (looksLikeAlias && models.includes(model.toLowerCase())) {
                      onChange({ model: model.toLowerCase() });
                      return;
                    }
                    onChange({ model });
                  }}
                  title={
                    looksLikeAlias
                      ? "疑似面板展示名：API 后端通常只认全小写的真实模型 ID，优先选不带大写的那个"
                      : undefined
                  }
                  className={cn(
                    "rounded px-1.5 py-0.5 font-mono text-[10px] transition-colors",
                    draft.model === model
                      ? "bg-accent/15 text-accent"
                      : "text-muted-foreground hover:bg-muted hover:text-foreground",
                  )}
                >
                  {model}
                  {looksLikeAlias ? (
                    <span className="ml-1 text-[9px] text-amber-500/80">展示名?</span>
                  ) : null}
                </button>
              );
            })}
          </div>
        ) : null}
      </div>

      <ProviderAdvancedFields draft={draft} onChange={onChange} />
    </div>
  );
}
