import { create } from "zustand";
import type { AudioLocalState, AudioLocalStatus } from "@/types";

type AudioChromeState = {
  status: AudioLocalStatus | null;
  state: AudioLocalState | "unknown";
  start: (() => void) | null;
  stop: (() => void) | null;
  setStatus: (status: AudioLocalStatus | null) => void;
  setActions: (actions: {
    start: (() => void) | null;
    stop: (() => void) | null;
  }) => void;
};

export const useAudioChromeStore = create<AudioChromeState>((set) => ({
  status: null,
  state: "unknown",
  start: null,
  stop: null,
  setStatus: (status) =>
    set({ status, state: status?.state ?? "unknown" }),
  setActions: (actions) => set(actions),
}));
