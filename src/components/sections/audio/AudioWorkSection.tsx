import type { AudioOutput } from "@/types";
import { AudioOutputList } from "./AudioOutputList";
import { AUDIO_MODE_LABEL } from "./audioUi";

export function AudioWorkSection({
  outputs,
  query,
  activePath,
  playing,
  elapsed,
  duration,
  onPlay,
  onReveal,
  onDeleted,
  onUseAsReference,
  onSendToConvert,
  onRenamed,
  onVoiceSaved,
}: {
  outputs: AudioOutput[];
  query: string;
  activePath: string | null;
  playing: boolean;
  elapsed: number;
  duration: number;
  onPlay: (output: AudioOutput) => void;
  onReveal: (path: string) => void;
  onDeleted: (path: string) => void;
  onUseAsReference: (output: AudioOutput) => void;
  onSendToConvert: (output: AudioOutput) => void;
  onRenamed: () => void;
  onVoiceSaved: () => void;
}) {
  const keyword = query.trim().toLowerCase();
  const filtered = keyword
    ? outputs.filter((output) =>
        [output.label, output.text, AUDIO_MODE_LABEL[output.mode]]
          .join("\n")
          .toLowerCase()
          .includes(keyword),
      )
    : outputs;

  return (
    <section>
      <div className="mb-2 text-[13px] font-medium text-muted-foreground">
        作品 {filtered.length ? `· ${filtered.length}` : ""}
      </div>
      <AudioOutputList
        outputs={filtered}
        query={keyword}
        activePath={activePath}
        playing={playing}
        elapsed={elapsed}
        duration={duration}
        onPlay={onPlay}
        onReveal={onReveal}
        onDeleted={onDeleted}
        onUseAsReference={onUseAsReference}
        onSendToConvert={onSendToConvert}
        onRenamed={onRenamed}
        onVoiceSaved={onVoiceSaved}
      />
    </section>
  );
}
