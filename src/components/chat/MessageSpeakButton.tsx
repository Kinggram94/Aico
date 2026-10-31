import { useEffect, useState } from "react";
import { Loader2, Square, Volume2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { speechText } from "@/lib/speechText";
import { notify } from "@/lib/toast";
import { useConfigStore } from "@/stores/configStore";
import { useReplySpeechStore } from "@/stores/replySpeechStore";
import type { AudioVoice } from "@/types";
import { MessageSpeakVoiceMenu } from "./MessageSpeakVoiceMenu";

const AUTO_READ_SESSION_START = Date.now();
const autoReadSpoken = new Set<string>();

export function MessageSpeakButton({
  content,
  assistant,
  messageId,
  messageCreatedAt,
  autoRead = false,
}: {
  content: string;
  assistant: boolean;
  messageId?: string;
  messageCreatedAt?: number;
  autoRead?: boolean;
}) {
  const [voices, setVoices] = useState<AudioVoice[]>([]);
  const [voiceId, setVoiceId] = useState("");
  const defaultVoiceId = useConfigStore((state) => state.settings.audio.defaultVoiceId);
  const effectiveVoice = voiceId || defaultVoiceId;
  const phase = useReplySpeechStore((state) =>
    messageId && state.messageId === messageId ? state.phase : "idle",
  );

  const loadVoices = async () => {
    try {
      setVoices(await api.audioListVoices());
    } catch {
      setVoices([]);
    }
  };

  const speak = () => {
    if (phase !== "idle") {
      useReplySpeechStore.getState().stopSpeech();
      return;
    }
    if (!messageId) return;
    if (!effectiveVoice) {
      notify.error("还没有设置 Aico 朗读音色", "在音坊 → 声音库点星标设置");
      return;
    }
    const text = speechText(content);
    if (!text) {
      notify.error("这条回复没有可朗读的文字");
      return;
    }
    useReplySpeechStore.getState().requestSpeak({
      text,
      voiceId: effectiveVoice,
      messageId,
    });
  };

  useEffect(() => {
    if (!autoRead || !assistant || !content.trim()) return;
    if (!messageId || !messageCreatedAt) return;
    if (messageCreatedAt < AUTO_READ_SESSION_START) return;
    if (autoReadSpoken.has(messageId)) return;
    if (!useConfigStore.getState().settings.audio.autoReadReplies) return;
    if (!effectiveVoice) return;
    const text = speechText(content);
    if (!text) return;
    autoReadSpoken.add(messageId);
    useReplySpeechStore.getState().requestSpeak({
      text,
      voiceId: effectiveVoice,
      messageId,
    });
  }, [autoRead, assistant, content, effectiveVoice, messageCreatedAt, messageId]);

  if (!assistant || !content.trim()) return null;

  return (
    <div className="flex items-center">
      <Button
        variant="ghost"
        size="iconSm"
        title={
          phase === "playing"
            ? "停止朗读"
            : phase === "loading"
              ? "取消朗读"
              : `朗读（${effectiveVoice || "未设置音色"}）`
        }
        onClick={speak}
      >
        {phase === "loading" ? (
          <Loader2 className="animate-spin" />
        ) : phase === "playing" ? (
          <Square />
        ) : (
          <Volume2 />
        )}
      </Button>
      <MessageSpeakVoiceMenu
        voiceId={voiceId}
        defaultVoiceId={defaultVoiceId}
        voices={voices}
        onOpen={() => void loadVoices()}
        onSelect={setVoiceId}
      />
    </div>
  );
}
