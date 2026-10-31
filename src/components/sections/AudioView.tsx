import { useState } from "react";
import { openPath } from "@tauri-apps/plugin-opener";
import { notify } from "@/lib/toast";
import { useUIStore } from "@/stores/uiStore";
import { AudioConvertPanel } from "./audio/AudioConvertPanel";
import { AudioGate } from "./audio/AudioGate";
import { AudioPreviewCard } from "./audio/AudioPreviewCard";
import { AudioSpeechForm } from "./audio/AudioSpeechForm";
import { AudioTabs, type AudioTab } from "./audio/AudioTabs";
import { AudioVoiceLibrary } from "./audio/AudioVoiceLibrary";
import type { AudioConvertPayload, AudioFormPayload } from "./audio/audioFormTypes";
import { audioParentDir } from "./audio/audioUi";
import { useAudioEngine } from "./audio/useAudioEngine";
import { useAudioGeneration } from "./audio/useAudioGeneration";
import { useAudioOutputs } from "./audio/useAudioOutputs";
import { useAudioPlayback } from "./audio/useAudioPlayback";
import { useWorkInjection } from "./audio/useWorkInjection";

export function AudioView() {
  const [tab, setTab] = useState<AudioTab>("design");
  const [selectedVoiceId, setSelectedVoiceId] = useState<string | undefined>();
  const { status, action, start } = useAudioEngine();
  const {
    player,
    generating,
    cancelling,
    result,
    setResult,
    generate,
    convert,
    cancel,
  } = useAudioGeneration();
  const { outputs, refresh: refreshOutputs } = useAudioOutputs(
    status?.state === "running",
  );
  const works = useWorkInjection(setTab);
  const { compare, setCompare, playOutput, togglePath, seekPath } = useAudioPlayback(
    player,
    (output) => setResult(output),
  );

  const reveal = (path: string) => {
    void openPath(audioParentDir(path)).catch((error) =>
      notify.error("打开文件夹失败", error),
    );
  };

  const handleGenerate = async (payload: AudioFormPayload) => {
    await generate(payload);
    await refreshOutputs();
  };

  const handleConvert = async (payload: AudioConvertPayload) => {
    const output = await convert(payload);
    if (output?.outputPath) {
      setCompare({
        path: payload.source,
        duration: payload.sourceDuration ?? 0,
        text: payload.text ?? "",
        resultPath: output.outputPath,
      });
    }
    await refreshOutputs();
  };

  const handleDeletedOutput = (path: string) => {
    if (result?.outputPath === path) {
      setResult(null);
      player.stop();
    }
    void refreshOutputs();
  };

  const handleRenamed = async () => {
    const next = await refreshOutputs();
    if (!result?.outputPath) return;
    const match = next.find((item) => item.outputPath === result.outputPath);
    if (match) setResult(match);
  };

  const useVoice = (id: string) => {
    setSelectedVoiceId(id);
    setTab("clone");
  };

  const compareSource = compare && result?.outputPath === compare.resultPath ? compare : null;
  const openSettings = () => useUIStore.getState().openSettings("audio");
  const preview = (
    <div className="min-[1120px]:sticky min-[1120px]:top-2">
      <AudioPreviewCard
        output={result}
        recent={outputs.slice(0, 8)}
        generating={generating}
        cancelling={cancelling}
        playing={player.playing}
        playingPath={player.filePath}
        playerMode={player.mode}
        elapsed={player.elapsed}
        duration={player.duration}
        peaks={player.peaks}
        onCancel={cancel}
        compareSourcePath={compareSource?.path ?? null}
        compareSourceDuration={compareSource?.duration ?? 0}
        onPlayPath={togglePath}
        onSeek={seekPath}
        onReveal={reveal}
        onSelectRecent={playOutput}
      />
    </div>
  );

  if (status?.state !== "running") {
    return (
      <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
        <AudioGate
          status={status}
          starting={action === "start"}
          onStart={() => void start()}
          onSettings={openSettings}
        />
      </div>
    );
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto w-full max-w-[1060px] px-6 pb-6 pt-1">
          <AudioTabs active={tab} onChange={setTab} />

          <div
            className={
              tab === "library"
                ? "hidden"
                : "mt-4 grid items-start gap-5 min-[1120px]:grid-cols-[minmax(0,1fr)_318px]"
            }
          >
            <div>
              <div className={tab === "design" ? "" : "hidden"}>
                <AudioSpeechForm
                  mode="design"
                  generating={generating}
                  onGenerate={(payload) => void handleGenerate(payload)}
                />
              </div>
              <div className={tab === "clone" ? "" : "hidden"}>
                <AudioSpeechForm
                  mode="clone"
                  generating={generating}
                  initialVoiceId={selectedVoiceId}
                  initialReference={works.clone?.reference}
                  initialRefText={works.clone?.text}
                  initialReferenceToken={works.clone?.token}
                  onGenerate={(payload) => void handleGenerate(payload)}
                />
              </div>
              <div className={tab === "direction" ? "" : "hidden"}>
                <AudioSpeechForm
                  mode="direction"
                  generating={generating}
                  initialVoiceId={selectedVoiceId}
                  onGenerate={(payload) => void handleGenerate(payload)}
                />
              </div>
              <div className={tab === "convert" ? "" : "hidden"}>
                <AudioConvertPanel
                  generating={generating}
                  initialSource={works.convert?.reference}
                  initialSourceText={works.convert?.text}
                  initialSourceToken={works.convert?.token}
                  onConvert={(payload) => void handleConvert(payload)}
                />
              </div>
            </div>
            {preview}
          </div>

          {tab === "library" ? (
            <AudioVoiceLibrary
              outputs={outputs}
              activePath={result?.outputPath ?? null}
              playing={player.playing}
              elapsed={player.elapsed}
              duration={player.duration}
              onUseVoice={useVoice}
              onPlayOutput={playOutput}
              onRevealOutput={reveal}
              onDeletedOutput={handleDeletedOutput}
              onUseOutputAsReference={works.useAsReference}
              onSendOutputToConvert={works.sendToConvert}
              onRenamed={() => void handleRenamed()}
            />
          ) : null}
        </div>
      </div>
    </div>
  );
}
