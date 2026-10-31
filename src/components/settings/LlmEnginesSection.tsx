import { useCallback, useEffect } from "react";
import { Bot, Check, FolderOpen, Plus, Star, Trash2 } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useLlmStore } from "@/stores/llmStore";
import type { LlmEngine } from "@/types";

const TYPE_LABEL: Record<string, string> = {
  llamacpp: "llama.cpp",
  ninfer: "Ninfer",
  ninfer_kvmem: "KVMem",
};

export function LlmEnginesSection() {
  const config = useLlmStore((state) => state.config);
  const save = useCallback(
    (mutate: (draft: import("@/types").LlmConfig) => import("@/types").LlmConfig) =>
      useLlmStore
        .getState()
        .saveConfig(mutate)
        .catch((error) => notify.error("保存失败", error)),
    [],
  );

  useEffect(() => {
    useLlmStore
      .getState()
      .loadConfig()
      .catch((error) => notify.error("读取 LLM 配置失败", error));
  }, []);

  const addEngine = async (path: string) => {
    const name = path.split(/[\\/]/).pop() || "引擎";
    await save((draft) => ({
      ...draft,
      engines: [
        ...draft.engines,
        { id: crypto.randomUUID(), name, path, createdAt: Date.now() } satisfies LlmEngine,
      ],
    }));
    notify.success("引擎已添加", path);
  };

  const addFromDir = async () => {
    try {
      const result = await api.llmPickServerDir();
      if (result.status === "cancelled") return;
      if (result.status === "none") {
        notify.warning("未找到引擎", "目录中没有检测到 server 可执行文件");
        return;
      }
      if (result.status === "multiple") {
        notify.info(
          "发现多个候选",
          `${result.candidates.length} 个可执行文件，请用「选择文件」手动指定`,
        );
        return;
      }
      await addEngine(result.selectedPath ?? "");
    } catch (error) {
      notify.error("添加引擎失败", error);
    }
  };

  const addFromFile = async () => {
    try {
      const path = await api.llmPickServerFile();
      if (path) await addEngine(path);
    } catch (error) {
      notify.error("添加引擎失败", error);
    }
  };

  if (!config) return null;
  const engines = config.engines;

  return (
    <section className="settings-group">
      <div className="flex items-start justify-between gap-4">
        <h3 className="settings-group-title">本地模型配置</h3>
        <div className="flex shrink-0 items-center gap-2">
          <Button variant="outline" size="sm" onClick={() => void addFromDir()}>
            <FolderOpen className="size-3.5" /> 选择目录
          </Button>
          <Button variant="outline" size="sm" onClick={() => void addFromFile()}>
            <Plus className="size-3.5" /> 选择文件
          </Button>
        </div>
      </div>

      {engines.length === 0 ? (
        <p className="rounded-lg border border-dashed border-border px-4 py-6 text-center text-[12px] text-muted-foreground">
          还没有添加引擎。选择 llama-server.exe / ninfer-serve.exe 所在目录即可自动识别。
        </p>
      ) : (
        <div className="settings-card divide-y divide-divider">
          {engines.map((engine) => {
            const active = config.activeEngineId === engine.id;
            return (
              <div
                key={engine.id}
                className="list-row flex min-h-[52px] items-center gap-3 px-5 py-2.5"
              >
                <Bot className="size-4 shrink-0 text-muted-foreground" strokeWidth={1.6} />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="truncate text-[13px] leading-snug">{engine.name}</span>
                    <span className="rounded-[4px] bg-muted px-1.5 py-0.5 text-[9.5px] leading-none text-muted-foreground">
                      {TYPE_LABEL[engine.engineType ?? "llamacpp"] ?? engine.engineType}
                    </span>
                    {active ? (
                      <Badge className="gap-0.5 px-1.5 py-0 text-[9px]">
                        <Star className="size-2.5 fill-current" /> 默认
                      </Badge>
                    ) : null}
                  </div>
                  <p
                    className="mt-0.5 truncate font-mono text-[11px] text-muted-foreground"
                    title={engine.path}
                  >
                    {engine.path}
                  </p>
                </div>
                {!active ? (
                  <button
                    type="button"
                    title="设为默认"
                    onClick={() =>
                      void save((draft) => ({ ...draft, activeEngineId: engine.id }))
                    }
                    className="rounded-md p-1.5 text-muted-foreground transition-colors duration-[180ms] hover:bg-rowactive hover:text-foreground"
                  >
                    <Check className="size-3.5" strokeWidth={1.6} />
                  </button>
                ) : null}
                <button
                  type="button"
                  title="删除"
                  onClick={() =>
                    void save((draft) => ({
                      ...draft,
                      engines: draft.engines.filter((item) => item.id !== engine.id),
                      activeEngineId:
                        draft.activeEngineId === engine.id ? null : draft.activeEngineId,
                    }))
                  }
                  className="rounded-md p-1.5 text-muted-foreground transition-colors duration-[180ms] hover:bg-destructive/10 hover:text-destructive"
                >
                  <Trash2 className="size-3.5" strokeWidth={1.6} />
                </button>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
