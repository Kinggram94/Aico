import { Loader2, ShieldAlert } from "lucide-react";
import { Button } from "@/components/ui/button";
import { useChatStore } from "@/stores/chatStore";
import type { ApprovalRequest } from "@/types";

export function ApprovalCard({ approval }: { approval: ApprovalRequest }) {
  const respond = useChatStore((state) => state.respondApproval);
  const pending = approval.status === "pending";

  return (
    <div className="mb-3 rounded-[10px] border border-border/70 bg-muted/25 px-3.5 py-3">
      <div className="flex items-start gap-2.5">
        <ShieldAlert className="mt-0.5 size-4 shrink-0 text-amber-500" />
        <div className="min-w-0 flex-1">
          <div className="text-[12px] font-medium text-foreground">
            Agent 请求执行一项需要确认的操作
          </div>
          <div className="mt-1 break-words font-mono text-[10.5px] leading-relaxed text-muted-foreground">
            {approval.detail}
          </div>
          <div className="mt-2 flex flex-wrap items-center gap-2">
            <Button
              size="sm"
              variant="outline"
              disabled={!pending}
              onClick={() => void respond(false)}
            >
              拒绝
            </Button>
            <Button
              size="sm"
              disabled={!pending}
              onClick={() => void respond(true)}
            >
              {approval.status === "responding" ? (
                <Loader2 className="size-3.5 animate-spin" />
              ) : null}
              允许一次
            </Button>
            <span className="text-[10.5px] text-muted-foreground/70">
              仅本次执行；拒绝后模型不会重试
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
