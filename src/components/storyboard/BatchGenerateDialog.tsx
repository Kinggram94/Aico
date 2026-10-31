import { useEffect, useMemo, useRef, useState } from "react";
import {
  Check,
  Clapperboard,
  Image as ImageIcon,
  Loader2,
  MessageSquare,
  Search,
  Square,
  StopCircle,
  X,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { assetUrl } from "@/lib/assets";
import { api } from "@/lib/api";
import { errorText, notify } from "@/lib/toast";
import { useChatStore } from "@/stores/chatStore";
import { useUIStore } from "@/stores/uiStore";
import { cn } from "@/lib/utils";
import { parseStoryboard } from "@/types";
import type {
  Asset,
  Attachment,
  ChatEvent,
  LocalWorkflow,
  StoryboardContent,
  StoryboardShot,
} from "@/types";

const RATIOS = ["1:1", "2:3", "3:2", "3:4", "4:3", "9:16", "16:9", "21:9"];
const MEGAPIXELS = [0.5, 1, 1.5, 2];
const SHOT_TIMEOUT_MS = 15 * 60 * 1000;

type ItemStatus = "queued" | "running" | "done" | "error" | "cancelled";

interface BatchItem {
  status: ItemStatus;
  phase: string;
  attachments: Attachment[];
  error?: string;
}

interface RunOutcome {
  status: "done" | "error" | "cancelled";
  attachments: Attachment[];
  error?: string;
}

interface BatchGenerateDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  asset: Asset;
  shotIds: string[];
  projectId?: string | null;
  onUpdated: (asset: Asset) => void;
  onOpenChat?: () => void;
}

function simpleRatio(value?: string | null) {
  const key = value?.trim().split(/\s+/)[0];
  return key && RATIOS.includes(key) ? key : null;
}

function computeSize(ratioValue: string, megapixels: number, multiple: number) {
  const [w, h] = ratioValue.split(":").map(Number);
  if (!w || !h || !Number.isFinite(megapixels) || megapixels <= 0) return null;
  const snap = Math.max(1, Math.min(128, Number.isFinite(multiple) ? multiple : 8));
  const scale = Math.sqrt((megapixels * 1024 * 1024) / (w * h));
  return {
    width: Math.max(snap, Math.round((w * scale) / snap) * snap),
    height: Math.max(snap, Math.round((h * scale) / snap) * snap),
  };
}

function eligible(workflow: LocalWorkflow) {
  return (
    workflow.runnable &&
    !workflow.requiresMedia &&
    !workflow.runNote?.includes("结构化") &&
    !workflow.runNote?.includes("没有可写提示词")
  );
}

function phaseLabel(event: Extract<ChatEvent, { type: "generation" }>) {
  if (event.phase === "running") {
    return event.elapsedMs
      ? `生成中 · ${(event.elapsedMs / 1000).toFixed(1)}s`
      : "生成中…";
  }
  if (event.phase === "queued") return "排队中…";
  return event.phase || "生成中…";
}

