import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { EditorSection, Field } from "./LlmPresetFields";
import type { LlmProfile } from "@/types";

type Patch = (patch: Partial<LlmProfile>) => void;

export function LlmPresetCustomArgs({
  no,
  profile,
  patch,
}: {
  no: string;
  profile: LlmProfile;
  patch: Patch;
}) {
  const [draft, setDraft] = useState(profile.extraArgs);
  const textarea = useRef<HTMLTextAreaElement>(null);
  const minHeight = profile.experimental ? 140 : 72;

  // Keep a local draft while editing: saves are async and a late response must
  // not rewrite the value and move the caret to the end.
  useEffect(() => {
    setDraft(profile.extraArgs);
  }, [profile.id]);

  useLayoutEffect(() => {
    const element = textarea.current;
    if (!element) return;
    element.style.height = "auto";
    element.style.height = `${Math.max(element.scrollHeight, minHeight)}px`;
  }, [draft, minHeight]);

  return (
    <EditorSection no={no} title="自定义注入">
      <div className="col-span-2 2xl:col-span-3">
        <Field label="Extra Arguments" flag="实验性">
          <textarea
            ref={textarea}
            value={draft}
            onChange={(event) => {
              const value = event.target.value;
              setDraft(value);
              patch({ extraArgs: value });
            }}
            rows={profile.experimental ? 6 : 3}
            style={{
              minHeight,
              maxHeight: "55vh",
              overflowY: "auto",
              resize: "none",
            }}
            className="w-full rounded-md border border-border/70 bg-background/70 px-2.5 py-2 font-mono text-[11.5px] outline-none focus:border-foreground/30"
            placeholder="--额外参数，例如 --spec mtp --max-context 65536"
          />
        </Field>
      </div>
    </EditorSection>
  );
}
