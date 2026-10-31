import {
  Clapperboard,
  LayoutList,
  PenLine,
  Puzzle,
  Wand2,
  type LucideIcon,
} from "lucide-react";
import type { Role } from "@/types";
import { cn } from "@/lib/utils";
import { AGENT_ICONS } from "./agentIcons";

const ICONS: Record<string, LucideIcon> = {
  creator: Wand2,
  prompt: PenLine,
  director: Clapperboard,
  storyboard: LayoutList,
  skill: Puzzle,
};

export function AgentIcon({
  role,
  className,
}: {
  role: Role;
  className?: string;
}) {
  const Icon = ICONS[role.id] ?? AGENT_ICONS[role.emoji];
  if (!Icon) {
    return (
      <span className={cn("text-[14px] leading-none", className)}>
        {role.emoji || "◈"}
      </span>
    );
  }
  return <Icon className={cn("size-4 shrink-0", className)} strokeWidth={1.6} />;
}
