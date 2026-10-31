import { useEffect } from "react";
import { Bot } from "lucide-react";
import { useLlmStore } from "@/stores/llmStore";

function fmtSize(bytes: number): string {
  if (!bytes) return "—";
  const gb = bytes / 1024 ** 3;
  return gb >= 1 ? `${gb.toFixed(1)} GB` : `${(bytes / 1024 ** 2).toFixed(0)} MB`;
}

// 设置 → 模型 的「本地模型」区：列表展示侧栏「模型」页导入的模型库。
// 直接读全局 llmStore，模型页增删后此处即时同步。
export function LocalModelsList() {
  const config = useLlmStore((state) => state.config);
  const loadConfig = useLlmStore((state) => state.loadConfig);

  useEffect(() => {
    void loadConfig().catch(() => {});
  }, [loadConfig]);

  const models = config?.models ?? [];
  if (!models.length) {
    return (
      <p className="rounded-lg border border-dashed border-border px-4 py-6 text-center text-[12px] text-muted-foreground">
        还没有本地模型。到侧栏「模型」页导入 .gguf/.ninfer 文件后会出现在这里。
      </p>
    );
  }

  return (
    <div className="settings-card divide-y divide-divider">
      {models.map((model) => (
        <div
          key={model.id}
          className="list-row flex min-h-[52px] items-center gap-3 px-5 py-2.5"
        >
          <div className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-muted/60">
            <Bot className="size-4 text-muted-foreground" strokeWidth={1.6} />
          </div>
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5">
              <span
                className="truncate text-[13px] leading-snug"
                title={model.displayName || model.name}
              >
                {model.displayName || model.name}
              </span>
              {model.parameters ? (
                <span className="rounded-[4px] bg-muted px-1.5 py-0.5 text-[9.5px] leading-none text-muted-foreground">
                  {model.parameters}
                </span>
              ) : null}
              {model.quantization ? (
                <span className="rounded-[4px] bg-muted px-1.5 py-0.5 text-[9.5px] leading-none text-muted-foreground">
                  {model.quantization}
                </span>
              ) : null}
            </div>
            <p
              className="mt-0.5 truncate font-mono text-[11px] leading-snug text-muted-foreground"
              title={model.path}
            >
              {model.path}
            </p>
          </div>
          <span className="shrink-0 font-mono text-[11px] tabular-nums text-muted-foreground">
            {fmtSize(model.sizeBytes)}
          </span>
        </div>
      ))}
    </div>
  );
}
