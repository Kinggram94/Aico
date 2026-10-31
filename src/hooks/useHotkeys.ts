import { useEffect } from "react";
import { useChatStore } from "@/stores/chatStore";
import { useUIStore } from "@/stores/uiStore";
import { notify } from "@/lib/toast";

export function useHotkeys() {
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const mod = event.ctrlKey || event.metaKey;
      // F5 / Ctrl+R are WebView2 refresh shortcuts; reloading the page looks
      // like an app restart and drops in-memory UI state, so keep them inert.
      if (event.key === "F5" || (mod && event.key.toLowerCase() === "r")) {
        event.preventDefault();
        event.stopPropagation();
        return;
      }
      if (mod && event.key.toLowerCase() === "b") {
        event.preventDefault();
        useUIStore.getState().toggleSidebar();
        return;
      }
      if (mod && event.key.toLowerCase() === "k") {
        event.preventDefault();
        useUIStore.getState().setSearchOpen(true);
        return;
      }
      if (mod && event.key === ",") {
        event.preventDefault();
        useUIStore.getState().openSettings();
        return;
      }
      if (mod && event.key.toLowerCase() === "n") {
        event.preventDefault();
        void useChatStore
          .getState()
          .openNewConversation()
          .then(() => useUIStore.getState().setView("chat"))
          .catch((error) => notify.error("新建对话失败", error));
        return;
      }
      if (event.key === "Escape") {
        useUIStore.getState().setMobileSidebarOpen(false);
        useUIStore.getState().setSearchOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, []);
}
