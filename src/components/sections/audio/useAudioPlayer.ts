import { useCallback, useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";

const BAR_COUNT = 56;
const FALLBACK_RATE = 24000;
const PUBLISH_MS = 80;

export type AudioPlayerMode = "idle" | "live" | "file";

export interface AudioPlayerSnapshot {
  mode: AudioPlayerMode;
  playing: boolean;
  elapsed: number;
  duration: number;
  peaks: number[];
  filePath: string | null;
}

interface Engine {
  ctx: AudioContext | null;
  mode: AudioPlayerMode;
  started: boolean;
  finished: boolean;
  prebuffer: number;
  pending: Float32Array[];
  pendingSeconds: number;
  chunks: Float32Array[];
  rate: number;
  peaks: number[];
  sources: AudioBufferSourceNode[];
  nextTime: number;
  startAt: number;
  lastEnd: number;
  duration: number;
  elapsed: number;
  playing: boolean;
  raf: number;
  filePath: string | null;
  fileBuffer: AudioBuffer | null;
  lastPublish: number;
  loadToken: number;
}

function createEngine(): Engine {
  return {
    ctx: null,
    mode: "idle",
    started: false,
    finished: false,
    prebuffer: 1.25,
    pending: [],
    pendingSeconds: 0,
    chunks: [],
    rate: FALLBACK_RATE,
    peaks: [],
    sources: [],
    nextTime: 0,
    startAt: 0,
    lastEnd: 0,
    duration: 0,
    elapsed: 0,
    playing: false,
    raf: 0,
    filePath: null,
    fileBuffer: null,
    lastPublish: 0,
    loadToken: 0,
  };
}

function decodePcm(base64: string): Float32Array {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const count = Math.floor(bytes.byteLength / 2);
  const samples = new Float32Array(count);
  for (let index = 0; index < count; index += 1) {
    samples[index] = view.getInt16(index * 2, true) / 32768;
  }
  return samples;
}

function peaksOf(samples: Float32Array, count: number): number[] {
  if (!samples.length) return [];
  const block = Math.max(1, Math.floor(samples.length / count));
  const peaks: number[] = [];
  for (let bar = 0; bar < count; bar += 1) {
    const start = bar * block;
    const end = Math.min(samples.length, start + block);
    let max = 0;
    for (let index = start; index < end; index += 1) {
      const value = Math.abs(samples[index]);
      if (value > max) max = value;
    }
    peaks.push(max);
  }
  return peaks;
}

function peaksOfAll(chunks: Float32Array[], rate: number, count: number): number[] {
  void rate;
  const total = chunks.reduce((sum, chunk) => sum + chunk.length, 0);
  if (!total) return [];
  const peaks = new Array<number>(count).fill(0);
  let cursor = 0;
  for (const chunk of chunks) {
    for (let index = 0; index < chunk.length; index += 1) {
      const bar = Math.min(count - 1, Math.floor(((cursor + index) / total) * count));
      const value = Math.abs(chunk[index]);
      if (value > peaks[bar]) peaks[bar] = value;
    }
    cursor += chunk.length;
  }
  return peaks;
}

export function useAudioPlayer() {
  const engineRef = useRef<Engine>(createEngine());
  const [snapshot, setSnapshot] = useState<AudioPlayerSnapshot>({
    mode: "idle",
    playing: false,
    elapsed: 0,
    duration: 0,
    peaks: [],
    filePath: null,
  });

  const publish = useCallback((force = false) => {
    const engine = engineRef.current;
    const now = performance.now();
    if (!force && now - engine.lastPublish < PUBLISH_MS) return;
    engine.lastPublish = now;
    setSnapshot({
      mode: engine.mode,
      playing: engine.playing,
      elapsed: engine.elapsed,
      duration: engine.duration,
      peaks: [...engine.peaks],
      filePath: engine.filePath,
    });
  }, []);

  const ensureContext = useCallback(() => {
    const engine = engineRef.current;
    if (!engine.ctx) engine.ctx = new AudioContext();
    if (engine.ctx.state === "suspended") void engine.ctx.resume();
    return engine.ctx;
  }, []);

  const stopSources = useCallback(() => {
    const engine = engineRef.current;
    for (const source of engine.sources) {
      try {
        source.stop();
      } catch {
        /* already stopped */
      }
    }
    engine.sources = [];
  }, []);

  const schedule = useCallback((samples: Float32Array) => {
    const engine = engineRef.current;
    const ctx = engine.ctx;
    if (!ctx) return;
    const buffer = ctx.createBuffer(1, samples.length, engine.rate);
    buffer.getChannelData(0).set(samples);
    const source = ctx.createBufferSource();
    source.buffer = buffer;
    source.connect(ctx.destination);
    const at = Math.max(ctx.currentTime + 0.06, engine.nextTime);
    source.start(at);
    engine.sources.push(source);
    if (!engine.started) {
      engine.started = true;
      engine.startAt = at;
      engine.playing = true;
    }
    engine.nextTime = at + buffer.duration;
    engine.lastEnd = engine.nextTime;
  }, []);

  const startPending = useCallback(() => {
    const engine = engineRef.current;
    if (!engine.pending.length) return;
    const pending = engine.pending;
    engine.pending = [];
    engine.pendingSeconds = 0;
    for (const chunk of pending) schedule(chunk);
    publish(true);
  }, [publish, schedule]);

  const startRaf = useCallback(() => {
    const engine = engineRef.current;
    if (engine.raf) return;
    const tick = () => {
      const current = engineRef.current;
      const ctx = current.ctx;
      if (!ctx) {
        current.raf = 0;
        return;
      }
      if (current.mode === "live") {
        if (current.started) {
          const elapsed = Math.max(0, ctx.currentTime - current.startAt);
          current.elapsed = Math.min(elapsed, current.duration || elapsed);
          if (current.finished && ctx.currentTime >= current.lastEnd - 0.04) {
            current.elapsed = current.duration;
            current.playing = false;
            stopSources();
          }
        } else {
          current.elapsed = 0;
          current.playing = false;
        }
      } else if (current.mode === "file") {
        const elapsed = Math.max(0, ctx.currentTime - current.startAt);
        current.elapsed = Math.min(elapsed, current.duration);
        if (ctx.currentTime >= current.lastEnd - 0.04) {
          current.elapsed = current.duration;
          current.playing = false;
          stopSources();
        }
      }
      publish();
      if (current.mode !== "idle" && (current.playing || (current.mode === "live" && !current.finished))) {
        current.raf = requestAnimationFrame(tick);
      } else {
        current.raf = 0;
        publish(true);
      }
    };
    engine.raf = requestAnimationFrame(tick);
  }, [publish, stopSources]);

  const reset = useCallback(() => {
    const engine = engineRef.current;
    stopSources();
    if (engine.raf) cancelAnimationFrame(engine.raf);
    const ctx = engine.ctx;
    engineRef.current = { ...createEngine(), ctx, loadToken: engine.loadToken + 1 };
    setSnapshot({ mode: "idle", playing: false, elapsed: 0, duration: 0, peaks: [], filePath: null });
  }, [stopSources]);

  const startLive = useCallback(
    (prebuffer: number) => {
      const engine = engineRef.current;
      stopSources();
      if (engine.raf) cancelAnimationFrame(engine.raf);
      ensureContext();
      const next = createEngine();
      next.ctx = engine.ctx;
      next.mode = "live";
      next.prebuffer = prebuffer;
      next.loadToken = engine.loadToken + 1;
      engineRef.current = next;
      setSnapshot({ mode: "live", playing: false, elapsed: 0, duration: 0, peaks: [], filePath: null });
      startRaf();
    },
    [ensureContext, startRaf, stopSources],
  );

  const pushLive = useCallback(
    (pcmBase64: string, sampleRate: number) => {
      const engine = engineRef.current;
      if (engine.mode !== "live") return;
      const samples = decodePcm(pcmBase64);
      if (!samples.length) return;
      engine.rate = sampleRate > 0 ? sampleRate : engine.rate;
      engine.chunks.push(samples);
      engine.duration += samples.length / engine.rate;
      engine.peaks = [...engine.peaks, ...peaksOf(samples, 6)].slice(-BAR_COUNT);
      if (!engine.started) {
        engine.pending.push(samples);
        engine.pendingSeconds += samples.length / engine.rate;
        if (engine.pendingSeconds >= engine.prebuffer) startPending();
      } else {
        schedule(samples);
      }
      publish();
    },
    [publish, schedule, startPending],
  );

  const finishLive = useCallback(() => {
    const engine = engineRef.current;
    if (engine.mode !== "live") return;
    engine.finished = true;
    engine.peaks = peaksOfAll(engine.chunks, engine.rate, BAR_COUNT);
    if (!engine.started) startPending();
    publish(true);
  }, [publish, startPending]);

  const playFile = useCallback(
    async (path: string, startAt = 0) => {
      const engine = engineRef.current;
      stopSources();
      if (engine.raf) cancelAnimationFrame(engine.raf);
      const ctx = ensureContext();
      engine.mode = "idle";
      engine.playing = false;
      const token = engine.loadToken + 1;
      engine.loadToken = token;
      const response = await fetch(convertFileSrc(path));
      if (!response.ok) throw new Error("读取作品失败");
      const bytes = await response.arrayBuffer();
      const buffer = await ctx.decodeAudioData(bytes);
      const current = engineRef.current;
      if (current.loadToken !== token) return;
      const offset = Math.max(0, Math.min(startAt, Math.max(0, buffer.duration - 0.05)));
      current.mode = "file";
      current.filePath = path;
      current.fileBuffer = buffer;
      current.rate = buffer.sampleRate;
      current.duration = buffer.duration;
      current.peaks = peaksOf(buffer.getChannelData(0), BAR_COUNT);
      current.elapsed = offset;
      current.started = true;
      current.finished = true;
      current.pending = [];
      current.chunks = [];
      current.nextTime = 0;
      current.lastEnd = 0;
      current.playing = false;
      const source = ctx.createBufferSource();
      source.buffer = buffer;
      source.connect(ctx.destination);
      const at = ctx.currentTime + 0.05;
      source.start(at, offset);
      current.sources = [source];
      current.startAt = at - offset;
      current.nextTime = at + (buffer.duration - offset);
      current.lastEnd = current.nextTime;
      current.playing = true;
      current.lastPublish = 0;
      publish(true);
      startRaf();
    },
    [ensureContext, publish, startRaf, stopSources],
  );

  const seek = useCallback(
    (seconds: number) => {
      const engine = engineRef.current;
      if (engine.mode !== "file" || !engine.fileBuffer || !engine.ctx) return;
      const ctx = ensureContext();
      const offset = Math.max(0, Math.min(seconds, Math.max(0, engine.duration - 0.05)));
      stopSources();
      if (engine.raf) cancelAnimationFrame(engine.raf);
      const at = ctx.currentTime + 0.04;
      const source = ctx.createBufferSource();
      source.buffer = engine.fileBuffer;
      source.connect(ctx.destination);
      source.start(at, offset);
      engine.sources = [source];
      engine.startAt = at - offset;
      engine.nextTime = at + (engine.duration - offset);
      engine.lastEnd = engine.nextTime;
      engine.elapsed = offset;
      engine.playing = true;
      engine.finished = true;
      engine.lastPublish = 0;
      publish(true);
      startRaf();
    },
    [ensureContext, publish, startRaf, stopSources],
  );

  const stop = useCallback(() => {
    const engine = engineRef.current;
    stopSources();
    if (engine.raf) cancelAnimationFrame(engine.raf);
    engine.raf = 0;
    engine.mode = "idle";
    engine.playing = false;
    engine.elapsed = 0;
    publish(true);
  }, [publish, stopSources]);

  useEffect(() => {
    return () => {
      const engine = engineRef.current;
      stopSources();
      if (engine.raf) cancelAnimationFrame(engine.raf);
      void engine.ctx?.close();
    };
  }, [stopSources]);

  return {
    ...snapshot,
    startLive,
    pushLive,
    finishLive,
    playFile,
    seek,
    stop,
    reset,
  };
}
