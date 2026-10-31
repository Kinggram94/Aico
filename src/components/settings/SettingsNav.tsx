import {
  AudioLines,
  BarChart3,
  Bot,
  Database,
  Frame,
  Gauge,
  Info,
  Palette,
  Plug,
  Cpu,
  SlidersHorizontal,
  Smartphone,
} from "lucide-react";
import { cn } from "@/lib/utils";
import type { SettingsTab } from "@/stores/uiStore";

const ITEMS: Array<{
  id: SettingsTab;
  label: string;
  icon: typeof Cpu;
}> = [
  { id: "general", label: "通用", icon: SlidersHorizontal },
  { id: "appearance", label: "外观", icon: Palette },
  { id: "models", label: "模型", icon: Cpu },
  { id: "performance", label: "性能", icon: Gauge },
  { id: "roles", label: "Agent", icon: Bot },
  { id: "comfyui", label: "画布", icon: Frame },
  { id: "audio", label: "音坊", icon: AudioLines },
  { id: "agent", label: "MCP", icon: Plug },
  { id: "remote", label: "远程", icon: Smartphone },
  { id: "data", label: "数据", icon: Database },
  { id: "usage", label: "用量", icon: BarChart3 },
  { id: "about", label: "关于", icon: Info },
];

interface SettingsNavProps {
  active: SettingsTab;
  onChange: (tab: SettingsTab) => void;
}

export function SettingsNav({ active, onChange }: SettingsNavProps) {
  return (
    <aside className="flex w-[196px] shrink-0 flex-col border-r border-border bg-sidebar px-2 py-4">
      <div className="px-3 pb-3">
        <div className="text-[15px] font-semibold tracking-[-0.01em]">设置</div>
      </div>
      <nav className="space-y-0.5">
        {ITEMS.map((item) => (
          <button
            key={item.id}
            type="button"
            onClick={() => onChange(item.id)}
            className={cn(
              "relative flex h-10 w-full items-center gap-2 rounded-md pl-3 pr-2.5 text-left text-[13px] transition-colors duration-[180ms] focus-visible:bg-rowhover focus-visible:outline-none",
              active === item.id
                ? "font-medium text-foreground before:absolute before:left-0 before:top-1/2 before:h-4 before:w-[3px] before:-translate-y-1/2 before:rounded-full before:bg-foreground/80"
                : "text-muted-foreground hover:bg-rowhover hover:text-foreground",
            )}
          >
            <item.icon
              className={cn(
                "size-[18px] shrink-0",
                active === item.id ? "text-foreground" : "text-muted-foreground",
              )}
              strokeWidth={1.6}
            />
            {item.label}
          </button>
        ))}
      </nav>
    </aside>
  );
}
