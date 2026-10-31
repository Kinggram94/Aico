import { Check, Circle, Loader2 } from "lucide-react";
import { cn } from "@/lib/utils";
import type { TodoItem } from "@/types";

/** Agent 任务清单：todo_write 工具维护，运行中实时更新，结束后存消息 metadata。 */
export function TodoList({ todos, streaming }: { todos: TodoItem[]; streaming?: boolean }) {
  if (!todos.length) return null;
  const done = todos.filter((item) => item.status === "done").length;
  const finished = done === todos.length;
  return (
    <details
      open={streaming}
      className="mb-3 rounded-[10px] border border-border/60 bg-muted/20 px-3 py-2"
    >
      <summary className="flex cursor-pointer list-none items-center gap-2 text-[11px] text-muted-foreground [&::-webkit-details-marker]:hidden">
        <span className="font-medium text-foreground">任务清单</span>
        <span>
          {done}/{todos.length}
        </span>
        {streaming || !finished ? (
          <span className="ml-auto text-[10.5px]">{streaming ? "进行中" : "未完成"}</span>
        ) : null}
      </summary>
      <div className="mt-1.5 space-y-1">
        {todos.map((item, index) => (
          <div key={index} className="flex items-start gap-2 text-[11.5px]">
            <span className="mt-0.5 shrink-0">
              {item.status === "done" ? (
                <Check className="size-3.5 text-emerald-500" />
              ) : item.status === "in_progress" ? (
                <Loader2 className="size-3.5 animate-spin text-accent" />
              ) : (
                <Circle className="size-3.5 text-muted-foreground/40" />
              )}
            </span>
            <span
              className={cn(
                "min-w-0 break-words",
                item.status === "done" && "text-muted-foreground/60 line-through",
                item.status === "in_progress" && "text-foreground",
              )}
            >
              {item.content}
            </span>
          </div>
        ))}
      </div>
    </details>
  );
}
