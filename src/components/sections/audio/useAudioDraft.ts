import { useCallback, useEffect, useRef, useState } from "react";
import type { Dispatch, SetStateAction } from "react";

const PREFIX = "aico.audio.draft.v1.";

function load<T>(storageKey: string, initial: T): T {
  try {
    const raw = localStorage.getItem(storageKey);
    if (!raw) return initial;
    const parsed = JSON.parse(raw) as T;
    if (
      parsed &&
      typeof parsed === "object" &&
      !Array.isArray(parsed) &&
      initial &&
      typeof initial === "object" &&
      !Array.isArray(initial)
    ) {
      return { ...initial, ...parsed };
    }
    return parsed;
  } catch {
    return initial;
  }
}

function save<T>(storageKey: string, value: T) {
  try {
    localStorage.setItem(storageKey, JSON.stringify(value));
  } catch {
    /* 存储满/被禁用时保留内存草稿 */
  }
}

export function useAudioDraft<T>(key: string, initial: T) {
  const storageKey = `${PREFIX}${key}`;
  const [value, setValue] = useState<T>(() => load(storageKey, initial));
  const latest = useRef(value);
  latest.current = value;

  useEffect(() => {
    const timer = window.setTimeout(() => save(storageKey, value), 200);
    return () => window.clearTimeout(timer);
  }, [storageKey, value]);

  useEffect(() => {
    const flush = () => save(storageKey, latest.current);
    window.addEventListener("beforeunload", flush);
    return () => {
      window.removeEventListener("beforeunload", flush);
      flush();
    };
  }, [storageKey]);

  const clear = useCallback(() => {
    try {
      localStorage.removeItem(storageKey);
    } catch {
      /* ignore */
    }
    setValue(initial);
  }, [initial, storageKey]);

  return [value, setValue as Dispatch<SetStateAction<T>>, clear] as const;
}
