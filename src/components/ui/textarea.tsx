import * as React from "react";
import { cn } from "@/lib/utils";

export type TextareaProps = React.TextareaHTMLAttributes<HTMLTextAreaElement>;

const Textarea = React.forwardRef<HTMLTextAreaElement, TextareaProps>(
  ({ className, ...props }, ref) => (
    <textarea
      className={cn(
        "flex min-h-[80px] w-full resize-none rounded-lg border border-border bg-card px-3 py-2 text-[13px] leading-relaxed text-foreground transition-colors placeholder:text-placeholder hover:border-borderhover focus-visible:border-borderhover focus-visible:outline-none focus-visible:ring-[3px] focus-visible:ring-ring/14 disabled:cursor-not-allowed disabled:opacity-55",
        className,
      )}
      ref={ref}
      {...props}
    />
  ),
);
Textarea.displayName = "Textarea";

export { Textarea };
