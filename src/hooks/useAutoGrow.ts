import { useLayoutEffect, type RefObject } from "react";

export function useAutoGrow(
  ref: RefObject<HTMLTextAreaElement>,
  value: string,
  maxHeight = 220,
) {
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) return;
    element.style.height = "auto";
    const next = Math.min(element.scrollHeight, maxHeight);
    element.style.height = `${Math.max(next, 24)}px`;
    element.style.overflowY = element.scrollHeight > maxHeight ? "auto" : "hidden";
  }, [ref, value, maxHeight]);
}
