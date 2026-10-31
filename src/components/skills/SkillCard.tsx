import {
  Aperture,
  Cpu,
  FileUp,
  Folder,
  Layers,
  LibraryBig,
  Pencil,
  Trash2,
  Workflow,
  type LucideIcon,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { cn } from "@/lib/utils";
import type { SkillMeta } from "@/types";

const KIND_ICONS: Record<string, LucideIcon> = {
  core: Layers,
  model: Cpu,
  style: Aperture,
  library: LibraryBig,
  pipeline: Workflow,
  custom: FileUp,
};

interface SkillCardProps {
  skill: SkillMeta;
  active: boolean;
  onToggle: () => void;
  onPreview: () => void;
  onEdit: () => void;
  onDelete: () => void;
}

export function SkillCard({
  skill,
  active,
  onToggle,
  onPreview,
  onEdit,
  onDelete,
}: SkillCardProps) {
  const Icon = KIND_ICONS[skill.kind] ?? Layers;
  return (
    <div
      role="button"
      tabIndex={0}
      onClick={onPreview}
      onKeyDown={(event) => {
        if (event.target !== event.currentTarget) return;
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onPreview();
        }
      }}
      className={cn(
        "group flex cursor-pointer items-start gap-3 rounded-xl border px-4 py-3.5 text-left transition-colors",
        active
          ? "border-foreground/20 bg-card/80"
          : "border-border/60 bg-card/35 hover:bg-card/60",
      )}
    >
      <div className="mt-0.5 flex size-8 shrink-0 items-center justify-center rounded-lg bg-muted/60 text-muted-foreground">
        <Icon className="size-4" strokeWidth={1.6} />
      </div>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="text-[13px] font-medium">{skill.name}</span>
          {skill.folder ? (
            <span className="inline-flex items-center gap-1 rounded bg-muted px-1.5 py-0.5 text-[9px] text-muted-foreground">
              <Folder className="size-2.5" /> 文件夹 · {skill.fileCount ?? 0} 文件
            </span>
          ) : !skill.builtIn ? (
            <span className="rounded bg-muted/60 px-1.5 py-0.5 text-[9px] text-muted-foreground">
              自定义
            </span>
          ) : skill.overridden ? (
            <span className="rounded bg-muted/60 px-1.5 py-0.5 text-[9px] text-muted-foreground">
              已修改
            </span>
          ) : null}
        </div>
        <p className="mt-1 line-clamp-2 text-[11.5px] leading-relaxed text-muted-foreground">
          {skill.description}
        </p>
        <div className="mt-1.5 flex items-center gap-2 text-[10px] text-muted-foreground/65">
          <span className="font-mono">{skill.model}</span>
          {skill.tags.length ? <span className="opacity-40">·</span> : null}
          <span className="truncate">{skill.tags.join(" / ")}</span>
        </div>
      </div>
      <div
        onClick={(event) => event.stopPropagation()}
        className="flex items-center gap-1 pt-0.5"
      >
        <Button
          size="iconSm"
          variant="ghost"
          className="size-6 text-muted-foreground/70"
          title={
            skill.builtIn
              ? "重命名"
              : skill.folder
                ? "编辑名称与标签"
                : "编辑技能"
          }
          aria-label={`编辑${skill.name}`}
          onClick={onEdit}
        >
          <Pencil className="size-3" />
        </Button>
        {!skill.builtIn ? (
          <Button
            size="iconSm"
            variant="ghost"
            className="size-6 text-muted-foreground/70 hover:text-destructive"
            title="删除"
            aria-label={`删除${skill.name}`}
            onClick={onDelete}
          >
            <Trash2 className="size-3" />
          </Button>
        ) : null}
        <Switch
          checked={active}
          onCheckedChange={onToggle}
          aria-label={`${active ? "关闭" : "开启"}${skill.name}`}
        />
      </div>
    </div>
  );
}
