import type { ReactNode } from "react";

export function SectionShell({
  title,
  actions,
  children,
}: {
  title: string;
  description: string;
  actions?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      <div className="mx-auto w-full max-w-[960px] px-8 py-10">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <h1 className="min-w-0 text-[24px] font-medium tracking-[-0.02em]">
            {title}
          </h1>
          {actions ? (
            <div className="flex shrink-0 items-center gap-2 pt-1">{actions}</div>
          ) : null}
        </div>
        <div className="mt-7">{children}</div>
      </div>
    </div>
  );
}
