import type { ReactNode } from "react";
import { Switch } from "@/components/ui/switch";

export const fieldInput =
  "h-8 w-full rounded-md border border-border/70 bg-background/70 px-2.5 text-[12.5px] text-foreground outline-none focus:border-foreground/30";

export function Field({
  label,
  flag,
  children,
}: {
  label: string;
  flag?: string;
  children: ReactNode;
}) {
  return (
    <div className="min-w-0">
      <div className="truncate text-[12px] text-foreground/90">{label}</div>
      <div className="truncate font-mono text-[9.5px] text-muted-foreground/60">
        {flag ?? " "}
      </div>
      <div className="mt-1.5">{children}</div>
    </div>
  );
}

export function EditorSection({
  no,
  title,
  children,
}: {
  no: string;
  title: string;
  children: ReactNode;
}) {
  return (
    <div className="grid grid-cols-[140px_1fr] gap-4 border-t border-border/60 py-4 first:border-t-0">
      <div>
        <div className="flex items-center gap-2">
          <span className="rounded bg-muted px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground">
            {no}
          </span>
          <span className="text-[13px] font-medium">{title}</span>
        </div>
      </div>
      <div className="grid grid-cols-2 gap-x-4 gap-y-3 2xl:grid-cols-3">{children}</div>
    </div>
  );
}

export function NumInput({
  value,
  onChange,
  step = 1,
  min,
  max,
}: {
  value: number | undefined;
  onChange: (value: number | undefined) => void;
  step?: number;
  min?: number;
  max?: number;
}) {
  return (
    <input
      type="number"
      step={step}
      min={min}
      max={max}
      value={value ?? ""}
      onChange={(event) => {
        const raw = event.target.value;
        if (raw === "") {
          onChange(undefined);
          return;
        }
        const parsed = Number(raw);
        if (Number.isFinite(parsed)) onChange(parsed);
      }}
      className={`${fieldInput} text-right font-mono`}
    />
  );
}

export function TextInput({
  value,
  onChange,
  placeholder,
}: {
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
}) {
  return (
    <input
      value={value}
      placeholder={placeholder}
      onChange={(event) => onChange(event.target.value)}
      className={fieldInput}
    />
  );
}

export function SelectInput({
  value,
  onChange,
  options,
}: {
  value: string;
  onChange: (value: string) => void;
  options: { value: string; label: string }[];
}) {
  return (
    <select value={value} onChange={(event) => onChange(event.target.value)} className={fieldInput}>
      {options.map((option) => (
        <option key={option.value} value={option.value}>
          {option.label}
        </option>
      ))}
    </select>
  );
}

export function ToggleBox({
  value,
  onChange,
}: {
  value: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <div className="flex h-8 w-full items-center justify-end pr-0.5">
      <Switch checked={value} onCheckedChange={onChange} />
    </div>
  );
}
