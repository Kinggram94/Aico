import { create } from "zustand";

interface AudioVoiceStore {
  revision: number;
  bump: () => void;
}

export const useAudioVoiceStore = create<AudioVoiceStore>((set) => ({
  revision: 0,
  bump: () => set((state) => ({ revision: state.revision + 1 })),
}));
