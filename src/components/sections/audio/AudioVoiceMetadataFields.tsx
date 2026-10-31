import { Plus, X } from "lucide-react";
import { Input } from "@/components/ui/input";

export interface AudioVoiceMetadataRow {
  key: string;
  value: string;
}

export function AudioVoiceMetadataFields({
  rows,
  disabled,
  onChange,
}: {
  rows: AudioVoiceMetadataRow[];
  disabled: boolean;
  onChange: (rows: AudioVoiceMetadataRow[]) => void;
}) {
  const update = (index: number, patch: Partial<AudioVoiceMetadataRow>) => {
    onChange(rows.map((row, position) => (position === index ? { ...row, ...patch } : row)));
  };

  return (
    <div>
      <div className="flex items-center justify-between">
        <div className="text-[12px] text-muted-foreground">附加字段</div>
        <button
          type="button"
          disabled={disabled}
          onClick={() => onChange([...rows, { key: "", value: "" }])}
          className="flex h-6 items-center gap-1 rounded-md px-1.5 text-[11px] text-muted-foreground transition-colors hover:bg-muted/60 hover:text-foreground disabled:opacity-40"
        >
          <Plus className="size-3" />
          添加
        </button>
      </div>
      {rows.length ? (
        <div className="mt-1.5 space-y-1.5">
          {rows.map((row, index) => (
            <div
              key={index}
              className="grid grid-cols-[minmax(0,1fr)_minmax(0,1.4fr)_24px] items-center gap-1.5"
            >
              <Input
                value={row.key}
                disabled={disabled}
                spellCheck={false}
                placeholder="字段名"
                className="h-7 text-[11.5px]"
                onChange={(event) => update(index, { key: event.target.value })}
              />
              <Input
                value={row.value}
                disabled={disabled}
                spellCheck={false}
                placeholder="值"
                className="h-7 text-[11.5px]"
                onChange={(event) => update(index, { value: event.target.value })}
              />
              <button
                type="button"
                title="移除字段"
                disabled={disabled}
                className="flex size-6 items-center justify-center rounded-md text-muted-foreground hover:bg-destructive/10 hover:text-destructive disabled:opacity-40"
                onClick={() => onChange(rows.filter((_, position) => position !== index))}
              >
                <X className="size-3" />
              </button>
            </div>
          ))}
        </div>
      ) : null}
    </div>
  );
}
