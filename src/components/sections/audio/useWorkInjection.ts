import { useRef, useState } from "react";
import type { AudioImportedReference, AudioOutput } from "@/types";
import type { AudioTab } from "./AudioTabs";
import { outputReference } from "./audioUi";

export interface WorkInjection {
  target: "clone" | "convert";
  reference: AudioImportedReference;
  text: string;
  token: number;
}

export function useWorkInjection(setTab: (tab: AudioTab) => void) {
  const [injection, setInjection] = useState<WorkInjection | null>(null);
  const token = useRef(0);

  const send = (output: AudioOutput, target: "clone" | "convert") => {
    if (!output.outputPath) return;
    token.current += 1;
    setInjection({
      target,
      reference: outputReference(output),
      text: output.text,
      token: token.current,
    });
    setTab(target);
  };

  return {
    clone: injection?.target === "clone" ? injection : null,
    convert: injection?.target === "convert" ? injection : null,
    useAsReference: (output: AudioOutput) => send(output, "clone"),
    sendToConvert: (output: AudioOutput) => send(output, "convert"),
  };
}
