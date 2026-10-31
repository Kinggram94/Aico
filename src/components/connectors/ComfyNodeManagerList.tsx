import { Loader2, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import type { ComfyNodeView } from "@/types";

interface ComfyNodeManagerListProps {
  nodes: ComfyNodeView[];
  loading: boolean;
  error: string | null;
  working: boolean;
  rowBusy: string | null;
  updateIds: Set<string>;
  onUpdate: (node: ComfyNodeView) => void;
  onToggle: (node: ComfyNodeView) => void;
  onUninstall: (node: ComfyNodeView) => void;
}

export function ComfyNodeManagerList({
  nodes,
  loading,
  error,
  working,
  rowBusy,
  updateIds,
  onUpdate,
  onToggle,
  onUninstall,
}: ComfyNodeManagerListProps) {
  return (
    <div className="max-h-[46vh] overflow-y-auto rounded-lg border border-border/70">
      {loading ? (
        <div className="flex items-center gap-2 px-3 py-6 text-[11px] text-muted-foreground">
          <Loader2 className="size-3.5 animate-spin" /> 正在读取节点…
        </div>
      ) : error ? (
        <p className="px-3 py-6 text-[11px] text-destructive">{error}</p>
      ) : nodes.length === 0 ? (
        <p className="px-3 py-6 text-center text-[11px] text-muted-foreground">
          还没有自定义节点
        </p>
      ) : (
        nodes.map((node) => (
          <div
            key={node.id}
            className="flex items-center gap-2 border-b border-border/60 px-3 py-2 last:border-0"
          >
            <div className="min-w-0 flex-1">
              <div className="truncate text-[12px]">{node.name}</div>
              <div className="mt-0.5 text-[9.5px] text-muted-foreground">
                {node.enabled ? "已启用" : "已禁用"}
                {node.hasGit ? " · Git" : ""}
              </div>
            </div>
            {rowBusy === node.id ? (
              <Loader2 className="size-3.5 animate-spin text-muted-foreground" />
            ) : null}
            {node.hasGit && updateIds.has(node.id) ? (
              <Button
                variant="ghost"
                size="sm"
                className="h-7 px-2 text-[10.5px]"
                disabled={working}
                onClick={() => onUpdate(node)}
              >
                更新
              </Button>
            ) : null}
            <Button
              variant="ghost"
              size="sm"
              className="h-7 px-2 text-[10.5px]"
              disabled={working}
              onClick={() => onToggle(node)}
            >
              {node.enabled ? "禁用" : "启用"}
            </Button>
            <Button
              variant="ghost"
              size="iconSm"
              className="text-muted-foreground hover:text-destructive"
              title="卸载节点"
              disabled={working}
              onClick={() => onUninstall(node)}
            >
              <Trash2 />
            </Button>
          </div>
        ))
      )}
    </div>
  );
}
