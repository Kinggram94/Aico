import { notify } from "@/lib/toast";

export function ComfyLogPanel({ logs }: { logs: string[] }) {
  const copyLogs = async () => {
    if (!logs.length) return;
    try {
      await navigator.clipboard.writeText(logs.join("\n"));
      notify.success("日志已复制");
    } catch (error) {
      notify.error("复制日志失败", error);
    }
  };

  return (
    <pre
      title="右键复制全部日志"
      onContextMenu={(event) => {
        event.preventDefault();
        event.stopPropagation();
        void copyLogs();
      }}
      className="mt-3 max-h-44 overflow-auto whitespace-pre-wrap break-all rounded-lg border border-border bg-muted/40 px-3 py-2 font-mono text-[10px] leading-relaxed text-muted-foreground"
    >
      {logs.length ? logs.join("\n") : "暂无日志"}
    </pre>
  );
}
