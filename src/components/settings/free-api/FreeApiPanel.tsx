import { useEffect, useMemo, useState } from "react";
import { ChevronRight, Gift } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { api } from "@/lib/api";
import { pinKey } from "@/lib/free-api";
import { errorText, notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import type {
  FreeCatalog,
  FreeModel,
  FreePin,
  ProviderTestResult,
} from "@/types";
import { FreeApiCatalog } from "./FreeApiCatalog";

export function FreeApiEntry({ onClick }: { onClick: () => void }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="mt-2 flex w-full items-center gap-3 rounded-lg border border-border bg-card p-5 text-left transition-colors duration-[180ms] hover:bg-rowhover"
    >
      <span className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-muted/60">
        <Gift className="size-4" strokeWidth={1.6} />
      </span>
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-1.5 text-[13.5px] font-medium">
          免费API
          <Badge variant="secondary" className="px-1.5 py-0 text-[9px]">
            内置
          </Badge>
        </span>
        <span className="mt-0.5 block text-[12px] leading-relaxed text-muted-foreground">
          无需 API Key，选择公开免费模型加入模型选择器。
        </span>
      </span>
      <ChevronRight className="size-4 shrink-0 text-muted-foreground" />
    </button>
  );
}

export function FreeApiPanel({ onBack }: { onBack: () => void }) {
  const [catalog, setCatalog] = useState<FreeCatalog | null>(null);
  const [pins, setPins] = useState<FreePin[]>([]);
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [testingKey, setTestingKey] = useState<string | null>(null);
  const [testResults, setTestResults] = useState<Record<string, ProviderTestResult>>({});

  const pinned = useMemo(
    () => new Set(pins.map((pin) => pinKey(pin.source, pin.model))),
    [pins],
  );

  const loadCatalog = async (refresh: boolean) => {
    if (refresh) setRefreshing(true);
    else setLoading(true);
    setError(null);
    try {
      setCatalog(await api.freeModelsCatalog(refresh));
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setLoading(false);
      setRefreshing(false);
    }
  };

  useEffect(() => {
    void loadCatalog(false);
    void api
      .freeModelsPins()
      .then(setPins)
      .catch((reason) => notify.error("读取免费API模型失败", errorText(reason)));
  }, []);

  const togglePin = async (model: FreeModel) => {
    const key = pinKey(model.source, model.id);
    const isPinned = pinned.has(key);
    setBusyKey(key);
    try {
      setPins(await api.freeModelsSetPin(model.source, model.id, !isPinned));
      await useConfigStore
        .getState()
        .load()
        .catch(() => undefined);
      notify.success(
        isPinned ? `已从模型选择器移除「${model.name}」` : `已加入「${model.name}」`,
      );
    } catch (reason) {
      notify.error("更新模型选择失败", reason);
    } finally {
      setBusyKey(null);
    }
  };

  const testModel = async (model: FreeModel) => {
    const key = pinKey(model.source, model.id);
    setTestingKey(key);
    try {
      const result = await api.freeModelsTest(model.source, model.id);
      setTestResults((current) => ({ ...current, [key]: result }));
      if (!result.ok) notify.warning("模型测试未通过", result.message);
    } catch (reason) {
      const message = errorText(reason);
      setTestResults((current) => ({
        ...current,
        [key]: { ok: false, message, latencyMs: 0 },
      }));
      notify.error("模型测试失败", message);
    } finally {
      setTestingKey(null);
    }
  };

  return (
    <FreeApiCatalog
      catalog={catalog}
      loading={loading}
      refreshing={refreshing}
      error={error}
      query={query}
      pinnedCount={pins.length}
      pinned={pinned}
      busyKey={busyKey}
      testingKey={testingKey}
      testResults={testResults}
      onBack={onBack}
      onQueryChange={setQuery}
      onRefresh={() => void loadCatalog(true)}
      onTogglePin={(model) => void togglePin(model)}
      onTest={(model) => void testModel(model)}
    />
  );
}
