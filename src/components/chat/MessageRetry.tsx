import { RotateCcw } from "lucide-react";
import { Button } from "@/components/ui/button";
import type { Message } from "@/types";

export interface RetryAction {
  label: string;
  hint: string;
  action: () => void;
}

export function resolveMessageRetry(
  message: Message,
  streaming: boolean,
  isError: boolean,
  isCancelled: boolean,
  onRetryWorkflow?: () => void,
  onRetryGeneration?: () => void,
): RetryAction | null {
  const workflow = message.metadata.workflowRun;
  const canRetryWorkflow =
    !streaming &&
    Boolean(workflow) &&
    Boolean(onRetryWorkflow) &&
    (workflow?.ok === false ||
      (workflow?.ok === undefined && (isError || isCancelled)));
  const canRetryGeneration =
    !streaming &&
    message.metadata.generationRetry?.ok === false &&
    Boolean(onRetryGeneration);
  if (canRetryWorkflow && onRetryWorkflow) {
    return {
      label: "重试工作流",
      hint: "使用上次的参数重新入队，不重新调用模型。",
      action: onRetryWorkflow,
    };
  }
  if (canRetryGeneration && onRetryGeneration) {
    return {
      label: "重试生成",
      hint: "沿用上次提示词与参数重新提交 ComfyUI。",
      action: onRetryGeneration,
    };
  }
  return null;
}

export function RetryBar({ retry }: { retry: RetryAction }) {
  return (
    <div className="mt-2 flex items-center gap-2">
      <Button variant="outline" size="sm" onClick={retry.action}>
        <RotateCcw className="size-3" /> {retry.label}
      </Button>
      <span className="text-[10.5px] text-muted-foreground">{retry.hint}</span>
    </div>
  );
}

export function RetryButton({
  retry,
  className,
}: {
  retry: RetryAction;
  className?: string;
}) {
  return (
    <Button
      variant="outline"
      size="sm"
      className={className}
      onClick={retry.action}
    >
      <RotateCcw className="size-3" /> {retry.label}
    </Button>
  );
}
