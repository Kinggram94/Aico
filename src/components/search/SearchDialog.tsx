import { useEffect, useRef, useState } from "react";
import { Search } from "lucide-react";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import { useChatStore } from "@/stores/chatStore";
import { useUIStore } from "@/stores/uiStore";

function relativeTime(timestamp: number) {
  const minutes = Math.floor((Date.now() - timestamp) / 60_000);
  if (minutes < 1) return "刚刚";
  if (minutes < 60) return `${minutes} 分钟前`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} 小时前`;
  return `${Math.floor(hours / 24)} 天前`;
}

export function SearchDialog() {
  const open = useUIStore((state) => state.searchOpen);
  const setOpen = useUIStore((state) => state.setSearchOpen);
  const setView = useUIStore((state) => state.setView);
  const conversations = useChatStore((state) => state.conversations);
  const [query, setQuery] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!open) return;
    setQuery("");
    requestAnimationFrame(() => inputRef.current?.focus());
  }, [open]);

  const needle = query.trim().toLowerCase();
  const filtered = conversations
    .filter((item) => !needle || item.title.toLowerCase().includes(needle))
    .slice(0, 12);

  const choose = (id: string) => {
    void useChatStore.getState().selectConversation(id);
    setView("chat");
    setOpen(false);
  };

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent className="max-w-[560px] gap-0 overflow-hidden p-0">
        <DialogTitle className="sr-only">搜索对话</DialogTitle>
        <DialogDescription className="sr-only">
          按标题搜索已有对话
        </DialogDescription>
        <div className="flex items-center gap-2 border-b border-border/70 px-4">
          <Search className="size-4 shrink-0 text-muted-foreground/70" />
          <input
            ref={inputRef}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && filtered[0]) choose(filtered[0].id);
            }}
            placeholder="搜索对话…"
            className="h-12 min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-muted-foreground/55"
          />
        </div>
        <div className="max-h-[360px] overflow-y-auto p-1.5">
          {filtered.length === 0 ? (
            <p className="px-3 py-8 text-center text-[12px] text-muted-foreground">
              没有匹配的对话
            </p>
          ) : (
            filtered.map((conversation) => (
              <button
                type="button"
                key={conversation.id}
                onClick={() => choose(conversation.id)}
                className="flex w-full items-center justify-between gap-3 rounded-md px-3 py-2 text-left transition-colors hover:bg-muted/60"
              >
                <span className="min-w-0 truncate text-[12.5px]">
                  {conversation.title}
                </span>
                <span className="shrink-0 text-[10.5px] text-muted-foreground/60">
                  {relativeTime(conversation.updatedAt)}
                </span>
              </button>
            ))
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
