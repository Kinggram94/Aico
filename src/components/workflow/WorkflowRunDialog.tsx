import { useCallback, useEffect, useMemo, useState } from "react";
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import {
  Check,
  ChevronDown,
  FolderOpen,
  Image as ImageIcon,
  Loader2,
  Play,
  Search,
  Star,
  Video,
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
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { Textarea } from "@/components/ui/textarea";
import { assetUrl } from "@/lib/assets";
import { api } from "@/lib/api";
import { errorText, notify } from "@/lib/toast";
import { cn, estimateTokens } from "@/lib/utils";
import { useChatStore } from "@/stores/chatStore";
import { useConfigStore } from "@/stores/configStore";
import { WorkflowPreflight } from "./WorkflowPreflight";
import type {
  Asset,
  Attachment,
  LocalWorkflow,
  WorkflowMediaTarget,
  WorkflowRunMediaChoice,
} from "@/types";

const RATIOS = [
  { value: "1:1", label: "1:1", w: 1, h: 1 },
  { value: "2:3", label: "2:3", w: 2, h: 3 },
  { value: "3:2", label: "3:2", w: 3, h: 2 },
  { value: "3:4", label: "3:4", w: 3, h: 4 },
  { value: "4:3", label: "4:3", w: 4, h: 3 },
  { value: "9:16", label: "9:16", w: 9, h: 16 },
  { value: "16:9", label: "16:9", w: 16, h: 9 },
  { value: "21:9", label: "21:9", w: 21, h: 9 },
];

const MEGAPIXELS = [0.1, 0.25, 0.5, 1, 1.5, 2, 4];
const KIND_LABELS: Record<string, string> = {
  image: "文生图",
  edit: "图像编辑",
  upscale: "放大",
  video: "视频",
  tool: "工具",
  asset: "资产",
};

interface MediaCandidate {
  key: string;
  kind: string;
  name: string;
  thumb?: string | null;
  attachmentId?: string;
  assetId?: string;
}

interface WorkflowRunDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  conversationId: string;
  prompt: string;
  negative: string;
  aspectRatio: string;
  resolution: string;
  model: string;
}

function simpleRatio(value?: string | null) {
  const key = value?.trim().split(/\s+/)[0];
  return key && RATIOS.some((item) => item.value === key) ? key : null;
}

function numberOrUndefined(value: string) {
  const number = Number(value.trim());
  return value.trim() && Number.isFinite(number) ? number : undefined;
}

function computeSize(ratioValue: string, megapixels: number, multiple: number) {
  const ratio = RATIOS.find((item) => item.value === ratioValue);
  if (!ratio || !Number.isFinite(megapixels) || megapixels <= 0) return null;
  const snap = Math.max(1, Math.min(128, Number.isFinite(multiple) ? multiple : 8));
  const scale = Math.sqrt((megapixels * 1024 * 1024) / (ratio.w * ratio.h));
  return {
    width: Math.max(snap, Math.round((ratio.w * scale) / snap) * snap),
    height: Math.max(snap, Math.round((ratio.h * scale) / snap) * snap),
  };
}

function assetCandidate(item: Asset): MediaCandidate {
  return {
    key: `asset:${item.id}`,
    kind: item.kind,
    name: item.name,
    thumb: item.thumbPath || item.path,
    assetId: item.id,
  };
}

function mergeAssets(current: Asset[], next: Asset[]): Asset[] {
  const seen = new Set(current.map((item) => item.id));
  return [...current, ...next.filter((item) => !seen.has(item.id))];
}

function buildCandidates(
  recent: Attachment[],
  local: Attachment[],
  assets: Asset[],
): MediaCandidate[] {
  const seen = new Set<string>();
  const out: MediaCandidate[] = [];
  for (const item of [...recent, ...local]) {
    if (item.kind !== "image" && item.kind !== "video") continue;
    const key = `attachment:${item.id}`;
    if (seen.has(key)) continue;
    seen.add(key);
    out.push({
      key,
      kind: item.kind,
      name: item.name,
        thumb: item.thumbPath || item.path,
      attachmentId: item.id,
    });
  }
  for (const item of assets) {
    if (item.kind !== "image" && item.kind !== "video") continue;
    const key = `asset:${item.id}`;
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(assetCandidate(item));
  }
  return out;
}

const MODEL_HINTS = [
  "krea2",
  "moss",
  "qwen",
  "flux",
  "sdxl",
  "seedvr",
  "h3",
  "ltx",
  "wan",
  "klein",
  "kontext",
];

function kindHint(prompt: string, model: string) {
  const modelValue = model.toLowerCase();
  if (/h3|ltx|wan|视频|video/.test(modelValue)) return "video";
  if (/文生图|krea2|moss|qwen|flux|sdxl|image/.test(modelValue)) return "image";
  const value = prompt.toLowerCase();
  if (/视频|动画|短片|动态|运镜|video|clip/.test(value)) return "video";
  if (/放大|超分|高清|清晰|修复|锐化|upscale|2x|4x/.test(value)) return "upscale";
  if (/编辑|换装|换脸|换背景|换衣服|修图|修一下|去掉|移除|替换|换成|变成|重绘|扩图|抠图|inpaint|edit|realistic/.test(value)) return "edit";
  if (/角色|资产|设定|character/.test(value)) return "asset";
  return "image";
}

