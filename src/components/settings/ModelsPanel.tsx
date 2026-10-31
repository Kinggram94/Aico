import { useState, type ReactNode } from "react";
import { Plus } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import { useUIStore } from "@/stores/uiStore";
import type { Provider, ProviderDraft } from "@/types";
import { PanelHeading } from "./SettingRow";
import { LlmEnginesSection } from "./LlmEnginesSection";
import { LocalModelsList } from "./LocalModelsList";
import { ProviderCard } from "./ProviderCard";
import { FreeApiEntry, FreeApiPanel } from "./free-api/FreeApiPanel";

const draftOf = (provider: Provider): ProviderDraft => ({
  id: provider.id,
  name: provider.name,
  kind: provider.kind,
  baseUrl: provider.baseUrl,
  requestFormat: provider.requestFormat,
  model: provider.model,
  apiKey: "",
  contextWindow: provider.contextWindow,
  maxOutputTokens: provider.maxOutputTokens,
  temperature: provider.temperature,
  reasoningEffort: provider.reasoningEffort,
  supportsImages: provider.supportsImages,
  presetId: provider.presetId,
});
export function ModelsPanel() {
  const providers = useConfigStore((state) => state.providers);
  const defaultId = useConfigStore((state) => state.settings.chat.defaultProviderId);
  const openDialog = useUIStore((state) => state.openProviderDialog);
  const setDefault = useConfigStore((state) => state.setDefaultProvider);
  const testProvider = useConfigStore((state) => state.testProvider);
  const deleteProvider = useConfigStore((state) => state.deleteProvider);
  const [testingId, setTestingId] = useState<string | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<Provider | null>(null);
  const [freeApiOpen, setFreeApiOpen] = useState(false);

  const test = async (provider: Provider) => {
    setTestingId(provider.id);
    try {
      const result = await testProvider(draftOf(provider));
      if (result.ok) {
        notify.success(result.message, result.models?.length
          ? `可用模型 ${result.models.length} 个`
          : undefined);
      } else {
        notify.error("连接测试失败", result.message);
      }
    } catch (error) {
      notify.error("连接测试失败", error);
    } finally {
      setTestingId(null);
    }
  };

  const remove = async (provider: Provider) => {
    try {
      await deleteProvider(provider.id);
      notify.success(`已删除「${provider.name}」`);
    } catch (error) {
      notify.error("删除供应商失败", error);
    }
  };

  const editProvider = (provider: Provider) =>
    provider.presetId === "free-api"
      ? setFreeApiOpen(true)
      : openDialog(provider.id);

  const online = providers.filter((item) => item.kind !== "local");
  const local = providers.filter((item) => item.kind === "local");

  const renderGroup = (
    label: string,
    items: Provider[],
    emptyHint?: string,
    extra?: ReactNode,
  ) => {
    return (
      <section className="settings-group">
        <h3 className="settings-group-title">{label}</h3>
        {extra}
        {items.length ? (
          <div className="grid gap-3 xl:grid-cols-2">
            {items.map((provider) => (
              <ProviderCard
                key={provider.id}
                provider={provider}
                isDefault={provider.id === defaultId}
                testing={testingId === provider.id}
                onTest={() => void test(provider)}
                onEdit={() => editProvider(provider)}
                onDelete={() => setDeleteTarget(provider)}
                onDefault={() =>
                  void setDefault(provider.id).catch((error) =>
                    notify.error("设置默认模型失败", error),
                  )
                }
              />
            ))}
          </div>
        ) : (
          <p className="rounded-lg border border-dashed border-border px-4 py-6 text-center text-[12px] text-muted-foreground">
            {emptyHint ?? "暂无条目"}
          </p>
        )}
      </section>
    );
  };

  if (freeApiOpen) {
    return <FreeApiPanel onBack={() => setFreeApiOpen(false)} />;
  }

  return (
    <div className="pb-2">
      <div className="flex items-start justify-between gap-4">
        <PanelHeading
          title="模型"
          description="接入在线 API 或本地模型服务。Aico 直接与你的端点通信，不中转请求。"
        />
        <Button size="sm" className="shrink-0" onClick={() => openDialog(null)}>
          <Plus /> 添加供应商
        </Button>
      </div>

      {renderGroup(
        "在线 API",
        online,
        "还没有配置在线模型。点击右上角「添加供应商」接入 OpenAI 兼容端点。",
        <FreeApiEntry onClick={() => setFreeApiOpen(true)} />,
      )}
      <section className="settings-group">
        <h3 className="settings-group-title">本地模型</h3>
        {local.length ? (
          <div className="mb-3 grid gap-3 xl:grid-cols-2">
            {local.map((provider) => (
              <ProviderCard
                key={provider.id}
                provider={provider}
                isDefault={provider.id === defaultId}
                testing={testingId === provider.id}
                onTest={() => void test(provider)}
                onEdit={() => editProvider(provider)}
                onDelete={() => setDeleteTarget(provider)}
                onDefault={() =>
                  void setDefault(provider.id).catch((error) =>
                    notify.error("设置默认模型失败", error),
                  )
                }
              />
            ))}
          </div>
        ) : null}
        <LocalModelsList />
      </section>

      <LlmEnginesSection />
      <AlertDialog
        open={Boolean(deleteTarget)}
        onOpenChange={(open) => !open && setDeleteTarget(null)}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>删除这个供应商？</AlertDialogTitle>
            <AlertDialogDescription>
              「{deleteTarget?.name}」的配置与本机保存的 API Key 会一并删除。已有对话不会被删除。
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction
              destructive
              onClick={() => {
                if (deleteTarget) void remove(deleteTarget);
                setDeleteTarget(null);
              }}
            >
              删除
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
