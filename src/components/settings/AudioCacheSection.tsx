import { useCallback, useEffect, useState } from "react";
import { Loader2, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { formatBytes } from "@/lib/utils";

interface CacheInfo {
  importsBytes: number;
  importsCount: number;
  outputsBytes: number;
  outputsCount: number;
  voicesBytes: number;
  voicesCount: number;
  logsBytes: number;
  logsCount: number;
}

function draftReferencePaths(): string[] {
  const paths: string[] = [];
  for (let index = 0; index < localStorage.length; index += 1) {
    const key = localStorage.key(index);
    if (!key?.startsWith("aico.audio.draft.v1.")) continue;
    try {
      const value = JSON.parse(localStorage.getItem(key) ?? "");
      const reference = value?.reference?.path;
      const source = value?.source?.path;
      if (typeof reference === "string") paths.push(reference);
      if (typeof source === "string") paths.push(source);
    } catch {
      /* 损坏的草稿不参与保留 */
    }
  }
  return paths;
}

export function AudioCacheSection() {
  const [info, setInfo] = useState<CacheInfo | null>(null);
  const [loading, setLoading] = useState(true);
  const [cleaning, setCleaning] = useState(false);
  const [cleaningLogs, setCleaningLogs] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setInfo(await api.audioCacheInfo());
    } catch {
      /* 读取失败保留上一帧 */
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const clean = async () => {
    setCleaning(true);
    try {
      const result = await api.audioCleanImports(draftReferencePaths());
      notify.success(
        `已清理 ${result.removed} 个参考文件`,
        result.freedBytes > 0 ? `释放 ${formatBytes(result.freedBytes)}` : undefined,
      );
      await load();
    } catch (error) {
      notify.error("清理参考缓存失败", error);
    } finally {
      setCleaning(false);
    }
  };

  const cleanLogs = async () => {
    setCleaningLogs(true);
    try {
      const result = await api.audioCleanLogs();
      notify.success(
        `已清理 ${result.removed} 个引擎日志`,
        result.freedBytes > 0 ? `释放 ${formatBytes(result.freedBytes)}` : undefined,
      );
      await load();
    } catch (error) {
      notify.error("清理引擎日志失败", error);
    } finally {
      setCleaningLogs(false);
    }
  };

  const rows = [
    { label: "参考缓存", bytes: info?.importsBytes ?? 0, count: info?.importsCount ?? 0 },
    { label: "作品", bytes: info?.outputsBytes ?? 0, count: info?.outputsCount ?? 0 },
    { label: "音色", bytes: info?.voicesBytes ?? 0, count: info?.voicesCount ?? 0 },
    { label: "引擎日志", bytes: info?.logsBytes ?? 0, count: info?.logsCount ?? 0 },
  ];

  return (
    <section className="settings-group">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="settings-group-title">存储</h2>
        <div className="flex items-center gap-2">
          <Button
            variant="outline"
            size="sm"
            disabled={loading || cleaningLogs || !info?.logsCount}
            onClick={() => void cleanLogs()}
          >
            {cleaningLogs ? <Loader2 className="animate-spin" /> : <Trash2 />}
            清理日志
          </Button>
          <Button
            variant="outline"
            size="sm"
            disabled={loading || cleaning || !info?.importsCount}
            onClick={() => void clean()}
          >
            {cleaning ? <Loader2 className="animate-spin" /> : <Trash2 />}
            清理未使用参考
          </Button>
        </div>
      </div>
      <div className="settings-card divide-y divide-divider">
        {rows.map((row) => (
          <div key={row.label} className="flex items-center justify-between px-5 py-3">
            <span className="text-[13px]">{row.label}</span>
            <span className="text-[11px] tabular-nums text-muted-foreground">
              {loading && !info ? "…" : `${row.count} 个 · ${formatBytes(row.bytes)}`}
            </span>
          </div>
        ))}
      </div>
      <p className="mt-2 px-1 text-[10.5px] leading-relaxed text-muted-foreground">
        只删除未被当前表单草稿使用的参考音频与引擎日志；作品和音色不会删除。
      </p>
    </section>
  );
}
