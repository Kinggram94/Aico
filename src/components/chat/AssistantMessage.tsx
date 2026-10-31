import { AlertTriangle, Ban, CircleStop, Download } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { cn, formatDuration } from "@/lib/utils";
import type { Conversation, Message, RunState, TodoItem } from "@/types";
import { AgentToolTimeline } from "./AgentToolTimeline";
import { ApprovalCard } from "./ApprovalCard";
import { AttachmentGrid } from "./AttachmentGrid";
import { GenerationProgress } from "./GenerationProgress";
import { TodoList } from "./TodoList";
import { MarkdownContent } from "./MarkdownContent";
import { MessageActions } from "./MessageActions";
import { RetryBar, RetryButton, resolveMessageRetry } from "./MessageRetry";
import { PromptCard } from "./PromptCard";
import { ReasoningBlock } from "./ReasoningBlock";
import { StreamingDots } from "./StreamingDots";
import { WorkflowPromptWarning } from "./WorkflowPromptWarning";
import { WorkflowRunMetaLine } from "./WorkflowRunMetaLine";

interface AssistantMessageProps {
  message: Message;
  conversation: Conversation | null;
  run?: RunState;
  showReasoning: boolean;
  onRegenerate?: () => void;
  onRetryWorkflow?: () => void;
  onResumeWorkflow?: () => void;
  onRetryGeneration?: () => void;
  onBranch: () => void;
  onDelete: (withAdjacent: boolean) => void;
  autoRead?: boolean;
}

