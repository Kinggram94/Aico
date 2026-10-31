import { Columns2, Download, Loader2, Trash2, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

interface GallerySelectionBarProps {
  count: number;
  allVisibleSelected: boolean;
  busy: "import" | "delete" | null;
  targetLabel: string;
  canCompare: boolean;
  onToggleAll: () => void;
  onClear: () => void;
  onSave: () => void;
  onDelete: () => void;
  onCompare: () => void;
}

export function GallerySelectionBar({
  count,
  allVisibleSelected,
  busy,
  targetLabel,
  canCompare,
  onToggleAll,
  onClear,
  onSave,
  onDelete,
  onCompare,
}: GallerySelectionBarProps) {
  return (
    <div className="mt-2 flex flex-wrap items-center gap-2 rounded-xl border border-border/70 bg-card/60 px-4 py-2.5 shadow-[0_6px_20px_rgba(0,0,0,0.06)] backdrop-blur-xl">
      <span className="text-[11px] text-muted-foreground">
        已选 <span className="font-medium text-foreground">{count}</span> 个
      </span>
      {count === 2 ? (
        <span
          className={cn(
            "text-[10px]",
            canCompare ? "text-muted-foreground" : "text-muted-foreground/60",
          )}
        >
          {canCompare ? "第一张为底图" : "需选择两张图片"}
        </span>
      ) : null}
      <Button
        size="sm"
        variant="ghost"
        className="h-7 px-2 text-[10.5px]"
        onClick={onToggleAll}
      >
        {allVisibleSelected ? "取消全选" : "全选当前"}
      </Button>
      {count > 0 ? (
        <Button
          size="sm"
          variant="ghost"
          className="h-7 px-2 text-[10.5px]"
          onClick={onClear}
        >
          <X className="size-3" /> 清除
        </Button>
      ) : null}
      <Button
        size="sm"
        variant="outline"
        className="h-7 px-2 text-[10.5px]"
        disabled={!canCompare || Boolean(busy)}
        title={
          canCompare
            ? "第一张为底图，向左滑动查看第二张"
            : "需要选中两张图片"
        }
        onClick={onCompare}
      >
        <Columns2 className="size-3.5" /> 对比
      </Button>
      <span className="ml-auto text-[10.5px] text-muted-foreground/70">
        存入至 {targetLabel}
      </span>
      <Button
        size="sm"
        variant="outline"
        disabled={!count || Boolean(busy)}
        onClick={onSave}
      >
        {busy === "import" ? (
          <Loader2 className="size-3.5 animate-spin" />
        ) : (
          <Download className="size-3.5" />
        )}
        存入资产库
      </Button>
      <Button
        size="sm"
        variant="ghost"
        className="text-destructive hover:text-destructive"
        disabled={!count || Boolean(busy)}
        onClick={onDelete}
      >
        {busy === "delete" ? (
          <Loader2 className="size-3.5 animate-spin" />
        ) : (
          <Trash2 className="size-3.5" />
        )}
        删除
      </Button>
    </div>
  );
}
