import { useEffect, useState } from "react";
import { openPath } from "@tauri-apps/plugin-opener";
import { Copy, FolderOpen, RefreshCw, Trash2 } from "lucide-react";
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
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { formatBytes } from "@/lib/utils";
import { useChatStore } from "@/stores/chatStore";
import { useConfigStore } from "@/stores/configStore";
import type { StorageStats } from "@/types";
import { BackupCard } from "./BackupCard";
import { MediaCleanupCard } from "./MediaCleanupCard";
import { BackupRestoreList } from "./BackupRestoreList";
import { PanelHeading } from "./SettingRow";

export function DataPanel() {
  const dataDir = useConfigStore((state) => state.dataDir);
  const [stats, setStats] = useState<StorageStats | null>(null);
  const [loading, setLoading] = useState(false);
  const [clearOpen, setClearOpen] = useState(false);
  const [backupVersion, setBackupVersion] = useState(0);

  const refresh = async () => {
    setLoading(true);
    try {
      setStats(await api.getStorageStats());
      setBackupVersion((value) => value + 1);
    } catch (error) {
      notify.error("读取存储信息失败", error);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void refresh();
  }, []);

  const clearAll = async () => {
    try {
      await api.clearAllData();
      await useChatStore.getState().loadConversations();
      await refresh();
      notify.success("已清空所有对话与附件");
    } catch (error) {
      notify.error("清空数据失败", error);
    }
  };

  return (
    <div className="pb-2">
      <PanelHeading
        title="数据"
        description="会话、附件与 API 配置都保存在本机用户目录，不上传云服务器。"
      />

      <section className="settings-group">
        <h3 className="settings-group-title">存储位置</h3>
        <div className="settings-card p-5">
          <div className="flex items-start justify-between gap-3">
            <p className="min-w-0 flex-1 break-all font-mono text-[11px] leading-relaxed text-muted-foreground">
              {dataDir}
            </p>
            <div className="flex shrink-0 items-center gap-1">
              <Button
                variant="ghost"
                size="iconSm"
                className="size-8 [&_svg]:size-3.5"
                title="复制路径"
                onClick={() =>
                  void navigator.clipboard
                    .writeText(dataDir)
                    .then(() => notify.success("路径已复制"))
                }
              >
                <Copy />
              </Button>
              <Button
                variant="ghost"
                size="iconSm"
                className="size-8 [&_svg]:size-3.5"
                title="打开数据目录"
                onClick={() =>
                  void openPath(dataDir).catch((error) =>
                    notify.error("无法打开目录", error),
                  )
                }
              >
                <FolderOpen />
              </Button>
              <Button
                variant="ghost"
                size="iconSm"
                className="size-8 [&_svg]:size-3.5"
                title="刷新"
                disabled={loading}
                onClick={() => void refresh()}
              >
                <RefreshCw className={loading ? "animate-spin" : ""} />
              </Button>
            </div>
          </div>
          <div className="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-4">
            {[
              ["对话", stats?.conversationCount ?? "—"],
              ["消息", stats?.messageCount ?? "—"],
              ["数据库", stats ? formatBytes(stats.dbBytes) : "—"],
              ["附件", stats ? formatBytes(stats.attachmentBytes) : "—"],
              ["资产", stats ? formatBytes(stats.assetBytes) : "—"],
              ["音坊", stats ? formatBytes(stats.audioBytes) : "—"],
              ["缓存", stats ? formatBytes(stats.cacheBytes) : "—"],
              ["备份", stats ? formatBytes(stats.backupBytes) : "—"],
            ].map(([label, value]) => (
              <div
                key={label}
                className="flex h-[58px] flex-col justify-center rounded-lg border border-border bg-muted/40 px-3"
              >
                <div className="text-[11px] leading-none text-muted-foreground">{label}</div>
                <div className="mt-1.5 font-mono text-[12px] leading-none">{value}</div>
              </div>
            ))}
          </div>
        </div>
      </section>

      <MediaCleanupCard onCleaned={refresh} />

      <section className="settings-group">
        <h3 className="settings-group-title">本地备份</h3>
        <BackupCard stats={stats} onChanged={refresh} />
        <BackupRestoreList version={backupVersion} />
      </section>

      <section className="settings-group">
        <h3 className="settings-group-title">危险操作</h3>
        <button
          type="button"
          onClick={() => setClearOpen(true)}
          className="flex w-full items-start gap-3 rounded-lg border border-dangerborder bg-dangersoft p-4 text-left transition-colors duration-[180ms] hover:border-destructive/30 hover:bg-destructive/8"
        >
          <Trash2 className="mt-0.5 size-4 text-destructive" strokeWidth={1.6} />
          <span>
            <span className="block text-[13.5px] font-medium text-destructive">清空所有对话</span>
            <span className="mt-1 block text-[12px] leading-relaxed text-muted-foreground">
              删除本机的会话、消息与附件，保留 API 配置。
            </span>
          </span>
        </button>
      </section>

      <p className="mt-6 text-[11px] leading-relaxed text-muted-foreground">
        配置文件为 <code className="rounded-[4px] bg-muted px-1 py-0.5">config.json</code>，
        数据库为 <code className="rounded-[4px] bg-muted px-1 py-0.5">chat.db</code>。
        API Key 使用 Windows DPAPI 加密，仅当前 Windows 用户可解密。
      </p>

      <AlertDialog open={clearOpen} onOpenChange={setClearOpen}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>清空所有对话与附件？</AlertDialogTitle>
            <AlertDialogDescription>
              这会删除全部会话、消息和附件文件，且无法撤销。API 供应商、Agent 与提示词会保留。
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction destructive onClick={() => void clearAll()}>
              确认清空
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
