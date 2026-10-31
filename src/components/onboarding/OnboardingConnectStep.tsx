import { openUrl } from "@tauri-apps/plugin-opener";
import { ArrowLeft, Loader2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { isLocalFormat } from "@/lib/providers";
import { cn } from "@/lib/utils";
import type { ProviderDraft, ProviderPreset, ProviderTestResult } from "@/types";

interface OnboardingConnectStepProps {
  preset: ProviderPreset | null;
  draft: ProviderDraft | null;
  testResult: ProviderTestResult | null;
  testing: boolean;
  saving: boolean;
  onChange: (patch: Partial<ProviderDraft>) => void;
  onTest: () => void;
  onSave: () => void;
  onBack: () => void;
}

export function OnboardingConnectStep({
  preset,
  draft,
  testResult,
  testing,
  saving,
  onChange,
  onTest,
  onSave,
  onBack,
}: OnboardingConnectStepProps) {
  const local = isLocalFormat(draft?.requestFormat ?? "openai_chat");
  const keyMissing = Boolean(preset?.keyRequired && !draft?.apiKey?.trim());
  return (
    <>
      <div className="rounded-lg border border-border/60 bg-muted/25 px-3 py-2">
        <div className="flex items-center gap-2 text-[11px]">
          <span className="flex size-6 items-center justify-center rounded-md accent-gradient text-[9px] font-semibold text-accent-foreground">
            {preset?.abbr ?? "K"}
          </span>
          <span className="font-medium">{preset?.name ?? "自定义供应商"}</span>
          <span className="text-muted-foreground">{local ? "本地" : "在线"}</span>
        </div>
        <p className="mt-1.5 text-[10px] leading-relaxed text-muted-foreground">
          {preset?.hint}
        </p>
      </div>

      <div className="mt-4 space-y-3">
        <div className="space-y-1.5">
          <Label>API Key</Label>
          <Input
            type="password"
            value={draft?.apiKey ?? ""}
            onChange={(event) => onChange({ apiKey: event.target.value })}
            placeholder={local ? "本地服务通常可以留空" : "粘贴 API Key"}
            autoFocus
          />
          {keyMissing ? (
            <p className="text-[10px] text-warning">需要 API Key 才能保存并开始</p>
          ) : null}
          {preset?.keyUrl ? (
            <button
              type="button"
              onClick={() => void openUrl(preset.keyUrl!).catch(() => undefined)}
              className="text-[10px] text-accent hover:underline"
            >
              打开注册 / API Key 页面 ↗
            </button>
          ) : null}
        </div>
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="space-y-1.5">
            <Label>API URL</Label>
            <Input
              value={draft?.baseUrl ?? ""}
              onChange={(event) => onChange({ baseUrl: event.target.value })}
              className="font-mono text-[11px]"
            />
          </div>
          <div className="space-y-1.5">
            <Label>模型</Label>
            <Input
              value={draft?.model ?? ""}
              onChange={(event) => onChange({ model: event.target.value })}
              className="font-mono text-[11px]"
            />
          </div>
        </div>
      </div>

      {testResult ? (
        <p
          className={cn(
            "mt-3 rounded-md px-2.5 py-2 text-[10.5px] leading-relaxed",
            testResult.ok
              ? "bg-success/10 text-success"
              : "bg-destructive/10 text-destructive",
          )}
        >
          {testResult.message}
        </p>
      ) : null}

      <div className="mt-auto flex items-center justify-between gap-2 pt-6">
        <Button variant="ghost" size="sm" onClick={onBack}>
          <ArrowLeft /> 返回
        </Button>
        <div className="flex gap-2">
          <Button
            variant="outline"
            size="sm"
            disabled={testing || keyMissing}
            onClick={onTest}
          >
            {testing ? <Loader2 className="animate-spin" /> : null}
            测试
          </Button>
          <Button
            variant="gradient"
            size="sm"
            disabled={saving || keyMissing}
            onClick={onSave}
          >
            {saving ? <Loader2 className="animate-spin" /> : null}
            保存并开始
          </Button>
        </div>
      </div>
    </>
  );
}
