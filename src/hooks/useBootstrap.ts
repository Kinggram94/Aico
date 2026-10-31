import { useCallback, useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "@/lib/api";
import { useChatStore } from "@/stores/chatStore";
import { useConfigStore } from "@/stores/configStore";
import { useUIStore } from "@/stores/uiStore";
import { notify } from "@/lib/toast";
import { readMigratedStorage } from "@/lib/storage";

export function useBootstrap() {
  const [error, setError] = useState<string | null>(null);
  const [ready, setReady] = useState(false);

  const boot = useCallback(async () => {
    setError(null);
    setReady(false);
    try {
      await useConfigStore.getState().load();
      await useChatStore.getState().loadConversations();
      const { providers } = useConfigStore.getState();
      const dismissed =
        readMigratedStorage(
          "aico.onboarding.dismissed",
          "koder.onboarding.dismissed",
        ) === "1";
      if (!providers.length && !dismissed) {
        useUIStore.getState().setOnboardingOpen(true);
      }
      setReady(true);
    } catch (bootError) {
      setError(String(bootError));
      notify.error("应用初始化失败", bootError);
    }
  }, []);

  useEffect(() => {
    void boot();
    void api
      .takeRestoreResult()
      .then((result) => {
        if (!result) return;
        if (result.ok) {
          notify.success("备份已恢复", result.message);
        } else {
          notify.error("备份恢复失败", result.message);
        }
      })
      .catch(() => {
        // 读取恢复结果失败不影响正常启动。
      });
    const appWindow = getCurrentWindow();
    void appWindow.show().then(() => appWindow.setFocus());
    // 注意：不要注册 JS 端 onCloseRequested。Tauri 检测到该监听器后会拦截原生关闭、
    // 委托给 JS 收尾（调用 destroy）；一旦该 IPC 因权限失败，窗口就永远关不掉。
    // 运行取消已在 Rust 端 lib.rs 的 on_window_event(CloseRequested) 中完成。
  }, [boot]);

  return { ready, error, retry: boot };
}
