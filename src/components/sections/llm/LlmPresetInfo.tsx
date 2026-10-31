import { EditorSection, Field, SelectInput, TextInput } from "./LlmPresetFields";
import type { LlmEngine, LlmProfile } from "@/types";

type Patch = (patch: Partial<LlmProfile>) => void;

export function LlmPresetInfo({
  profile,
  patch,
  engines,
  nameDraft,
  onNameChange,
}: {
  profile: LlmProfile;
  patch: Patch;
  engines: LlmEngine[];
  nameDraft: string;
  onNameChange: (value: string) => void;
}) {
  return (
    <EditorSection
      no="01"
      title="预设信息"
    >
      <Field label="预设名称">
        <TextInput
          value={nameDraft}
          placeholder="未命名预设"
          onChange={(value) => {
            onNameChange(value);
            patch({ name: value });
          }}
        />
      </Field>
      <Field label="监听地址" flag="--host">
        <TextInput value={profile.host} onChange={(value) => patch({ host: value })} />
      </Field>
      <Field label="服务端口" flag="--port">
        <input
          type="number"
          value={profile.port}
          onChange={(event) => {
            const parsed = Number(event.target.value);
            if (Number.isFinite(parsed) && parsed > 0 && parsed < 65536) {
              patch({ port: parsed });
            }
          }}
          className="h-8 w-full rounded-md border border-border/70 bg-background/70 px-2.5 text-right font-mono text-[12.5px] outline-none focus:border-foreground/30"
        />
      </Field>
      <Field label="说明">
        <TextInput
          value={profile.description}
          placeholder="可选"
          onChange={(value) => patch({ description: value })}
        />
      </Field>
      <Field label="推理引擎">
        <SelectInput
          value={profile.engineId ?? ""}
          onChange={(value) => patch({ engineId: value || null })}
          options={[
            { value: "", label: "跟随默认引擎" },
            ...engines.map((engine) => ({
              value: engine.id,
              label: engine.name,
            })),
          ]}
        />
      </Field>
    </EditorSection>
  );
}
