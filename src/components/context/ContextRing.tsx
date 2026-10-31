import { cn } from "@/lib/utils";

export function ContextRing({
  percent,
  className,
}: {
  percent: number;
  className?: string;
}) {
  const radius = 8.5;
  const circumference = 2 * Math.PI * radius;
  const safe = Math.max(0, Math.min(100, percent));
  return (
    <svg viewBox="0 0 24 24" className={cn("size-4 shrink-0 -rotate-90", className)}>
      <circle
        cx="12"
        cy="12"
        r={radius}
        fill="none"
        stroke="currentColor"
        strokeOpacity="0.16"
        strokeWidth="2.2"
      />
      <circle
        cx="12"
        cy="12"
        r={radius}
        fill="none"
        stroke="currentColor"
        strokeWidth="2.2"
        strokeLinecap="round"
        strokeDasharray={circumference}
        strokeDashoffset={circumference * (1 - safe / 100)}
        className="transition-all duration-300 ease-out"
      />
    </svg>
  );
}
