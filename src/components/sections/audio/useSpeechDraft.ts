import { useCallback } from "react";
import type { AudioMode } from "@/types";
import { useAudioDraft } from "./useAudioDraft";

export interface SpeechDraft {
  text: string;
  instruction: string;
  cfg: string;
  seed: string;
  temperature: string;
  topK: string;
  splitChars: string;
  streaming: boolean;
  buffer: number;
}

const DEFAULTS: SpeechDraft = {
  text: "",
  instruction: "",
  cfg: "1.0",
  seed: "42",
  temperature: "",
  topK: "",
  splitChars: "600",
  streaming: true,
  buffer: 1.25,
};

export function useSpeechDraft(mode: AudioMode) {
  const [draft, setDraft] = useAudioDraft<SpeechDraft>(`speech-${mode}`, DEFAULTS);
  const patch = useCallback(
    (value: Partial<SpeechDraft>) => setDraft((current) => ({ ...current, ...value })),
    [setDraft],
  );
  return { draft, patch };
}
