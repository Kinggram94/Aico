import { GitBranch, Loader2, RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

interface ComfyInstallNodeRowProps {
  disabled: boolean;
  gitUrl: string;
  installing: boolean;
  checking: boolean;
  canCheckUpdates: boolean;
  onGitUrlChange: (value: string) => void;
  onInstall: () => void;
  onCheckUpdates: () => void;
}

export function ComfyInstallNodeRow({
  disabled,
  gitUrl,
  installing,
  checking,
  canCheckUpdates,
  onGitUrlChange,
  onInstall,
  onCheckUpdates,
}: ComfyInstallNodeRowProps) {
  return (
    <div className="border-b border-border/60 py-3">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="text-[12px] font-medium">安装节点</div>
        <div className="flex items-center gap-1.5">
          <Button
            variant="outline"
            size="sm"
            disabled={disabled || !canCheckUpdates}
            title={canCheckUpdates ? undefined : "没有可检测的 Git 节点"}
            onClick={onCheckUpdates}
          >
            {checking ? <Loader2 className="animate-spin" /> : <RefreshCw />}
            检测更新
          </Button>
          <Button
            variant="outline"
            size="sm"
            disabled={disabled || !gitUrl.trim()}
            onClick={onInstall}
          >
            {installing ? <Loader2 className="animate-spin" /> : <GitBranch />}
            安装
          </Button>
        </div>
      </div>
      <Input
        value={gitUrl}
        onChange={(event) => onGitUrlChange(event.target.value)}
        disabled={disabled}
        spellCheck={false}
        placeholder="https://github.com/owner/node.git"
        className="mt-2 h-8 text-[11px]"
      />
    </div>
  );
}
