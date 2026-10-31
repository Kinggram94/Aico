import { useEffect, useState } from "react";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import { PROVIDER_PRESETS } from "@/lib/providers";
import { notify } from "@/lib/toast";
import { writeMigratedStorage } from "@/lib/storage";
import { cn } from "@/lib/utils";
import { useConfigStore } from "@/stores/configStore";
import { useUIStore } from "@/stores/uiStore";
import type { ProviderDraft, ProviderPreset, ProviderTestResult } from "@/types";
import { OnboardingBrand } from "./OnboardingBrand";
import { OnboardingConnectStep } from "./OnboardingConnectStep";
import { OnboardingPresetStep } from "./OnboardingPresetStep";

export function OnboardingDialog() {
  const open = useUIStore((state) => state.onboardingOpen);
  const setOpen = useUIStore((state) => state.setOnboardingOpen);
  const providers = useConfigStore((state) => state.providers);
  const upsert = useConfigStore((state) => state.upsertProvider);
  const setDefault = useConfigStore((state) => state.setDefaultProvider);
  const testProvider = useConfigStore((state) => state.testProvider);

  const [step, setStep] = useState<0 | 1>(0);
  const [preset, setPreset] = useState<ProviderPreset | null>(null);
  const [draft, setDraft] = useState<ProviderDraft | null>(null);
  const [testing, setTesting] = useState(false);
  const [saving, setSaving] = useState(false);
  const [testResult, setTestResult] = useState<ProviderTestResult | null>(null);

  useEffect(() => {
    if (!open) return;
    setStep(0);
    setTestResult(null);
    if (!preset && PROVIDER_PRESETS[0]) {
      const first = PROVIDER_PRESETS[0];
      setPreset(first);
      setDraft({
        name: first.name,
        kind: first.kind,
        baseUrl: first.baseUrl,
        requestFormat: first.requestFormat,
        model: first.model,
        apiKey: "",
        contextWindow: null,
        maxOutputTokens: null,
        temperature: null,
        reasoningEffort: "auto",
        supportsImages: null,
        presetId: first.id,
      });
    }
  }, [open, preset]);

  useEffect(() => {
    if (providers.length && open) setOpen(false);
  }, [providers.length, open, setOpen]);

  const choose = (value: ProviderPreset) => {
    setPreset(value);
    setDraft({
      name: value.name,
      kind: value.kind,
      baseUrl: value.baseUrl,
      requestFormat: value.requestFormat,
      model: value.model,
      apiKey: "",
      contextWindow: null,
      maxOutputTokens: null,
      temperature: null,
      reasoningEffort: "auto",
      supportsImages: null,
      presetId: value.id,
    });
  };

  const patch = (value: Partial<ProviderDraft>) =>
    setDraft((current) => (current ? { ...current, ...value } : current));

  const test = async () => {
    if (!draft) return;
    setTesting(true);
    try {
      setTestResult(await testProvider(draft));
    } catch (error) {
      setTestResult({ ok: false, message: String(error), latencyMs: 0 });
    } finally {
      setTesting(false);
    }
  };

  const save = async () => {
    if (!draft) return;
    if (!draft.baseUrl.trim() || !draft.model.trim()) {
      notify.warning("请填写 API URL 与模型名");
      return;
    }
    if (preset?.keyRequired && !draft.apiKey?.trim()) {
      notify.warning("请填写 API Key");
      return;
    }
    setSaving(true);
    try {
      const saved = await upsert({
        ...draft,
        name: draft.name || preset?.name || "我的模型",
      });
      await setDefault(saved.id);
      writeMigratedStorage(
        "aico.onboarding.dismissed",
        "koder.onboarding.dismissed",
        "1",
      );
      notify.success("模型已添加，开始聊天吧");
      setOpen(false);
    } catch (error) {
      notify.error("保存失败", error);
    } finally {
      setSaving(false);
    }
  };

  const skip = () => {
    writeMigratedStorage(
        "aico.onboarding.dismissed",
        "koder.onboarding.dismissed",
        "1",
      );
    setOpen(false);
  };

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent
        showClose={false}
        className="grid max-h-[88vh] w-[min(900px,calc(100vw-2rem))] max-w-none grid-cols-1 gap-0 overflow-hidden p-0 md:grid-cols-[300px_1fr]"
      >
        <DialogTitle className="sr-only">欢迎使用 Aico</DialogTitle>
        <DialogDescription className="sr-only">
          添加一个模型供应商开始使用
        </DialogDescription>
        <OnboardingBrand />
        <div className="flex min-h-0 flex-col overflow-y-auto p-6 sm:p-8">
          <div className="mb-5 flex items-center justify-between">
            <div>
              <h3 className="text-base font-semibold">
                {step === 0 ? "选择模型供应商" : "填入连接信息"}
              </h3>
              <p className="mt-1 text-[11.5px] text-muted-foreground">
                {step === 0
                  ? "选一个模板，大多数服务只需要再填 API Key。"
                  : "模型请求会从你的电脑直接发往该端点。"}
              </p>
            </div>
            <div className="hidden items-center gap-1.5 sm:flex">
              {[0, 1].map((item) => (
                <span
                  key={item}
                  className={cn(
                    "h-1 rounded-full transition-all",
                    step === item ? "w-5 bg-accent" : "w-1.5 bg-muted-foreground/25",
                  )}
                />
              ))}
            </div>
          </div>

          {step === 0 ? (
            <OnboardingPresetStep
              preset={preset}
              onSelect={choose}
              onSkip={skip}
              onContinue={() => setStep(1)}
            />
          ) : (
            <OnboardingConnectStep
              preset={preset}
              draft={draft}
              testResult={testResult}
              testing={testing}
              saving={saving}
              onChange={patch}
              onTest={() => void test()}
              onSave={() => void save()}
              onBack={() => setStep(0)}
            />
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
