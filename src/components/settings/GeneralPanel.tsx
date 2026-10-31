import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { useConfigStore } from "@/stores/configStore";
import { useUIStore } from "@/stores/uiStore";
import { ChatPanel } from "./ChatPanel";
import { PanelHeading, SettingRow } from "./SettingRow";
import { SettingsSelect } from "./SettingsSelect";

export function GeneralPanel() {
  const settings = useConfigStore((state) => state.settings);
  const providers = useConfigStore((state) => state.providers);
  const roles = useConfigStore((state) => state.roles);
  const update = useConfigStore((state) => state.updateSettings);
  const setDefaultRole = useConfigStore((state) => state.setDefaultRole);
  const openSettings = useUIStore((state) => state.openSettings);

  return (
    <div className="pb-2">
      <PanelHeading
        title="通用"
        description="设置默认模型、发送方式与生成行为。所有偏好保存在本机。"
      />

      <section className="settings-group">
        <h3 className="settings-group-title">对话基础</h3>
        <div className="settings-card divide-y divide-divider">
          <SettingRow title="默认模型" description="新对话默认使用的供应商与模型。">
            {providers.length ? (
              <SettingsSelect
                value={settings.chat.defaultProviderId}
                options={providers.map((provider) => ({
                  value: provider.id,
                  label: `${provider.name} · ${provider.model}`,
                }))}
                onChange={(value) =>
                  update({ chat: { defaultProviderId: value } })
                }
                className="w-[280px]"
                placeholder="选择默认模型"
              />
            ) : (
              <Button variant="outline" size="sm" onClick={() => openSettings("models")}>
                添加模型
              </Button>
            )}
          </SettingRow>

          <SettingRow title="默认 Agent" description="Agent 决定系统提示词与创作方式；对话内可单独覆盖。">
            <SettingsSelect
              value={settings.chat.defaultRoleId}
              options={roles.map((role) => ({
                value: role.id,
                label: role.name,
              }))}
              onChange={(value) => void setDefaultRole(value)}
              className="w-[180px]"
            />
          </SettingRow>

          <SettingRow title="发送快捷键" description="按你的习惯选择；另一种组合始终保留换行。">
            <div className="settings-segmented">
              {[
                ["ctrl_enter", "Ctrl+Enter"],
                ["enter", "Enter"],
              ].map(([value, label]) => (
                <button
                  key={value}
                  type="button"
                  data-active={settings.chat.sendShortcut === value}
                  onClick={() =>
                    update({
                      chat: { sendShortcut: value as "ctrl_enter" | "enter" },
                    })
                  }
                  className="settings-segmented-item"
                >
                  {label}
                </button>
              ))}
            </div>
          </SettingRow>
        </div>
      </section>

      <section className="settings-group">
        <h3 className="settings-group-title">对话显示行为</h3>
        <div className="settings-card divide-y divide-divider">
          <SettingRow title="流式输出" description="关闭后会在模型完成整段回复后一次性显示。">
            <Switch
              checked={settings.chat.stream}
              onCheckedChange={(value) => update({ chat: { stream: value } })}
            />
          </SettingRow>

          <SettingRow title="自动滚动" description="生成内容时始终跟随到底部；手动向上翻阅时不会抢回。">
            <Switch
              checked={settings.chat.autoScroll}
              onCheckedChange={(value) => update({ chat: { autoScroll: value } })}
            />
          </SettingRow>

          <SettingRow title="展示思考过程" description="模型返回推理内容时，在回复上方显示可折叠的思考块。">
            <Switch
              checked={settings.chat.showReasoning}
              onCheckedChange={(value) => update({ chat: { showReasoning: value } })}
            />
          </SettingRow>

          <SettingRow title="自动生成标题" description="用第一条用户消息的前 36 个字符作为对话标题。">
            <Switch
              checked={settings.chat.autoTitle}
              onCheckedChange={(value) => update({ chat: { autoTitle: value } })}
            />
          </SettingRow>
        </div>
      </section>

      <section className="settings-group">
        <h3 className="settings-group-title">上下文</h3>
        <div className="settings-card">
          <SettingRow title="上下文提醒" description="用量达到该比例时，上下文圆环会变成警告色；0 表示不提醒。">
            <div className="flex items-center gap-3">
              <Slider
                value={[settings.chat.contextWarningPercent]}
                min={0}
                max={100}
                step={5}
                className="w-32"
                onValueChange={(value) =>
                  update({ chat: { contextWarningPercent: value[0] ?? 0 } })
                }
              />
              <span className="w-10 text-right font-mono text-[12px] leading-none tabular-nums text-muted-foreground">
                {settings.chat.contextWarningPercent}%
              </span>
            </div>
          </SettingRow>
        </div>
      </section>

      <ChatPanel />
    </div>
  );
}
