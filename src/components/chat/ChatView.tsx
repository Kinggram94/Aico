import { useEffect } from "react";
import { Composer } from "@/components/composer/Composer";
import { HomeView } from "@/components/home/HomeView";
import { useChatStore } from "@/stores/chatStore";
import { LoadingSkeleton } from "./LoadingSkeleton";
import { MessageList } from "./MessageList";

export function ChatView() {
  const currentId = useChatStore((state) => state.currentId);
  const messages = useChatStore((state) =>
    state.currentId ? state.messages[state.currentId] : undefined,
  );
  const loading = useChatStore((state) => state.loadingConversation);

  useEffect(() => {
    if (!currentId || messages !== undefined) return;
    void useChatStore.getState().loadConversation(currentId);
  }, [currentId, messages]);

  if (!currentId) return <HomeView />;
  if (messages === undefined) {
    return (
      <div className="flex min-h-0 flex-1 items-center justify-center px-6">
        <LoadingSkeleton />
      </div>
    );
  }
  if (messages.length === 0 && !loading) return <HomeView />;

  return (
    <main className="flex min-w-0 flex-1 flex-col overflow-hidden">
      <div className="min-h-0 flex-1">
        <MessageList />
      </div>
      <div className="mx-auto w-full max-w-[720px] px-5 pb-4">
        <Composer />
      </div>
    </main>
  );
}
