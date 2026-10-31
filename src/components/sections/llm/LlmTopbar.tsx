import { useState } from "react";
import {
  BrushCleaning,
  LayoutGrid,
  List,
  ListChecks,
  Plus,
  Power,
  ScrollText,
  Settings2,
  Trash2,
  X,
} from "lucide-react";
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
import { useUIStore } from "@/stores/uiStore";
import { LlmGpuMonitor } from "./LlmGpuMonitor";

export function LlmTopbar({
  viewMode,
  onViewMode,
  batchMode,
  onToggleBatch,
  selectedCount,
  onDeleteSelected,
  busy,
  importing,
  onImport,
  logsOpen,
  onToggleLogs,
}: {
  viewMode: "card" | "list";
  onViewMode: (mode: "card" | "list") => void;
  batchMode: boolean;
  onToggleBatch: () => void;
  selectedCount: number;
  onDeleteSelected: () => void;
  busy: boolean;
  importing: boolean;
  onImport: () => void;
  logsOpen: boolean;
  onToggleLogs: () => void;
}) {
  const iconBtn =
    "flex size-8 items-center justify-center rounded-lg border border-border/70 text-muted-foreground hover:bg-muted/60 hover:text-foreground";
  const [cleaning, setCleaning] = useState(false);
  const [releaseOpen, setReleaseOpen] = useState(false);
  const [releasing, setReleasing] = useState(false);

  const freeMemory = async () => {
    setCleaning(true);
    try {
      notify.success(await api.llmFreeMemory());
    } catch (error) {
      notify.error("清理失败", error);
    } finally {
      setCleaning(false);
    }
  };

  const releaseAll = async () => {
    setReleasing(true);
    try {
      notify.success(await api.releaseAllResources());
      setReleaseOpen(false);
    } catch (error) {
      notify.error("全部释放失败", error);
    } finally {
      setReleasing(false);
    }
  };
  return (
    <div>
      <div className="flex flex-wrap items-center gap-3">
        <LlmGpuMonitor />
        <button
          type="button"
          title="清理显存/共享缓存（卸载 ComfyUI 模型、结束残留进程并整理工作集）"
          disabled={cleaning}
          onClick={() => void freeMemory()}
          className={`${iconBtn} disabled:opacity-40`}
        >
          <BrushCleaning className="size-4" strokeWidth={1.6} />
        </button>
        <button
          type="button"
          title="停止本地模型与音坊并释放显存"
          disabled={releasing}
          onClick={() => setReleaseOpen(true)}
          className={`${iconBtn} disabled:opacity-40`}
        >
          <Power className="size-4" strokeWidth={1.6} />
        </button>
        <button
          type="button"
          title="运行日志"
          onClick={onToggleLogs}
          className={`${iconBtn} ${logsOpen ? "bg-muted/70 text-foreground" : ""}`}
        >
          <ScrollText className="size-4" strokeWidth={1.6} />
        </button>
        <button
          type="button"
          title="模型设置"
          onClick={() => useUIStore.getState().openSettings("models")}
          className={iconBtn}
        >
          <Settings2 className="size-4" strokeWidth={1.6} />
        </button>
        <div className="ml-auto flex items-center gap-1">
          <button
            type="button"
            title="卡片视图"
            onClick={() => onViewMode("card")}
            className={`${iconBtn} ${viewMode === "card" ? "bg-muted/70 text-foreground" : ""}`}
          >
            <LayoutGrid className="size-4" strokeWidth={1.6} />
          </button>
          <button
            type="button"
            title="列表视图"
            onClick={() => onViewMode("list")}
            className={`${iconBtn} ${viewMode === "list" ? "bg-muted/70 text-foreground" : ""}`}
          >
            <List className="size-4" strokeWidth={1.6} />
          </button>
        </div>
        <button
          type="button"
          onClick={onToggleBatch}
          className={`flex h-8 items-center gap-1.5 rounded-lg border px-3 text-[12px] ${
            batchMode
              ? "border-amber-500/50 bg-amber-500/10 text-amber-700 dark:text-amber-400"
              : "border-border/70 text-foreground/80 hover:bg-muted/60"
          }`}
        >
          {batchMode ? (
            <>
              <X className="size-3.5" strokeWidth={1.6} /> 退出批量
            </>
          ) : (
            <>
              <ListChecks className="size-3.5" strokeWidth={1.6} /> 批量管理
            </>
          )}
        </button>
        <button
          type="button"
          disabled={busy || importing}
          onClick={onImport}
          className="flex h-8 items-center gap-1.5 rounded-lg bg-foreground px-3 text-[12px] font-medium text-background hover:opacity-85 disabled:opacity-40"
        >
          <Plus className="size-3.5" strokeWidth={1.8} /> 添加模型
        </button>
      </div>

      {batchMode && selectedCount > 0 ? (
        <div className="mt-3 flex items-center gap-3 rounded-lg border border-amber-500/40 bg-amber-500/5 px-3.5 py-2 text-[12px]">
          已选 {selectedCount} 个模型
          <button
            type="button"
            onClick={onDeleteSelected}
            className="ml-auto flex h-7 items-center gap-1 rounded-md border border-red-500/40 px-2.5 text-[11.5px] text-red-600 hover:bg-red-500/10 dark:text-red-400"
          >
            <Trash2 className="size-3.5" strokeWidth={1.6} /> 删除所选
          </button>
        </div>
      ) : null}
      <AlertDialog open={releaseOpen} onOpenChange={setReleaseOpen}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>停止全部本地引擎并释放显存？</AlertDialogTitle>
            <AlertDialogDescription>
              会停止本地聊天模型和音坊，并卸载 ComfyUI 模型；正在运行的生成任务会中断。
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel disabled={releasing}>取消</AlertDialogCancel>
            <AlertDialogAction
              disabled={releasing}
              onClick={() => void releaseAll()}
            >
              {releasing ? "释放中…" : "全部释放"}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
