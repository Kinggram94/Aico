import { useEffect, useState } from "react";
import { api } from "@/lib/api";
import { errorText, notify } from "@/lib/toast";

export function useComfyNodeUpdates(open: boolean) {
  const [updateIds, setUpdateIds] = useState<Set<string>>(() => new Set());
  const [checking, setChecking] = useState(false);

  useEffect(() => {
    if (!open) return;
    setUpdateIds(new Set());
    setChecking(false);
  }, [open]);

  const check = async () => {
    setChecking(true);
    try {
      const results = await api.comfyNodesCheckUpdates();
      const available = results.filter((item) => item.hasUpdate);
      const failed = results.filter((item) => item.error);
      setUpdateIds(new Set(available.map((item) => item.id)));
      if (failed.length > 0) {
        notify.error(
          `${failed.length} 个节点检测失败`,
          failed
            .slice(0, 3)
            .map((item) => `${item.id}：${item.error}`)
            .join("\n"),
        );
      }
      if (available.length > 0) {
        notify.success(`发现 ${available.length} 个节点有更新`);
      } else if (failed.length === 0) {
        notify.success("所有节点已是最新");
      }
    } catch (error) {
      notify.error("检测更新失败", errorText(error));
    } finally {
      setChecking(false);
    }
  };

  const clear = (id: string) => {
    setUpdateIds((current) => {
      if (!current.has(id)) return current;
      const next = new Set(current);
      next.delete(id);
      return next;
    });
  };

  return { updateIds, checking, check, clear };
}
