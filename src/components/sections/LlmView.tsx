import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useLlmStore } from "@/stores/llmStore";
import { useConfigStore } from "@/stores/configStore";
import type { LlmConfig, LlmLifecyclePayload, LlmServerStatus } from "@/types";
import { LlmLibrary } from "./llm/LlmLibrary";
import { LlmLogDrawer } from "./llm/LlmLogDrawer";
import type { LlmPhase } from "./llm/LlmModelCard";
import { LlmPresetDialog } from "./llm/LlmPresetDialog";

function sameStatus(a: LlmServerStatus | null, b: LlmServerStatus): boolean {
  return Boolean(
    a &&
      a.running === b.running &&
      a.pid === b.pid &&
      a.port === b.port &&
      a.modelId === b.modelId &&
      a.modelName === b.modelName &&
      a.profileId === b.profileId &&
      a.profileName === b.profileName &&
      a.startedAt === b.startedAt &&
      a.engineName === b.engineName &&
      a.engineType === b.engineType,
  );
}

export function LlmView() {
  const config = useLlmStore((state) => state.config);
  const saveConfig = useCallback(
    (mutate: (draft: LlmConfig) => LlmConfig) =>
      useLlmStore
        .getState()
        .saveConfig(mutate)
        .catch((error) => notify.error("保存失败", error)),
    [],
  );
  const [status, setStatus] = useState<LlmServerStatus | null>(null);
  const [phase, setPhase] = useState<LlmPhase>("idle");
  const [logsOpen, setLogsOpen] = useState(false);
  const [logHeight, setLogHeight] = useState(320);
  const [presetDialog, setPresetDialog] = useState<{
    open: boolean;
    profileId: string | null;
  }>({ open: false, profileId: null });

  useEffect(() => {
    useLlmStore
      .getState()
      .loadConfig()
      .catch((error) => notify.error("读取 LLM 配置失败", error));
    api
      .llmServerStatus()
      .then((next) => {
        setStatus(next);
        if (next.running) setPhase("running");
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    const timer = window.setInterval(() => {
      if (document.hidden) return;
      api
        .llmServerStatus()
        .then((next) => {
          // 状态没变时复用旧对象，避免每次轮询整页重渲染。
          setStatus((prev) => (sameStatus(prev, next) ? prev : next));
          setPhase((prev) => {
            if (next.running) return prev === "starting" ? "starting" : "running";
            return prev === "running" || prev === "starting" ? "idle" : prev;
          });
        })
        .catch(() => {});
    }, 5000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    const unbind = listen<LlmLifecyclePayload>("llm-runtime-lifecycle", (event) => {
      const { phase: next, error } = event.payload;
      if (next === "ready") {
        setPhase("running");
        // 本地端点已注册为 Provider：刷新设置里的模型列表，会话立即可选
        void useConfigStore
          .getState()
          .load()
          .catch(() => {});
      } else if (next === "starting") setPhase("starting");
      else if (next === "stopped") setPhase("idle");
      else if (next === "failed") {
        setPhase("failed");
        notify.error("本地模型服务异常", error ?? "启动失败");
      }
    });
    return () => {
      void unbind.then((fn) => fn());
    };
  }, []);

  const start = async (modelId: string, profileId: string) => {
    if (!modelId || !profileId) {
      notify.error("无法启动", "请先选择运行预设");
      return;
    }
    setPhase("starting");
    try {
      await api.llmStartServer(modelId, profileId);
      await saveConfig((draft) => ({
        ...draft,
        preferredModelId: modelId,
        preferredProfileId: profileId,
      }));
    } catch (error) {
      setPhase("failed");
      notify.error("启动失败", error);
    }
  };

  const stop = async () => {
    try {
      await api.llmStopServer();
      setPhase("idle");
    } catch (error) {
      notify.error("停止失败", error);
    }
  };

  return (
    <div className="relative flex min-h-0 flex-1 flex-col">
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto w-full max-w-[1200px] px-8 py-6">
          {config ? (
            <LlmLibrary
              config={config}
              onSave={saveConfig}
              phase={phase}
              status={status}
              onStart={(modelId, profileId) => void start(modelId, profileId)}
              onStop={() => void stop()}
              onEditProfile={(profileId) =>
                setPresetDialog({ open: true, profileId })
              }
              logsOpen={logsOpen}
              onToggleLogs={() => setLogsOpen((prev) => !prev)}
            />
          ) : null}
        </div>
      </div>

      {logsOpen ? (
        <LlmLogDrawer
          status={status}
          onClose={() => setLogsOpen(false)}
          height={logHeight}
          onResize={setLogHeight}
        />
      ) : null}

      {config ? (
        <LlmPresetDialog
          open={presetDialog.open}
          onOpenChange={(open) =>
            setPresetDialog((prev) => ({ ...prev, open }))
          }
          config={config}
          initialProfileId={presetDialog.profileId}
          onSave={saveConfig}
        />
      ) : null}
    </div>
  );
}
