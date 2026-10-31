import { useEffect, useMemo, useState } from "react";
import {
  buildContextSnapshot,
  selectProvider,
  selectRole,
  type ContextSnapshot,
} from "@/lib/context";
import type { Message, RunState } from "@/types";
import { useChatStore } from "@/stores/chatStore";
import { useConfigStore } from "@/stores/configStore";

const EMPTY_MESSAGES: Message[] = [];

export function useContextSnapshot(draft: string): ContextSnapshot {
  const conversation = useChatStore(
    (state) =>
      state.conversations.find((item) => item.id === state.currentId) ?? null,
  );
  const messages = useChatStore(
    (state) => (state.currentId ? state.messages[state.currentId] : undefined),
  );
  const runId = useChatStore((state) =>
    state.currentId ? (state.runs[state.currentId]?.runId ?? null) : null,
  );
  const providers = useConfigStore((state) => state.providers);
  const roles = useConfigStore((state) => state.roles);
  const settings = useConfigStore((state) => state.settings);
  // 只按秒采样运行态；流式 token 每 36ms 更新一次，不应带着上下文面板一起重算。
  const [run, setRun] = useState<RunState | null>(null);
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    const read = () => {
      const state = useChatStore.getState();
      const next = state.currentId ? (state.runs[state.currentId] ?? null) : null;
      setRun((prev) => (prev === next ? prev : next));
      setNow(Date.now());
    };
    read();
    if (!runId) return;
    const timer = setInterval(read, 1000);
    return () => clearInterval(timer);
  }, [runId]);

  return useMemo(() => {
    const provider = selectProvider(
      providers,
      conversation,
      settings.chat.defaultProviderId,
    );
    const role = selectRole(roles, conversation, settings.chat.defaultRoleId);
    return buildContextSnapshot({
      conversation,
      messages: messages ?? EMPTY_MESSAGES,
      run: run ?? null,
      provider,
      role,
      settings,
      draft,
      now,
    });
  }, [conversation, messages, run, providers, roles, settings, draft, now]);
}
