import { EditorSection, Field, NumInput, SelectInput, ToggleBox } from "./LlmPresetFields";
import type { LlmProfile } from "@/types";

type Patch = (patch: Partial<LlmProfile>) => void;

export function LlmPresetNinferMore({
  profile,
  patch,
}: {
  profile: LlmProfile;
  patch: Patch;
}) {
  const num = (key: keyof LlmProfile) => (value: number | undefined) =>
    patch({ [key]: value } as Partial<LlmProfile>);
  const str = (key: keyof LlmProfile) => (value: string) =>
    patch({ [key]: value } as Partial<LlmProfile>);

  return (
    <>
      <EditorSection no="05" title="采样控制">
        <Field label="Temperature" flag="--temperature">
          <NumInput value={profile.temperature} step={0.01} onChange={(v) => patch({ temperature: v ?? 0.7 })} />
        </Field>
        <Field label="Top-P" flag="--top-p">
          <NumInput value={profile.topP} step={0.01} onChange={(v) => patch({ topP: v ?? 0.9 })} />
        </Field>
        <Field label="Min-P" flag="--min-p">
          <NumInput value={profile.minP} step={0.01} onChange={(v) => patch({ minP: v ?? 0 })} />
        </Field>
        <Field label="Top-K" flag="--top-k">
          <NumInput value={profile.topK ?? 20} min={0} max={128} onChange={(v) => patch({ topK: v ?? 20 })} />
        </Field>
        <Field label="随机种子" flag="--seed">
          <NumInput value={profile.seed ?? 42} onChange={(v) => patch({ seed: v ?? 42 })} />
        </Field>
        <Field label="Repeat Penalty" flag="--repeat-penalty">
          <NumInput value={profile.repeatPenalty} step={0.01} onChange={(v) => patch({ repeatPenalty: v ?? 1 })} />
        </Field>
      </EditorSection>

      <EditorSection no="06" title="图片与视频">
        <Field label="启用图片与视频输入" flag="--vision">
          <ToggleBox value={profile.vision ?? false} onChange={(v) => patch({ vision: v })} />
        </Field>
        <Field label="快捷开启 CPU 视觉" flag="--vision-cpu">
          <ToggleBox value={profile.visionCpu ?? false} onChange={(v) => patch({ visionCpu: v })} />
        </Field>
        <Field label="视觉组件放置位置" flag="--vision-residency">
          <SelectInput
            value={profile.visionResidency ?? "cpu"}
            onChange={str("visionResidency")}
            options={[
              { value: "cpu", label: "仅 CPU (cpu)" },
              { value: "resident", label: "常驻 GPU (resident)" },
              { value: "overlay", label: "叠加 (overlay)" },
            ]}
          />
        </Field>
        <Field label="视觉 Token 上限" flag="--vision-max-merged">
          <NumInput value={profile.visionMaxMerged ?? undefined} onChange={num("visionMaxMerged")} />
        </Field>
        <Field label="媒体缓存 MiB" flag="--media-cache-mib">
          <NumInput value={profile.mediaCacheMib ?? undefined} onChange={num("mediaCacheMib")} />
        </Field>
        <Field label="活跃媒体预算 MiB" flag="--media-live-mib">
          <NumInput value={profile.mediaLiveMib ?? undefined} onChange={num("mediaLiveMib")} />
        </Field>
      </EditorSection>

      <EditorSection no="07" title="推测解码 / MTP (Speculative)">
        <Field label="MTP 多Token投机采样" flag="--spec mtp">
          <ToggleBox value={profile.specMtp ?? profile.mtp ?? false} onChange={(v) => patch({ specMtp: v })} />
        </Field>
        <Field label="自适应草稿衰减" flag="--adaptive-mtp">
          <ToggleBox value={profile.adaptiveMtp ?? false} onChange={(v) => patch({ adaptiveMtp: v })} />
        </Field>
        <Field label="MTP 草稿步长" flag="--draft-tokens">
          <NumInput value={profile.draftTokens ?? undefined} min={1} max={15} onChange={num("draftTokens")} />
        </Field>
        <Field label="N-gram 匹配步长" flag="--ngram-draft-tokens">
          <NumInput value={profile.ngramDraftTokens ?? undefined} min={1} max={63} onChange={num("ngramDraftTokens")} />
        </Field>
      </EditorSection>
    </>
  );
}
