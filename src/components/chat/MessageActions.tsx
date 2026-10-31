import { useState } from "react";
import {
  Check,
  Copy,
  GitBranch,
  MoreHorizontal,
  Pencil,
  Play,
  RefreshCw,
  Repeat2,
  RotateCcw,
  Trash2,
  Wand2,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { notify } from "@/lib/toast";
import { useChatStore } from "@/stores/chatStore";
import type { Message } from "@/types";
import { MessageSpeakButton } from "./MessageSpeakButton";

interface MessageActionsProps {
  message: Message;
  onRegenerate?: () => void;
  onRetryWorkflow?: () => void;
  onRetryGeneration?: () => void;
  onEdit?: () => void;
  onBranch: () => void;
  onDelete: (withAdjacent: boolean) => void; autoRead?: boolean;
}

export function MessageActions({
  message,
  onRegenerate,
  onRetryWorkflow,
  onRetryGeneration,
  onEdit,
  onBranch,
  onDelete, autoRead = false,
}: MessageActionsProps) {
  const [copied, setCopied] = useState(false);
  const isUser = message.role === "user";
  const workflow = message.metadata.workflowRun;
  const canRetryWorkflow =
    !isUser &&
    Boolean(onRetryWorkflow) &&
    Boolean(workflow) &&
    (workflow?.ok === false ||
      (workflow?.ok === undefined &&
        (message.metadata.status === "error" ||
          message.metadata.status === "cancelled")));
  const canRetryGeneration =
    !isUser &&
    Boolean(onRetryGeneration) &&
    message.metadata.generationRetry?.ok === false;
  const retry =
    canRetryWorkflow && onRetryWorkflow
      ? { title: "重试工作流（沿用上次参数）", action: onRetryWorkflow }
      : canRetryGeneration && onRetryGeneration
        ? { title: "重试生成（沿用上次参数）", action: onRetryGeneration }
        : null;
  const done = message.metadata.status === "done";
  const canRepeat = !isUser && done && Boolean(workflow || message.metadata.generationRetry);
  const hasImage = (message.metadata.attachments ?? []).some(
    (item) => item.kind === "image",
  );
  const repeat = () => {
    if (workflow && onRetryWorkflow) {
      onRetryWorkflow();
      return;
    }
    if (message.metadata.generationRetry && onRetryGeneration) {
      onRetryGeneration();
    }
  };
  const upscale = () => {
    void useChatStore
      .getState()
      .send(
        "把最近这张图放大修复，保持人物、构图和内容不变。优先使用默认放大工作流，不要重新写提示词。",
        [],
      )
      .catch((error) => notify.error("提交放大失败", error));
  };
  const resumePromptId = !isUser ? workflow?.promptId : null;
  const canResume =
    Boolean(resumePromptId) &&
    (workflow?.ok === false ||
      message.metadata.status === "error" ||
      message.metadata.status === "cancelled");
  const resume = () => {
    if (!resumePromptId) return;
    void useChatStore
      .getState()
      .send(
        `继续上次的工作流任务（prompt_id=${resumePromptId}）：先查 queue 状态；已完成就取回产物，仍在运行就告诉我继续等待，不要重新入队。`,
        [],
      )
      .catch((error) => notify.error("继续任务失败", error));
  };

  const copy = async () => {
    await navigator.clipboard.writeText(message.content);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <div className="hover-actions mt-1.5 flex items-center gap-0.5">
      <Button
        variant="ghost"
        size="iconSm"
        title="复制"
        onClick={() => void copy().catch(() => notify.error("复制失败"))}
      >
        {copied ? <Check className="text-success" /> : <Copy />}
      </Button>
      <MessageSpeakButton
        content={message.content}
        assistant={message.role === "assistant"}
        messageId={message.id}
        messageCreatedAt={message.createdAt}
        autoRead={autoRead}
      />
      {isUser && onEdit ? (
        <Button variant="ghost" size="iconSm" title="编辑并重新发送" onClick={onEdit}>
          <Pencil />
        </Button>
      ) : null}
      {!isUser && onRegenerate ? (
        <Button
          variant="ghost"
          size="iconSm"
          title="重新生成"
          onClick={onRegenerate}
        >
          <RefreshCw />
        </Button>
      ) : null}
      {retry ? (
        <Button
          variant="ghost"
          size="iconSm"
          title={retry.title}
          onClick={retry.action}
        >
          <RotateCcw />
        </Button>
      ) : null}
      <Button variant="ghost" size="iconSm" title="分支到新对话" onClick={onBranch}>
        <GitBranch />
      </Button>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="ghost" size="iconSm" title="更多">
            <MoreHorizontal />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          {canRepeat ? (
            <>
              <DropdownMenuItem onSelect={repeat}>
                <Repeat2 />
                再生成一张
              </DropdownMenuItem>
              {hasImage ? (
                <DropdownMenuItem onSelect={upscale}>
                  <Wand2 />
                  放大 / 修复这张图
                </DropdownMenuItem>
              ) : null}
              {canResume ? (
                <DropdownMenuItem onSelect={resume}>
                  <Play />
                  继续等待 / 取回结果
                </DropdownMenuItem>
              ) : null}
              <DropdownMenuSeparator />
            </>
          ) : null}
          <DropdownMenuItem destructive onClick={() => onDelete(false)}>
            <Trash2 />
            仅删除此条
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem destructive onClick={() => onDelete(true)}>
            <Trash2 />
            {isUser ? "删除提问和回复" : "删除提问和回复"}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}
