import { readMigratedStorage } from "@/lib/storage";

export interface WallpaperConfig {
  image: string;
  /** 0-100；0 表示不显示首页背景 */
  opacity: number;
  enabled: boolean;
}

export const DEFAULT_WALLPAPER_CONFIG: WallpaperConfig = {
  image: "/wallpaper/default-wallpaper-home.webp",
  opacity: 100,
  enabled: true,
};

const STORAGE_KEY = "aico.wallpaper.config";
const LEGACY_STARTUP_KEY = "aico.startup.config";
const LEGACY_STARTUP_KEY_AUTEUR = "auteur.startup.config";
const CONFIG_VERSION = 3;
const CHANGE_EVENT = "aico-wallpaper-changed";
const LEGACY_DEFAULT_WALLPAPERS = new Set([
  "/startup/default-wallpaper.png",
  "/wallpaper/default-wallpaper.png",
  "/wallpaper/default-wallpaper.webp",
]);

type StoredWallpaper = Partial<WallpaperConfig> & {
  version?: number;
  wallpaper?: number;
};

function clampOpacity(value: unknown): number {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    return DEFAULT_WALLPAPER_CONFIG.opacity;
  }
  return Math.max(0, Math.min(100, Math.round(value)));
}

function persist(config: WallpaperConfig): void {
  localStorage.setItem(
    STORAGE_KEY,
    JSON.stringify({ ...config, version: CONFIG_VERSION }),
  );
}

function announce(): void {
  window.dispatchEvent(new Event(CHANGE_EVENT));
}

export function loadWallpaperConfig(): WallpaperConfig {
  try {
    let raw = readMigratedStorage(STORAGE_KEY, "auteur.wallpaper.config");
    let migrated = false;
    if (raw === null) {
      raw = readMigratedStorage(LEGACY_STARTUP_KEY, LEGACY_STARTUP_KEY_AUTEUR);
      migrated = raw !== null;
    }
    if (!raw) return { ...DEFAULT_WALLPAPER_CONFIG };

    const parsed = JSON.parse(raw) as StoredWallpaper;
    const source =
      typeof parsed.image === "string" ? parsed.image : "";
    const storedVersion =
      typeof parsed.version === "number" ? parsed.version : 0;
    const legacyDefault =
      !source || LEGACY_DEFAULT_WALLPAPERS.has(source);
    const seedDefault = storedVersion < CONFIG_VERSION && legacyDefault;
    const image = seedDefault ? DEFAULT_WALLPAPER_CONFIG.image : source;
    const rawOpacity = parsed.opacity ?? parsed.wallpaper;
    const next: WallpaperConfig = {
      image,
      opacity: seedDefault
        ? DEFAULT_WALLPAPER_CONFIG.opacity
        : clampOpacity(rawOpacity),
      enabled: seedDefault ? true : parsed.enabled !== false && Boolean(image),
    };

    if (
      migrated ||
      parsed.version !== CONFIG_VERSION ||
      source !== image ||
      parsed.enabled !== next.enabled
    ) {
      persist(next);
      localStorage.removeItem(LEGACY_STARTUP_KEY);
      localStorage.removeItem(LEGACY_STARTUP_KEY_AUTEUR);
    }
    return next;
  } catch {
    return { ...DEFAULT_WALLPAPER_CONFIG };
  }
}

export function saveWallpaperConfig(
  patch: Partial<WallpaperConfig>,
): WallpaperConfig {
  const next: WallpaperConfig = {
    ...loadWallpaperConfig(),
    ...patch,
  };
  next.opacity = clampOpacity(next.opacity);
  next.enabled = next.enabled !== false && Boolean(next.image);
  persist(next);
  announce();
  return next;
}

export function onWallpaperChange(callback: () => void): () => void {
  window.addEventListener(CHANGE_EVENT, callback);
  return () => window.removeEventListener(CHANGE_EVENT, callback);
}
