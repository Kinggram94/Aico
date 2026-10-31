import * as React from "react";
import { cn } from "@/lib/utils";

export type InputProps = React.InputHTMLAttributes<HTMLInputElement>;

const Input = React.forwardRef<HTMLInputElement, InputProps>(
  ({ className, type, ...props }, ref) => (
    <input
      type={type}
      className={cn(
        "flex h-8 w-full rounded-lg border border-border bg-card px-2.5 py-1 text-[13px] text-foreground transition-colors placeholder:text-placeholder hover:border-borderhover focus-visible:border-borderhover focus-visible:outline-none focus-visible:ring-[3px] focus-visible:ring-ring/14 disabled:cursor-not-allowed disabled:border-[rgb(var(--border-disabled))] disabled:opacity-55",
        className,
      )}
      ref={ref}
      {...props}
    />
  ),
);
Input.displayName = "Input";

export { Input };
