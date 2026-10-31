import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import type {
  AudioChunkPayload,
  AudioGenerateParams,
  AudioOutput,
} from "@/types";
import type { AudioConvertPayload, AudioFormPayload } from "./audioFormTypes";
import { AUDIO_MODE_LABEL, audioTitle } from "./audioUi";
import { useAudioPlayer } from "./useAudioPlayer";

export function useAudioGeneration() {
  const [generating, setGenerating] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const [result, setResult] = useState<AudioOutput | null>(null);
  const player = useAudioPlayer();
  const {
    startLive,
    pushLive,
    finishLive,
    stop: stopPlayback,
    reset: resetPlayback,
    playFile,
  } = player;
  const generatingRef = useRef(false);
  const cancellingRef = useRef(false);
  const chunkRef = useRef<(payload: AudioChunkPayload) => void>(() => undefined);
  const requestIdRef = useRef<string | null>(null);

  chunkRef.current = (payload) => {
    const active = requestIdRef.current;
    if (!active || payload.requestId !== active || !generatingRef.current) return;
    pushLive(payload.pcm, payload.sampleRate);
  };

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void listen<AudioChunkPayload>("audio-generation-chunk", (event) => {
      chunkRef.current(event.payload);
    })
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  useEffect(
    () => () => {
      if (generatingRef.current) void api.audioCancelGeneration();
    },
    [],
  );

  const begin = () => {
    generatingRef.current = true;
    cancellingRef.current = false;
    setGenerating(true);
    setCancelling(false);
    setResult(null);
  };

  const end = () => {
    generatingRef.current = false;
    cancellingRef.current = false;
    setGenerating(false);
    setCancelling(false);
  };

  const generate = useCallback(
    async (payload: AudioFormPayload) => {
      if (generatingRef.current) return;
      begin();
      const requestId = crypto.randomUUID();
      requestIdRef.current = requestId;
      startLive(
        payload.streaming ? payload.bufferSeconds : Number.POSITIVE_INFINITY,
      );
      try {
        if (cancellingRef.current) {
          stopPlayback();
          resetPlayback();
          return;
        }
        const params: AudioGenerateParams = {
          mode: payload.mode,
          text: payload.text,
          instruction: payload.instruction,
          refAudio: payload.refAudio,
          refText: payload.refText,
          voiceId: payload.voiceId,
          cfgScale: payload.cfgScale,
          seed: payload.seed,
          temperature: payload.temperature,
          topK: payload.topK,
          splitChars: payload.splitChars,
          requestId,
        };
        const next = await api.audioGenerate(params);
        if (cancellingRef.current || next.cancelled) {
          stopPlayback();
          resetPlayback();
          return;
        }
        finishLive();
        setResult({
          ...next,
          label: audioTitle(payload.text, AUDIO_MODE_LABEL[payload.mode]),
          createdAt: Date.now(),
          text: payload.text,
        });
      } catch (error) {
        stopPlayback();
        resetPlayback();
        if (!cancellingRef.current) notify.error("生成失败", error);
      } finally {
        requestIdRef.current = null;
        end();
      }
    },
    [finishLive, resetPlayback, startLive, stopPlayback],
  );

  const convert = useCallback(
    async (payload: AudioConvertPayload) => {
      if (generatingRef.current) return null;
      begin();
      stopPlayback();
      resetPlayback();
      try {
        const next = await api.audioConvert(payload);
        if (cancellingRef.current || next.cancelled) {
          stopPlayback();
          resetPlayback();
          return null;
        }
        const output = {
          ...next,
          label: audioTitle(payload.text ?? "", AUDIO_MODE_LABEL.convert),
          createdAt: Date.now(),
          text: payload.text ?? "",
        };
        setResult(output);
        if (next.outputPath) {
          void playFile(next.outputPath).catch(() => undefined);
        }
        return output;
      } catch (error) {
        stopPlayback();
        resetPlayback();
        if (!cancellingRef.current) notify.error("声音变换失败", error);
        return null;
      } finally {
        end();
      }
    },
    [playFile, resetPlayback, stopPlayback],
  );

  const cancel = useCallback(() => {
    if (!generatingRef.current || cancellingRef.current) return;
    cancellingRef.current = true;
    setCancelling(true);
    stopPlayback();
    void api.audioCancelGeneration().catch(() => undefined);
  }, [stopPlayback]);

  useEffect(() => {
    if (!generating) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      cancel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [cancel, generating]);

  return {
    player,
    generating,
    cancelling,
    result,
    setResult,
    generate,
    convert,
    cancel,
  };
}
