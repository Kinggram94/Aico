import { EditorSection, Field, NumInput, SelectInput, TextInput, ToggleBox } from "./LlmPresetFields";
import type { LlmProfile } from "@/types";

type Patch = (patch: Partial<LlmProfile>) => void;

export function LlmPresetLlama({ profile, patch }: { profile: LlmProfile; patch: Patch }) {
  const num = (key: keyof LlmProfile) => (value: number | undefined) =>
    patch({ [key]: value } as Partial<LlmProfile>);
  const str = (key: keyof LlmProfile) => (value: string) =>
    patch({ [key]: value } as Partial<LlmProfile>);

  return (
    <>
      <EditorSection no="02" title="加载与上下文">
        <Field label="GPU 层数" flag="-ngl">
          <NumInput value={profile.gpuLayers} min={0} onChange={(v) => patch({ gpuLayers: v ?? 0 })} />
        </Field>
        <Field label="上下文窗口" flag="-c">
          <NumInput value={profile.contextSize} min={256} step={256} onChange={num("contextSize")} />
        </Field>
        <Field label="线程数" flag="-t">
          <NumInput value={profile.threads} min={1} onChange={(v) => patch({ threads: v ?? 8 })} />
        </Field>
        <Field label="并行槽位" flag="-np">
          <NumInput value={profile.parallel} min={1} onChange={(v) => patch({ parallel: v ?? 1 })} />
        </Field>
        <Field label="批处理" flag="-b / -ub">
          <div className="flex gap-1.5">
            <NumInput value={profile.batchSize} onChange={(v) => patch({ batchSize: v ?? 512 })} />
            <NumInput value={profile.ubatchSize} onChange={(v) => patch({ ubatchSize: v ?? 256 })} />
          </div>
        </Field>
        <Field label="加载模式" flag="--load-mode">
          <SelectInput
            value={profile.loadMode}
            onChange={str("loadMode")}
            options={[
              { value: "mmap", label: "mmap 内存映射" },
              { value: "direct", label: "direct 直读" },
            ]}
          />
        </Field>
        <Field label="KV 类型 K" flag="--cache-type-k">
          <TextInput value={profile.cacheTypeK} onChange={str("cacheTypeK")} />
        </Field>
        <Field label="KV 类型 V" flag="--cache-type-v">
          <TextInput value={profile.cacheTypeV} onChange={str("cacheTypeV")} />
        </Field>
        <Field label="Flash Attention" flag="--flash-attn">
          <ToggleBox value={profile.flashAttention} onChange={(v) => patch({ flashAttention: v })} />
        </Field>
        <Field label="Jinja 模板" flag="--jinja">
          <ToggleBox value={profile.jinja} onChange={(v) => patch({ jinja: v })} />
        </Field>
      </EditorSection>

      <EditorSection no="03" title="采样与推理">
        <Field label="温度" flag="--temp">
          <NumInput value={profile.temperature} step={0.05} onChange={(v) => patch({ temperature: v ?? 0.7 })} />
        </Field>
        <Field label="Top-P" flag="--top-p">
          <NumInput value={profile.topP} step={0.05} onChange={(v) => patch({ topP: v ?? 0.9 })} />
        </Field>
        <Field label="Min-P" flag="--min-p">
          <NumInput value={profile.minP} step={0.01} onChange={(v) => patch({ minP: v ?? 0.05 })} />
        </Field>
        <Field label="重复惩罚" flag="--repeat-penalty">
          <NumInput value={profile.repeatPenalty} step={0.05} onChange={(v) => patch({ repeatPenalty: v ?? 1.1 })} />
        </Field>
        <Field label="思维链" flag="--reasoning">
          <SelectInput
            value={profile.reasoning}
            onChange={str("reasoning")}
            options={[
              { value: "auto", label: "auto 自动" },
              { value: "on", label: "on 开启" },
              { value: "force-off", label: "off 关闭" },
            ]}
          />
        </Field>
        <Field label="思维强度" flag="--reasoning-effort">
          <TextInput value={profile.reasoningEffort} onChange={str("reasoningEffort")} />
        </Field>
      </EditorSection>

      <EditorSection no="04" title="视觉与投机解码">
        <Field label="视觉模型 (mmproj)" flag="--mmproj">
          <TextInput value={profile.mmprojPath ?? ""} placeholder="可选，模型文件路径" onChange={(v) => patch({ mmprojPath: v || null })} />
        </Field>
        <Field label="视觉不卸载" flag="--no-mmproj-offload">
          <ToggleBox value={profile.noMmprojOffload} onChange={(v) => patch({ noMmprojOffload: v })} />
        </Field>
        <Field label="MTP 投机采样" flag="--spec-type draft-mtp">
          <ToggleBox value={profile.mtp} onChange={(v) => patch({ mtp: v })} />
        </Field>
        <Field label="Draft 模型" flag="-md">
          <TextInput value={profile.mtpDraftPath ?? ""} placeholder="可选路径" onChange={(v) => patch({ mtpDraftPath: v || null })} />
        </Field>
        <Field label="Draft 最大步数" flag="--spec-draft-n-max">
          <NumInput value={profile.specDraftNMax} min={1} onChange={(v) => patch({ specDraftNMax: v ?? 3 })} />
        </Field>
      </EditorSection>
    </>
  );
}
