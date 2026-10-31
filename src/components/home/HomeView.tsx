import { Composer } from "@/components/composer/Composer";
import { useConfigStore } from "@/stores/configStore";
import { useUIStore } from "@/stores/uiStore";

export function HomeView() {
  const providers = useConfigStore((state) => state.providers);
  const setOnboardingOpen = useUIStore((state) => state.setOnboardingOpen);

  return (
    <div className="flex min-h-0 flex-1 items-center justify-center overflow-y-auto px-6 py-10">
      <div className="w-full max-w-[720px]">
        <h1 className="canvas-hero-copy text-center text-[32px] font-medium leading-tight tracking-[-0.02em] text-foreground">
          今天想创作什么？
        </h1>

        <div className="mt-9">
          <Composer home />
        </div>

        {providers.length === 0 ? (
          <div className="mt-4 text-center">
            <button
              type="button"
              onClick={() => setOnboardingOpen(true)}
              className="text-[12px] text-muted-foreground transition-colors duration-[180ms] hover:text-foreground"
            >
              还没有模型 · 添加 API 供应商
            </button>
          </div>
        ) : null}
      </div>
    </div>
  );
}
