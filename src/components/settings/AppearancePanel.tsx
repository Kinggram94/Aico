import { useState } from "react";
import { Moon, Monitor, Settings2, Sun } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { useConfigStore } from "@/stores/configStore";
import { cn } from "@/lib/utils";
import type { ThemeMode } from "@/types";
import { StartupSettingsDialog } from "@/startup/StartupSettingsDialog";
import { HomeWallpaperSetting } from "./HomeWallpaperSetting";
import { PanelHeading, SettingRow } from "./SettingRow";

const THEMES: Array<{ id: ThemeMode; label: string; icon: typeof Sun }> = [
  { id: "dark", label: "深色", icon: Moon },
  { id: "light", label: "浅色", icon: Sun },
  { id: "system", label: "跟随系统", icon: Monitor },
];

const FONT_STACKS: Record<string, string> = {
  sans: 'Inter Variable, "HarmonyOS Sans SC", "Microsoft YaHei UI", sans-serif',
  serif: 'Georgia, "Songti SC", SimSun, "Times New Roman", serif',
  rounded: '"Segoe UI Variable Display", "HarmonyOS Sans SC", "Microsoft YaHei UI", Inter, sans-serif',
};

export function AppearancePanel() {
  const appearance = useConfigStore((state) => state.settings.appearance);
  const update = useConfigStore((state) => state.updateSettings);
  const [startupOpen, setStartupOpen] = useState(false);

  return (
    <div className="pb-2">
      <PanelHeading
        title="外观"
        description="Aico 使用黑白灰的单色界面，默认深色；也可手动切换浅色或跟随系统。"
      />

      <div className="settings-card mt-6 divide-y divide-divider">
        <SettingRow title="主题模式" description="深色是默认外观；跟随系统会根据 Windows 的浅色/深色设置自动切换。" className="items-start">
          <div className="grid w-[292px] grid-cols-3 gap-2">
            {THEMES.map((theme) => (
              <button
                key={theme.id}
                type="button"
                onClick={() => update({ appearance: { theme: theme.id } })}
                className={cn(
                  "flex h-[62px] flex-col items-center justify-center gap-1.5 rounded-lg border text-[12px] transition-all duration-[180ms]",
                  appearance.theme === theme.id
                    ? "border-borderhover bg-rowactive text-foreground"
                    : "border-border bg-card text-muted-foreground hover:bg-rowhover hover:text-foreground",
                )}
              >
                <theme.icon
                  className={cn(
                    "size-4",
                    appearance.theme === theme.id ? "text-foreground" : "text-muted-foreground",
                  )}
                  strokeWidth={1.6}
                />
                {theme.label}
              </button>
            ))}
          </div>
        </SettingRow>

        <SettingRow title="聊天字号" description="只影响消息正文，界面字号与代码块字号保持不变。">
          <div className="flex items-center gap-3">
            <Slider
              value={[appearance.chatFontSize]}
              min={13}
              max={18}
              step={1}
              className="w-32"
              onValueChange={(value) =>
                update({ appearance: { chatFontSize: value[0] ?? 15 } })
              }
            />
            <span className="w-10 text-right font-mono text-[12px] leading-none tabular-nums text-muted-foreground">
              {appearance.chatFontSize}px
            </span>
          </div>
        </SettingRow>

        <SettingRow title="聊天字体" description="界面使用 Inter；这里只调整消息正文的字体族。">
          <select
            value={appearance.chatFontFamily}
            onChange={(event) =>
              update({ appearance: { chatFontFamily: event.target.value } })
            }
            className="settings-select min-w-[160px]"
          >
            <option value="sans">默认（鸿蒙）</option>
            <option value="serif">衬线</option>
            <option value="rounded">圆润</option>
          </select>
        </SettingRow>

        <SettingRow title="减少动效" description="关闭过渡与打字动画，适合对动态效果敏感的场景。">
          <Switch
            checked={appearance.reduceMotion}
            onCheckedChange={(value) => update({ appearance: { reduceMotion: value } })}
          />
        </SettingRow>

        <SettingRow title="启动动画">
          <div className="flex h-8 items-center gap-2">
            <Button
              variant="outline"
              size="sm"
              className="h-8 px-2.5 text-xs"
              onClick={() => setStartupOpen(true)}
            >
              <Settings2 className="size-3.5" /> 自定义
            </Button>
            <Switch
              checked={appearance.startupAnimation}
              onCheckedChange={(value) =>
                update({ appearance: { startupAnimation: value } })
              }
            />
          </div>
        </SettingRow>

        <SettingRow title="首页背景">
          <HomeWallpaperSetting />
        </SettingRow>
      </div>

      {startupOpen ? (
        <StartupSettingsDialog onClose={() => setStartupOpen(false)} />
      ) : null}

      <div className="mt-4 rounded-lg border border-border bg-muted/40 p-5">
        <div className="mb-3 text-[11px] leading-none text-muted-foreground">
          预览
        </div>
        <div
          className="leading-[1.75] text-foreground"
          style={{
            fontSize: `${appearance.chatFontSize}px`,
            fontFamily: FONT_STACKS[appearance.chatFontFamily] ?? FONT_STACKS.sans,
          }}
        >
          <p>Aico 让创作保持安静：清晰的层级、克制的颜色，以及恰到好处的留白。</p>
          <p className="mt-2">The quick brown fox jumps over the lazy dog.</p>
        </div>
      </div>
    </div>
  );
}
