import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

interface SettingRowProps {
  title: string;
  description?: string;
  children: ReactNode;
  className?: string;
}

export function SettingRow({ title, children, className }: SettingRowProps) {
  return (
    <div className={cn("settings-row", className)}>
      <div className="min-w-0 text-[14px] font-normal leading-snug text-foreground">
        {title}
      </div>
      <div className="flex shrink-0 items-center">{children}</div>
    </div>
  );
}

export function PanelHeading({ title }: { title: string; description?: string }) {
  return (
    <div className="mb-1">
      <h2 className="settings-title">{title}</h2>
    </div>
  );
}
