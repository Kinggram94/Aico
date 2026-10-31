import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useConfigStore } from "@/stores/configStore";
import { writeMigratedStorage } from "@/lib/storage";
import type { AppearanceSettings } from "@/types";

const FONT_FAMILIES: Record<string, string> = {
  sans: '"SF Pro Display", "SF Pro Text", "Inter Variable", Inter, "HarmonyOS Sans SC", "PingFang SC", "MiSans", "Microsoft YaHei UI", system-ui, sans-serif',
  serif: 'Georgia, "Songti SC", SimSun, "Times New Roman", serif',
  rounded: '"Segoe UI Variable Display", "Microsoft YaHei UI", Inter, sans-serif',
};

const appWindow = getCurrentWindow();

type ResolvedTheme = "light" | "dark";

function mediaTheme(): ResolvedTheme {
  return window.matchMedia("(prefers-color-scheme: dark)").matches
    ? "dark"
    : "light";
}

function initialTheme(theme: AppearanceSettings["theme"]): ResolvedTheme {
  if (theme === "system") return mediaTheme();
  return theme === "dark" ? "dark" : "light";
}

function applyTheme(theme: ResolvedTheme) {
  const root = document.documentElement;
  root.dataset.theme = theme;
  root.classList.toggle("dark", theme === "dark");
}

export function useTheme() {
  const appearance = useConfigStore((state) => state.settings.appearance);
  const [resolved, setResolved] = useState<ResolvedTheme>(() =>
    initialTheme(appearance.theme),
  );

  useEffect(() => {
    const root = document.documentElement;
    let disposed = false;

    const apply = (theme: ResolvedTheme) => {
      if (disposed) return;
      setResolved(theme);
      applyTheme(theme);
    };

    const sync = async () => {
      if (appearance.theme === "system") {
        await appWindow.setTheme(null).catch(() => undefined);
        const current = await appWindow.theme().catch(() => null);
        apply(
          current === "light" || current === "dark" ? current : mediaTheme(),
        );
      } else {
        const next: ResolvedTheme = appearance.theme === "dark" ? "dark" : "light";
        await appWindow.setTheme(next).catch(() => undefined);
        apply(next);
      }
    };
    void sync();

    root.dataset.accent = appearance.accent;
    root.dataset.reduceMotion = String(appearance.reduceMotion);
    root.style.setProperty("--chat-font-size", `${appearance.chatFontSize}px`);
    root.style.setProperty(
      "--chat-font-family",
      FONT_FAMILIES[appearance.chatFontFamily] ?? FONT_FAMILIES.sans,
    );
    writeMigratedStorage(
      "aico.appearance",
      "koder.appearance",
      JSON.stringify({ theme: appearance.theme, accent: appearance.accent }),
    );

    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const onMedia = () => {
      if (useConfigStore.getState().settings.appearance.theme === "system") {
        apply(media.matches ? "dark" : "light");
      }
    };
    media.addEventListener("change", onMedia);
    return () => {
      disposed = true;
      media.removeEventListener("change", onMedia);
    };
  }, [appearance]);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void appWindow
      .onThemeChanged(({ payload }) => {
        if (useConfigStore.getState().settings.appearance.theme !== "system") {
          return;
        }
        if (payload === "light" || payload === "dark") {
          setResolved(payload);
          applyTheme(payload);
        }
      })
      .then((callback) => {
        if (disposed) callback();
        else unlisten = callback;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  return resolved;
}
