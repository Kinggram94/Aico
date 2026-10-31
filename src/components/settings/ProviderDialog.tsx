import { useEffect, useState } from "react";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { isLocalFormat } from "@/lib/providers";
import { notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import { useUIStore } from "@/stores/uiStore";
import type { ProviderDraft, ProviderPreset, ProviderTestResult } from "@/types";
import { EMPTY_PRICING } from "@/types/settings";
import { ProviderDialogFooter } from "./ProviderDialogFooter";
import { ProviderPricingFields } from "./ProviderPricingFields";
import { ProviderTestBanner } from "./ProviderTestBanner";
import { ProviderFields } from "./ProviderFields";
import { ProviderPresetGrid } from "./ProviderPresetGrid";

const BLANK: ProviderDraft = {
  name: "",
  kind: "online",
  baseUrl: "",
  requestFormat: "openai_chat",
  model: "",
  apiKey: "",
  contextWindow: null,
  maxOutputTokens: null,
  temperature: null,
  reasoningEffort: "auto",
  supportsImages: null,
  presetId: null,
  pricing: EMPTY_PRICING,
};

export function ProviderDialog() {
  const open = useUIStore((state) => state.providerDialogOpen);
  const editingId = useUIStore((state) => state.editingProviderId);
  const close = useUIStore((state) => state.closeProviderDialog);
  const providers = useConfigStore((state) => state.providers);
  const settings = useConfigStore((state) => state.settings);
  const upsert = useConfigStore((state) => state.upsertProvider);
  const setDefault = useConfigStore((state) => state.setDefaultProvider);
  const testProvider = useConfigStore((state) => state.testProvider);
  const fetchModels = useConfigStore((state) => state.fetchProviderModels);

  const [draft, setDraft] = useState<ProviderDraft>(BLANK);
  const [models, setModels] = useState<string[]>([]);
  const [fetching, setFetching] = useState(false);
  const [testing, setTesting] = useState(false);
  const [saving, setSaving] = useState(false);
  const [testResult, setTestResult] = useState<ProviderTestResult | null>(null);
  const [makeDefault, setMakeDefault] = useState(true);

  useEffect(() => {
    if (!open) return;
    const existing = providers.find((item) => item.id === editingId);
    if (existing) {
      setDraft({
        id: existing.id,
        name: existing.name,
        kind: existing.kind,
        baseUrl: existing.baseUrl,
        requestFormat: existing.requestFormat,
        model: existing.model,
        apiKey: "",
        contextWindow: existing.contextWindow,
        maxOutputTokens: existing.maxOutputTokens,
        temperature: existing.temperature,
        reasoningEffort: existing.reasoningEffort,
        supportsImages: existing.supportsImages,
        presetId: existing.presetId,
        pricing: existing.pricing ?? EMPTY_PRICING,
      });
      setMakeDefault(settings.chat.defaultProviderId === existing.id);
    } else {
      setDraft({ ...BLANK });
      setMakeDefault(providers.length === 0);
    }
    setModels([]);
    setTestResult(null);
  }, [open, editingId, providers, settings.chat.defaultProviderId]);

  const patch = (value: Partial<ProviderDraft>) =>
    setDraft((current) => ({ ...current, ...value }));

  const applyPreset = (preset: ProviderPreset) => {
    setDraft((current) => ({
      ...current,
      name: preset.name,
      kind: preset.kind,
      baseUrl: preset.baseUrl,
      requestFormat: preset.requestFormat,
      model: preset.model,
      presetId: preset.id,
      supportsImages: isLocalFormat(preset.requestFormat)
        ? null
        : current.supportsImages,
    }));
    setModels([]);
    setTestResult(null);
  };

  const handleFetch = async () => {
    setFetching(true);
    try {
      const list = await fetchModels(draft);
      setModels(list);
      notify.success(`发现 ${list.length} 个模型`);
    } catch (error) {
      notify.error("获取模型列表失败", error);
    } finally {
      setFetching(false);
    }
  };

  const handleTest = async () => {
    setTesting(true);
    setTestResult(null);
    try {
      const result = await testProvider(draft);
      setTestResult(result);
      if (result.models?.length) setModels(result.models);
    } catch (error) {
      setTestResult({
        ok: false,
        message: String(error),
        latencyMs: 0,
      });
    } finally {
      setTesting(false);
    }
  };

  const save = async () => {
    if (!draft.name.trim() || !draft.baseUrl.trim() || !draft.model.trim()) {
      notify.warning("请填写供应商名称、API URL 与模型名");
      return;
    }
    // 中转面板的 /models 列表常混有展示名；真实 ID 校验失败会 400。
    if (
      models.length > 0 &&
      !models.some((item) => item === draft.model.trim()) &&
      models.some((item) => item !== item.toLowerCase())
    ) {
      notify.warning(
        `模型名 ${draft.model.trim()} 不在 API 返回的列表中`,
        "可能选到了面板展示名（如 DeepSeek-V4.1-Flash）；API 通常只认真实 ID（如 deepseek-flash）。建议先点「测试」验证。",
      );
    }
    setSaving(true);
    try {
      const saved = await upsert({ ...draft, apiKey: draft.apiKey ?? "" });
      if (makeDefault) await setDefault(saved.id);
      notify.success(editingId ? "供应商已更新" : "供应商已添加");
      close();
    } catch (error) {
      notify.error("保存供应商失败", error);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={(value) => !value && close()}>
      <DialogContent className="max-h-[88vh] max-w-3xl overflow-y-auto">
        <DialogHeader>
          <DialogTitle>{editingId ? "编辑供应商" : "添加供应商"}</DialogTitle>
          <DialogDescription>API Key 只保存在本机。</DialogDescription>
        </DialogHeader>

        <div>
          <div className="mb-2 text-[11px] font-medium text-muted-foreground">
            供应商模板
          </div>
          <ProviderPresetGrid selectedId={draft.presetId} onSelect={applyPreset} />
        </div>

        <ProviderFields
          draft={draft}
          onChange={patch}
          models={models}
          fetching={fetching}
          onFetchModels={() => void handleFetch()}
        />

        <ProviderPricingFields
          value={draft.pricing ?? EMPTY_PRICING}
          onChange={(pricing) => patch({ pricing })}
        />

        {testResult ? <ProviderTestBanner result={testResult} /> : null}

        <ProviderDialogFooter
          makeDefault={makeDefault}
          onMakeDefault={setMakeDefault}
          testing={testing}
          saving={saving}
          onTest={() => void handleTest()}
          onSave={() => void save()}
          onClose={close}
        />
      </DialogContent>
    </Dialog>
  );
}
