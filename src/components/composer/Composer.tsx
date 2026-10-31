import { useEffect, useRef, useState } from "react";
import { Plus, X } from "lucide-react";
import { useAutoGrow } from "@/hooks/useAutoGrow";
import { useAttachments } from "@/hooks/useAttachments";
import { preferredProvider } from "@/lib/providers";
import { notify } from "@/lib/toast";
import { useChatStore } from "@/stores/chatStore";
import { useConfigStore } from "@/stores/configStore";
import { useUIStore } from "@/stores/uiStore";
import type { Asset, ReasoningEffort, SkillMeta } from "@/types";
import { ContextPanel } from "@/components/context/ContextPanel";
import { AttachmentTray } from "./AttachmentTray";
import { ComposerAssetPicker } from "./ComposerAssetPicker";
import { ComposerModelPicker } from "./ComposerModelPicker";
import { ComposerSendButton } from "./ComposerSendButton";
import { ComposerShell } from "./ComposerShell";
import { ComposerSkillPicker } from "./ComposerSkillPicker";
import { PermissionPicker } from "./ComposerModes";

interface MentionState {
  start: number;
  query: string;
}

interface SelectedSkill {
  id: string;
  name: string;
}

export function Composer({ home = false }: { home?: boolean }) {
  const [text, setText] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [thinking, setThinking] = useState<ReasoningEffort>("auto");
  const [mention, setMention] = useState<MentionState | null>(null);
  const [skillMention, setSkillMention] = useState<MentionState | null>(null);
  const [selectedSkills, setSelectedSkills] = useState<SelectedSkill[]>([]);
  const [execute, setExecute] = useState(false);
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  const currentId = useChatStore((state) => state.currentId);
  const running = useChatStore((state) =>
    Boolean(state.currentId ? state.runs[state.currentId] : null),
  );
  const sending = useChatStore((state) =>
    state.currentId ? Boolean(state.sending[state.currentId]) : false,
  );
  const conversation = useChatStore(
    (state) =>
      state.conversations.find((item) => item.id === state.currentId) ?? null,
  );
  const providers = useConfigStore((state) => state.providers);
  const settings = useConfigStore((state) => state.settings);
  const setOnboardingOpen = useUIStore((state) => state.setOnboardingOpen);
  const pendingDraft = useUIStore((state) => state.pendingDraft);
  const setPendingDraft = useUIStore((state) => state.setPendingDraft);

  const {
    attachments,
    adding,
    dragging,
    pickFiles,
    addPaths,
    addClipboardImages,
    remove,
    clear,
  } = useAttachments();

  useAutoGrow(textareaRef, text);

  const roleId = conversation?.roleId ?? settings.chat.defaultRoleId;
  const promptRole = roleId === "prompt";
  const activeProvider = preferredProvider(
    providers,
    conversation?.providerId,
    settings.chat.defaultProviderId,
  );
  const toolsSupported = activeProvider?.requestFormat !== "codex_responses";

  useEffect(() => {
    setExecute(
      settings.agent.enabled ||
        roleId === "director" ||
        roleId === "storyboard" ||
        roleId === "prompt" ||
        roleId === "skill",
    );
  }, [conversation?.id, roleId, settings.agent.enabled]);

  useEffect(() => {
    setSelectedSkills([]);
  }, [conversation?.id]);

  useEffect(() => {
    // 会话没显式选过（或选了 Auto=跟随）时，显示 provider 配置的默认思考强度。
    const providerDefault =
      activeProvider?.reasoningEffort && activeProvider.reasoningEffort !== "auto"
        ? activeProvider.reasoningEffort
        : "auto";
    const stored = conversation?.reasoningEffort;
    setThinking(!stored || stored === "auto" ? providerDefault : stored);
  }, [conversation?.id, conversation?.reasoningEffort, activeProvider?.reasoningEffort]);

  useEffect(() => {
    if (pendingDraft === null) return;
    setText(pendingDraft);
    setPendingDraft(null);
    requestAnimationFrame(() => {
      textareaRef.current?.focus();
      const length = pendingDraft.length;
      textareaRef.current?.setSelectionRange(length, length);
    });
  }, [pendingDraft, setPendingDraft]);

  const busy = running || sending || submitting;

  const submit = async () => {
    // 运行中仍允许发送：Agent 模式会作为插话在步间注入（store 内分流）。
    if (sending || submitting) return;
    if (!text.trim() && !attachments.length) return;
    if (!providers.length) {
      notify.error("还没有可用的模型", "请先添加 API 供应商。");
      setOnboardingOpen(true);
      return;
    }
    if (execute && !toolsSupported) {
      notify.error(
        "当前 API 协议不支持工具调用",
        "请在设置中换用 OpenAI 兼容、Claude、Gemini 或 Ollama，或关闭本轮执行。",
      );
      return;
    }
    setSubmitting(true);
    try {
      const ok = await useChatStore.getState().send(text, attachments, {
        reasoningEffort: thinking,
        agentMode: promptRole ? true : execute,
        skillIds: selectedSkills.length
          ? selectedSkills.map((skill) => skill.id)
          : undefined,
      });
      if (ok) {
        setText("");
        setMention(null);
        setSkillMention(null);
        setSelectedSkills([]);
        clear();
        requestAnimationFrame(() => textareaRef.current?.focus());
      }
    } catch {
      /* the store already shows a toast */
    } finally {
      setSubmitting(false);
    }
  };

  const stop = () => {
    if (!currentId) return;
    void useChatStore.getState().cancel(currentId);
  };

  const onKeyDown = (event: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Escape" && (mention || skillMention)) {
      event.preventDefault();
      setMention(null);
      setSkillMention(null);
      return;
    }
    const sendWithModifier =
      settings.chat.sendShortcut === "ctrl_enter"
        ? event.key === "Enter" && (event.ctrlKey || event.metaKey)
        : event.key === "Enter" && !event.shiftKey;
    if (sendWithModifier) {
      event.preventDefault();
      void submit();
    }
  };

  const onChange = (event: React.ChangeEvent<HTMLTextAreaElement>) => {
    const value = event.target.value;
    setText(value);
    const caret = event.target.selectionStart ?? value.length;
    const before = value.slice(0, caret);
    const atMatch = before.match(/(?:^|\s)@([^\s@]*)$/);
    const slashMatch = before.match(/(?:^|\s)\/([^\s/]*)$/);
    const atStart = atMatch ? caret - atMatch[1].length - 1 : -1;
    const slashStart = slashMatch ? caret - slashMatch[1].length - 1 : -1;
    if (atMatch && atStart >= slashStart) {
      setMention({ start: atStart, query: atMatch[1] });
      setSkillMention(null);
    } else if (slashMatch) {
      setSkillMention({ start: slashStart, query: slashMatch[1] });
      setMention(null);
    } else {
      setMention(null);
      setSkillMention(null);
    }
  };

  const selectAsset = (asset: Asset) => {
    if (!mention) return;
    const end = mention.start + mention.query.length + 1;
    if (asset.kind === "image" || asset.kind === "video") {
      setText((value) => value.slice(0, mention.start) + value.slice(end));
      setMention(null);
      void addPaths([asset.path]);
      notify.success(
        asset.kind === "video" ? "已引用视频资产" : "已引用图片资产",
        asset.name,
      );
      return;
    }
    if (asset.kind === "prompt") {
      const inserted = asset.content;
      setText((value) => value.slice(0, mention.start) + inserted + value.slice(end));
      setMention(null);
      const position = mention.start + inserted.length;
      requestAnimationFrame(() => {
        textareaRef.current?.focus();
        textareaRef.current?.setSelectionRange(position, position);
      });
    }
  };

  const toggleSkill = (skill: SkillMeta) => {
    if (!skillMention) return;
    const end = skillMention.start + skillMention.query.length + 1;
    setText((value) => value.slice(0, skillMention.start) + value.slice(end));
    setSkillMention(null);
    setSelectedSkills((value) => {
      if (value.some((item) => item.id === skill.id)) {
        return value.filter((item) => item.id !== skill.id);
      }
      return [...value, { id: skill.id, name: skill.name }];
    });
    requestAnimationFrame(() => textareaRef.current?.focus());
  };

  const onPaste = (event: React.ClipboardEvent<HTMLTextAreaElement>) => {
    const files = Array.from(event.clipboardData.files).filter((file) =>
      file.type.startsWith("image/"),
    );
    if (files.length) {
      event.preventDefault();
      void addClipboardImages(files);
    }
  };

  const canSend = Boolean(text.trim() || attachments.length);

  return (
    <div className="relative w-full">
      {mention ? (
        <ComposerAssetPicker
          query={mention.query}
          onSelect={selectAsset}
          onClose={() => setMention(null)}
        />
      ) : null}
      {skillMention ? (
        <ComposerSkillPicker
          query={skillMention.query}
          selected={selectedSkills.map((skill) => skill.id)}
          onToggle={toggleSkill}
          onClose={() => setSkillMention(null)}
        />
      ) : null}
      <ComposerShell home={home} dragging={dragging}>
        <AttachmentTray
          attachments={attachments}
          adding={adding}
          onRemove={(id) => void remove(id)}
        />
        {selectedSkills.length ? (
          <div className="mb-1.5 flex flex-wrap items-center gap-1">
            <span className="text-[9.5px] text-muted-foreground/60">本轮技能</span>
            {selectedSkills.map((skill) => (
              <span
                key={skill.id}
                className="flex items-center gap-1 rounded-[4px] bg-muted/70 px-1.5 py-0.5 text-[10px] text-muted-foreground"
              >
                {skill.name}
                <button
                  type="button"
                  className="rounded p-0.5 hover:bg-background/70 hover:text-foreground"
                  onClick={() =>
                    setSelectedSkills((value) =>
                      value.filter((item) => item.id !== skill.id),
                    )
                  }
                  aria-label={`移除技能 ${skill.name}`}
                >
                  <X className="size-2.5" />
                </button>
              </span>
            ))}
          </div>
        ) : null}
        <textarea
          ref={textareaRef}
          value={text}
          onChange={onChange}
          onKeyDown={onKeyDown}
          onPaste={onPaste}
          rows={1}
          placeholder={
            providers.length
              ? "向 Aico 提问，@ 引用资产，/ 调用技能"
              : "先添加模型，然后开始创作…"
          }
          className={`max-h-[200px] ${home ? "min-h-[30px]" : "min-h-[36px]"} w-full resize-none bg-transparent leading-6 text-[14px] text-foreground outline-none placeholder:text-placeholder`}
        />

        <div className="mt-auto flex items-center gap-1.5 pt-0.5">
          <button
            type="button"
            title="添加图片或文本文件"
            onClick={() => void pickFiles()}
            className="composer-chip size-7 shrink-0 justify-center p-0"
          >
            <Plus className="size-3.5" strokeWidth={1.7} />
          </button>
          <PermissionPicker />
          <div className="ml-auto flex items-center gap-1.5">
            <ContextPanel draft={text} compact />
            <ComposerModelPicker value={thinking} onChange={setThinking} />
            <ComposerSendButton
              running={running}
              busy={busy}
              sending={sending}
              submitting={submitting}
              canSend={canSend}
              onSend={() => void submit()}
              onStop={stop}
            />
          </div>
        </div>
      </ComposerShell>
    </div>
  );
}
