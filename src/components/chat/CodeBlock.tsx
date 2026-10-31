import { useEffect, useRef, useState } from "react";
import { Check, Copy, Play, X } from "lucide-react";
import { cn } from "@/lib/utils";
import { normalizeLanguage } from "@/lib/language";

// 预览页里第三方生成的元素常带 title 属性，会弹出 WebView2 原生黑色提示；
// 注入脚本在悬停时移除 title，与主窗口 chrome.ts 的处理一致。
const TOOLTIP_SUPPRESSOR =
  '<script>document.addEventListener("mouseover",function(e){var t=e.target&&e.target.closest?e.target.closest("[title]"):null;if(t){t.setAttribute("data-held-title",t.getAttribute("title")||"");t.removeAttribute("title");}},true);<\/script>';

function withTooltipSuppressor(code: string): string {
  if (/<head[^>]*>/i.test(code)) {
    return code.replace(/<head[^>]*>/i, (match) => match + TOOLTIP_SUPPRESSOR);
  }
  if (/<html[^>]*>/i.test(code)) {
    return code.replace(/<html[^>]*>/i, (match) => match + TOOLTIP_SUPPRESSOR);
  }
  return TOOLTIP_SUPPRESSOR + code;
}

interface CodeBlockProps {
  code: string;
  language: string;
  streaming?: boolean;
}

export function CodeBlock({ code, language, streaming = false }: CodeBlockProps) {
  const [html, setHtml] = useState("");
  const [copied, setCopied] = useState(false);
  const [previewOpen, setPreviewOpen] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout>>();

  const normalized = normalizeLanguage(language).toLowerCase();
  const previewable =
    normalized === "html" || normalized === "htm" || /<!doctype html|<html[\s>]/i.test(code);

  useEffect(() => {
    if (streaming || !code) {
      setHtml("");
      return;
    }
    let cancelled = false;
    void (async () => {
      try {
        const { highlightCode } = await import("@/lib/shiki");
        const result = await highlightCode(code, language);
        if (!cancelled) setHtml(result);
      } catch {
        if (!cancelled) setHtml("");
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [code, language, streaming]);

  const copy = async () => {
    await navigator.clipboard.writeText(code);
    setCopied(true);
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => setCopied(false), 1600);
  };

  return (
    <div className="code-block-wrap">
      <div className="code-block-head">
        <span>{normalizeLanguage(language) || "text"}</span>
        <div className="flex items-center gap-1">
          {previewable && !streaming ? (
            <button
              type="button"
              onClick={() => setPreviewOpen(true)}
              className="flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
            >
              <Play className="size-3" /> 运行预览
            </button>
          ) : null}
          <button
            type="button"
            onClick={() => void copy()}
            className="flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
          >
            {copied ? <Check className="size-3" /> : <Copy className="size-3" />}
            {copied ? "已复制" : "复制"}
          </button>
        </div>
      </div>
      {html ? (
        <div
          className={cn("shiki-shell", streaming && "opacity-80")}
          dangerouslySetInnerHTML={{ __html: html }}
        />
      ) : (
        <pre>
          <code>{code}</code>
        </pre>
      )}
      {previewOpen ? (
        <div className="fixed inset-0 z-[120] flex flex-col bg-background/80 p-6 backdrop-blur-sm">
          <div className="flex h-10 shrink-0 items-center gap-2">
            <button
              type="button"
              onClick={() => setPreviewOpen(false)}
              className="ml-auto flex size-8 items-center justify-center rounded-lg border border-border/70 text-muted-foreground hover:bg-muted/60 hover:text-foreground"
              title="关闭预览"
            >
              <X className="size-4" strokeWidth={1.6} />
            </button>
          </div>
          <iframe
            aria-label="HTML 预览"
            srcDoc={withTooltipSuppressor(code)}
            sandbox="allow-scripts allow-forms allow-modals allow-popups"
            className="min-h-0 w-full flex-1 rounded-xl border border-border/70 bg-white"
          />
        </div>
      ) : null}
    </div>
  );
}
