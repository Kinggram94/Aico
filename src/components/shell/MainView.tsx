import { useEffect, useState } from "react";
import { PanelLeft } from "lucide-react";
import { ChatMoreMenu } from "@/components/chat/ChatMoreMenu";
import { ChatView } from "@/components/chat/ChatView";
import { RenameDialog } from "@/components/chat/RenameDialog";
import { SectionView } from "@/components/sections/SectionView";
import { CanvasTopBar } from "@/components/titlebar/CanvasTopBar";
import { ReplySpeechIndicator } from "@/components/chat/ReplySpeechIndicator";
import { AudioTitleStatus } from "@/components/titlebar/AudioTitleStatus";
import { WindowControls } from "@/components/titlebar/WindowControls";
import { api } from "@/lib/api";
import { useChatStore } from "@/stores/chatStore";
import { useUIStore } from "@/stores/uiStore";

export function MainView() {
  const view = useUIStore((state) => state.view);
  const collapsed = useUIStore((state) => state.sidebarCollapsed);
  const setCollapsed = useUIStore((state) => state.setSidebarCollapsed);
  const conversation = useChatStore(
    (state) =>
      state.conversations.find((item) => item.id === state.currentId) ?? null,
  );
  const [renameOpen, setRenameOpen] = useState(false);
  const hasMessages = useChatStore((state) =>
    state.currentId
      ? (state.messages[state.currentId]?.length ?? 0) > 0
      : false,
  );
  const headerConversation =
    view === "chat" && hasMessages ? conversation : null;

  // 离开画布后强制定位内嵌 ComfyUI webview 隐藏，避免盖住音坊等页面。
  useEffect(() => {
    if (view === "connectors") return;
    void api.comfyEmbeddedHide().catch(() => undefined);
    const timer = window.setTimeout(() => {
      void api.comfyEmbeddedHide().catch(() => undefined);
    }, 300);
    return () => window.clearTimeout(timer);
  }, [view]);

  return (
    <main className="flex min-w-0 flex-1 flex-col overflow-hidden">
      <div className="flex h-11 shrink-0 items-center gap-3 pl-3.5 pr-0">
        {collapsed ? (
          <button
            type="button"
            onClick={() => setCollapsed(false)}
            className="no-drag flex size-6 items-center justify-center rounded-md text-muted-foreground/70 transition-colors hover:bg-muted/60 hover:text-foreground"
            title="展开侧栏"
          >
            <PanelLeft className="size-4" strokeWidth={1.6} />
          </button>
        ) : null}

        {view === "connectors" ? <CanvasTopBar /> : null}
        {view === "audio" ? <AudioTitleStatus /> : null}
        {headerConversation ? (
          <button
            type="button"
            onClick={() => setRenameOpen(true)}
            className="no-drag max-w-[46%] truncate text-[12px] text-muted-foreground transition-colors hover:text-foreground"
            title="点击重命名"
          >
            {headerConversation.title}
          </button>
        ) : null}

        <div data-tauri-drag-region className="h-full flex-1" />

        <ReplySpeechIndicator />
        {headerConversation ? (
          <div className="no-drag mr-1">
            <ChatMoreMenu
              conversation={headerConversation}
              onRename={() => setRenameOpen(true)}
            />
          </div>
        ) : null}
        <WindowControls />
      </div>

      {view === "chat" ? <ChatView /> : <SectionView view={view} />}

      <RenameDialog
        conversationId={conversation?.id ?? null}
        open={renameOpen}
        initialTitle={conversation?.title ?? ""}
        onClose={() => setRenameOpen(false)}
      />
    </main>
  );
}
