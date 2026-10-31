import { Check, FlaskConical, Loader2, Plus } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { formatTokenCount } from "@/lib/free-api";
import { cn } from "@/lib/utils";
import type { FreeModel, ProviderTestResult } from "@/types";

interface FreeApiModelRowProps {
  model: FreeModel;
  pinned: boolean;
  busy: boolean;
  testing: boolean;
  testResult?: ProviderTestResult;
  onToggle: () => void;
  onTest: () => void;
}

export function FreeApiModelRow({
  model,
  pinned,
  busy,
  testing,
  testResult,
  onToggle,
  onTest,
}: FreeApiModelRowProps) {
  const context = formatTokenCount(model.contextWindow);
  const output = formatTokenCount(model.maxOutputTokens);

  return (
    <div className="flex flex-col gap-2 rounded-lg border border-border/60 bg-card/40 px-3 py-2.5 sm:flex-row sm:items-center">
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="truncate text-[12.5px] font-medium">{model.name}</span>
          {model.supportsImages ? (
            <Badge variant="secondary" className="px-1.5 py-0 text-[9px]">
              视觉
            </Badge>
          ) : null}
          {model.supportsTools ? (
            <Badge variant="secondary" className="px-1.5 py-0 text-[9px]">
              工具
            </Badge>
          ) : null}
          {model.mayLogPrompts ? (
            <Badge
              variant="outline"
              className="px-1.5 py-0 text-[9px]"
              title="上游可能记录提示词并用于改进服务，请勿发送敏感内容。"
            >
              可能记录提示词
            </Badge>
          ) : null}
        </div>
        <div className="mt-0.5 truncate font-mono text-[10px] text-muted-foreground">
          {model.id}
        </div>
        {model.description ? (
          <p
            className="mt-0.5 line-clamp-1 text-[10px] text-muted-foreground/70"
            title={model.description}
          >
            {model.description}
          </p>
        ) : null}
        {context || output ? (
          <div className="mt-1 flex flex-wrap items-center gap-x-2 text-[9.5px] text-muted-foreground/70">
            {context ? <span>上下文 {context}</span> : null}
            {output ? <span>最长输出 {output}</span> : null}
          </div>
        ) : null}
        {testResult ? (
          <p
            className={cn(
              "mt-1 line-clamp-2 text-[10px]",
              testResult.ok ? "text-muted-foreground" : "text-destructive",
            )}
            title={testResult.message}
          >
            {testResult.ok ? "测试通过" : "测试失败"} · {testResult.latencyMs} ms ·{" "}
            {testResult.message}
          </p>
        ) : null}
      </div>

      <div className="flex shrink-0 items-center gap-1.5">
        <Button
          variant="ghost"
          size="sm"
          className="h-7 px-2 text-[11px]"
          disabled={testing}
          onClick={onTest}
        >
          {testing ? <Loader2 className="animate-spin" /> : <FlaskConical />}
          测试
        </Button>
        <Button
          variant={pinned ? "secondary" : "outline"}
          size="sm"
          className="h-7 px-2 text-[11px]"
          disabled={busy}
          onClick={onToggle}
        >
          {busy ? <Loader2 className="animate-spin" /> : pinned ? <Check /> : <Plus />}
          {pinned ? "已加入" : "加入模型"}
        </Button>
      </div>
    </div>
  );
}
