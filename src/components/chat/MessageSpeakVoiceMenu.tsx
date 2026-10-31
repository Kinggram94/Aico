import { Check, ChevronDown } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import type { AudioVoice } from "@/types";

export function MessageSpeakVoiceMenu({
  voiceId,
  defaultVoiceId,
  voices,
  onOpen,
  onSelect,
}: {
  voiceId: string;
  defaultVoiceId: string;
  voices: AudioVoice[];
  onOpen: () => void;
  onSelect: (id: string) => void;
}) {
  return (
    <DropdownMenu onOpenChange={(open) => open && onOpen()}>
      <DropdownMenuTrigger asChild>
        <Button
          variant="ghost"
          size="iconSm"
          className="w-4 px-0"
          aria-label="选择朗读音色"
          title="选择朗读音色"
        >
          <ChevronDown className="size-3" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="max-h-72 w-56 overflow-y-auto">
        <DropdownMenuLabel>朗读音色</DropdownMenuLabel>
        <DropdownMenuItem onClick={() => onSelect("")}>
          <Check
            className={voiceId ? "size-3.5 opacity-0" : "size-3.5 text-foreground"}
          />
          <span className="min-w-0 flex-1 truncate">
            默认{defaultVoiceId ? ` · ${defaultVoiceId}` : "（未设置）"}
          </span>
        </DropdownMenuItem>
        {voices.length ? <DropdownMenuSeparator /> : null}
        {voices.map((voice) => (
          <DropdownMenuItem key={voice.id} onClick={() => onSelect(voice.id)}>
            <Check
              className={
                voiceId === voice.id
                  ? "size-3.5 text-foreground"
                  : "size-3.5 opacity-0"
              }
            />
            <span className="min-w-0 flex-1 truncate">{voice.id}</span>
            {voice.saved ? null : (
              <span className="shrink-0 text-[9px] text-muted-foreground">
                临时
              </span>
            )}
          </DropdownMenuItem>
        ))}
        {!voices.length ? (
          <DropdownMenuItem disabled>音色库为空或引擎未启动</DropdownMenuItem>
        ) : null}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
