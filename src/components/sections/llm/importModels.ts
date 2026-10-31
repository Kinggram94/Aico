import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import type { LlmConfig, LlmModel } from "@/types";
import { ensureTemplates } from "./profileTemplates";

/** 弹出文件选择框导入 .gguf/.ninfer 模型，自动生成匹配的默认预设并入库。 */
export async function importModelFiles(
  onSave: (mutate: (draft: LlmConfig) => LlmConfig) => Promise<void>,
): Promise<void> {
  const picked = await api.llmPickFiles(["gguf", "ninfer"]);
  if (picked.length === 0) return;
  const metas = await Promise.all(
    picked.map(async (file) => ({
      file,
      meta: await api.llmInspectModel(file.path).catch(() => null),
    })),
  );
  let added = 0;
  await onSave((draft) => {
    const known = new Set(draft.models.map((model) => model.path.toLowerCase()));
    const models: LlmModel[] = [...draft.models];
    let profiles = draft.profiles;
    for (const { file, meta } of metas) {
      if (known.has(file.path.toLowerCase())) continue;
      const modelId = crypto.randomUUID();
      const ensured = ensureTemplates(profiles, file.path, modelId);
      profiles = ensured.profiles;
      models.push({
        id: modelId,
        name: file.path.split(/[\\/]/).pop() || file.path,
        path: file.path,
        sizeBytes: file.sizeBytes,
        architecture: meta?.architecture ?? "",
        parameters: meta?.parameters ?? "",
        quantization: meta?.quantization ?? "",
        metadataSource: meta ? "gguf" : "filename",
        defaultProfileId: ensured.defaultProfileId,
      });
      added += 1;
    }
    if (models.length > 0 && !draft.preferredModelId) {
      draft.preferredModelId = models[0].id;
    }
    return { ...draft, models, profiles };
  });
  if (added > 0) notify.success(`已导入 ${added} 个模型`);
  else notify.info("未新增模型", "所选文件已在仓库中");
}
