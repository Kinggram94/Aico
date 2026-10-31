import { convertFileSrc } from "@tauri-apps/api/core";

export function assetUrl(path: string | null | undefined) {
  if (!path) return "";
  try {
    return convertFileSrc(path);
  } catch {
    return "";
  }
}
