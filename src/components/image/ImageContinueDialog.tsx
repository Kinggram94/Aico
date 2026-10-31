import { useEffect, useMemo, useState } from "react";
import { Loader2, Play, Wand2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { api } from "@/lib/api";
import {
  continueCandidates,
  pickContinueWorkflow,
  planContinueMedia,
  type ImageContinueMode,
} from "@/lib/imageContinue";
import { errorText, notify } from "@/lib/toast";
import { useChatStore } from "@/stores/chatStore";
import { useConfigStore } from "@/stores/configStore";
import { useUIStore } from "@/stores/uiStore";
import type { ImageContinueSource } from "@/stores/imageContinueStore";
import type { LocalWorkflow } from "@/types";
import { ImageContinueFields } from "./ImageContinueFields";

interface ImageContinueDialogProps {
  source: ImageContinueSource;
  onClose: () => void;
}

export function ImageContinueDialog({ source, onClose }: ImageContinueDialogProps) {
  const comfy = useConfigStore((state) => state.settings.comfyui);
  const [workflows, setWorkflows] = useState<LocalWorkflow[]>([]);
  const [loading, setLoading] = useState(true);
  const [mode, setMode] = useState<ImageContinueMode>(source.mode ?? "vary");
  const [filename, setFilename] = useState("");
  const [prompt, setPrompt] = useState(source.prompt ?? "");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    void api
      .listLocalWorkflows()
      .then((items) => {
        if (!cancelled) setWorkflows(items);
      })
      .catch((error) => {
        if (!cancelled) notify.error("读取工作流失败", errorText(error));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    setPrompt(mode === "vary" ? source.prompt ?? "" : "");
  }, [mode, source.prompt]);

  const candidates = useMemo(
    () => continueCandidates(workflows, mode),
    [workflows, mode],
  );

  useEffect(() => {
    if (loading) return;
    if (candidates.some((workflow) => workflow.filename === filename)) return;
    const next = pickContinueWorkflow(workflows, mode, source.workflowFilename, {
      defaultImageWorkflow: comfy.defaultImageWorkflow,
      defaultEditWorkflow: comfy.defaultEditWorkflow,
      defaultUpscaleWorkflow: comfy.defaultUpscaleWorkflow,
    });
    setFilename(next?.filename ?? "");
  }, [candidates, comfy, filename, loading, mode, source.workflowFilename, workflows]);

  const selected = useMemo(
    () => candidates.find((workflow) => workflow.filename === filename) ?? null,
    [candidates, filename],
  );
  const plan = useMemo(() => planContinueMedia(selected, mode), [selected, mode]);
  const canSubmit = Boolean(
    selected &&
      !plan.error &&
      !loading &&
      !busy &&
      (mode !== "edit" || prompt.trim().length > 0),
  );

  const submit = async () => {
    if (!selected || !canSubmit) return;
    setBusy(true);
    try {
      let assetId = source.assetId;
      let attachmentId = source.attachmentId;
      if (!assetId && !attachmentId) {
        const attachment = await api.saveAttachment(source.path);
        attachmentId = attachment.id;
      }
      const conversation = await useChatStore.getState().createConversation({
        title: `继续创作 · ${source.name}`.slice(0, 60),
      });
      if (source.projectId) {
        await api
          .setConversationProject(conversation.id, source.projectId)
          .catch(() => undefined);
        void useChatStore.getState().loadConversations();
      }
      await useChatStore.getState().runWorkflow({
        conversationId: conversation.id,
        filename: selected.filename,
        prompt: prompt.trim(),
        negativePrompt: source.negativePrompt?.trim() || undefined,
        media: plan.target
          ? [{ slot: plan.target.nodeId, assetId, attachmentId }]
          : [],
        attachmentIds: attachmentId ? [attachmentId] : [],
        source: {
          assetId: source.assetId,
          attachmentId: source.attachmentId,
          name: source.name,
          projectId: source.projectId,
        },
      });
      useUIStore.getState().setView("chat");
      notify.success("已提交继续创作", selected.name);
      onClose();
    } catch (error) {
      notify.error("继续创作失败", error);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open && !busy) onClose();
      }}
    >
      <DialogContent className="max-w-lg gap-0 p-0">
        <DialogHeader className="border-b border-border/70 px-6 py-4 pr-14">
          <DialogTitle className="flex items-center gap-2 text-[15px]">
            <Wand2 className="size-4" /> 继续创作
          </DialogTitle>
          <DialogDescription className="text-[10.5px]">
            基于「{source.name}」生成新结果，完成后自动进入资产库并沿用原项目。
          </DialogDescription>
        </DialogHeader>

        <ImageContinueFields
          source={source}
          mode={mode}
          onMode={setMode}
          candidates={candidates}
          loading={loading}
          filename={filename}
          onFilename={setFilename}
          selected={selected}
          prompt={prompt}
          onPrompt={setPrompt}
          error={plan.error}
          busy={busy}
          onOpenSettings={() => {
            onClose();
            useUIStore.getState().openSettings("comfyui");
          }}
        />

        <div className="flex items-center gap-2 border-t border-border/70 px-6 py-3">
          <span className="min-w-0 flex-1 truncate text-[10px] text-muted-foreground/60">
            {source.name}
          </span>
          <Button variant="ghost" onClick={onClose} disabled={busy}>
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