export function BatchGenerateDialog({
  open,
  onOpenChange,
  asset,
  shotIds,
  projectId,
  onUpdated,
  onOpenChat,
}: BatchGenerateDialogProps) {
  const [content, setContent] = useState<StoryboardContent | null>(null);
  const [workflows, setWorkflows] = useState<LocalWorkflow[]>([]);
  const [loading, setLoading] = useState(false);
  const [selectedFilename, setSelectedFilename] = useState("");
  const [query, setQuery] = useState("");
  const [ratio, setRatio] = useState("9:16");
  const [megapixels, setMegapixels] = useState(1);
  const [running, setRunning] = useState(false);
  const [stopping, setStopping] = useState(false);
  const [items, setItems] = useState<Record<string, BatchItem>>({});
  const [conversationId, setConversationId] = useState<string | null>(null);
  const cancelRef = useRef(false);
  const runIdRef = useRef<string | null>(null);

  useEffect(() => {
    if (!open) return;
    const parsed = parseStoryboard(asset);
    setContent(parsed);
    setRatio(simpleRatio(parsed?.aspectRatio) ?? "9:16");
    setMegapixels(1);
    setQuery("");
    setSelectedFilename("");
    setConversationId(null);
    setStopping(false);
    cancelRef.current = false;
    setItems(
      Object.fromEntries(
        (parsed?.shots ?? [])
          .filter((shot) => shotIds.includes(shot.id))
          .map((shot) => [
            shot.id,
            { status: "queued" as const, phase: "等待", attachments: [] },
          ]),
      ),
    );
    let cancelled = false;
    setLoading(true);
    api
      .listLocalWorkflows()
      .then((list) => {
        if (cancelled) return;
        const mode = parsed?.mode ?? "image";
        const usable = list.filter(eligible);
        const preferred = usable.filter((workflow) =>
          mode === "video" ? workflow.kind === "video" : workflow.kind === "image",
        );
        const next = preferred.length ? preferred : usable;
        setWorkflows(next);
        setSelectedFilename(next[0]?.filename ?? "");
      })
      .catch((error) => {
        if (!cancelled) notify.error("加载工作流失败", errorText(error));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
    // 只在本轮打开时初始化；生成过程中资产内容回写不应重置进度。
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  const shots = useMemo(
    () =>
      (content?.shots ?? []).filter((shot) => shotIds.includes(shot.id)),
    [content, shotIds],
  );

  const selectedWorkflow = workflows.find(
    (workflow) => workflow.filename === selectedFilename,
  );
  const supportsResolution = Boolean(selectedWorkflow?.resolutionTargets.length);
  const multiple =
    selectedWorkflow?.resolutionTargets.find((target) => target.kind === "ratio")
      ?.multiple ?? 8;
  const size = supportsResolution ? computeSize(ratio, megapixels, multiple) : null;
  const filteredWorkflows = useMemo(() => {
    const keyword = query.trim().toLowerCase();
    if (!keyword) return workflows;
    return workflows.filter((workflow) =>
      [workflow.name, workflow.filename, ...workflow.models].some((value) =>
        value.toLowerCase().includes(keyword),
      ),
    );
  }, [workflows, query]);

  const finished = Object.values(items).filter((item) =>
    ["done", "error", "cancelled"].includes(item.status),
  ).length;
  const succeeded = Object.values(items).filter(
    (item) => item.status === "done",
  ).length;
  const failed = Object.values(items).filter(
    (item) => item.status === "error",
  ).length;
  const cancelled = Object.values(items).filter(
    (item) => item.status === "cancelled",
  ).length;

  const patchItem = (shotId: string, patch: Partial<BatchItem>) => {
    setItems((value) => {
      const current = value[shotId] ?? {
        status: "queued" as const,
        phase: "",
        attachments: [] as Attachment[],
      };
      return {
        ...value,
        [shotId]: { ...current, ...patch },
      };
    });
  };

  const runShot = (
    conversation: string,
    shot: StoryboardShot,
    workflow: LocalWorkflow,
  ) =>
    new Promise<RunOutcome>((resolve) => {
      let settled = false;
      let artifacts: Attachment[] = [];
      let timer = 0;
      runIdRef.current = null;
      const finish = (outcome: RunOutcome) => {
        if (settled) return;
        settled = true;
        window.clearTimeout(timer);
        resolve(outcome);
      };
      timer = window.setTimeout(() => {
        if (runIdRef.current) void api.cancelRun(runIdRef.current);
        finish({
          status: "error",
          attachments: artifacts,
          error: "单镜生成超时（15 分钟）",
        });
      }, SHOT_TIMEOUT_MS);
      const input = {
        conversationId: conversation,
        filename: workflow.filename,
        prompt: shot.prompt,
        negativePrompt: shot.negative.trim() || undefined,
        media: [],
        aspectRatio: supportsResolution ? ratio : undefined,
        megapixels: supportsResolution ? megapixels : undefined,
        saveToAssets: false,
      };
      api
        .runWorkflowFromCard(input, (event) => {
          if (event.type === "started") {
            runIdRef.current = event.runId;
            patchItem(shot.id, { phase: "已入队" });
          } else if (event.type === "generation") {
            patchItem(shot.id, { phase: phaseLabel(event) });
          } else if (event.type === "status") {
            patchItem(shot.id, { phase: event.message });
          } else if (event.type === "artifact") {
            artifacts = [...artifacts, ...event.attachments];
          } else if (event.type === "done") {
            finish({
              status: "done",
              attachments:
                artifacts.length > 0
                  ? artifacts
                  : (event.assistantMessage.metadata.attachments ?? []),
            });
          } else if (event.type === "error") {
            finish({ status: "error", attachments: artifacts, error: event.message });
          } else if (event.type === "cancelled") {
            finish({ status: "cancelled", attachments: artifacts });
          }
        })
        .then((start) => {
          runIdRef.current = start.runId;
        })
        .catch((error) => {
          finish({
            status: "error",
            attachments: artifacts,
            error: errorText(error),
          });
        });
    });

  const persist = async (working: StoryboardContent) => {
    try {
      const updated = await api.updateAsset(asset.id, {
        content: JSON.stringify(working, null, 2),
      });
      onUpdated(updated);
    } catch (error) {
      notify.error("回写分镜结果失败", errorText(error));
    }
  };

  const start = async () => {
    if (!content || !selectedWorkflow || running || shots.length === 0) return;
    setRunning(true);
    setStopping(false);
    cancelRef.current = false;
    setItems(
      Object.fromEntries(
        shots.map((shot) => [
          shot.id,
          { status: "queued" as const, phase: "等待", attachments: [] },
        ]),
      ),
    );
    let conversation = "";
    try {
      const created = await api.createConversation({
        title: `分镜生成 · ${content.scriptName || asset.name}`.slice(0, 120),
      });
      conversation = created.id;
      setConversationId(created.id);
      if (projectId) {
        await api.setConversationProject(created.id, projectId).catch(() => undefined);
      }
      void useChatStore.getState().loadConversations();
    } catch (error) {
      notify.error("创建生成对话失败", errorText(error));
      setRunning(false);
      return;
    }

    const working: StoryboardContent = {
      ...content,
      shots: content.shots.map((shot) => ({ ...shot })),
    };
    let doneCount = 0;
    let errorCount = 0;
    let cancelledCount = 0;
    for (const shot of shots) {
      if (cancelRef.current) break;
      patchItem(shot.id, {
        status: "running",
        phase: "提交工作流…",
        attachments: [],
        error: undefined,
      });
      const outcome = await runShot(conversation, shot, selectedWorkflow);
      if (outcome.status === "done") doneCount += 1;
      else if (outcome.status === "error") errorCount += 1;
      else cancelledCount += 1;
      const target = working.shots.find((item) => item.id === shot.id);
      if (target) {
        target.result = {
          status: outcome.status,
          attachments: outcome.attachments,
          error: outcome.error,
          completedAt: Date.now(),
        };
      }
      patchItem(shot.id, {
        status: outcome.status,
        phase:
          outcome.status === "done"
            ? "已完成"
            : outcome.status === "cancelled"
              ? "已停止"
              : "生成失败",
        attachments: outcome.attachments,
        error: outcome.error,
      });
      await persist(working);
    }

    const wasCancelled = cancelRef.current;
    if (wasCancelled) {
      const selectedIds = new Set(shots.map((shot) => shot.id));
      for (const shot of working.shots) {
        if (selectedIds.has(shot.id) && !shot.result) {
          shot.result = {
            status: "cancelled",
            attachments: [],
            completedAt: Date.now(),
          };
        }
      }
      await persist(working);
      setItems((value) => {
        const next = { ...value };
        for (const [id, item] of Object.entries(next)) {
          if (item.status === "queued") {
            next[id] = { ...item, status: "cancelled", phase: "已停止" };
          }
        }
        return next;
      });
    }
    setStopping(false);
    setRunning(false);
    cancelRef.current = false;

    if (wasCancelled || cancelledCount > 0) {
      notify.warning(`已停止：成功 ${doneCount}，失败 ${errorCount}`);
    } else if (errorCount > 0) {
      notify.warning(`批量生成结束：成功 ${doneCount}，失败 ${errorCount}`);
    } else {
      notify.success(`批量生成完成：${doneCount} 个镜头`);
    }
  };

  const stop = () => {
    cancelRef.current = true;
    setStopping(true);
    if (runIdRef.current) void api.cancelRun(runIdRef.current);
  };

  const openChat = async () => {
    if (!conversationId) return;
    try {
      await useChatStore.getState().loadConversations();
      await useChatStore.getState().selectConversation(conversationId);
      useUIStore.getState().setView("chat");
      onOpenChange(false);
      onOpenChat?.();
    } catch (error) {
      notify.error("打开生成对话失败", errorText(error));
    }
  };

  return (
    <Dialog
      open={open}
      onOpenChange={(value) => {
        if (!running) onOpenChange(value);
      }}
    >
      <DialogContent className="max-w-3xl gap-0 p-0">
        <DialogHeader className="border-b border-border/70 px-6 py-4 pr-14">
          <DialogTitle className="flex items-center gap-2 text-[15px]">
            <Clapperboard className="size-4" /> 批量生成镜头
          </DialogTitle>
          <DialogDescription className="text-[11.5px]">
            共 {shots.length} 个镜头；按顺序运行，结果会回写分镜资产，并保留一个生成对话。
          </DialogDescription>
        </DialogHeader>

        <div className="max-h-[66vh] overflow-y-auto px-5 py-4">
          {loading ? (
            <div className="flex items-center gap-2 py-8 text-[11.5px] text-muted-foreground">
              <Loader2 className="size-3.5 animate-spin" /> 正在加载可用工作流…
            </div>
          ) : !content ? (
            <p className="py-8 text-center text-[11.5px] text-muted-foreground">
              分镜数据无法解析。
            </p>
          ) : workflows.length === 0 ? (
            <div className="rounded-xl border border-dashed border-border/70 px-5 py-10 text-center">
              <p className="text-[12px] font-medium">没有可直接批量运行的工作流</p>
              <p className="mt-1 text-[11px] leading-relaxed text-muted-foreground">
                批量生成需要「可运行、无需素材、有可写提示词」的工作流。视频工作流（如 H3）通常需要参考素材，请先在图库或画布中准备。
              </p>
            </div>
          ) : (
            <>
              <div className="grid grid-cols-1 gap-4 md:grid-cols-[1.05fr_1fr]">
                <div>
                  <div className="flex items-center gap-2">
                    <span className="text-[11px] font-medium">工作流</span>
                    <span className="text-[9.5px] text-muted-foreground/60">
                      {workflows.length} 个可用
                    </span>
                  </div>
                  <div className="relative mt-2">
                    <Search className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground/60" />
                    <Input
                      value={query}
                      disabled={running}
                      onChange={(event) => setQuery(event.target.value)}
                      placeholder="搜索工作流或模型"
                      className="h-8 pl-8 text-[11px]"
                    />
                  </div>
                  <div className="mt-2 max-h-56 space-y-1 overflow-y-auto pr-1">
                    {filteredWorkflows.map((workflow) => (
                      <button
                        key={workflow.filename}
                        type="button"
                        disabled={running}
                        onClick={() => setSelectedFilename(workflow.filename)}
                        className={cn(
                          "flex w-full items-start gap-2 rounded-lg border px-2.5 py-2 text-left transition-colors",
                          selectedFilename === workflow.filename
                            ? "border-foreground/35 bg-muted/40"
                            : "border-border/60 hover:bg-muted/30",
                        )}
                      >
                        <span
                          className={cn(
                            "mt-0.5 flex size-4 shrink-0 items-center justify-center rounded-full border text-background",
                            selectedFilename === workflow.filename
                              ? "border-foreground bg-foreground"
                              : "border-border",
                          )}
                        >
                          {selectedFilename === workflow.filename ? (
                            <Check className="size-2.5" strokeWidth={3} />
                          ) : null}
                        </span>
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-[11.5px]">
                            {workflow.name}
                          </span>
                          <span className="mt-0.5 block truncate text-[9px] text-muted-foreground/60">
                            {workflow.folder || workflow.kind}
                            {workflow.models.length
                              ? ` · ${workflow.models.slice(0, 2).join(", ")}`
                              : ""}
                          </span>
                        </span>
                      </button>
                    ))}
                    {filteredWorkflows.length === 0 ? (
                      <p className="px-1 py-3 text-[10.5px] text-muted-foreground">
                        没有匹配的工作流。
                      </p>
                    ) : null}
                  </div>
                </div>

                <div className="space-y-3">
                  <div>
                    <div className="text-[11px] font-medium">输出设置</div>
                    {supportsResolution ? (
                      <>
                        <div className="mt-1.5 flex flex-wrap gap-1">
                          {RATIOS.map((item) => (
                            <button
                              key={item}
                              type="button"
                              disabled={running}
                              onClick={() => setRatio(item)}
                              className={cn(
                                "rounded-md border px-2 py-1 text-[10px] transition-colors",
                                ratio === item
                                  ? "border-foreground/40 bg-foreground text-background"
                                  : "border-border/70 text-muted-foreground hover:text-foreground",
                              )}
                            >
                              {item}
                            </button>
                          ))}
                        </div>
                        <div className="mt-1.5 flex flex-wrap items-center gap-1">
                          {MEGAPIXELS.map((value) => (
                            <button
                              key={value}
                              type="button"
                              disabled={running}
                              onClick={() => setMegapixels(value)}
                              className={cn(
                                "rounded-md border px-1.5 py-1 text-[10px] transition-colors",
                                megapixels === value
                                  ? "border-foreground/40 bg-foreground text-background"
                                  : "border-border/70 text-muted-foreground hover:text-foreground",
                              )}
                            >
                              {value} MP
                            </button>
                          ))}
                          {size ? (
                            <span className="ml-auto text-[9.5px] text-muted-foreground/60">
                              {size.width} × {size.height}
                            </span>
                          ) : null}
                        </div>
                      </>
                    ) : (
                      <p className="mt-1.5 text-[10px] leading-relaxed text-muted-foreground/65">
                        该工作流使用保存的尺寸，不注入画幅。
                      </p>
                    )}
                  </div>
                  <div className="rounded-lg border border-border/60 bg-muted/20 px-2.5 py-2">
                    <div className="flex items-center gap-1.5 text-[10.5px] text-muted-foreground">
                      <ImageIcon className="size-3" />
                      {selectedWorkflow?.name ?? "请选择工作流"}
                    </div>
                    <p className="mt-1 text-[9.5px] leading-relaxed text-muted-foreground/60">
                      每镜使用分镜里的英文提示词与负面词；生成期间会自动启动 ComfyUI。
                    </p>
                  </div>
                </div>
              </div>

              <div className="mt-5">
                <div className="flex items-center gap-2">
                  <span className="text-[11px] font-medium">生成进度</span>
                  <span className="text-[9.5px] text-muted-foreground/60">
                    {finished}/{shots.length}
                    {failed > 0 ? ` · 失败 ${failed}` : ""}
                    {cancelled > 0 ? ` · 已停止 ${cancelled}` : ""}
                    {succeeded > 0 ? ` · 成功 ${succeeded}` : ""}
                  </span>
                  {running ? (
                    <Button
                      size="sm"
                      variant="ghost"
                      className="ml-auto h-7 px-2 text-[10.5px] text-destructive hover:text-destructive"
                      disabled={stopping}
                      onClick={stop}
                    >
                      {stopping ? (
                        <Loader2 className="size-3 animate-spin" />
                      ) : (
                        <StopCircle className="size-3" />
                      )}
                      {stopping ? "正在停止…" : "停止"}
                    </Button>
                  ) : null}
                </div>
                <div className="mt-2 h-1 overflow-hidden rounded-full bg-muted">
                  <div
                    className="h-full rounded-full bg-foreground/45 transition-[width] duration-300"
                    style={{
                      width: `${shots.length ? (finished / shots.length) * 100 : 0}%`,
                    }}
                  />
                </div>
                <div className="mt-2 max-h-52 space-y-1 overflow-y-auto pr-1">
                  {shots.map((shot) => {
                    const item = items[shot.id] ?? {
                      status: "queued",
                      phase: "等待",
                      attachments: [],
                    };
                    return (
                      <div
                        key={shot.id}
                        className="flex items-center gap-2 rounded-lg border border-border/60 px-2.5 py-1.5"
                      >
                        <span className="w-6 shrink-0 font-mono text-[9px] text-muted-foreground/55">
                          #{String(shot.index).padStart(2, "0")}
                        </span>
                        <span className="min-w-0 flex-1 truncate text-[10.5px]">
                          {shot.scene || `镜头 ${shot.index}`}
                        </span>
                        <span
                          className={cn(
                            "inline-flex shrink-0 items-center gap-1 text-[9.5px]",
                            item.status === "done"
                              ? "text-emerald-600 dark:text-emerald-400"
                              : item.status === "error"
                                ? "text-destructive"
                                : "text-muted-foreground/60",
                          )}
                        >
                          {item.status === "running" ? (
                            <Loader2 className="size-3 animate-spin" />
                          ) : item.status === "done" ? (
                            <Check className="size-3" />
                          ) : item.status === "error" ||
                            item.status === "cancelled" ? (
                            <X className="size-3" />
                          ) : (
                            <Square className="size-2.5" />
                          )}
                          {item.error || item.phase}
                        </span>
                        {item.attachments.slice(0, 3).map((attachment) =>
                          attachment.kind === "image" ? (
                            <img
                              key={attachment.id}
                              src={assetUrl(attachment.thumbPath || attachment.path)}
                              alt={attachment.name}
                              className="size-7 shrink-0 rounded border border-border/70 object-cover"
                            />
                          ) : null,
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>
            </>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-1.5 border-t border-border/70 px-4 py-3">
          {conversationId ? (
            <Button
              size="sm"
              variant="ghost"
              disabled={running}
              onClick={() => void openChat()}
            >
              <MessageSquare className="size-3.5" /> 打开生成对话
            </Button>
          ) : null}
          <span className="text-[9.5px] text-muted-foreground/55">
            {running ? "生成期间请保持应用开启" : "结果不会自动进入资产库"}
          </span>
          <Button
            size="sm"
            variant="ghost"
            className="ml-auto"
            disabled={running}
            onClick={() => onOpenChange(false)}
          >
            关闭
          </Button>
          <Button
            size="sm"
            disabled={
              running ||
              loading ||
              !content ||
              shots.length === 0 ||
              !selectedWorkflow
            }
            onClick={() => void start()}
          >
            {running ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Clapperboard className="size-3.5" />
            )}
            {running ? "批量生成中…" : `开始生成 ${shots.length} 镜`}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
