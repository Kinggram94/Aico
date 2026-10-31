import type { AudioVoice } from "@/types";

export function AudioSavedVoicePicker({
  voices,
  voiceId,
  selected,
  disabled,
  onChange,
}: {
  voices: AudioVoice[];
  voiceId: string;
  selected?: AudioVoice;
  disabled: boolean;
  onChange: (id: string) => void;
}) {
  return (
    <>
      <select
        value={voiceId}
        disabled={disabled || !voices.length}
        className="mt-2 h-8 w-full rounded-lg border border-border bg-background px-2 text-[12px] outline-none focus:border-borderhover disabled:opacity-50"
        onChange={(event) => onChange(event.target.value)}
      >
        {voices.length ? null : <option value="">暂无可用音色</option>}
        {voices.map((voice) => (
          <option key={voice.id} value={voice.id}>
            {voice.id}
            {voice.seconds ? ` · ${voice.seconds.toFixed(1)} 秒` : ""}
            {voice.saved ? "" : " · 临时"}
          </option>
        ))}
      </select>
      <p className="mt-1.5 text-[10.5px] leading-relaxed text-muted-foreground">
        {selected?.description ||
          (voices.length
            ? "使用音色库里的音色，不需要再上传参考音频。"
            : "在克隆或指导里保存音色后会出现在这里。")}
      </p>
    </>
  );
}
