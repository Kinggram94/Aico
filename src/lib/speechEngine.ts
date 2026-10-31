import { api } from "@/lib/api";

export async function ensureSpeechEngine(): Promise<void> {
  let status = await api.audioEngineStatus();
  if (status.state === "running") return;
  if (!status.engineDir) throw new Error("先在音坊设置声音引擎目录");
  await api.audioEngineStart();
  const deadline = Date.now() + 60000;
  while (Date.now() < deadline) {
    await new Promise((resolve) => setTimeout(resolve, 600));
    status = await api.audioEngineStatus();
    if (status.state === "running") return;
    if (status.state === "error" || status.state === "stopped") {
      throw new Error(status.error || "声音引擎启动失败");
    }
  }
  throw new Error("声音引擎启动超时");
}
