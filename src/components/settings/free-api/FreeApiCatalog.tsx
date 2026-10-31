import { useMemo } from "react";
import { ArrowLeft, Loader2, RefreshCw, Search } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { pinKey } from "@/lib/free-api";
import type {
  FreeCatalog,
  FreeModel,
  ProviderTestResult,
} from "@/types";
import { FreeApiModelRow } from "./FreeApiModelRow";

interface FreeApiCatalogProps {
  catalog: FreeCatalog | null;
  loading: boolean;
  refreshing: boolean;
  error: string | null;
  query: string;
  pinnedCount: number;
  pinned: Set<string>;
  busyKey: string | null;
  testingKey: string | null;
  testResults: Record<string, ProviderTestResult>;
  onBack: () => void;
  onQueryChange: (value: string) => void;
  onRefresh: () => void;
  onTogglePin: (model: FreeModel) => void;
  onTest: (model: FreeModel) => void;
}

export function FreeApiCatalog({
  catalog,
  loading,
  refreshing,
  error,
  query,
  pinnedCount,
  pinned,
  busyKey,
  testingKey,
  testResults,
  onBack,
  onQueryChange,
  onRefresh,
  onTogglePin,
  onTest,
}: FreeApiCatalogProps) {
  const needle = query.trim().toLowerCase();
  const sources = useMemo(() => {
    if (!catalog) return [];
    return catalog.sources.map((source) => ({
      ...source,
      models: source.models.filter(
        (model) =>
          !needle ||
          `${model.name} ${model.id}`.toLowerCase().includes(needle),
      ),
    }));
  }, [catalog, needle]);
  const totalModels =
    catalog?.sources.reduce((total, source) => total + source.models.length, 0) ?? 0;

  return (
    <>
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <div className="flex items-center gap-1">
            <Button
              variant="ghost"
              size="iconSm"
              className="-ml-1.5"
              title="返回模型"
              onClick={onBack}
            >
              <ArrowLeft />
            </Button>
            <h2 className="text-[15px] font-medium">模型清单</h2>
          </div>
          <p className="mt-1 text-[11px] text-muted-foreground">
            {catalog
              ? `${totalModels} 个可用模型 · 已加入 ${pinnedCount} 个${
                  catalog.stale ? " · 显示上次缓存" : ""
                } · ${new Date(catalog.fetchedAt).toLocaleString()}`
              : "正在读取上游清单…"}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <div className="relative">
            <Search className="absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground" />
            <Input
              value={query}
              onChange={(event) => onQueryChange(event.target.value)}
              placeholder="搜索模型…"
              className="h-8 w-[180px] pl-8 text-xs"
            />
          </div>
          <Button
            variant="outline"
            size="sm"
            disabled={loading || refreshing}
            onClick={onRefresh}
          >
            {refreshing ? <Loader2 className="animate-spin" /> : <RefreshCw />}
            刷新
          </Button>
        </div>
      </div>

      {error ? (
        <p className="mt-3 rounded-lg border border-destructive/25 bg-destructive/5 px-3 py-2 text-[11px] text-destructive">
          {error}
        </p>
      ) : null}

      {loading && !catalog ? (
        <div className="mt-4 flex items-center gap-2 text-[11px] text-muted-foreground">
          <Loader2 className="size-3.5 animate-spin" /> 正在连接 Kilo 与 Pollinations…
        </div>
      ) : null}

      {catalog ? (
        <div className="mt-3 space-y-5">
          {sources.map((source) => (
            <section key={source.id}>
              <div className="flex items-center gap-2">
                <h3 className="text-[12px] font-medium">{source.name}</h3>
                <span className="text-[10px] text-muted-foreground">
                  {source.models.length} 个
                </span>
              </div>
              <p className="mt-1 text-[10.5px] text-muted-foreground/70">
                {source.description}
              </p>
              {source.error ? (
                <p className="mt-2 rounded-lg border border-border/60 bg-muted/25 px-2.5 py-1.5 text-[10.5px] text-muted-foreground">
                  {source.error}
                </p>
              ) : null}
              {source.models.length ? (
                <div className="mt-2 space-y-1.5">
                  {source.models.map((model) => {
                    const key = pinKey(model.source, model.id);
                    return (
                      <FreeApiModelRow
                        key={key}
                        model={model}
                        pinned={pinned.has(key)}
                        busy={busyKey === key}
                        testing={testingKey === key}
                        testResult={testResults[key]}
                        onToggle={() => onTogglePin(model)}
                        onTest={() => onTest(model)}
                      />
                    );
                  })}
                </div>
              ) : !source.error ? (
                <p className="mt-2 text-[10.5px] text-muted-foreground/60">
                  没有匹配的模型
                </p>
              ) : null}
            </section>
          ))}
        </div>
      ) : null}
    </>
  );
}
