import { useEffect, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { ArrowDown } from "lucide-react";
import { useMessageScroll } from "@/hooks/useMessageScroll";
import { useChatStore } from "@/stores/chatStore";
import { useConfigStore } from "@/stores/configStore";
import { notify } from "@/lib/toast";
import { cn } from "@/lib/utils";
import type { Message } from "@/types";
import { EditMessageDialog } from "./EditMessageDialog";
import { EmptyState } from "./EmptyState";
import { LoadingSkeleton } from "./LoadingSkeleton";
import { MessageItem } from "./MessageItem";

export function MessageList() {
  const currentId = useChatStore((state) => state.currentId);
  const messages = useChatStore((state) =>
    state.currentId ? state.messages[state.currentId] : undefined,
  ) ?? [];
  const run = useChatStore((state) =>
    state.currentId ? state.runs[state.currentId] : undefined,
  );
  const conversation = useChatStore(
    (state) =>
      state.conversations.find((item) => item.id === state.currentId) ?? null,
  );
  const loading = useChatStore((state) => state.loadingConversation);
  const showReasoning = useConfigStore(
    (state) => state.settings.chat.showReasoning,
  );
  const autoScroll = useConfigStore((state) => state.settings.chat.autoScroll);

  const [editing, setEditing] = useState<Message | null>(null);
  const virtual = messages.length > 100;
  const virtualizer = useVirtualizer({
    count: messages.length,
    getScrollElement: () => document.querySelector(".message-scroll"),
    estimateSize: () => 180,
    overscan: 6,
    enabled: virtual,
  });

  const lastMessage = messages[messages.length - 1];
  const contentLength = run?.content.length ?? 0;
  const reasoningLength = run?.reasoning.length ?? 0;
  const {
    scrollRef,
    showJump,
    jumpToBottom,
    onScroll,
    onWheel,
    onPointerDown,
    onPointerUp,
  } = useMessageScroll({
    currentId,
    messagesLength: messages.length,
    lastRole: lastMessage?.role,
    contentLength,
    reasoningLength,
    loading,
    autoScroll,
    virtual,
    virtualizer,
  });

  useEffect(() => {
    if (!currentId) return;
    if (useChatStore.getState().messages[currentId] === undefined) {
      void useChatStore.getState().loadConversation(currentId);
    }
  }, [currentId]);

  const onEdit = (message: Message) => setEditing(message);
  const onRegenerate = (messageId: string) => {
    void useChatStore.getState().regenerate(messageId).catch(() => undefined);
  };
  const onRetryWorkflow = (messageId: string) => {
    void useChatStore.getState().retryWorkflow(messageId).catch(() => undefined);
  };
  const onResumeWorkflow = (messageId: string) => {
    void useChatStore.getState().resumeWorkflow(messageId).catch(() => undefined);
  };
  const onRetryGeneration = (messageId: string) => {
    void useChatStore.getState().retryGeneration(messageId).catch(() => undefined);
  };
  const onBranch = (messageId: string) => {
    const id = useChatStore.getState().currentId;
    if (!id) return;
    void useChatStore
      .getState()
      .branchConversation(id, messageId)
      .catch((error) => notify.error("分支失败", error));
  };
  const onDelete = (messageId: string, withAdjacent: boolean) => {
    void useChatStore.getState().deleteMessage(messageId, withAdjacent);
  };

  const items = virtualizer.getVirtualItems();

  return (
    <>
      <div
        ref={scrollRef}
        onScroll={onScroll}
        onWheel={onWheel}
        onPointerDown={onPointerDown}
        onPointerUp={onPointerUp}
        onPointerLeave={onPointerUp}
        className="message-scroll relative h-full overflow-y-auto overflow-x-hidden overscroll-contain"
      >
        <div className="mx-auto w-full max-w-[720px] px-5 pb-8 pt-4 sm:px-6">
          {loading && messages.length === 0 ? (
            <LoadingSkeleton />
          ) : messages.length === 0 ? (
            <EmptyState />
          ) : virtual ? (
            <div
              className="relative w-full"
              style={{ height: `${virtualizer.getTotalSize()}px` }}
            >
              {items.map((virtualItem) => {
                const message = messages[virtualItem.index];
                return (
                  <div
                    key={message.id}
                    data-index={virtualItem.index}
                    ref={virtualizer.measureElement}
                    className="absolute left-0 top-0 w-full"
                    style={{ transform: `translateY(${virtualItem.start}px)` }}
                  >
                    <MessageItem
                      message={message}
                      conversation={conversation}
                      run={run}
                      showReasoning={showReasoning}
                      onEdit={onEdit}
                      onRegenerate={onRegenerate}
                      onRetryWorkflow={onRetryWorkflow}
                      onResumeWorkflow={onResumeWorkflow}
                      onRetryGeneration={onRetryGeneration}
                      onBranch={onBranch}
                      onDelete={onDelete}
                      autoRead={virtualItem.index === messages.length - 1}
                    />
                  </div>
                );
              })}
            </div>
          ) : (
            <div className="animate-fade-up">
              {messages.map((message, index) => (
                <MessageItem
                  key={message.id}
                  message={message}
                  conversation={conversation}
                  run={run}
                  showReasoning={showReasoning}
                  onEdit={onEdit}
                  onRegenerate={onRegenerate}
                  onRetryWorkflow={onRetryWorkflow}
                  onResumeWorkflow={onResumeWorkflow}
                  onRetryGeneration={onRetryGeneration}
                  onBranch={onBranch}
                  onDelete={onDelete}
                  autoRead={index === messages.length - 1}
                />
              ))}
            </div>
          )}
        </div>

        <button
          type="button"
          onClick={jumpToBottom}
          className={cn(
            "sticky bottom-4 left-full z-10 mr-5 flex size-9 items-center justify-center rounded-full border border-border bg-card/90 text-muted-foreground shadow-lift backdrop-blur transition-all duration-200 hover:text-foreground",
            showJump && messages.length > 0
              ? "translate-y-0 opacity-100"
              : "pointer-events-none translate-y-2 opacity-0",
          )}
          aria-label="回到底部"
        >
          <ArrowDown className="size-4" />
        </button>
      </div>
      <EditMessageDialog message={editing} onClose={() => setEditing(null)} />
    </>
  );
}
