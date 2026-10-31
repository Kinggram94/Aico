import type { AudioMode } from "@/types";

export type AudioTab = AudioMode | "convert" | "library";

const TABS: Array<{ id: AudioTab; label: string; tag?: string }> = [
  { id: "design", label: "声音设计" },
  { id: "clone", label: "声音克隆" },
  { id: "direction", label: "声音指导" },
  { id: "convert", label: "声音变换", tag: "实验" },
  { id: "library", label: "声音库" },
];

export function AudioTabs({
  active,
  onChange,
}: {
  active: AudioTab;
  onChange: (tab: AudioTab) => void;
}) {
  return (
    <div className="mt-0 flex gap-1 overflow-x-auto border-b border-border/70">
      {TABS.map((item) => (
        <button
          key={item.id}
          type="button"
          onClick={() => onChange(item.id)}
          className={
            active === item.id
              ? "relative h-9 whitespace-nowrap px-3 text-[13px] font-medium text-foreground after:absolute after:inset-x-2.5 after:-bottom-px after:h-0.5 after:rounded-full after:bg-foreground/80"
              : "h-9 whitespace-nowrap px-3 text-[13px] text-muted-foreground hover:text-foreground"
          }
        >
          {item.label}
          {item.tag ? (
            <span className="ml-1.5 rounded bg-muted px-1 py-px text-[9.5px] font-normal text-muted-foreground">
              {item.tag}
            </span>
          ) : null}
        </button>
      ))}
    </div>
  );
}
