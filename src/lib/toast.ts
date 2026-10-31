import { toast } from "sonner";

export function errorText(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return "发生了未知错误";
}

export const notify = {
  error(title: string, error?: unknown) {
    toast.error(title, {
      description: error === undefined ? undefined : errorText(error),
      duration: 1500,
    });
  },
  success(title: string, description?: string) {
    toast.success(title, { description, duration: 3000 });
  },
  info(title: string, description?: string) {
    toast(title, { description, duration: 3500 });
  },
  warning(title: string, description?: string) {
    toast.warning(title, { description, duration: 5000 });
  },
};
