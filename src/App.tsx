import { lazy, Suspense, useEffect, useState } from "react";
import { ErrorBoundary } from "react-error-boundary";
import { Button } from "@/components/ui/button";
import { Toaster } from "@/components/ui/sonner";
import { Lightbox } from "@/components/chat/Lightbox";
import { ReplySpeechHost } from "@/components/chat/ReplySpeechHost";
import { ImageContinueHost } from "@/components/image/ImageContinueHost";
import { SearchDialog } from "@/components/search/SearchDialog";
import { AppSidebar } from "@/components/shell/AppSidebar";
import { MainView } from "@/components/shell/MainView";
import { ResizeHandles } from "@/components/titlebar/ResizeHandles";
import { TooltipProvider } from "@/components/ui/tooltip";
import { useBootstrap } from "@/hooks/useBootstrap";
import { useHotkeys } from "@/hooks/useHotkeys";
import { useTheme } from "@/hooks/useTheme";
import { useChatStore } from "@/stores/chatStore";
import { useUIStore } from "@/stores/uiStore";
import { useConfigStore } from "@/stores/configStore";
import { useCanvasChromeStore } from "@/stores/canvasChromeStore";
import { useAudioChromeStore } from "@/stores/audioChromeStore";
import { startupAnimationEnabledHint } from "@/startup/animation-config";
import { StartupAnimation } from "@/startup/StartupAnimation";
import {
  loadWallpaperConfig,
  onWallpaperChange,
} from "@/wallpaper/wallpaper-config";

const SettingsDialog = lazy(() =>
  import("@/components/settings/SettingsDialog").then((module) => ({
    default: module.SettingsDialog,
  })),
);
const OnboardingDialog = lazy(() =>
  import("@/components/onboarding/OnboardingDialog").then((module) => ({
    default: module.OnboardingDialog,
  })),
);

function CrashFallback({ resetErrorBoundary }: { resetErrorBoundary: () => void }) {
  return (
    <div className="flex h-full flex-col items-center justify-center gap-4 bg-background p-8 text-center">
      <img src="/aico-mark.png" alt="" className="size-14 rounded-2xl opacity-80" />
      <div>
        <h1 className="text-lg font-semibold">界面遇到了问题</h1>
        <p className="mt-1 max-w-md text-sm text-muted-foreground">
          数据仍保存在本地。可以重试渲染，或重启应用；如果问题持续出现，请查看 README 中的数据目录说明。
        </p>
      </div>
      <Button onClick={resetErrorBoundary}>重试</Button>
    </div>
  );
}

function BootError({ message, onRetry }: { message: string; onRetry: () => void }) {
  return (
    <div className="absolute inset-0 z-[90] flex items-center justify-center bg-background/80 p-6 backdrop-blur-sm">
      <div className="w-full max-w-md rounded-xl border border-border bg-card p-6 shadow-lift">
        <h2 className="text-base font-semibold">启动失败</h2>
        <p className="mt-2 whitespace-pre-wrap break-words text-sm text-muted-foreground">
          {message}
        </p>
        <Button className="mt-4" onClick={onRetry}>
          重试
        </Button>
      </div>
    </div>
  );
}

export default function App() {
  const resolvedTheme = useTheme();
  const { error, retry } = useBootstrap();
  const settingsOpen = useUIStore((state) => state.settingsOpen);
  const onboardingOpen = useUIStore((state) => state.onboardingOpen);
  const sidebarCollapsed = useUIStore((state) => state.sidebarCollapsed);
  const view = useUIStore((state) => state.view);
  const currentId = useChatStore((state) => state.currentId);
  const messageCount = useChatStore((state) =>
    state.currentId ? (state.messages[state.currentId]?.length ?? 0) : 0,
  );
  const appearance = useConfigStore((state) => state.settings.appearance);
  const configLoaded = useConfigStore((state) => state.loaded);
  const canvasRunning = useCanvasChromeStore((state) => state.running);
  const audioState = useAudioChromeStore((state) => state.state);
  const [startupHintEnabled] = useState(startupAnimationEnabledHint);
  const [wallpaper, setWallpaper] = useState(loadWallpaperConfig);
  const [introDone, setIntroDone] = useState(false);
  const chatVisible = view === "chat" && Boolean(currentId) && messageCount > 0;
  const homeVisible = view === "chat" && !chatVisible;
  const workspaceIdle =
    (view === "connectors" && !canvasRunning) ||
    (view === "audio" && audioState !== "running") ||
    view === "llm";
  const showWallpaper =
    wallpaper.enabled &&
    wallpaper.opacity > 0 &&
    Boolean(wallpaper.image) &&
    (!appearance.wallpaperHomeOnly || homeVisible || workspaceIdle);
  useEffect(
    () => onWallpaperChange(() => setWallpaper(loadWallpaperConfig())),
    [],
  );
  const startupEnabled = configLoaded
    ? appearance.startupAnimation
    : startupHintEnabled;
  useEffect(() => {
    if (configLoaded && !appearance.startupAnimation) setIntroDone(true);
  }, [appearance.startupAnimation, configLoaded]);
  const showIntro = !error && startupEnabled && !introDone;
  useHotkeys();

  useEffect(() => {
    const suppress = (event: MouseEvent) => event.preventDefault();
    document.addEventListener("contextmenu", suppress);
    return () => document.removeEventListener("contextmenu", suppress);
  }, []);

  return (
    <ErrorBoundary FallbackComponent={CrashFallback}>
      <TooltipProvider delayDuration={350}>
        <div className="app-bg relative h-full w-full overflow-hidden text-foreground">
          <div className="relative flex h-full w-full overflow-hidden border border-border/60 bg-background rounded-[10px]">
            {showWallpaper ? (
              <div
                className="home-wallpaper"
                style={{
                  backgroundImage: `url(${wallpaper.image})`,
                  opacity: wallpaper.opacity / 100,
                }}
              />
            ) : null}
            <div className="relative z-10 flex h-full w-full overflow-hidden">
              {sidebarCollapsed ? null : <AppSidebar />}
              <MainView />
            </div>
            <ReplySpeechHost />
          </div>
          <ResizeHandles />
          <Suspense fallback={null}>
            {settingsOpen ? <SettingsDialog /> : null}
            {onboardingOpen ? <OnboardingDialog /> : null}
          </Suspense>
          <SearchDialog />
          <Lightbox />
          <ImageContinueHost />
          <Toaster
            theme={resolvedTheme === "dark" ? "dark" : "light"}
            position={view === "audio" ? "bottom-right" : "top-center"}
          />
          {error ? <BootError message={error} onRetry={() => void retry()} /> : null}
          {showIntro ? (
            <StartupAnimation
              reduceMotion={appearance.reduceMotion}
              onFinish={() => setIntroDone(true)}
            />
          ) : null}
        </div>
      </TooltipProvider>
    </ErrorBoundary>
  );
}
