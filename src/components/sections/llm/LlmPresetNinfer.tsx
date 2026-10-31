import { EditorSection, Field, NumInput, SelectInput, TextInput, ToggleBox } from "./LlmPresetFields";
import { LlmPresetNinferMore } from "./LlmPresetNinferMore";
import type { LlmProfile } from "@/types";

type Patch = (patch: Partial<LlmProfile>) => void;

const NINFER_KV_DTYPES = [
  "bf16",
  "int8",
  "fp8",
  "rk8v4",
  "rk4v4",
  "rk4v4-e8",
  "rk2v4-e8",
  "nvfp4",
  "k8v4",
];
const NINFER_CUDA_POLICIES = ["default", "mixed", "strict"];
const NINFER_REASONING_EFFORTS = ["high", "xhigh", "medium", "low", "minimal", "none"];

export function LlmPresetNinfer({
  profile,
  patch,
  kvmem,
}: {
  profile: LlmProfile;
  patch: Patch;
  kvmem: boolean;
}) {
  const num = (key: keyof LlmProfile) => (value: number | undefined) =>
    patch({ [key]: value } as Partial<LlmProfile>);
  const str = (key: keyof LlmProfile) => (value: string) =>
    patch({ [key]: value } as Partial<LlmProfile>);

  const currentKv = (profile.kvDtype || "k8v4").toLowerCase();
  const kvCustom = !NINFER_KV_DTYPES.includes(currentKv);

  return (
    <>
      <EditorSection no="02" title="性能参数">
        <Field label="上下文长度" flag="--max-context">
          <NumInput value={profile.contextSize} min={512} step={512} onChange={num("contextSize")} />
        </Field>
        <Field label="并行槽位" flag="--parallel">
          <NumInput value={profile.parallel} min={1} max={8} onChange={(v) => patch({ parallel: v ?? 1 })} />
        </Field>
        <Field label="Prefill 分块步长" flag="--prefill-chunk">
          <NumInput value={profile.prefillChunk ?? 512} min={128} step={128} onChange={num("prefillChunk")} />
        </Field>
        <Field label="快速预填内核" flag="--fast-prefill-kernel">
          <ToggleBox
            value={Boolean(profile.fastPrefillKernel)}
            onChange={(v) => patch({ fastPrefillKernel: v })}
          />
        </Field>
        <Field label="CUDA 显卡序号" flag="--device">
          <NumInput value={profile.deviceIndex ?? 0} min={0} onChange={(v) => patch({ deviceIndex: v ?? 0 })} />
        </Field>
        <Field label="显存分配策略" flag={kvmem ? "KVMem 专属托管" : "--cuda-memory-policy"}>
          {kvmem ? (
            <TextInput value="KVMem 独占托管 (自动)" onChange={() => undefined} />
          ) : (
            <SelectInput
              value={profile.cudaMemoryPolicy || "default"}
              onChange={str("cudaMemoryPolicy")}
              options={NINFER_CUDA_POLICIES.map((value) => ({ value, label: value }))}
            />
          )}
        </Field>
        <Field label="CUDA Graph 预留 (MiB)" flag="--cuda-graph-allowance-mib">
          <NumInput value={profile.cudaGraphAllowanceMib ?? undefined} min={0} step={8} onChange={num("cudaGraphAllowanceMib")} />
        </Field>
      </EditorSection>

      <EditorSection no="03" title="高级选项">
        <Field label="KV 缓存格式" flag="--kv-dtype">
          <SelectInput
            value={currentKv}
            onChange={str("kvDtype")}
            options={[
              ...(kvCustom && profile.kvDtype
                ? [{ value: profile.kvDtype, label: profile.kvDtype }]
                : []),
              ...NINFER_KV_DTYPES.map((value) => ({ value, label: value })),
            ]}
          />
        </Field>
        {kvmem ? (
          <>
            <Field label="GPU 历史 KV 预算" flag="--kvmem-budget">
              <NumInput value={profile.kvmemBudget ?? 36864} min={1024} step={1024} onChange={num("kvmemBudget")} />
            </Field>
            <Field label="GPU 生成预留显存" flag="--kvmem-gen-reserve">
              <NumInput value={profile.kvmemGenReserve ?? 16384} min={512} step={512} onChange={num("kvmemGenReserve")} />
            </Field>
            <Field label="主机内存配额 (MiB)" flag="--kvmem-host-mib">
              <NumInput value={profile.kvmemHostMib ?? 16384} min={1024} step={1024} onChange={num("kvmemHostMib")} />
            </Field>
            <Field label="历史会话保持数量" flag="--kvmem-sessions">
              <NumInput value={profile.kvmemSessions ?? 1} min={1} max={16} onChange={num("kvmemSessions")} />
            </Field>
          </>
        ) : (
          <>
            <Field label="系统内存借用 (MiB)" flag="--host-cache-mib">
              <NumInput value={profile.hostCacheMib ?? 8192} min={0} step={512} onChange={num("hostCacheMib")} />
            </Field>
            <Field label="KV 缓存总上限" flag="--kv-capacity">
              <NumInput value={profile.kvCapacity ?? 32768} min={1024} step={1024} onChange={num("kvCapacity")} />
            </Field>
            <Field label="GPU 状态快照槽位" flag="--device-snapshot-slots">
              <NumInput value={profile.deviceSnapshotSlots ?? undefined} min={0} onChange={num("deviceSnapshotSlots")} />
            </Field>
          </>
        )}
        <Field label="GDN 状态 FP16" flag="--gdn-state-fp16">
          <ToggleBox
            value={profile.gdnStateFp16 ?? true}
            onChange={(v) => patch({ gdnStateFp16: v })}
          />
        </Field>
        {!kvmem ? (
          <Field label="混合前缀缓存优化" flag="--use-alt-prefix-caching">
            <ToggleBox
              value={profile.useAltPrefixCaching ?? true}
              onChange={(v) => patch({ useAltPrefixCaching: v })}
            />
          </Field>
        ) : null}
      </EditorSection>

      <EditorSection no="04" title="推理设置">
        <Field label="思考强度" flag="--default-reasoning-effort">
          <SelectInput
            value={NINFER_REASONING_EFFORTS.includes(profile.reasoningEffort) ? profile.reasoningEffort : "medium"}
            onChange={str("reasoningEffort")}
            options={NINFER_REASONING_EFFORTS.map((value) => ({ value, label: value }))}
          />
        </Field>
        <Field label="输出上限" flag="--default-max-tokens · 0=不限">
          <NumInput value={profile.defaultMaxTokens ?? 0} min={0} onChange={(v) => patch({ defaultMaxTokens: v ?? 0 })} />
        </Field>
        <Field label="保留历史思考" flag="--preserve-thinking">
          <ToggleBox value={profile.preserveThinking ?? true} onChange={(v) => patch({ preserveThinking: v })} />
        </Field>
      </EditorSection>
      <LlmPresetNinferMore profile={profile} patch={patch} />
    </>
  );
}
