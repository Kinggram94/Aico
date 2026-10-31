import { useState } from "react";
import { Loader2, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { formatBytes } from "@/lib/utils";

export function MediaCleanupCard({ onCleaned }: { onCleaned: () => Promise<void> }) {
  const [cleaning, setCleaning] = useState(false);

  const cleanup = async () => {
    setCleaning(true);
    try {
      const report = await api.cleanupUnusedMedia();
      await onCleaned();
      if (report.files + report.thumbnails === 0) {
        notify.success("没有需要清理的未引用文件");
      } else {
        notify.success(
          `已清理 ${report.files} 个附件、${report.thumbnails} 个缩略图`,
          formatBytes(report.bytes),
        );
      }
    } catch (error) {
      notify.error("清理未引用附件失败", error);
    } finally {
      setCleaning(false);
    }
  };

  return (
    <section className="settings-group">
      <h3 className="settings-group-title">维护</h3>
      <div className="settings-card flex items-center justify-between gap-4 p-4">
        <div className="min-w-0">
          <div className="text-[12.5px] font-medium">清理未引用附件</div>
          <p className="mt-1 text-[11px] leading-relaxed text-muted-foreground">
            删除超过 24 小时且未被引用的附件，以及超过 30 天的图库缩略图缓存；不会动当前内容。
          </p>
        </div>
        <Button
          variant="outline"
          size="sm"
          className="shrink-0"
          disabled={cleaning}
          onClick={() => void cleanup()}
        >
          {cleaning ? (
            <Loader2 className="size-3.5 animate-spin" />
          ) : (
            <Trash2 className="size-3.5" />
          )}
          清理
        </Button>
      </div>
    </section>
  );
}
