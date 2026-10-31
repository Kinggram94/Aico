import { useEffect, useMemo, useState } from "react";
import { RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { errorText, notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import type { LocalWorkflow } from "@/types";

const DEFAULT_ROLES = [
  {
    key: "defaultImageWorkflow",
    kind: "image",
    label: "文生图",
    hint: "用户只说“生成一张图”时优先使用",
  },
  {
    key: "defaultVideoWorkflow",
    kind: "video",
    label: "视频",
    hint: "生成视频、动画时优先使用",
  },
  {
    key: "defaultUpscaleWorkflow",
    kind: "upscale",
    label: "放大 / 修复",
    hint: "用户说“放大这张 / 修复这张”时使用",
  },
  {
    key: "defaultEditWorkflow",
    kind: "edit",
    label: "改图 / 编辑",
    hint: "换装、重绘、局部编辑时使用",
  },
] as const;

type DefaultKey = (typeof DEFAULT_ROLES)[number]["key"];

const KIND_LABELS: Record<string, string> = {
  image: "文生图",
  video: "视频",
  upscale: "放大",
  edit: "编辑",
  tool: "工具",
  asset: "资产",
};

export function WorkflowDefaultsSection() {
  const comfy = useConfigStore((state) => state.settings.comfyui);
  const update = useConfigStore((state) => state.updateSettings);
  const flush = useConfigStore((state) => state.flushSettings);
  const [workflows, setWorkflows] = useState<LocalWorkflow[]>([]);
  const [loading, setLoading] = useState(true);

  const load = async () => {
    setLoading(true);
    try {
      setWorkflows(await api.listLocalWorkflows());
    } catch (error) {
      notify.error("扫描本地工作流失败", errorText(error));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
  }, []);

  const runnable = useMemo(
    () => workflows.filter((workflow) => workflow.runnable),
    [workflows],
  );

  const optionsFor = (kind: string, current: string) => {
    const items = runnable.filter((workflow) => workflow.kind === kind);
    const exists = items.some((workflow) => workflow.filename === current);
    return { items, missing: Boolean(current) && !exists };
  };

  const setDefault = async (key: DefaultKey, value: string) => {
    update({ comfyui: { [key]: value } });
    await flush();
  };


  return (
    <section className="settings-group">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h3 className="settings-group-title mb-0">默认工作流</h3>
        <Button
          variant="ghost"
          size="sm"
          className="h-8 px-2.5 text-xs [&_svg]:size-3.5"
          disabled={loading}
          onClick={() => void load()}
        >
          <RefreshCw className={loading ? "animate-spin" : ""} />
          重新扫描
        </Button>
      </div>

      <div className="settings-card mt-2 p-5">
        <p className="text-[12px] leading-relaxed text-muted-foreground">
          Agent 没点名工作流时按这里选择；留空则按提示词自动匹配。放大/修复会优先用「放大 / 修复」这一项。
        </p>

        <div className="mt-4 grid gap-x-4 gap-y-4 sm:grid-cols-2">
          {DEFAULT_ROLES.map((role) => {
            const current = comfy[role.key] ?? "";
            const { items, missing } = optionsFor(role.kind, current);
            return (
              <label key={role.key} className="block">
                <span className="flex items-baseline justify-between gap-2">
                  <span className="text-[12.5px] font-medium">{role.label}</span>
                  <span className="text-[10.5px] text-muted-foreground">
                    {items.length} 个可运行
                  </span>
                </span>
                <select
                  value={current}
                  onChange={(event) => void setDefault(role.key, event.target.value)}
                  className="settings-select mt-1.5 w-full text-[12px]"
                >
                  <option value="">自动匹配（按提示词）</option>
                  {missing ? (
                    <option value={current}>{current}（未扫描到或不可运行）</option>
                  ) : null}
                  {items.map((workflow) => (
                    <option key={workflow.filename} value={workflow.filename}>
                      {workflow.name} · {KIND_LABELS[workflow.kind] ?? workflow.kind}
                    </option>
                  ))}
                </select>
                <span className="mt-1.5 block text-[11px] leading-relaxed text-muted-foreground">
                  {role.hint}
                </span>
              </label>
            );
          })}
        </div>

        {!loading && workflows.length === 0 ? (
          <p className="mt-4 rounded-lg border border-dashed border-border px-3 py-2.5 text-[11px] text-muted-foreground">
            没有扫描到本地工作流。请先在「画布」选择 ComfyUI 便携包路径，并确认
            user/default/workflows 里有工作流 JSON。
          </p>
        ) : null}
      </div>
    </section>
  );
}
