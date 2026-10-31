import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import { useUIStore } from "@/stores/uiStore";
import { AboutPanel } from "./AboutPanel";
import { AgentPanel } from "./AgentPanel";
import { AppearancePanel } from "./AppearancePanel";
import { AudioSettingsPanel } from "./AudioSettingsPanel";
import { ComfySettingsPanel } from "./ComfySettingsPanel";
import { DataPanel } from "./DataPanel";
import { GeneralPanel } from "./GeneralPanel";
import { ModelsPanel } from "./ModelsPanel";
import { PerformancePanel } from "./PerformancePanel";
import { ProviderDialog } from "./ProviderDialog";
import { RemoteAccessPanel } from "./RemoteAccessPanel";
import { RolesPanel } from "./RolesPanel";
import { SettingsNav } from "./SettingsNav";
import { UsagePanel } from "./UsagePanel";

const PANELS = {
  general: GeneralPanel,
  appearance: AppearancePanel,
  models: ModelsPanel,
  performance: PerformancePanel,
  roles: RolesPanel,
  agent: AgentPanel,
  remote: RemoteAccessPanel,
  comfyui: ComfySettingsPanel,
  audio: AudioSettingsPanel,
  data: DataPanel,
  usage: UsagePanel,
  about: AboutPanel,
};

export function SettingsDialog() {
  const open = useUIStore((state) => state.settingsOpen);
  const tab = useUIStore((state) => state.settingsTab);
  const setTab = useUIStore((state) => state.setSettingsTab);
  const close = useUIStore((state) => state.closeSettings);
  const Panel = PANELS[tab] ?? GeneralPanel;

  return (
    <>
      <Dialog open={open} onOpenChange={(value) => !value && close()}>
        <DialogContent
          className="flex h-[80vh] max-h-[760px] w-[min(980px,calc(100vw-2.5rem))] max-w-none gap-0 overflow-hidden bg-background p-0"
          onOpenAutoFocus={(event) => event.preventDefault()}
        >
          <DialogTitle className="sr-only">设置</DialogTitle>
          <DialogDescription className="sr-only">
            调整 Aico 的模型、性能、外观、创作与数据设置
          </DialogDescription>
          <SettingsNav active={tab} onChange={setTab} />
          <div className="settings-panel min-w-0 flex-1 overflow-y-auto py-7 pl-8 pr-10">
            <Panel />
          </div>
        </DialogContent>
      </Dialog>
      <ProviderDialog />
    </>
  );
}
