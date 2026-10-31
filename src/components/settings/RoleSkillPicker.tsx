import { useMemo, useState } from "react";
import { Check, Search } from "lucide-react";
import { Input } from "@/components/ui/input";
import { cn } from "@/lib/utils";
import type { SkillMeta } from "@/types";

interface RoleSkillPickerProps {
  skills: SkillMeta[];
  selected: string[];
  onToggle: (id: string) => void;
}

export function RoleSkillPicker({
  skills,
  selected,
  onToggle,
}: RoleSkillPickerProps) {
  const [query, setQuery] = useState("");
  const filtered = useMemo(() => {
    const keyword = query.trim().toLowerCase();
    if (!keyword) return skills;
    return skills.filter((skill) =>
      [skill.name, skill.description, skill.model, ...skill.tags].some((value) =>
        value.toLowerCase().includes(keyword),
      ),
    );
  }, [skills, query]);

  return (
    <div className="space-y-1.5">
      <div className="relative">
        <Search className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground/60" />
        <Input
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder="搜索已开启技能…"
          className="h-8 pl-8 text-[11px]"
        />
      </div>
      <div className="grid max-h-56 gap-1 overflow-y-auto rounded-lg border border-border/70 p-1.5 sm:grid-cols-2">
        {skills.length === 0 ? (
          <span className="px-2 py-1.5 text-[10.5px] text-muted-foreground">
            还没有可用技能，先到技能页打开开关
          </span>
        ) : filtered.length === 0 ? (
          <span className="px-2 py-1.5 text-[10.5px] text-muted-foreground">
            没有匹配的技能
          </span>
        ) : (
          filtered.map((skill) => {
            const active = selected.includes(skill.id);
            return (
              <button
                key={skill.id}
                type="button"
                onClick={() => onToggle(skill.id)}
                className={cn(
                  "flex items-center gap-1.5 rounded-md px-2 py-1.5 text-left text-[10.5px] transition-colors",
                  active
                    ? "bg-muted text-foreground"
                    : "text-muted-foreground hover:bg-muted/50",
                )}
              >
                <span
                  className={cn(
                    "flex size-3.5 shrink-0 items-center justify-center rounded border",
                    active
                      ? "border-foreground bg-foreground text-background"
                      : "border-border",
                  )}
                >
                  {active ? <Check className="size-2.5" strokeWidth={3} /> : null}
                </span>
                <span className="min-w-0 flex-1 truncate">{skill.name}</span>
              </button>
            );
          })
        )}
      </div>
    </div>
  );
}
