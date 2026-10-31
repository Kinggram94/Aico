import { useEffect, useRef } from "react";
import { listen } from "@tauri-apps/api/event";
import { useAudioPlayer } from "@/components/sections/audio/useAudioPlayer";
import { api } from "@/lib/api";
import { ensureSpeechEngine } from "@/lib/speechEngine";
import { notify } from "@/lib/toast";
import { useReplySpeechStore } from "@/stores/replySpeechStore";
import type { AudioChunkPayload } from "@/types";

export function ReplySpeechHost() {
  const { playing, startLive, pushLive, finishLive, stop } = useAudioPlayer();
  const request = useReplySpeechStore((state) => state.request);
  const phase = useReplySpeechStore((state) => state.phase);
  const runRef = useRef(0);
  const startedRef = useRef(false);
  const generationDoneRef = useRef(false);
  const playedRef = useRef(false);
  const unlistenRef = useRef<(() => void) | null>(null);

  useEffect(() => {
    const handler = () => {
      runRef.current += 1;
      unlistenRef.current?.();
      unlistenRef.current = null;
      startedRef.current = false;
      generationDoneRef.current = false;
      playedRef.current = false;
      void api.audioCancelGeneration().catch(() => undefined);
      stop();
      useReplySpeechStore.getState().setPhase("idle");
    };
    useReplySpeechStore.getState().setStopHandler(handler);
    return () => useReplySpeechStore.getState().setStopHandler(null);
  }, [stop]);

  useEffect(() => {
    if (!request) return;
    const runId = ++runRef.current;
    const requestId = crypto.randomUUID();
    let disposed = false;
    startedRef.current = false;
    generationDoneRef.current = false;
    playedRef.current = false;
    const cleanup = () => {
      unlistenRef.current?.();
      unlistenRef.current = null;
    };
    useReplySpeechStore.getState().setPhase("loading");

    void (async () => {
      try {
        await ensureSpeechEngine();
      } catch (error) {
        if (disposed || runRef.current !== runId) return;
        cleanup();
        stop();
        notify.error("朗读失败", error);
        useReplySpeechStore.getState().setPhase("idle");
        return;
      }
      if (disposed || runRef.current !== runId) return;
      try {
        unlistenRef.current = await listen<AudioChunkPayload>(
          "audio-generation-chunk",
          (event) => {
            if (event.payload.requestId !== requestId) return;
            pushLive(event.payload.pcm, event.payload.sampleRate);
          },
        );
        if (disposed || runRef.current !== runId) {
          cleanup();
          return;
        }
        startLive(1.25);
        startedRef.current = true;
        const result = await api.audioGenerate({
          mode: "clone",
          text: request.text,
          voiceId: request.voiceId,
          cfgScale: 1.0,
          seed: 42,
          requestId,
        });
        if (disposed || runRef.current !== runId) {
          cleanup();
          return;
        }
        if (result.cancelled) {
          cleanup();
          stop();
          useReplySpeechStore.getState().setPhase("idle");
          return;
        }
        finishLive();
        generationDoneRef.current = true;
      } catch (error) {
        if (disposed || runRef.current !== runId) return;
        cleanup();
        stop();
        notify.error("朗读失败", error);
        useReplySpeechStore.getState().setPhase("idle");
      }
    })();

    return () => {
      disposed = true;
      cleanup();
      void api.audioCancelGeneration().catch(() => undefined);
      stop();
    };
  }, [finishLive, pushLive, request?.token, startLive, stop]);

  useEffect(() => {
    if (playing && startedRef.current) {
      playedRef.current = true;
      const state = useReplySpeechStore.getState();
      if (state.phase === "loading") state.setPhase("playing");
    } else if (playedRef.current && generationDoneRef.current) {
      useReplySpeechStore.getState().setPhase("idle");
    }
  }, [playing]);

  useEffect(() => {
    if (phase === "idle") return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      useReplySpeechStore.getState().stopSpeech();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [phase]);

  return null;
}
