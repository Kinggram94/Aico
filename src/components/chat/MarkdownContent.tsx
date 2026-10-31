import { memo, type ReactNode } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import remarkBreaks from "remark-breaks";
import rehypeKatex from "rehype-katex";
import { openUrl } from "@tauri-apps/plugin-opener";
import { CodeBlock } from "./CodeBlock";

interface MarkdownContentProps {
  content: string;
  streaming?: boolean;
}

function textOf(node: ReactNode): string {
  if (typeof node === "string" || typeof node === "number") return String(node);
  if (Array.isArray(node)) return node.map(textOf).join("");
  if (node && typeof node === "object" && "props" in node) {
    return textOf((node as { props: { children?: ReactNode } }).props.children);
  }
  return "";
}

function openLink(href: string) {
  if (!/^https?:\/\//i.test(href)) return;
  void openUrl(href).catch(() => {
    window.open(href, "_blank", "noopener,noreferrer");
  });
}

export const MarkdownContent = memo(function MarkdownContent({
  content,
  streaming = false,
}: MarkdownContentProps) {
  return (
    <div className="markdown">
      <ReactMarkdown
        remarkPlugins={[remarkGfm, remarkMath, remarkBreaks]}
        rehypePlugins={[[rehypeKatex, { throwOnError: false, strict: false }]]}
        components={{
          a: ({ href, children }) => (
            <a
              href={href}
              onClick={(event) => {
                event.preventDefault();
                if (href) openLink(href);
              }}
            >
              {children}
            </a>
          ),
          pre: ({ children }) => {
            const child = Array.isArray(children) ? children[0] : children;
            if (child && typeof child === "object" && "props" in child) {
              const props = (child as { props: { className?: string; children?: ReactNode } })
                .props;
              const className = props.className ?? "";
              const match = /language-([\w+#-]+)/.exec(className);
              const code = textOf(props.children).replace(/\n$/, "");
              if (match || code.includes("\n")) {
                return (
                  <CodeBlock
                    code={code}
                    language={match?.[1] ?? "text"}
                    streaming={streaming}
                  />
                );
              }
            }
            return <pre>{children}</pre>;
          },
          code: ({ className, children }) => {
            if (className?.startsWith("language-")) {
              return <code className={className}>{children}</code>;
            }
            return <code>{children}</code>;
          },
          img: ({ src, alt }) => (
            <img src={src} alt={alt ?? ""} loading="lazy" referrerPolicy="no-referrer" />
          ),
        }}
      >
        {content}
      </ReactMarkdown>
    </div>
  );
});
