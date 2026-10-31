import { useEffect, useState } from "react";
import { Loader2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import type { ConnectorDraft, ConnectorView } from "@/types";
import { ConnectorAgentRow } from "./ConnectorAgentRow";
import { ConnectorAutoStartRow } from "./ConnectorAutoStartRow";

interface ConnectorDialogProps {
  open: boolean;
  connector: ConnectorView | null;
  onClose: () => void;
  onSaved: (view: ConnectorView) => void | Promise<void>;
}

export function ConnectorDialog({
  open,
  connector,
  onClose,
  onSaved,
}: ConnectorDialogProps) {
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [port, setPort] = useState("9100");
  const [comfyUrl, setComfyUrl] = useState("");
  const [autoStart, setAutoStart] = useState(false);
  const [agentEnabled, setAgentEnabled] = useState(false);
  const [saving, setSaving] = useState(false);

  const managed = connector?.config.kind === "managed_http";
  const adding = !connector;

  useEffect(() => {
    if (!open) return;
    if (connector) {
      setName(connector.config.name);
      setUrl(connector.config.url);
      setPort(String(connector.config.port || 9100));
      setComfyUrl(connector.config.env.COMFYUI_URL ?? "");
      setAutoStart(connector.config.autoStart);
      setAgentEnabled(connector.config.agentEnabled);
    } else {
      setName("");
      setUrl("http://127.0.0.1:9100/mcp");
      setPort("9100");
      setComfyUrl("");
      setAutoStart(false);
      setAgentEnabled(false);
    }
  }, [open, connector]);

  const save = async () => {
    if (!name.trim()) {
      notify.warning("请填写连接器名称");
      return;
    }
    if (!connector && !url.trim()) {
      notify.warning("请填写 MCP URL");
      return;
    }
    if (managed) {
      const value = Number(port);
      if (!Number.isInteger(value) || value < 1 || value > 65535) {
        notify.warning("端口必须是 1-65535 之间的整数");
        return;
      }
    }

    const draft: ConnectorDraft = managed && connector
      ? {
          id: connector.config.id,
          name: name.trim(),
          kind: "managed_http",
          url: "",
          command: connector.config.command,
          args: connector.config.args,
          env: { ...connector.config.env, COMFYUI_URL: comfyUrl.trim() },
          port: Number(port),
          autoStart,
          agentEnabled,
        }
      : {
          id: connector?.config.id ?? null,
          name: name.trim(),
          kind: "remote_http",
          url: url.trim(),
          command: "",
          args: [],
          env: {},
          port: 0,
          autoStart,
          agentEnabled,
        };

    setSaving(true);
    try {
      const saved = await api.connectorSave(draft);
      notify.success(connector ? "连接器已更新" : "连接器已添加");
      await onSaved(saved);
      onClose();
    } catch (reason) {
      notify.error("保存连接器失败", reason);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={(value) => !value && onClose()}>
      <DialogContent className="max-w-xl">
        <DialogHeader>
          <DialogTitle>
            {adding ? "添加自定义 MCP" : "编辑连接器"}
          </DialogTitle>
          <DialogDescription>
            {adding
              ? "连接一个已经运行的 Streamable HTTP MCP 端点；Aico 负责检测、工具发现和调用，不托管该进程。"
              : "修改连接器配置。运行中的连接器需要先停止再编辑。"}
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          <div className="space-y-1.5">
            <Label>名称</Label>
            <Input
              value={name}
              onChange={(event) => setName(event.target.value)}
              placeholder="例如 ComfyUI MCP"
            />
          </div>

          {managed ? (
            <>
              <div className="grid gap-3 sm:grid-cols-2">
                <div className="space-y-1.5">
                  <Label>MCP 端口</Label>
                  <Input
                    type="number"
                    min={1}
                    max={65535}
                    value={port}
                    onChange={(event) => setPort(event.target.value)}
                    className="font-mono text-xs"
                  />
                </div>
                <div className="space-y-1.5">
                  <Label>COMFYUI_URL（可选）</Label>
                  <Input
                    value={comfyUrl}
                    onChange={(event) => setComfyUrl(event.target.value)}
                    placeholder="留空自动探测 8188 / 8000"
                    className="font-mono text-xs"
                  />
                </div>
              </div>
              <div className="rounded-lg bg-muted/30 px-3 py-2 text-[10.5px] leading-relaxed text-muted-foreground">
                启动命令：<span className="font-mono">{connector?.config.command}</span>{" "}
                <span className="break-all font-mono">
                  {(connector?.config.args ?? []).join(" ")}
                </span>
                <br />
                首次启动会通过 npx 下载运行时，需要 Node.js 22+，可能耗时几分钟。
              </div>
            </>
          ) : (
            <div className="space-y-1.5">
              <Label>MCP URL</Label>
              <Input
                value={url}
                onChange={(event) => setUrl(event.target.value)}
                placeholder="http://127.0.0.1:9100/mcp"
                className="font-mono text-xs"
                spellCheck={false}
              />
              <p className="text-[10px] leading-relaxed text-muted-foreground">
                填写完整的 Streamable HTTP 端点。远程端点不在本机托管进程。
              </p>
            </div>
          )}

          <ConnectorAutoStartRow checked={autoStart} onChange={setAutoStart} />
          <ConnectorAgentRow checked={agentEnabled} onChange={setAgentEnabled} />
        </div>

        <div className="mt-2 flex justify-end gap-2">
          <Button variant="ghost" onClick={onClose} disabled={saving}>
            取消
          </Button>
          <Button onClick={() => void save()} disabled={saving}>
            {saving ? <Loader2 className="animate-spin" /> : null}
            保存
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
