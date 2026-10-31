import { useState } from "react";
import { openPath } from "@tauri-apps/plugin-opener";
import { FolderOpen, Loader2, Save } from "lucide-react";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { formatRelativeTime } from "@/lib/utils";
import type { StorageStats } from "@/types";

interface BackupCardProps {
  stats: StorageStats | null;
  onChanged: () => Promise<void> | void;
}

export function BackupCard({ stats, onChanged }: BackupCardProps) {
  const [busy, setBusy] = useState(false);

  const backupNow = async () => {
    setBusy(true);
    try {
      const info = await api.createBackup();
      await onChanged();
      notify.success("备份完成", info.name);
    } catch (error) {
      notify.error("备份失败", error);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="settings-card p-5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <div className="text-[12px] leading-relaxed text-muted-foreground">
            每天自动备份设置、会话与技能，保留 7 份；不含附件。
          </div>
        </div>
        <div className="flex items-center gap-1.5">
          <Button
            variant="outline"
            size="sm"
            disabled={busy}
            onClick={() => void backupNow()}
          >
            {busy ? <Loader2 className="animate-spin" /> : <Save />}
            立即备份
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={!stats?.backupDir}
            onClick={() =>
              void openPath(stats?.backupDir ?? "").catch((error) =>
                notify.error("无法打开备份目录", error),
              )
            }
          >
            <FolderOpen /> 目录
          </Button>
        </div>
      </div>
      <div className="mt-2.5 text-[11px] text-muted-foreground">
        {stats?.lastBackupAt
          ? `最近一次：${formatRelativeTime(stats.lastBackupAt)} · 共 ${stats.backupCount} 份`
          : "还没有备份"}
      </div>
    </div>
  );
}
