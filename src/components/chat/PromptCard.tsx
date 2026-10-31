import { useState } from "react";
import {
  BookmarkPlus,
  Check,
  Copy,
  Loader2,
  Pencil,
  PenLine,
  Workflow,
  X,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { WorkflowRunDialog } from "@/components/workflow/WorkflowRunDialog";
import { api } from "@/lib/api";
import { errorText, notify } from "@/lib/toast";
import { useChatStore } from "@/stores/chatStore";
import { useUIStore } from "@/stores/uiStore";
import type { PromptCard as PromptCardData } from "@/types";

interface Fields {
  title: string;
  model: string;
  prompt: string;
  negative: string;
  ratio: string;
  resolution: string;
  notes: string;
}

const field = (card: PromptCardData, ...keys: string[]) => {
  for (const key of keys) {
    const value = card[key];
    if (typeof value === "string" && value.trim()) return value.trim();
  }
  return "";
};

const fieldsOf = (card: PromptCardData): Fields => ({
  title: field(card, "title") || "未命名提示词",
  model: field(card, "model"),
  prompt: field(card, "prompt"),
  negative: field(card, "negative", "negative_prompt", "negativePrompt"),
  ratio: field(card, "aspect_ratio", "aspectRatio"),
  resolution: field(card, "resolution"),
  notes: field(card, "notes"),
});

const composeText = (prompt: string, negative: string) =>
  negative ? `${prompt}\n\n负面提示词：${negative}` : prompt;

export function PromptCard({ card }: { card: PromptCardData }) {
  const setPendingDraft = useUIStore((state) => state.setPendingDraft);
  const conversationId = useChatStore((state) => state.currentId);
  const projectId = useChatStore(
    (state) =>
      state.conversations.find((item) => item.id === state.currentId)?.projectId ??
      null,
  );
  const initial = fieldsOf(card);
  const [edited, setEdited] = useState<Fields | null>(null);
  const [draft, setDraft] = useState<Fields>(initial);
  const [editing, setEditing] = useState(false);
  const [savedKey, setSavedKey] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [workflowOpen, setWorkflowOpen] = useState(false);

  const view = edited ?? initial;
  const content = composeText(view.prompt, view.negative);
  const currentKey = `${projectId ?? ""}\u0000${view.title}\u0000${content}`;
  const isSaved = savedKey === currentKey;

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(view.prompt);
      notify.success("提示词已复制");
    } catch {
      notify.error("复制失败");
    }
  };

  const saveAsset = async (fields: Fields) => {
    const text = composeText(fields.prompt, fields.negative);
    if (!fields.title.trim() || !text.trim()) {
      notify.warning("标题和提示词正文不能为空");
      return;
    }
    const key = `${projectId ?? ""}\u0000${fields.title}\u0000${text}`;
    setSaving(true);
    try {
      const existing = await api.listAssets(
        "prompt",
        null,
        projectId,
        !projectId,
      );
      if (existing.some((asset) => asset.name === fields.title && asset.content === text)) {
        setSavedKey(key);
        notify.info("这张提示词已在资产库");
        return;
      }
      await api.createTextAsset(
        "prompt",
        {
          title: fields.title,
          content: text,
          model: fields.model,
          tags: [fields.model, fields.ratio].filter(Boolean),
        },
        projectId,
      );
      setSavedKey(key);
      notify.success("已保存到资产");
    } catch (error) {
      notify.error("保存失败", errorText(error));
    } finally {
      setSaving(false);
    }
  };

  const startEdit = () => {
    setDraft({ ...view });
    setEditing(true);
  };

  const finishEdit = async () => {
    if (!draft.title.trim() || !draft.prompt.trim() || saving) return;
    const next = { ...draft };
    setEdited(next);
    setEditing(false);
    await saveAsset(next);
  };

  return (
    <div className="mt-3 overflow-hidden rounded-xl border border-border/70 bg-card/50">
      <div className="flex flex-wrap items-center gap-2 border-b border-border/60 px-3.5 py-2">
        <span className="text-[10.5px] font-medium tracking-[0.02em] text-muted-foreground">
          提示词卡
        </span>
        {view.model ? (
          <span className="rounded bg-muted/60 px-1.5 py-0.5 font-mono text-[9.5px] text-muted-foreground">
            {view.model}
          </span>
        ) : null}
        <div className="ml-auto flex items-center gap-1.5 text-[10px] text-muted-foreground/80">
          {view.ratio ? <span>{view.ratio}</span> : null}
          {view.ratio && view.resolution ? <span className="opacity-40">·</span> : null}
          {view.resolution ? <span>{view.resolution}</span> : null}
        </div>
      </div>

      <div className="px-3.5 py-3">
        {editing ? (
          <div className="space-y-2.5">
            <Input
              value={draft.title}
              onChange={(event) => setDraft((value) => ({ ...value, title: event.target.value }))}
              placeholder="标题"
              className="h-8 text-[12px]"
            />
            <div className="grid grid-cols-3 gap-2">
              <Input
                value={draft.model}
                onChange={(event) => setDraft((value) => ({ ...value, model: event.target.value }))}
                placeholder="模型"
                className="h-8 text-[11px]"
              />
              <Input
                value={draft.ratio}
                onChange={(event) => setDraft((value) => ({ ...value, ratio: event.target.value }))}
                placeholder="画幅"
                className="h-8 text-[11px]"
              />
              <Input
                value={draft.resolution}
                onChange={(event) =>
                  setDraft((value) => ({ ...value, resolution: event.target.value }))
                }
                placeholder="分辨率"
                className="h-8 text-[11px]"
              />
            </div>
            <Textarea
              rows={6}
              value={draft.prompt}
              onChange={(event) => setDraft((value) => ({ ...value, prompt: event.target.value }))}
              placeholder="提示词正文"
              className="text-[12px] leading-relaxed"
            />
            <Textarea
              rows={2}
              value={draft.negative}
              onChange={(event) =>
                setDraft((value) => ({ ...value, negative: event.target.value }))
              }
              placeholder="负面提示词（可选）"
              className="text-[11.5px] leading-relaxed"
            />
            <Input
              value={draft.notes}
              onChange={(event) => setDraft((value) => ({ ...value, notes: event.target.value }))}
              placeholder="备注（可选）"
              className="h-8 text-[11px]"
            />
          </div>
        ) : (
          <>
            <div className="text-[13px] font-medium leading-snug">{view.title}</div>
            <p className="mt-2 whitespace-pre-wrap text-[12.5px] leading-[1.8] text-foreground/90">
              {view.prompt}
            </p>
            {view.negative ? (
              <div className="mt-2.5 rounded-lg bg-muted/35 px-2.5 py-2">
                <div className="text-[9.5px] text-muted-foreground/70">负面提示词</div>
                <p className="mt-0.5 whitespace-pre-wrap text-[11.5px] leading-relaxed text-muted-foreground">
                  {view.negative}
                </p>
              </div>
            ) : null}
            {view.notes ? (
              <p className="mt-2 text-[11px] leading-relaxed text-muted-foreground">{view.notes}</p>
            ) : null}
          </>
        )}
      </div>

      {editing ? (
        <div className="flex items-center gap-1 border-t border-border/60 px-2 py-1.5">
          <Button
            size="sm"
            variant="ghost"
            className="h-7 px-2 text-[11px]"
            onClick={() => setEditing(false)}
          >
            <X className="size-3.5" /> 取消
          </Button>
          <Button
            size="sm"
            variant="outline"
            className="ml-auto h-7 px-2 text-[11px]"
            disabled={saving || !draft.title.trim() || !draft.prompt.trim()}
            onClick={() => void finishEdit()}
          >
            {saving ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <BookmarkPlus className="size-3.5" />
            )}
            保存为资产
          </Button>
        </div>
      ) : (
        <div className="flex flex-wrap items-center gap-0.5 border-t border-border/60 px-2 py-1.5">
          <Button size="sm" variant="ghost" className="h-7 px-2 text-[11px]" onClick={() => void copy()}>
            <Copy className="size-3.5" /> 复制
          </Button>
          <Button
            size="sm"
            variant="ghost"
            className="h-7 px-2 text-[11px]"
            onClick={() => setPendingDraft(content)}
          >
            <PenLine className="size-3.5" /> 填入输入框
          </Button>
          <Button
            size="sm"
            variant="ghost"
            className="h-7 px-2 text-[11px]"
            onClick={startEdit}
          >
            <Pencil className="size-3.5" /> 编辑
          </Button>
          <Button
            size="sm"
            variant="ghost"
            className="h-7 px-2 text-[11px]"
            disabled={saving || isSaved}
            onClick={() => void saveAsset(view)}
          >
            {saving ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : isSaved ? (
              <Check className="size-3.5" />
            ) : (
              <BookmarkPlus className="size-3.5" />
            )}
            {isSaved ? "已保存" : "存为资产"}
          </Button>
          <Button
            size="sm"
            variant="outline"
            className="ml-auto h-7 px-2 text-[11px]"
            disabled={!conversationId}
            onClick={() => setWorkflowOpen(true)}
          >
            <Workflow className="size-3.5" /> 选择工作流并生成
          </Button>
        </div>
      )}

      <WorkflowRunDialog
        open={workflowOpen}
        onOpenChange={setWorkflowOpen}
        conversationId={conversationId ?? ""}
        prompt={view.prompt}
        negative={view.negative}
        aspectRatio={view.ratio}
        resolution={view.resolution}
        model={view.model}
      />
    </div>
  );
}
