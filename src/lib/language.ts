const ALIASES: Record<string, string> = {
  js: "javascript",
  mjs: "javascript",
  cjs: "javascript",
  ts: "typescript",
  py: "python",
  rb: "ruby",
  sh: "bash",
  shell: "shellscript",
  zsh: "bash",
  console: "bash",
  yml: "yaml",
  md: "markdown",
  "c++": "cpp",
  "c#": "csharp",
  cs: "csharp",
  rs: "rust",
  golang: "go",
  ps1: "powershell",
  pwsh: "powershell",
  htm: "html",
  plaintext: "text",
  plain: "text",
  txt: "text",
};

export const normalizeLanguage = (language: string) =>
  ALIASES[language.toLowerCase()] ?? language.toLowerCase();
