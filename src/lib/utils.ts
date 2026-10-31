import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";
import { format, formatDistanceToNowStrict, isToday, isYesterday } from "date-fns";
import { zhCN } from "date-fns/locale";

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

export function formatBytes(bytes: number) {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  const index = Math.min(
    Math.floor(Math.log(bytes) / Math.log(1024)),
    units.length - 1,
  );
  const value = bytes / 1024 ** index;
  return `${value >= 10 || index === 0 ? Math.round(value) : value.toFixed(1)} ${units[index]}`;
}

export function formatRelativeTime(timestamp: number | null | undefined) {
  if (!timestamp) return "";
  const date = new Date(timestamp);
  if (isToday(date)) return format(date, "HH:mm");
  if (isYesterday(date)) return "昨天";
  const distance = formatDistanceToNowStrict(date, { locale: zhCN, addSuffix: false });
  return distance
    .replace("seconds", "秒")
    .replace("second", "秒")
    .replace("minutes", "分钟")
    .replace("minute", "分钟")
    .replace("hours", "小时")
    .replace("hour", "小时")
    .replace("days", "天")
    .replace("day", "天")
    .replace("months", "个月")
    .replace("month", "个月")
    .replace("years", "年")
    .replace("year", "年");
}

export function formatTime(timestamp: number | null | undefined) {
  if (!timestamp) return "";
  return format(new Date(timestamp), "yyyy-MM-dd HH:mm");
}

export function formatDuration(ms: number | null | undefined) {
  if (!ms || ms < 0) return "";
  if (ms < 1000) return `${Math.round(ms)}ms`;
  if (ms < 60_000) return `${(ms / 1000).toFixed(ms < 10_000 ? 1 : 0)}s`;
  const minutes = Math.floor(ms / 60_000);
  const seconds = Math.round((ms % 60_000) / 1000);
  return `${minutes}m ${seconds}s`;
}

export function truncate(value: string, length: number) {
  const text = value.replace(/\s+/g, " ").trim();
  return text.length > length ? `${text.slice(0, length)}…` : text;
}

export function estimateTokens(text: string) {
  if (!text) return 0;
  let cjk = 0;
  let other = 0;
  for (const char of text) {
    if (/[\u3400-\u9fff\uf900-\ufaff]/.test(char)) cjk += 1;
    else other += 1;
  }
  return Math.ceil(cjk * 1.1 + other / 3.6);
}

export async function copyText(text: string) {
  await navigator.clipboard.writeText(text);
}
