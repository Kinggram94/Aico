export interface StartupAnimationConfig {
  avatar: string;
  title: string;
  caption: string;
}

const LEGACY_AVATARS = new Set([
  "/wallpaper/aico-avatar.png",
  "/wallpaper/aico-avatar.webp",
]);

export const STARTUP_ANIMATION_DEFAULTS: StartupAnimationConfig = {
  avatar: "/wallpaper/feiyu.png",
  title: "Aico",
  caption: "AICO INITIALIZE / TYPE-0",
};

const STORAGE_KEY = "aico.startup.animation.v1";
const ENABLED_KEY = "aico.startup.enabled";

export function startupAnimationEnabledHint(): boolean {
  try {
    return localStorage.getItem(ENABLED_KEY) !== "0";
  } catch {
    return true;
  }
}

export function mirrorStartupAnimationEnabled(enabled: boolean): void {
  try {
    localStorage.setItem(ENABLED_KEY, enabled ? "1" : "0");
  } catch {
    /* 忽略 */
  }
}

function text(value: unknown, fallback: string, max: number): string {
  return typeof value === "string" ? value.slice(0, max) : fallback;
}

export function loadStartupAnimationConfig(): StartupAnimationConfig {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return { ...STARTUP_ANIMATION_DEFAULTS };
    const parsed = JSON.parse(raw) as Partial<StartupAnimationConfig>;
    const avatar =
      typeof parsed.avatar === "string" &&
      parsed.avatar &&
      !LEGACY_AVATARS.has(parsed.avatar)
        ? parsed.avatar
        : STARTUP_ANIMATION_DEFAULTS.avatar;
    return {
      avatar,
      title: text(parsed.title, STARTUP_ANIMATION_DEFAULTS.title, 16),
      caption: text(parsed.caption, STARTUP_ANIMATION_DEFAULTS.caption, 48),
    };
  } catch {
    return { ...STARTUP_ANIMATION_DEFAULTS };
  }
}

export function saveStartupAnimationConfig(
  config: StartupAnimationConfig,
): StartupAnimationConfig {
  const next: StartupAnimationConfig = {
    ...config,
    title: config.title.slice(0, 16),
    caption: config.caption.slice(0, 48),
  };
  localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  return next;
}

export function resetStartupAnimationConfig(): StartupAnimationConfig {
  try {
    localStorage.removeItem(STORAGE_KEY);
  } catch {
    /* 忽略 */
  }
  return { ...STARTUP_ANIMATION_DEFAULTS };
}
