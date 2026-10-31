import { useEffect, useState } from "react";
import { AlertTriangle, CheckCircle2, Loader2 } from "lucide-react";
import { api } from "@/lib/api";
import type { WorkflowPreflight as Preflight } from "@/types";

export function WorkflowPreflight({ filename }: { filename: string }) {
  const [report, setReport] = useState<Preflight | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!filename) {
      setReport(null);
      setError(null);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setError(null);
    void api
      .preflightLocalWorkflow(filename)
      .then((value) => {
        if (!cancelled) setReport(value);
      })
      .catch((reason) => {
        if (!cancelled) setError(String(reason));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [filename]);

  if (!filename) return null;
  if (loading) {
    return (
      <div className="mt-2 flex items-center gap-1.5 text-[10px] text-muted-foreground">
        <Loader2 className="size-3 animate-spin" /> 正在预检模型与节点…
      </div>
    );
  }
  if (error) {
    return (
      <div className="mt-2 flex items-start gap-1.5 text-[10px] text-muted-foreground">
        <AlertTriangle className="mt-0.5 size-3 shrink-0" /> 预检失败：{error.slice(0, 120)}
      </div>
    );
  }
  if (!report) return null;
  if (!report.available) {
    return (
      <div className="mt-2 flex items-start gap-1.5 text-[10px] text-muted-foreground">
        <AlertTriangle className="mt-0.5 size-3 shrink-0" />
        {report.warnings[0] ?? "ComfyUI 未运行，已跳过预检"}
      </div>
    );
  }
  const missing = [
    report.missingModels.length ? `缺模型：${report.missingModels.join("、")}` : "",
    report.missingNodes.length ? `缺节点：${report.missingNodes.join("、")}` : "",
  ].filter(Boolean);
  if (missing.length) {
    return (
      <div className="mt-2 flex items-start gap-1.5 text-[10px] leading-relaxed text-amber-600 dark:text-amber-400">
        <AlertTriangle className="mt-0.5 size-3 shrink-0" />
        <span>{missing.join("；")}。仍可提交，但 ComfyUI 可能拒绝。</span>
      </div>
    );
  }
  return (
    <div className="mt-2 flex items-center gap-1.5 text-[10px] text-emerald-600 dark:text-emerald-400">
      <CheckCircle2 className="size-3" /> 预检通过
    </div>
  );
}
