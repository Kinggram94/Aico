import { useCallback } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import type { Conversation } from "@/types";

export function useConversationExport() {
  return useCallback(async (conversation: Conversation, format: "markdown" | "json") => {
    const extension = format === "markdown" ? "md" : "json";
    const safeTitle =
      conversation.title.replace(/[\\/:*?"<>|]/g, "_").slice(0, 60) || "conversation";
    try {
      const path = await save({
        defaultPath: `${safeTitle}.${extension}`,
        filters: [
          {
            name: format === "markdown" ? "Markdown" : "JSON",
            extensions: [extension],
          },
        ],
      });
      if (!path) return;
      await api.exportConversation(conversation.id, format, path);
      notify.success("对话已导出", path);
    } catch (error) {
      notify.error("导出失败", error);
    }
  }, []);
}