function workflowScore(workflow: LocalWorkflow, model: string, hint: string) {
  let score = workflow.kind === hint ? 30 : 0;
  const modelValue = model.trim().toLowerCase();
  if (!modelValue) return score;
  const haystack = `${workflow.name} ${workflow.filename} ${workflow.models.join(" ")}`.toLowerCase();
  for (const hintKey of MODEL_HINTS) {
    if (modelValue.includes(hintKey) && haystack.includes(hintKey)) {
      score += 100;
    }
  }
  if (workflow.name.toLowerCase().includes(modelValue)) score += 60;
  if (workflow.filename.toLowerCase().includes(modelValue)) score += 20;
  return score;
}

function pickWorkflow(workflows: LocalWorkflow[], model: string, prompt: string) {
  const runnable = workflows.filter((workflow) => workflow.runnable);
  const pool = runnable.length ? runnable : workflows;
  const hint = kindHint(prompt, model);
  return [...pool].sort(
    (a, b) => workflowScore(b, model, hint) - workflowScore(a, model, hint),
  )[0] ?? null;
}

function workflowTags(workflow: LocalWorkflow) {
  const tags: string[] = [];
  if (workflow.mediaTargets.length) tags.push("需素材");
  if (workflow.resolutionTargets.length) tags.push("可调分辨率");
  if (workflow.runNote?.includes("结构化")) tags.push("结构化");
  else if (workflow.runNote?.includes("没有可写提示词")) tags.push("无提示词");
  return tags;
}

function slotLabel(target: WorkflowMediaTarget) {
  return target.title || `${target.classType} #${target.nodeId}`;
}

