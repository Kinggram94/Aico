import { create } from "zustand";

export type ReplySpeechPhase = "idle" | "loading" | "playing";

export interface ReplySpeechRequest {
  token: number;
  text: string;
  voiceId: string;
  messageId: string;
}

interface ReplySpeechState {
  phase: ReplySpeechPhase;
  messageId: string | null;
  request: ReplySpeechRequest | null;
  stopHandler: (() => void) | null;
  requestSpeak: (input: Omit<ReplySpeechRequest, "token">) => void;
  stopSpeech: () => void;
  setPhase: (phase: ReplySpeechPhase, messageId?: string | null) => void;
  setStopHandler: (handler: (() => void) | null) => void;
}

export const useReplySpeechStore = create<ReplySpeechState>((set, get) => ({
  phase: "idle",
  messageId: null,
  request: null,
  stopHandler: null,
  requestSpeak: (input) =>
    set((state) => ({
      request: { ...input, token: (state.request?.token ?? 0) + 1 },
      phase: "loading",
      messageId: input.messageId,
    })),
  stopSpeech: () => {
    const handler = get().stopHandler;
    if (handler) handler();
    set({ phase: "idle", messageId: null });
  },
  setPhase: (phase, messageId) =>
    set({ phase, messageId: phase === "idle" ? null : (messageId ?? null) }),
  setStopHandler: (stopHandler) => set({ stopHandler }),
}));
