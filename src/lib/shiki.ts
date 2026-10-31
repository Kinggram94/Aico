import { createHighlighterCore, type HighlighterCore } from "shiki/core";
import { createOnigurumaEngine } from "shiki/engine/oniguruma";
import { normalizeLanguage } from "./language";

// Keep the bundled grammars to the languages Aico actually highlights.
const LANGS = [
  import("shiki/langs/javascript.mjs"),
  import("shiki/langs/typescript.mjs"),
  import("shiki/langs/tsx.mjs"),
  import("shiki/langs/jsx.mjs"),
  import("shiki/langs/python.mjs"),
  import("shiki/langs/rust.mjs"),
  import("shiki/langs/ruby.mjs"),
  import("shiki/langs/json.mjs"),
  import("shiki/langs/bash.mjs"),
  import("shiki/langs/shellscript.mjs"),
  import("shiki/langs/sql.mjs"),
  import("shiki/langs/html.mjs"),
  import("shiki/langs/css.mjs"),
  import("shiki/langs/markdown.mjs"),
  import("shiki/langs/yaml.mjs"),
  import("shiki/langs/toml.mjs"),
  import("shiki/langs/go.mjs"),
  import("shiki/langs/java.mjs"),
  import("shiki/langs/c.mjs"),
  import("shiki/langs/cpp.mjs"),
  import("shiki/langs/csharp.mjs"),
  import("shiki/langs/diff.mjs"),
  import("shiki/langs/xml.mjs"),
  import("shiki/langs/ini.mjs"),
  import("shiki/langs/dockerfile.mjs"),
  import("shiki/langs/powershell.mjs"),
];

const THEMES = [
  import("shiki/themes/github-dark.mjs"),
  import("shiki/themes/github-light.mjs"),
];

let highlighterPromise: Promise<HighlighterCore> | null = null;

function getHighlighter() {
  if (!highlighterPromise) {
    highlighterPromise = createHighlighterCore({
      themes: THEMES,
      langs: LANGS,
      engine: createOnigurumaEngine(import("shiki/wasm")),
    });
  }
  return highlighterPromise;
}

export async function highlightCode(code: string, language: string) {
  const highlighter = await getHighlighter();
  const normalized = normalizeLanguage(language);
  const loaded = highlighter.getLoadedLanguages();
  const lang = loaded.includes(normalized) ? normalized : "text";
  return highlighter.codeToHtml(code, {
    lang,
    themes: { dark: "github-dark", light: "github-light" },
  });
}