export function AssistantMessage({
  message,
  conversation,
  run,
  showReasoning,
  onRegenerate,
  onRetryWorkflow,
  onResumeWorkflow,
  onRetryGeneration,
  onBranch,
  onDelete,
  autoRead = false,
}: AssistantMessageProps) {
  const streaming = Boolean(run && run.assistantMessageId === message.id);
  const content = streaming ? run?.content ?? "" : message.content;
  const reasoning = streaming ? run?.reasoning ?? "" : message.reasoning;
  const status = streaming ? "streaming" : message.metadata.status;
  const error = message.metadata.error;
  const usage = streaming ? run?.usage : message.metadata.usage;
  const model = message.metadata.model || conversation?.model || "";
  const isError = message.role === "error" || status === "error";
  const isCancelled = status === "cancelled";
  const isInterrupted = status === "interrupted";
  const hasContent = Boolean(content.trim());
  const toolRuns = streaming
    ? run?.toolRuns ?? []
    : message.metadata.toolRuns ?? [];
  const todos = streaming
    ? run?.todos ?? []
    : ((message.metadata.todos as TodoItem[] | undefined) ?? []);
  const attachments = streaming
    ? run?.attachments ?? []
    : message.metadata.attachments ?? [];
  const promptCards = streaming ? [] : message.metadata.promptCards ?? [];
  const workflowRun = message.metadata.workflowRun;
  const comfyPromptId = message.metadata.comfyPrompt?.promptId?.trim();
  const promptWarning =
    !streaming && workflowRun?.promptApplied === false
      ? workflowRun.promptNote || "提示词未写入工作流，本次沿用默认提示词。"
      : null;
  const retry = resolveMessageRetry(
    message,
    streaming,
    isError,
    isCancelled,
    onRetryWorkflow,
    onRetryGeneration,
  );

  return (
    <div className="group/message message-row flex gap-3 py-4">
      <div className="mt-0.5 flex size-6 shrink-0 items-center justify-center overflow-hidden rounded-md">
        <img src="/aico-mark.png" alt="" className="size-6" />
      </div>
      <div className="min-w-0 flex-1">
        <div className="mb-1.5 flex items-center gap-2">
          <span className="text-[12.5px] font-medium text-foreground">Aico</span>
          {model ? (
            <span className="max-w-[220px] truncate font-mono text-[10px] text-muted-foreground/70">
              {model}
            </span>
          ) : null}
          {isCancelled ? (
            <Badge variant="outline" className="gap-1">
              <CircleStop className="size-2.5" /> 已停止
            </Badge>
          ) : null}
          {isInterrupted ? (
            <Badge variant="outline" className="gap-1">
              <Ban className="size-2.5" /> 已中断
            </Badge>
          ) : null}
          {streaming && !hasContent ? (
            <span className="text-[11px] text-muted-foreground">
              {run?.statusText}
            </span>
          ) : null}
        </div>

        <div className="min-w-0">
          {run?.approval ? <ApprovalCard approval={run.approval} /> : null}
          {streaming && run?.generation ? (
            <GenerationProgress generation={run.generation} />
          ) : null}

          {showReasoning ? (
            <ReasoningBlock
              reasoning={reasoning}
              streaming={streaming && !hasContent}
              durationMs={message.metadata.reasoningMs}
            />
          ) : null}

          <AgentToolTimeline runs={toolRuns} streaming={streaming} />

          <TodoList todos={todos} streaming={streaming} />

          {hasContent ? (
            <div className={cn(streaming && "stream-caret")}>
              <MarkdownContent content={content} streaming={streaming} />
            </div>
          ) : streaming ? (
            <div className="flex items-center gap-2 py-1 text-sm text-muted-foreground">
              <StreamingDots />
              <span className="shimmer-text">{run?.statusText || "正在生成…"}</span>
            </div>
          ) : null}

          {!hasContent && !streaming && (isCancelled || isInterrupted) ? (
            <div className="flex items-center gap-2 py-1 text-xs text-muted-foreground">
              <CircleStop className="size-3.5" />
              {isInterrupted && comfyPromptId
                ? "本轮暂未回传正文，ComfyUI 任务仍在后台。"
                : "已停止生成，本轮没有产生正文。"}
            </div>
          ) : null}

          {isInterrupted && comfyPromptId && onResumeWorkflow ? (
            <div className="mt-2 flex flex-wrap items-center gap-2 rounded-lg border border-border/70 bg-muted/25 px-3 py-2 text-[11px] text-muted-foreground">
              <Download className="size-3.5 shrink-0" />
              <span className="min-w-0 flex-1">
                ComfyUI 任务已提交，应用重启后仍可继续收取结果。
              </span>
              <button
                type="button"
                onClick={onResumeWorkflow}
                className="rounded-md border border-border/70 bg-background px-2.5 py-1 text-[10.5px] font-medium text-foreground transition-colors hover:bg-muted/50"
              >
                收取结果
              </button>
            </div>
          ) : null}

          {retry && !isError ? <RetryBar retry={retry} /> : null}

          {isError ? (
            <div className="mt-3 flex items-start gap-2 rounded-lg border border-destructive/25 bg-destructive/10 px-3 py-2 text-[12.5px] leading-relaxed text-destructive">
              <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />
              <span className="max-h-40 min-w-0 flex-1 overflow-y-auto whitespace-pre-wrap break-all">
                {error || content || "生成失败，请稍后重试。"}
              </span>
              {retry ? <RetryButton retry={retry} className="shrink-0" /> : null}
            </div>
          ) : null}

          {promptCards.map((card, index) => (
            <PromptCard key={`${card.title}-${index}`} card={card} />
          ))}

          {attachments.length ? (
            <AttachmentGrid attachments={attachments} compact />
          ) : null}

          {!streaming && workflowRun && !isError ? (
            <WorkflowRunMetaLine
              run={workflowRun}
              onRetry={onRetryWorkflow}
            />
          ) : null}

          {promptWarning ? <WorkflowPromptWarning note={promptWarning} /> : null}
        </div>

        {!streaming ? (
          <div className="mt-1.5 flex items-center gap-3">
            <div className="hover-actions flex items-center">
              <MessageActions
                message={message}
                onRegenerate={onRegenerate}
                onRetryWorkflow={onRetryWorkflow}
                onRetryGeneration={onRetryGeneration}
                onBranch={onBranch}
                onDelete={onDelete}
                autoRead={autoRead}
              />
            </div>
            <div className="ml-auto flex items-center gap-2 text-[10.5px] text-muted-foreground/65">
              {usage && usage.totalTokens > 0 ? (
                <span title="输入 / 输出 Tokens">
                  {usage.promptTokens} / {usage.completionTokens} tokens
                </span>
              ) : null}
              {message.metadata.durationMs ? (
                <span>{formatDuration(message.metadata.durationMs)}</span>
              ) : null}
              {message.metadata.finishReason === "length" ? (
                <span className="text-warning">输出达到长度上限</span>
              ) : null}
            </div>
          </div>
        ) : null}
      </div>
    </div>
  );
}
