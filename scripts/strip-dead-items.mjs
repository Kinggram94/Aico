import fs from "node:fs";

// 按名字删除 Rust 顶层/impl 内的死项（fn/const/struct），连同前置属性与后面空行。
const [file, ...names] = process.argv.slice(2);
const lines = fs.readFileSync(file, "utf8").split(/\r?\n/);

const startOf = (name) => {
  const patterns = [
    new RegExp(`^\\s*(pub )?(async )?(unsafe )?fn ${name}\\b`),
    new RegExp(`^\\s*(pub )?const ${name}\\b`),
    new RegExp(`^\\s*(pub )?struct ${name}\\b`),
  ];
  return lines.findIndex((line) => patterns.some((re) => re.test(line)));
};

let removed = [];
for (const name of names) {
  let start = startOf(name);
  if (start < 0) {
    console.error(`MISS ${name}`);
    continue;
  }
  const indent = lines[start].match(/^\s*/)[0];
  // 吸收前置属性/文档注释。
  while (start > 0 && (/^\s*#\[/.test(lines[start - 1]) || /^\s*\/\/\//.test(lines[start - 1]))) {
    start -= 1;
  }
  let end = start;
  const isConst = /\bconst\b/.test(lines[start]);
  while (end < lines.length) {
    const line = lines[end];
    if (isConst && line.trimEnd().endsWith(";")) break;
    if (!isConst && line === `${indent}}`) break;
    end += 1;
  }
  if (end >= lines.length) {
    console.error(`NOEND ${name}`);
    continue;
  }
  let stop = end + 1;
  while (stop < lines.length && lines[stop].trim() === "") stop += 1;
  removed.push(`${name}: ${start + 1}-${stop}`);
  lines.splice(start, stop - start);
}

fs.writeFileSync(file, lines.join("\n"));
console.log(removed.join("\n"));
