import { CheckCircle2, Loader2, Pencil, Star, Trash2 } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import type { Provider } from "@/types";

interface ProviderCardProps {
  provider: Provider;
  isDefault: boolean;
  testing: boolean;
  onTest: () => void;
  onEdit: () => void;
  onDelete: () => void;
  onDefault: () => void;
}

export function ProviderCard({
  provider,
  isDefault,
  testing,
  onTest,
  onEdit,
  onDelete,
  onDefault,
}: ProviderCardProps) {
  const managed =
    provider.presetId === "free-api" || provider.presetId === "llm-runtime";
  return (
    <div
      className={cn(
        "group rounded-lg border bg-card p-5 transition-colors duration-[180ms] hover:bg-rowhover",
        isDefault ? "border-borderhover bg-rowhover/60" : "border-border",
      )}
    >
      <div className="flex items-start gap-3">
        <span
          className={cn(
            "flex size-9 shrink-0 items-center justify-center rounded-lg text-[11px] font-semibold",
            isDefault
              ? "bg-primary text-primary-foreground"
              : "bg-muted text-muted-foreground",
          )}
        >
          {provider.name.slice(0, 2).toUpperCase()}
        </span>
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-1.5">
            <span className="truncate text-[13.5px] font-medium">{provider.name}</span>
            <Badge variant="secondary" className="px-1.5 py-0 text-[9px]">
              {provider.kind === "local" ? "本地" : "在线"}
            </Badge>
            {provider.presetId === "free-api" ? (
              <Badge
                variant="outline"
                className="px-1.5 py-0 text-[9px]"
                title="由免费API管理；点击编辑进入模型清单。"
              >
                免费API
              </Badge>
            ) : null}
            {isDefault ? (
              <Badge className="gap-0.5 px-1.5 py-0 text-[9px]">
                <Star className="size-2.5 fill-current" /> 默认
              </Badge>
            ) : null}
          </div>
          <div
            className="mt-1 truncate font-mono text-[10.5px] text-muted-foreground"
            title={`${provider.model || "未填写模型"} · ${provider.baseUrl}`}
          >
            {provider.model || "未填写模型"} · {provider.baseUrl}
          </div>
          <div className="mt-1 flex items-center gap-2 text-[10px] text-muted-foreground">
            <span>{provider.requestFormat}</span>
            <span className="text-muted-foreground/50">·</span>
            <span>{provider.hasApiKey ? "已保存 Key" : "无 Key"}</span>
            {provider.contextWindow ? (
              <>
                <span className="text-muted-foreground/50">·</span>
                <span>{provider.contextWindow.toLocaleString()} ctx</span>
              </>
            ) : null}
          </div>
        </div>
      </div>

      <div className="mt-3 flex items-center gap-1 border-t border-divider pt-2.5">
        <Button
          variant="ghost"
          size="sm"
          className="h-7 gap-1.5 px-2 text-[11.5px] [&_svg]:size-3.5"
          disabled={testing}
          onClick={onTest}
        >
          {testing ? (
            <Loader2 className="animate-spin" />
          ) : (
            <CheckCircle2 />
          )}
          测试
        </Button>
        {!managed ? (
          <Button
            variant="ghost"
            size="sm"
            className="h-7 gap-1.5 px-2 text-[11.5px] [&_svg]:size-3.5"
            onClick={onEdit}
          >
            <Pencil /> 编辑
          </Button>
        ) : null}
        {!isDefault ? (
          <Button
            variant="ghost"
            size="sm"
            className="h-7 gap-1.5 px-2 text-[11.5px]"
            onClick={onDefault}
          >
            设为默认
          </Button>
        ) : null}
        {provider.presetId === "free-api" ? (
          <Button
            variant="ghost"
            size="sm"
            className="h-7 gap-1.5 px-2 text-[11.5px] [&_svg]:size-3.5"
            onClick={onEdit}
          >
            <Pencil /> 编辑
          </Button>
        ) : null}
        {managed ? (
          <span className="ml-auto text-[10px] text-muted-foreground">
            {provider.presetId === "llm-runtime"
              ? "参数由推理框架启动器管理"
              : "由免费API管理"}
          </span>
        ) : (
          <Button
            variant="ghost"
            size="iconSm"
            className="ml-auto size-7 text-muted-foreground hover:text-destructive [&_svg]:size-3.5"
            title="删除"
            onClick={onDelete}
          >
            <Trash2 />
          </Button>
        )}
      </div>
    </div>
  );
}
