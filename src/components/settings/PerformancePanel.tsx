import { PanelHeading } from "./SettingRow";
import { LlmRuntimeSection } from "./LlmRuntimeSection";

export function PerformancePanel() {
  return (
    <div className="pb-2">
      <PanelHeading
        title="性能"
        description="管理 ComfyUI、本地大模型与音坊的显存优先级。默认关闭，开启后才自动卸载、回收和让位。"
      />
      <LlmRuntimeSection />
    </div>
  );
}
