import { useEffect, useState } from "react";
import { Check, Loader2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { cn } from "@/lib/utils";
import type { SkillMeta } from "@/types";

interface ComposerSkillPickerProps {
  query: string;
  selected: string[];
  onToggle: (skill: SkillMeta) => void;
  onClose: () => void;
}

export function ComposerSkillPicker({
  query,
  selected,
  onToggle,
  onClose,
}: ComposerSkillPickerProps) {
  const [skills, setSkills] = useState<SkillMeta[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let alive = true;
    api
      .skillsList()
      .then((items) => {
        if (alive) setSkills(items);
      })
      .catch((error) => {
        if (alive) notify.error("加载技能失败", error);
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
  }, []);

  const keyword = query.trim().toLowerCase();
  const items = skills
    .filter(
      (skill) =>
        !keyword ||
        [skill.name, skill.description, skill.model, ...skill.tags].some((value) =>
          value.toLowerCase().includes(keyword),
        ),
    )
    .slice(0, 16);

  return (
    <div
      onMouseDown={(event) => event.preventDefault()}
      className="absolute bottom-full left-0 right-0 z-30 mb-2 overflow-hidden rounded-lg border border-border bg-popover/95 shadow-pop backdrop-blur-xl"
    >
      <div className="flex items-center justify-between border-b border-border/60 px-3 py-2 text-[10px] text-muted-foreground">
        <span>本轮技能 · 只显示技能页已开启项</span>
        <div className="flex items-center gap-1.5">
          <span className="text-[9.5px]">已选 {selected.length}</span>
          <Button size="sm" variant="ghost" className="h-6 px-1.5 text-[9.5px]" onClick={onClose}>
            完成
          </Button>
        </div>
      </div>
      <div className="max-h-64 overflow-y-auto p-1">
        {loading ? (
          <div className="flex items-center gap-2 px-3 py-4 text-[11px] text-muted-foreground">
            <Loader2 className="size-3.5 animate-spin" /> 正在加载技能…
          </div>
        ) : items.length === 0 ? (
          <div className="px-3 py-4 text-[11px] text-muted-foreground">
            {skills.length === 0 ? "还没有已开启的技能，先到技能页打开开关" : "没有匹配的技能"}
          </div>
        ) : (
          items.map((skill) => {
            const checked = selected.includes(skill.id);
            return (
              <button
                key={skill.id}
                type="button"
                onClick={() => onToggle(skill)}
                className="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left transition-colors hover:bg-muted/60"
              >
                <span
                  className={cn(
                    "flex size-3.5 shrink-0 items-center justify-center rounded border",
                    checked
                      ? "border-foreground bg-foreground text-background"
                      : "border-border",
                  )}
                >
                  {checked ? <Check className="size-2.5" strokeWidth={3} /> : null}
                </span>
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-[11.5px]">{skill.name}</span>
                  <span className="block truncate text-[9.5px] text-muted-foreground">
                    {skill.model} · {skill.description}
                  </span>
                </span>
                {!skill.builtIn ? (
                  <span className="shrink-0 rounded bg-muted/60 px-1 py-0.5 text-[8.5px] text-muted-foreground">
                    自定义
                  </span>
                ) : null}
              </button>
            );
          })
        )}
      </div>
    </div>
  );
}
