import { useEffect, useState } from "react";
import { Loader2, RefreshCw, RotateCcw } from "lucide-react";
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
import { formatRelativeTime } from "@/lib/utils";
import type { BackupInfo } from "@/types";

interface BackupRestoreListProps {
  version: number;
}

export function BackupRestoreList({ version }: BackupRestoreListProps) {
  const [items, setItems] = useState<BackupInfo[]>([]);
  const [loading, setLoading] = useState(false);
  const [target, setTarget] = useState<BackupInfo | null>(null);
  const [pending, setPending] = useState(false);

  const load = async () => {
    setLoading(true);
    try {
      setItems(await api.listBackups());
    } catch (error) {
      notify.error("读取备份列表失败", error);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [version]);

  const restore = async () => {
    if (!target || pending) return;
    setPending(true);
    try {
      await api.prepareRestore(target.path);
    } catch (error) {
      setPending(false);
      notify.error("无法准备恢复", error);
      return;
    }
    try {
      await api.restartApp();
    } catch {
      notify.success("恢复已准备", "请手动退出并重新打开 Aico 完成恢复");
      setPending(false);
    }
  };

  return (
    <div className="mt-2 overflow-hidden rounded-lg border border-border">
      <div className="flex items-center justify-between gap-2 border-b border-border bg-muted/30 py-1.5 pl-4 pr-2">
        <span className="text-[11px] text-muted-foreground">
          从历史备份恢复（不含附件）
        </span>
        <Button
          variant="ghost"
          size="iconSm"
          className="size-7 [&_svg]:size-3.5"
          title="刷新备份列表"
          disabled={loading}
          onClick={() => void load()}
        >
          <RefreshCw className={loading ? "animate-spin" : ""} />
        </Button>
      </div>
      {items.length === 0 ? (
        <div className="px-4 py-4 text-[11px] text-muted-foreground">
          {loading ? "正在读取备份…" : "暂无可用备份"}
        </div>
      ) : (
        items.map((item) => (
          <div
            key={item.path}
            className="flex items-center justify-between gap-3 border-b border-border/60 py-2 pl-4 pr-3 last:border-b-0"
          >
            <div className="min-w-0">
              <div className="truncate font-mono text-[11.5px] leading-tight">
                {item.name}
              </div>
              <div className="mt-1 text-[11px] leading-none text-muted-foreground">
                {formatRelativeTime(item.createdAt)}
              </div>
            </div>
            <Button
              variant="outline"
              size="sm"
              disabled={pending}
              onClick={() => setTarget(item)}
            >
              <RotateCcw /> 恢复
            </Button>
          </div>
        ))
      )}

      <AlertDialog
        open={!!target}
        onOpenChange={(open) => {
          if (!open && !pending) setTarget(null);
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>恢复此备份？</AlertDialogTitle>
            <AlertDialogDescription>
              将用「{target?.name}」覆盖当前的设置、会话、技能与窗口状态，附件不在备份内。
              恢复前会自动保存一份当前数据快照，应用随后自动重启并完成恢复。
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel disabled={pending}>取消</AlertDialogCancel>
            <AlertDialogAction
              destructive
              disabled={pending}
              onClick={() => void restore()}
            >
              {pending ? <Loader2 className="animate-spin" /> : null}
              恢复并重启
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