export function WorkflowRunDialog({
  open,
  onOpenChange,
  conversationId,
  prompt,
  negative,
  aspectRatio,
  resolution,
  model,
}: WorkflowRunDialogProps) {
  const messages = useChatStore((state) => state.messages[conversationId]);
  const projectId = useChatStore(
    (state) =>
      state.conversations.find((item) => item.id === conversationId)?.projectId ??
      null,
  );
  const [workflows, setWorkflows] = useState<LocalWorkflow[]>([]);
  const [assets, setAssets] = useState<Asset[]>([]);
  const [localAttachments, setLocalAttachments] = useState<Attachment[]>([]);
  const comfy = useConfigStore((state) => state.settings.comfyui);
  const updateSettings = useConfigStore((state) => state.updateSettings);
  const flushSettings = useConfigStore((state) => state.flushSettings);
  const [selectedFilename, setSelectedFilename] = useState("");
  const [selectedMedia, setSelectedMedia] = useState<Record<string, string>>({});
  const [promptText, setPromptText] = useState("");
  const [negativeText, setNegativeText] = useState("");
  const [ratio, setRatio] = useState("1:1");
  const [megapixels, setMegapixels] = useState(1);
  const [seed, setSeed] = useState("");
  const [steps, setSteps] = useState("");
  const [cfg, setCfg] = useState("");
  const [batch, setBatch] = useState("");
  const [query, setQuery] = useState("");
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [promptExpanded, setPromptExpanded] = useState(false);

  const recentMedia = useMemo(() => {
    const list = messages ?? [];
    const seen = new Set<string>();
    const out: Attachment[] = [];
    for (let index = list.length - 1; index >= 0; index -= 1) {
      const items = list[index].metadata.attachments ?? [];
      for (let itemIndex = items.length - 1; itemIndex >= 0; itemIndex -= 1) {
        const item = items[itemIndex];
        if (
          (item.kind === "image" || item.kind === "video") &&
          !seen.has(item.id)
        ) {
          seen.add(item.id);
          out.push(item);
        }
      }
    }
    return out.slice(0, 12);
  }, [messages]);

  const candidates = useMemo(
    () => buildCandidates(recentMedia, localAttachments, assets),
    [recentMedia, localAttachments, assets],
  );

  const searchAssets = useCallback(
    async (kind: string, query: string) => {
      const page = await api.listAssetsPage(
        kind,
        null,
        projectId,
        !projectId,
        query,
        "newest",
        30,
        0,
      );
      setAssets((current) => mergeAssets(current, page.items));
      return page.items;
    },
    [projectId],
  );

  const applyWorkflow = (
    workflow: LocalWorkflow,
    available: MediaCandidate[],
  ) => {
    setSelectedFilename(workflow.filename);
    const nextRatio =
      simpleRatio(aspectRatio) ??
      simpleRatio(
        workflow.resolutionTargets.find((target) => target.kind === "ratio")
          ?.currentRatio,
      ) ??
      "1:1";
    const nextMegapixels =
      workflow.resolutionTargets.find((target) => target.kind === "ratio")
        ?.currentMegapixels ??
      workflow.resolutionTargets.find((target) => target.kind === "output")
        ?.currentMegapixels ??
      1;
    setRatio(nextRatio);
    const sampler = workflow.samplerTargets[0];
    const batchTarget = workflow.batchTargets[0];
    setSteps(sampler?.steps != null ? String(sampler.steps) : "");
    setCfg(sampler?.cfg != null ? String(sampler.cfg) : "");
    setBatch(batchTarget ? String(batchTarget.current) : "");
    setMegapixels(
      Number.isFinite(nextMegapixels) && Number(nextMegapixels) > 0
        ? Number(nextMegapixels)
        : 1,
    );
    const nextMedia: Record<string, string> = {};
    const used = new Set<string>();
    for (const target of workflow.mediaTargets) {
      if (target.current.trim()) continue;
      const candidate = available.find(
        (item) => item.kind === target.kind && !used.has(item.key),
      );
      if (candidate) {
        nextMedia[target.nodeId] = candidate.key;
        used.add(candidate.key);
      }
    }
    setSelectedMedia(nextMedia);
  };

  useEffect(() => {
    if (!open) return;
    setPromptText(prompt);
    setNegativeText(negative);
    setPromptExpanded(false);
    setQuery("");
    setLocalAttachments([]);
    setSelectedFilename("");
    setSelectedMedia({});
    setSeed("");
    setSteps("");
    setCfg("");
    setBatch("");
    setWorkflows([]);
    setAssets([]);
    let cancelled = false;
    setLoading(true);
    Promise.all([
      api.listLocalWorkflows(),
      api
        .listAssetsPage("image", null, projectId, !projectId, "", "newest", 40, 0)
        .then((page) => page.items)
        .catch(() => []),
      api
        .listAssetsPage("video", null, projectId, !projectId, "", "newest", 40, 0)
        .then((page) => page.items)
        .catch(() => []),
    ])
      .then(([items, images, videos]) => {
        if (cancelled) return;
        const allAssets = [...images, ...videos];
        setWorkflows(items);
        setAssets(allAssets);
        const hint = kindHint(prompt, model);
        const configured =
          hint === "video"
            ? comfy.defaultVideoWorkflow
            : hint === "upscale"
              ? comfy.defaultUpscaleWorkflow
              : hint === "edit"
                ? comfy.defaultEditWorkflow
                : comfy.defaultImageWorkflow;
        const remembered = localStorage.getItem(`aico:lastWorkflow:${conversationId}`);
        const rememberedWorkflow = items.find(
          (workflow) => workflow.runnable && workflow.filename === remembered,
        );
        const configuredWorkflow = items.find(
          (workflow) => workflow.runnable && workflow.filename === configured,
        );
        const initial =
          rememberedWorkflow ?? configuredWorkflow ?? pickWorkflow(items, model, prompt);
        if (initial) {
          applyWorkflow(initial, buildCandidates(recentMedia, [], allAssets));
        }
      })
      .catch((error) => {
        if (!cancelled) {
          notify.error("加载工作流失败", errorText(error));
        }
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
    // 打开弹窗时读取一次即可；模型/最近素材变化不应重置用户选择。
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  const selectedWorkflow = useMemo(
    () =>
      workflows.find((workflow) => workflow.filename === selectedFilename) ??
      null,
    [workflows, selectedFilename],
  );

  const defaultKey =
    selectedWorkflow?.kind === "image"
      ? "defaultImageWorkflow"
      : selectedWorkflow?.kind === "video"
        ? "defaultVideoWorkflow"
        : selectedWorkflow?.kind === "upscale"
          ? "defaultUpscaleWorkflow"
          : selectedWorkflow?.kind === "edit"
            ? "defaultEditWorkflow"
            : null;
  const isDefault =
    Boolean(defaultKey && selectedWorkflow) &&
    comfy[defaultKey as keyof typeof comfy] === selectedWorkflow?.filename;

  const makeDefault = async () => {
    if (!defaultKey || !selectedWorkflow) return;
    updateSettings({ comfyui: { [defaultKey]: selectedWorkflow.filename } });
    await flushSettings();
    notify.success("已设为默认工作流", selectedWorkflow.name);
  };

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    const items = needle
      ? workflows.filter((workflow) =>
          [workflow.name, workflow.filename, ...workflow.models]
            .join(" ")
            .toLowerCase()
            .includes(needle),
        )
      : workflows;
    const hint = kindHint(prompt, model);
    return [...items].sort((a, b) => {
      if (a.runnable !== b.runnable) return a.runnable ? -1 : 1;
      const scoreDiff =
        workflowScore(b, model, hint) - workflowScore(a, model, hint);
      if (scoreDiff !== 0) return scoreDiff;
      return a.name.localeCompare(b.name, "zh-Hans-CN");
    });
  }, [workflows, query, model, prompt]);

  const groups = useMemo(() => {
    const map = new Map<string, LocalWorkflow[]>();
    for (const workflow of filtered) {
      const kind = workflow.kind || "other";
      const list = map.get(kind) ?? [];
      list.push(workflow);
      map.set(kind, list);
    }
    return [...map.entries()].map(([kind, items]) => ({
      kind,
      label: KIND_LABELS[kind] ?? "其他",
      items,
    }));
  }, [filtered]);

  const supportsResolution = Boolean(
    selectedWorkflow?.resolutionTargets.length,
  );
  const multiple =
    selectedWorkflow?.resolutionTargets.find((target) => target.kind === "ratio")
      ?.multiple ?? 8;
  const size = supportsResolution
    ? computeSize(ratio, megapixels, multiple)
    : null;
  const promptLocked = Boolean(
    selectedWorkflow?.runNote?.includes("结构化"),
  );
  const promptChars = promptText.trim().length;
  const promptTokens = estimateTokens(promptText.trim());
  const promptTooLong = promptChars > 6000;
  const missingMedia =
    selectedWorkflow?.mediaTargets.filter(
      (target) => !target.current.trim() && !selectedMedia[target.nodeId],
    ) ?? [];
  const megapixelOptions = useMemo(() => {
    const values = MEGAPIXELS.includes(megapixels)
      ? MEGAPIXELS
      : [...MEGAPIXELS, megapixels].sort((a, b) => a - b);
    return values;
  }, [megapixels]);
  const canSubmit = Boolean(
    selectedWorkflow?.runnable &&
      selectedWorkflow &&
      conversationId &&
      !loading &&
      !busy &&
      missingMedia.length === 0,
  );

  const chooseLocal = async (target: WorkflowMediaTarget) => {
    try {
      const selected = await openFileDialog({
        multiple: false,
        filters: [
          {
            name: target.kind === "video" ? "视频" : "图片",
            extensions:
              target.kind === "video"
                ? ["mp4", "webm", "mov", "m4v"]
                : ["png", "jpg", "jpeg", "webp", "gif", "bmp"],
          },
        ],
      });
      if (!selected || Array.isArray(selected)) return;
      const attachment = await api.saveAttachment(selected);
      if (attachment.kind !== target.kind) {
        notify.warning("素材类型不匹配", `这个槽位需要${target.kind === "video" ? "视频" : "图片"}`);
        return;
      }
      setLocalAttachments((value) => [...value, attachment]);
      setSelectedMedia((value) => ({
        ...value,
        [target.nodeId]: `attachment:${attachment.id}`,
      }));
    } catch (error) {
      notify.error("选择素材失败", errorText(error));
    }
  };

  const submit = async () => {
    if (!selectedWorkflow || !conversationId || !canSubmit) return;
    const media: WorkflowRunMediaChoice[] = [];
    const localIds = new Set(localAttachments.map((item) => item.id));
    const attachmentIds = new Set<string>();
    for (const target of selectedWorkflow.mediaTargets) {
      const key = selectedMedia[target.nodeId];
      if (!key) continue;
      const candidate = candidates.find((item) => item.key === key);
      if (!candidate) continue;
      media.push({
        attachmentId: candidate.attachmentId,
        assetId: candidate.assetId,
        slot: target.nodeId,
      });
      if (candidate.attachmentId && localIds.has(candidate.attachmentId)) {
        attachmentIds.add(candidate.attachmentId);
      }
    }
    setBusy(true);
    try {
      await useChatStore.getState().runWorkflow({
        conversationId,
        filename: selectedWorkflow.filename,
        prompt: promptLocked ? "" : promptText.trim(),
        negativePrompt: promptLocked ? undefined : negativeText.trim() || undefined,
        media,
        attachmentIds: [...attachmentIds],
        aspectRatio: supportsResolution ? ratio : undefined,
        megapixels: supportsResolution ? megapixels : undefined,
        seed: numberOrUndefined(seed),
        steps: numberOrUndefined(steps),
        cfg: numberOrUndefined(cfg),
        batch: numberOrUndefined(batch),
      });
      localStorage.setItem(`aico:lastWorkflow:${conversationId}`, selectedWorkflow.filename);
      onOpenChange(false);
      notify.success("已提交工作流", selectedWorkflow.name);
    } catch (error) {
      notify.error("提交失败", errorText(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-3xl gap-0 p-0">
        <DialogHeader className="border-b border-border/70 px-6 py-4 pr-14">
          <DialogTitle className="text-[15px]">选择工作流并生成</DialogTitle>
          <DialogDescription className="text-[11.5px]">
            选择本地工作流、参考素材和输出尺寸。提交后结果会回到当前对话，并自动进入资产库。
          </DialogDescription>
        </DialogHeader>

        <div className="max-h-[70vh] space-y-5 overflow-y-auto px-6 py-4">
          <section>
            <div className="flex items-baseline justify-between gap-3">
              <div>
                <h3 className="text-[12px] font-medium">工作流</h3>
                <p className="mt-0.5 text-[10.5px] text-muted-foreground">
                  从 ComfyUI 本地工作流中选择；不可运行的工作流会显示原因。
                </p>
              </div>
              {selectedWorkflow ? (
                <div className="flex min-w-0 items-center gap-2">
                  <span className="truncate font-mono text-[9.5px] text-muted-foreground/60">
                    {selectedWorkflow.filename}
                  </span>
                  {defaultKey ? (
                    <Button
                      size="sm"
                      variant={isDefault ? "ghost" : "outline"}
                      className="h-6 shrink-0 px-2 text-[9.5px]"
                      disabled={isDefault}
                      onClick={() => void makeDefault()}
                      title={isDefault ? "已是默认工作流" : "设为该类型的默认工作流"}
                    >
                      {isDefault ? <Check /> : <Star />}
                      {isDefault ? "默认" : "设为默认"}
                    </Button>
                  ) : null}
                </div>
              ) : null}
            </div>
            <div className="relative mt-2.5">
              <Search className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground/60" />
              <Input
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder="搜索工作流、模型或文件名"
                className="h-8 pl-8 text-[11.5px]"
              />
            </div>
            <div className="mt-2 max-h-56 overflow-y-auto rounded-xl border border-border/70 bg-card/30 p-1.5">
              {loading ? (
                <div className="flex items-center gap-2 px-2 py-6 text-[11px] text-muted-foreground">
                  <Loader2 className="size-3.5 animate-spin" /> 正在扫描本地工作流…
                </div>
              ) : groups.length === 0 ? (
                <div className="px-2 py-6 text-[11px] leading-relaxed text-muted-foreground">
                  没有扫描到本地工作流。请先在「设置 → ComfyUI」选择便携包路径，并确认
                  `user/default/workflows` 里有工作流文件。
                </div>
              ) : (
                groups.map((group) => (
                  <div key={group.kind} className="mb-2 last:mb-0">
                    <div className="px-2 pb-1 pt-1 text-[9.5px] font-medium tracking-wide text-muted-foreground/60">
                      {group.label}
                    </div>
                    <div className="space-y-1">
                      {group.items.map((workflow) => {
                        const active = workflow.filename === selectedFilename;
                        return (
                          <button
                            key={workflow.filename}
                            type="button"
                            disabled={!workflow.runnable}
                            onClick={() => applyWorkflow(workflow, candidates)}
                            className={cn(
                              "w-full rounded-lg border px-2.5 py-2 text-left transition-colors",
                              active
                                ? "border-foreground/25 bg-muted/65"
                                : "border-transparent hover:bg-muted/40",
                              !workflow.runnable && "cursor-not-allowed opacity-50",
                            )}
                          >
                            <div className="flex items-center gap-2">
                              <span className="truncate text-[11.5px] font-medium">
                                {workflow.name}
                              </span>
                              <span className="ml-auto shrink-0 rounded bg-muted/60 px-1.5 py-0.5 text-[8.5px] text-muted-foreground">
                                {KIND_LABELS[workflow.kind] ?? workflow.kind}
                              </span>
                            </div>
                            <div className="mt-1 flex flex-wrap items-center gap-1 text-[9px] text-muted-foreground/75">
                              {workflow.models.slice(0, 2).map((item) => (
                                <span
                                  key={item}
                                  className="rounded bg-muted/50 px-1 py-0.5 font-mono"
                                >
                                  {item}
                                </span>
                              ))}
                              {workflowTags(workflow).map((tag) => (
                                <span key={tag}>{tag}</span>
                              ))}
                            </div>
                            {!workflow.runnable && workflow.runNote ? (
                              <p className="mt-1 text-[9.5px] leading-relaxed text-destructive/80">
                                {workflow.runNote}
                              </p>
                            ) : null}
                          </button>
                        );
                      })}
                    </div>
                  </div>
                ))
              )}
            </div>
          </section>

          <WorkflowPreflight filename={selectedFilename} />

          <section>
            <div className="flex items-center gap-2">
              <h3 className="text-[12px] font-medium">提示词</h3>
              {promptLocked ? (
                <span className="rounded bg-muted/60 px-1.5 py-0.5 text-[9px] text-muted-foreground">
                  结构化提示词，沿用工作流默认值
                </span>
              ) : (
                <span className="text-[10px] text-muted-foreground/60">
                  已从提示词卡带入
                  {negativeText.trim() ? " · 含负面提示词" : ""}
                </span>
              )}
              {!promptLocked ? (
                <Button
                  size="sm"
                  variant="ghost"
                  className="ml-auto h-6 px-2 text-[10px]"
                  onClick={() => setPromptExpanded((value) => !value)}
                >
                  {promptExpanded ? "收起" : "编辑"}
                </Button>
              ) : null}
            </div>
            {promptExpanded && !promptLocked ? (
              <>
                <Textarea
                  rows={5}
                  value={promptText}
                  onChange={(event) => setPromptText(event.target.value)}
                  placeholder="工作流提示词（可选）"
                  className="mt-2 text-[12px] leading-relaxed"
                />
                <Textarea
                  rows={2}
                  value={negativeText}
                  onChange={(event) => setNegativeText(event.target.value)}
                  placeholder="负面提示词（可选）"
                  className="mt-2 text-[11.5px] leading-relaxed"
                />
              </>
            ) : (
              <p className="mt-1.5 line-clamp-3 whitespace-pre-wrap rounded-lg bg-muted/25 px-2.5 py-2 text-[10.5px] leading-relaxed text-muted-foreground">
                {promptText.trim() || "未填写提示词，将沿用工作流默认值。"}
              </p>
            )}
            {!promptLocked ? (
              <div
                className={cn(
                  "mt-1 flex items-center justify-between gap-3 text-[9.5px]",
                  promptTooLong
                    ? "text-destructive/85"
                    : "text-muted-foreground/60",
                )}
              >
                <span>
                  {promptChars
                    ? `${promptChars} 字 · 约 ${promptTokens} tokens`
                    : "未填写提示词"}
                  {promptTooLong
                    ? ` · 超过 6000 字，运行时只保留前 6000 字`
                    : ""}
                </span>
                {promptTooLong ? <span>提示词过长</span> : null}
              </div>
            ) : null}
            {promptLocked ? (
              <p className="mt-1 text-[10px] text-muted-foreground/70">
                这个工作流的提示词是结构化模板，自动改写会破坏构图；本次运行会沿用工作流保存的提示词。
              </p>
            ) : null}
          </section>

          {selectedWorkflow ? (
            <section>
              <div className="flex items-baseline justify-between gap-3">
                <h3 className="text-[12px] font-medium">参考素材</h3>
                <span className="text-[10px] text-muted-foreground/60">
                  {selectedWorkflow.mediaTargets.length
                    ? "按槽位分配；空槽位必须选择"
                    : "这个工作流不需要参考素材"}
                </span>
              </div>
              {selectedWorkflow.mediaTargets.length ? (
                <div className="mt-2 space-y-2">
                  {selectedWorkflow.mediaTargets.map((target, index) => (
                    <MediaSlot
                      key={target.nodeId}
                      target={target}
                      index={index}
                      candidates={candidates}
                      selectedKey={selectedMedia[target.nodeId] ?? ""}
                      onSearch={searchAssets}
                      onSelect={(key) =>
                        setSelectedMedia((value) => {
                          const next = { ...value };
                          if (key) next[target.nodeId] = key;
                          else delete next[target.nodeId];
                          return next;
                        })
                      }
                      onLocal={() => void chooseLocal(target)}
                    />
                  ))}
                </div>
              ) : (
                <p className="mt-2 rounded-lg border border-dashed border-border/70 px-3 py-2.5 text-[10.5px] text-muted-foreground">
                  不需要参考图或视频；直接使用提示词和尺寸运行。
                </p>
              )}
              {missingMedia.length ? (
                <p className="mt-2 text-[10.5px] text-destructive/80">
                  还需要选择：{missingMedia.map((target) => slotLabel(target)).join("、")}
                </p>
              ) : null}
            </section>
          ) : null}

          {selectedWorkflow ? (
            <section>
              <div className="flex items-baseline justify-between gap-3">
                <h3 className="text-[12px] font-medium">输出尺寸</h3>
                {supportsResolution && size ? (
                  <span className="text-[10.5px] text-muted-foreground">
                    目标 {size.width} × {size.height} px
                    <span className="ml-1 text-muted-foreground/50">
                      · 按 {multiple} 对齐
                    </span>
                  </span>
                ) : null}
              </div>
              {supportsResolution ? (
                <div className="mt-2 grid gap-3 sm:grid-cols-2">
                  <div>
                    <div className="mb-1.5 text-[10px] text-muted-foreground">
                      宽高比例
                    </div>
                    <div className="flex flex-wrap gap-1">
                      {RATIOS.map((item) => (
                        <button
                          key={item.value}
                          type="button"
                          onClick={() => setRatio(item.value)}
                          className={cn(
                            "rounded-md px-2 py-1 text-[10.5px] transition-colors",
                            ratio === item.value
                              ? "bg-foreground text-background"
                              : "bg-muted/45 text-muted-foreground hover:text-foreground",
                          )}
                        >
                          {item.label}
                        </button>
                      ))}
                    </div>
                  </div>
                  <div>
                    <div className="mb-1.5 text-[10px] text-muted-foreground">
                      分辨率档位
                    </div>
                    <div className="flex flex-wrap gap-1">
                      {megapixelOptions.map((item) => (
                        <button
                          key={item}
                          type="button"
                          onClick={() => setMegapixels(item)}
                          className={cn(
                            "rounded-md px-2 py-1 text-[10.5px] transition-colors",
                            megapixels === item
                              ? "bg-foreground text-background"
                              : "bg-muted/45 text-muted-foreground hover:text-foreground",
                          )}
                        >
                          {item} MP
                        </button>
                      ))}
                    </div>
                  </div>
                </div>
              ) : (
                <p className="mt-2 rounded-lg border border-dashed border-border/70 px-3 py-2.5 text-[10.5px] text-muted-foreground">
                  这个工作流跟随输入图或使用保存的尺寸，不能在弹窗里修改输出分辨率。
                </p>
              )}
            </section>
          ) : null}
        </div>

          {selectedWorkflow ? (
            <section>
              <div className="flex items-baseline justify-between gap-3">
                <h3 className="text-[12px] font-medium">生成参数</h3>
                <span className="text-[10px] text-muted-foreground/60">
                  留空沿用工作流默认值
                </span>
              </div>
              <div className="mt-2 grid grid-cols-2 gap-2 sm:grid-cols-4">
                <label className="block">
                  <span className="text-[10px] text-muted-foreground">种子</span>
                  <Input
                    type="number"
                    min={0}
                    max={1125899906842624}
                    value={seed}
                    onChange={(event) => setSeed(event.target.value)}
                    placeholder="随机"
                    className="mt-1 h-8 text-[11px]"
                  />
                </label>
                {selectedWorkflow.samplerTargets.length ? (
                  <>
                    <label className="block">
                      <span className="text-[10px] text-muted-foreground">步数</span>
                      <Input
                        type="number"
                        min={1}
                        max={200}
                        value={steps}
                        onChange={(event) => setSteps(event.target.value)}
                        className="mt-1 h-8 text-[11px]"
                      />
                    </label>
                    <label className="block">
                      <span className="text-[10px] text-muted-foreground">CFG</span>
                      <Input
                        type="number"
                        min={0}
                        max={30}
                        step={0.1}
                        value={cfg}
                        onChange={(event) => setCfg(event.target.value)}
                        className="mt-1 h-8 text-[11px]"
                      />
                    </label>
                  </>
                ) : null}
                {selectedWorkflow.batchTargets.length ? (
                  <label className="block">
                    <span className="text-[10px] text-muted-foreground">数量</span>
                    <Input
                      type="number"
                      min={1}
                      max={16}
                      value={batch}
                      onChange={(event) => setBatch(event.target.value)}
                      className="mt-1 h-8 text-[11px]"
                    />
                  </label>
                ) : null}
              </div>
            </section>
          ) : null}

        <div className="flex flex-wrap items-center gap-2 border-t border-border/70 px-6 py-3">
          <div className="min-w-0 text-[10.5px] text-muted-foreground">
            {selectedWorkflow
              ? `${selectedWorkflow.name}${missingMedia.length ? " · 还有素材未选" : ""}`
              : "先选择一个工作流"}
            {resolution && !supportsResolution ? ` · 卡片尺寸 ${resolution}` : ""}
          </div>
          <Button
            variant="ghost"
            className="ml-auto"
            onClick={() => onOpenChange(false)}
            disabled={busy}
          >
            取消
          </Button>
          <Button disabled={!canSubmit} onClick={() => void submit()}>
            {busy ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Play className="size-3.5" />
            )}
            开始生成
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}

function MediaSlot({
  target,
  index,
  candidates,
  selectedKey,
  onSearch,
  onSelect,
  onLocal,
}: {
  target: WorkflowMediaTarget;
  index: number;
  candidates: MediaCandidate[];
  selectedKey: string;
  onSearch: (kind: string, query: string) => Promise<Asset[]>;
  onSelect: (key: string | null) => void;
  onLocal: () => void;
}) {
  const selected = candidates.find((item) => item.key === selectedKey);
  const matching = candidates.filter((item) => item.kind === target.kind);
  const label = slotLabel(target);
  const [query, setQuery] = useState("");
  const [searchResults, setSearchResults] = useState<Asset[]>([]);
  const [searching, setSearching] = useState(false);

  useEffect(() => {
    const needle = query.trim();
    if (!needle) {
      setSearchResults([]);
      setSearching(false);
      return;
    }
    let cancelled = false;
    setSearching(true);
    const timer = window.setTimeout(() => {
      void onSearch(target.kind, needle)
        .then((items) => {
          if (!cancelled) setSearchResults(items);
        })
        .catch(() => {
          if (!cancelled) setSearchResults([]);
        })
        .finally(() => {
          if (!cancelled) setSearching(false);
        });
    }, 250);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [onSearch, query, target.kind]);

  const needle = query.trim().toLowerCase();
  const searchKeys = new Set(
    searchResults.map((item) => `asset:${item.id}`),
  );
  const visible = (
    needle
      ? [
          ...searchResults.map(assetCandidate),
          ...matching.filter(
            (item) =>
              !searchKeys.has(item.key) &&
              item.name.toLowerCase().includes(needle),
          ),
        ]
      : matching
  ).slice(0, needle ? 30 : 24);
  return (
    <div className="flex flex-wrap items-center gap-2 rounded-lg border border-border/70 bg-card/40 px-3 py-2.5">
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="text-[11px] font-medium">{label}</span>
          <span className="rounded bg-muted/60 px-1.5 py-0.5 text-[9px] text-muted-foreground">
            {target.kind === "video" ? "视频" : target.kind === "audio" ? "音频" : "图片"}
          </span>
        </div>
        <div className="mt-0.5 truncate text-[9.5px] text-muted-foreground/60">
          {target.current.trim()
            ? `工作流当前：${target.current}`
            : `槽位 ${index + 1} 需要选择素材`}
        </div>
      </div>
      <Popover>
        <PopoverTrigger asChild>
          <button
            type="button"
            className="flex h-9 min-w-[160px] max-w-[240px] items-center gap-2 rounded-lg border border-border/70 bg-background px-2.5 text-left text-[10.5px] transition-colors hover:bg-muted/40"
          >
            {selected ? (
              <MediaThumb item={selected} className="size-6" />
            ) : target.current.trim() ? (
              <FolderOpen className="size-3.5 shrink-0 text-muted-foreground" />
            ) : (
              <ImageIcon className="size-3.5 shrink-0 text-muted-foreground" />
            )}
            <span className="min-w-0 flex-1 truncate">
              {selected?.name || (target.current.trim() ? "沿用工作流素材" : "选择素材")}
            </span>
            <ChevronDown className="size-3.5 shrink-0 text-muted-foreground" />
          </button>
        </PopoverTrigger>
        <PopoverContent align="end" className="w-[360px] p-2">
          <div className="relative mb-1">
            <Search className="pointer-events-none absolute left-2 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground" />
            <input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder={`搜索全部${target.kind === "video" ? "视频" : "图片"}资产`}
              className="h-8 w-full rounded-md border border-border/70 bg-background pl-7 pr-7 text-[10.5px] outline-none placeholder:text-muted-foreground/50 focus:border-foreground/30"
            />
            {searching ? (
              <Loader2 className="absolute right-2 top-1/2 size-3.5 -translate-y-1/2 animate-spin text-muted-foreground" />
            ) : null}
          </div>
          <div className="max-h-72 overflow-y-auto">
            {target.current.trim() ? (
              <button
                type="button"
                onClick={() => onSelect(null)}
                className={cn(
                  "mb-1 flex w-full items-center gap-2 rounded-lg px-2 py-2 text-left transition-colors hover:bg-muted/50",
                  !selectedKey && "bg-muted/40",
                )}
              >
                <FolderOpen className="size-4 shrink-0 text-muted-foreground" />
                <span className="min-w-0 flex-1">
                  <span className="block text-[11px]">沿用工作流素材</span>
                  <span className="block truncate text-[9.5px] text-muted-foreground/60">
                    {target.current}
                  </span>
                </span>
                {!selectedKey ? <Check className="size-3.5 shrink-0" /> : null}
              </button>
            ) : null}
            {visible.length ? (
              <div className="grid grid-cols-2 gap-1">
                {visible.map((item) => (
                  <button
                    key={item.key}
                    type="button"
                    onClick={() => onSelect(item.key)}
                    className={cn(
                      "flex items-center gap-2 rounded-lg border px-1.5 py-1.5 text-left transition-colors hover:bg-muted/50",
                      selectedKey === item.key
                        ? "border-foreground/25 bg-muted/50"
                        : "border-transparent",
                    )}
                  >
                    <MediaThumb item={item} className="size-8" />
                    <span className="min-w-0 flex-1 truncate text-[10px]">{item.name}</span>
                    {selectedKey === item.key ? (
                      <Check className="size-3.5 shrink-0" />
                    ) : null}
                  </button>
                ))}
              </div>
            ) : (
              <p className="px-2 py-3 text-[10.5px] leading-relaxed text-muted-foreground">
                {needle
                  ? `没有找到名称包含「${query.trim()}」的${target.kind === "video" ? "视频" : "图片"}。`
                  : `最近对话和资产库里还没有匹配的${target.kind === "video" ? "视频" : "图片"}。可以先从本地选择。`}
              </p>
            )}
            {!needle && matching.length > visible.length ? (
              <p className="px-2 py-1.5 text-[9.5px] text-muted-foreground/60">
                先显示最近 {visible.length} 个，输入关键词可搜索全部资产。
              </p>
            ) : null}
            <Button
              size="sm"
              variant="ghost"
              className="mt-1 w-full justify-start text-[10.5px]"
              onClick={onLocal}
            >
              <FolderOpen className="size-3.5" /> 从本地选择
            </Button>
          </div>
        </PopoverContent>
      </Popover>
    </div>
  );
}

function MediaThumb({
  item,
  className,
}: {
  item: MediaCandidate;
  className?: string;
}) {
  if (item.kind === "video") {
    return (
      <span
        className={cn(
          "flex shrink-0 items-center justify-center rounded-md bg-muted text-muted-foreground",
          className,
        )}
      >
        <Video className="size-3.5" />
      </span>
    );
  }
  if (!item.thumb) {
    return (
      <span
        className={cn(
          "flex shrink-0 items-center justify-center rounded-md bg-muted text-muted-foreground",
          className,
        )}
      >
        <ImageIcon className="size-3.5" />
      </span>
    );
  }
  return (
    <img
      src={assetUrl(item.thumb)}
      alt={item.name}
      className={cn("shrink-0 rounded-md object-cover", className)}
    />
  );
}
