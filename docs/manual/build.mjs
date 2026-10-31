import fs from "node:fs";
import path from "node:path";
import { meta, sections } from "./content.mjs";

const root = path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1"));
const shotDir = path.join(root, "screenshots");

const cache = new Map();
function dataUri(name) {
  if (!cache.has(name)) {
    const file = path.join(shotDir, name);
    cache.set(name, `data:image/webp;base64,${fs.readFileSync(file).toString("base64")}`);
  }
  return cache.get(name);
}

function esc(s) {
  return String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function inline(s) {
  return esc(s)
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\[([^\]]+)\]\(([^)]+)\)/g, '<a href="$2">$1</a>');
}

function block(b) {
  switch (b.t) {
    case "h":
      return `<h3 class="sub">${inline(b.text)}</h3>`;
    case "p":
      return `<p class="body">${inline(b.text)}</p>`;
    case "shot":
      return `<figure class="shot ${b.size || "wide"} reveal">
  <div class="shot-frame"><img src="${dataUri(b.src)}" alt="${esc(b.caption || "")}" loading="lazy"></div>
  ${b.caption ? `<figcaption>${inline(b.caption)}</figcaption>` : ""}
</figure>`;
    case "split":
      return `<div class="split ${b.side === "right" ? "flip" : ""}">
  <div class="split-media reveal"><div class="shot-frame"><img src="${dataUri(b.media)}" alt="" loading="lazy"></div></div>
  <div class="split-text reveal">${b.body.map(block).join("\n")}</div>
</div>`;
    case "cards":
      return `<div class="cards">${b.items
        .map(
          (it) => `<article class="card reveal">
  ${it.tag ? `<span class="tag">${esc(it.tag)}</span>` : ""}
  <h4>${inline(it.title)}</h4>
  <p>${inline(it.text)}</p>
</article>`,
        )
        .join("\n")}</div>`;
    case "steps":
      return `<ol class="steps">${b.items
        .map(
          (it, i) => `<li class="reveal">
  <span class="step-no">${String(i + 1).padStart(2, "0")}</span>
  <div class="step-body"><h4>${inline(it.title)}</h4><p>${inline(it.text)}</p></div>
</li>`,
        )
        .join("\n")}</ol>`;
    case "table":
      return `<div class="table-wrap reveal"><table>
<thead><tr>${b.head.map((h) => `<th>${inline(h)}</th>`).join("")}</tr></thead>
<tbody>${b.rows
        .map((r) => `<tr>${r.map((c) => `<td>${inline(c)}</td>`).join("")}</tr>`)
        .join("\n")}</tbody>
</table></div>`;
    case "note":
      return `<aside class="note ${b.tone || "info"} reveal">
  <span class="note-dot"></span>
  <div>${b.title ? `<h4>${inline(b.title)}</h4>` : ""}<p>${inline(b.text)}</p></div>
</aside>`;
    case "kv":
      return `<dl class="kv reveal">${b.rows
        .map(([k, v]) => `<div><dt>${inline(k)}</dt><dd>${inline(v)}</dd></div>`)
        .join("")}</dl>`;
    default:
      return "";
  }
}

const navItems = [
  ["shell", "界面"],
  ["chat", "对话"],
  ["agent", "Agent"],
  ["models", "模型"],
  ["canvas", "画布"],
  ["audio", "音坊"],
  ["library", "素材"],
  ["phone", "手机"],
  ["settings", "设置"],
  ["sched", "调度"],
];

const body = sections
  .map(
    (s) => `<section class="sec" id="${s.id}">
  <div class="sec-head reveal">
    <div class="eyebrow"><span class="no">${s.no}</span><span class="line"></span>${esc(s.eyebrow)}</div>
    <h2>${esc(s.title)}</h2>
    <p class="lead">${inline(s.lead)}</p>
  </div>
  <div class="sec-body">${s.body.map(block).join("\n")}</div>
</section>`,
  )
  .join("\n");

const html = `<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${meta.title}</title>
<style>
:root{
  --bg:#050506;
  --ink:#f2f2f4;
  --muted:rgba(240,240,245,.62);
  --faint:rgba(240,240,245,.40);
  --line:rgba(255,255,255,.10);
  --glass-hi:rgba(255,255,255,.09);
  --radius:22px;
  --max:1120px;
}
*{box-sizing:border-box}
html{scroll-behavior:smooth}
html{background:var(--bg)}
body{
  margin:0;background:transparent;color:var(--ink);
  font-family:"Segoe UI Variable Display","Inter Variable","Inter","HarmonyOS Sans SC","Microsoft YaHei UI",system-ui,sans-serif;
  font-size:16px;line-height:1.8;
  -webkit-font-smoothing:antialiased;
  text-rendering:optimizeLegibility;
  overflow-x:hidden;
}
::selection{background:rgba(255,255,255,.18)}

/* ---------- atmosphere ---------- */
.aurora{position:fixed;inset:-20vh -10vw;z-index:0;filter:blur(90px);opacity:.72;pointer-events:none}
.aurora i{position:absolute;display:block;border-radius:50%}
.a1{width:52vw;height:52vw;left:-8vw;top:-6vh;background:radial-gradient(circle at 40% 40%,#8d1230,rgba(141,18,48,0) 65%)}
.a2{width:46vw;height:46vw;right:-6vw;top:6vh;background:radial-gradient(circle at 50% 50%,#2b1f78,rgba(43,31,120,0) 66%);opacity:.85}
.a3{width:40vw;height:40vw;left:28vw;bottom:-14vh;background:radial-gradient(circle at 50% 50%,#0a4f49,rgba(10,79,73,0) 68%);opacity:.7}
.grain{position:fixed;inset:0;z-index:1;pointer-events:none;opacity:.035;
  background-image:url("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='160' height='160'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='.9' numOctaves='2'/></filter><rect width='160' height='160' filter='url(%23n)'/></svg>");
}
.vignette{position:fixed;inset:0;z-index:1;pointer-events:none;
  background:radial-gradient(120% 80% at 50% 0%,transparent 40%,rgba(0,0,0,.55) 100%)}

/* ---------- nav ---------- */
.topbar{
  z-index:50;position:fixed;top:0;left:0;right:0;z-index:50;
  display:flex;align-items:center;gap:18px;
  padding:14px clamp(18px,4vw,44px);
  background:linear-gradient(180deg,rgba(12,12,14,.72),rgba(12,12,14,.36));
  backdrop-filter:blur(22px) saturate(160%);
  -webkit-backdrop-filter:blur(22px) saturate(160%);
  border-bottom:1px solid rgba(255,255,255,.07);
  transition:background .4s ease;
}
.brand{display:flex;align-items:center;gap:10px;font-weight:600;letter-spacing:-.01em;font-size:14.5px;white-space:nowrap}
.mark{
  width:26px;height:26px;border-radius:9px;display:grid;place-items:center;
  background:linear-gradient(160deg,rgba(255,255,255,.22),rgba(255,255,255,.05));
  border:1px solid rgba(255,255,255,.16);
  box-shadow:0 6px 18px -8px rgba(0,0,0,.9),inset 0 1px 0 rgba(255,255,255,.35);
  font-family:"Segoe UI Variable Display";font-size:13px;font-weight:700;
}
.brand small{color:var(--faint);font-weight:500;font-size:11.5px;letter-spacing:.04em}
.topnav{display:flex;gap:2px;margin-left:auto;overflow:auto;scrollbar-width:none;max-width:70vw;padding:3px;border-radius:999px;
  background:rgba(255,255,255,.045);border:1px solid rgba(255,255,255,.07);
  box-shadow:inset 0 1px 0 rgba(255,255,255,.08)}
.topnav::-webkit-scrollbar{display:none}
.topnav a{
  padding:6px 12px;border-radius:999px;font-size:12.5px;color:rgba(240,240,245,.62);
  text-decoration:none;white-space:nowrap;transition:color .25s,background .25s;
}
.topnav a:hover{color:#fff;background:rgba(255,255,255,.06)}
.topnav a.on{color:#fff;background:rgba(255,255,255,.13);box-shadow:inset 0 1px 0 rgba(255,255,255,.18)}
.progress{position:fixed;top:0;left:0;height:2px;width:0;z-index:60;
  background:linear-gradient(90deg,rgba(255,255,255,.55),#fff);box-shadow:0 0 18px rgba(255,255,255,.5)}

/* ---------- hero ---------- */
.hero{
  position:relative;z-index:2;max-width:1240px;margin:0 auto;
  padding:clamp(104px,13vh,152px) clamp(20px,4vw,44px) 40px;
  text-align:center;
}
.hero .kicker{
  display:inline-flex;align-items:center;gap:9px;
  padding:6px 14px;border-radius:999px;font-size:11.5px;letter-spacing:.12em;text-transform:uppercase;
  color:rgba(255,255,255,.72);
  background:rgba(255,255,255,.055);border:1px solid rgba(255,255,255,.10);
  backdrop-filter:blur(14px);box-shadow:inset 0 1px 0 rgba(255,255,255,.14);
}
.hero h1{
  margin:26px 0 0;font-size:clamp(44px,6.6vw,90px);line-height:.98;letter-spacing:-.045em;font-weight:600;
  background:linear-gradient(180deg,#fff 26%,rgba(255,255,255,.74) 100%);
  -webkit-background-clip:text;background-clip:text;color:transparent;
}
.hero .sub{
  margin:22px auto 0;max-width:640px;font-size:clamp(15px,1.5vw,18.5px);line-height:1.75;color:var(--muted);
}
.chips{display:flex;flex-wrap:wrap;gap:8px;justify-content:center;margin-top:22px}
.chip{font-size:12px;padding:6px 13px;border-radius:999px;color:rgba(255,255,255,.7);
  background:rgba(255,255,255,.04);border:1px solid rgba(255,255,255,.08)}
.hero-stage{position:relative;margin:clamp(30px,4.6vw,56px) auto 0;max-width:1000px}
.hero-stage::before{
  content:"";position:absolute;inset:6% 8% -6%;z-index:-1;border-radius:50%;
  background:radial-gradient(60% 60% at 50% 40%,rgba(180,30,60,.35),transparent 70%);
  filter:blur(60px);
}
.device{
  position:relative;border-radius:26px;padding:10px;
  background:linear-gradient(180deg,rgba(255,255,255,.10),rgba(255,255,255,.03));
  border:1px solid rgba(255,255,255,.12);
  box-shadow:0 60px 120px -40px rgba(0,0,0,.95),inset 0 1px 0 rgba(255,255,255,.22);
  backdrop-filter:blur(30px) saturate(150%);
}
.device img{display:block;width:100%;border-radius:17px;border:1px solid rgba(0,0,0,.6);box-shadow:0 0 0 1px rgba(255,255,255,.04)}
.device{animation:rise .95s cubic-bezier(.2,.8,.2,1) both}
@keyframes rise{from{opacity:0;transform:translateY(26px) scale(.985)}to{opacity:1;transform:none}}
.device::after{
  content:"";position:absolute;inset:0;border-radius:26px;pointer-events:none;
  background:linear-gradient(125deg,rgba(255,255,255,.16),transparent 32%,transparent 70%,rgba(255,255,255,.06));
  mix-blend-mode:screen;opacity:.5;
}
.scroll-cue{margin:34px auto 0;width:24px;height:38px;border-radius:14px;border:1px solid rgba(255,255,255,.18);position:relative;opacity:.7}
.scroll-cue::after{content:"";position:absolute;left:50%;top:8px;width:3px;height:8px;margin-left:-1.5px;border-radius:2px;background:#fff;animation:cue 1.8s infinite}
@keyframes cue{0%{opacity:0;transform:translateY(0)}30%{opacity:1}100%{opacity:0;transform:translateY(12px)}}

/* ---------- sections ---------- */
main{position:relative;z-index:2;max-width:var(--max);margin:0 auto;padding:0 clamp(20px,4vw,44px) 120px}
.sec{padding:clamp(56px,9vw,104px) 0 0;scroll-margin-top:92px}
.sec-head{max-width:820px}
.eyebrow{display:flex;align-items:center;gap:12px;font-size:11px;letter-spacing:.18em;text-transform:uppercase;color:rgba(255,255,255,.42)}
.eyebrow .no{color:#fff;font-variant-numeric:tabular-nums}
.eyebrow .line{width:34px;height:1px;background:linear-gradient(90deg,rgba(255,255,255,.45),transparent)}
.sec h2{margin:18px 0 0;font-size:clamp(28px,3.6vw,46px);line-height:1.15;letter-spacing:-.03em;font-weight:600;
  background:linear-gradient(180deg,#fff,rgba(255,255,255,.66));-webkit-background-clip:text;background-clip:text;color:transparent}
.lead{margin:20px 0 0;font-size:clamp(15px,1.4vw,17.5px);line-height:1.85;color:var(--muted)}
.sec-body{margin-top:clamp(30px,4vw,46px)}
.sub{margin:44px 0 14px;font-size:18px;letter-spacing:-.01em;font-weight:600;color:#fff}
.body{margin:14px 0;color:var(--muted);font-size:15.5px;line-height:1.9}
.body strong{color:#fff;font-weight:600}

/* ---------- figures ---------- */
.shot{margin:26px 0 0}
.shot-frame{
  padding:9px;border-radius:20px;
  background:linear-gradient(180deg,rgba(255,255,255,.08),rgba(255,255,255,.028));
  border:1px solid rgba(255,255,255,.10);
  box-shadow:0 40px 90px -40px rgba(0,0,0,.95),inset 0 1px 0 rgba(255,255,255,.16);
  backdrop-filter:blur(24px) saturate(140%);
}
.shot-frame img{display:block;width:100%;border-radius:13px;border:1px solid rgba(0,0,0,.55);background:#000}
.shot figcaption{margin:12px 2px 0;font-size:12.5px;color:var(--faint);line-height:1.7}
.shot.full .shot-frame{padding:11px;border-radius:24px}
.shot.full .shot-frame img{border-radius:15px}

/* ---------- split ---------- */
.split{display:grid;grid-template-columns:minmax(0,.9fr) minmax(0,1.1fr);gap:clamp(24px,4vw,52px);align-items:center;margin:26px 0 0}
.split.flip .split-media{order:2}
.split-media .shot-frame{padding:7px;border-radius:18px}
.split-media img{max-height:620px;object-fit:cover;object-position:top}
.split-media img{border-radius:12px}
.split-text .sub{margin-top:0}

/* ---------- cards ---------- */
.cards{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:14px;margin:22px 0 0}
.card{
  position:relative;padding:22px 22px 20px;border-radius:18px;overflow:hidden;
  background:linear-gradient(180deg,rgba(255,255,255,.065),rgba(255,255,255,.022));
  border:1px solid rgba(255,255,255,.085);
  box-shadow:inset 0 1px 0 rgba(255,255,255,.10),0 20px 50px -30px rgba(0,0,0,.9);
  transition:transform .5s cubic-bezier(.2,.8,.2,1),border-color .5s,background .5s;
}
.card::before{content:"";position:absolute;inset:0;border-radius:inherit;pointer-events:none;
  background:radial-gradient(120% 90% at 15% 0%,rgba(255,255,255,.10),transparent 55%);opacity:.6}
.card:hover{transform:translateY(-3px);border-color:rgba(255,255,255,.16);background:linear-gradient(180deg,rgba(255,255,255,.085),rgba(255,255,255,.03))}
.card h4{margin:0 0 8px;font-size:15px;font-weight:600;color:#fff}
.card p{margin:0;font-size:13.8px;line-height:1.85;color:var(--muted)}
.tag{display:inline-block;margin-bottom:10px;font-size:10.5px;letter-spacing:.08em;text-transform:uppercase;
  padding:3px 8px;border-radius:999px;color:rgba(255,255,255,.62);background:rgba(255,255,255,.06);border:1px solid rgba(255,255,255,.08)}

/* ---------- steps ---------- */
.steps{list-style:none;margin:22px 0 0;padding:0}
.steps li{position:relative;display:grid;grid-template-columns:64px minmax(0,1fr);gap:18px;padding:18px 0}
.steps li + li{border-top:1px solid rgba(255,255,255,.06)}
.step-no{font-variant-numeric:tabular-nums;font-size:12.5px;letter-spacing:.1em;color:rgba(255,255,255,.35);padding-top:4px}
.step-body h4{margin:0 0 6px;font-size:15.5px;font-weight:600;color:#fff}
.step-body p{margin:0;font-size:14.2px;line-height:1.9;color:var(--muted)}

/* ---------- table ---------- */
.table-wrap{margin:22px 0 0;border-radius:18px;overflow-x:auto;overflow-y:hidden;
  background:linear-gradient(180deg,rgba(255,255,255,.05),rgba(255,255,255,.02));
  border:1px solid rgba(255,255,255,.085);
  box-shadow:inset 0 1px 0 rgba(255,255,255,.09),0 24px 60px -36px rgba(0,0,0,.95)}
table{width:100%;border-collapse:collapse;font-size:13.8px}
th,td{padding:14px 18px;text-align:left;vertical-align:top;line-height:1.75}
th{font-size:11.5px;letter-spacing:.1em;text-transform:uppercase;color:rgba(255,255,255,.45);font-weight:500;
  background:rgba(255,255,255,.03);border-bottom:1px solid rgba(255,255,255,.08)}
td{color:var(--muted);border-bottom:1px solid rgba(255,255,255,.05)}
td:first-child{color:#fff}
tr:last-child td{border-bottom:none}

/* ---------- note ---------- */
.note{display:flex;gap:14px;margin:26px 0 0;padding:18px 20px;border-radius:16px;
  background:linear-gradient(180deg,rgba(255,255,255,.055),rgba(255,255,255,.018));
  border:1px solid rgba(255,255,255,.08);
  box-shadow:inset 0 1px 0 rgba(255,255,255,.10)}
.note-dot{flex:none;width:7px;height:7px;margin-top:9px;border-radius:50%;background:#fff;box-shadow:0 0 14px rgba(255,255,255,.55)}
.note.tip .note-dot{background:#7fe3c0;box-shadow:0 0 16px rgba(127,227,192,.6)}
.note.warn .note-dot{background:#ff9a76;box-shadow:0 0 16px rgba(255,154,118,.6)}
.note h4{margin:0 0 5px;font-size:13.8px;font-weight:600;color:#fff}
.note p{margin:0;font-size:13.6px;line-height:1.85;color:var(--muted)}

/* ---------- kv ---------- */
.kv{margin:22px 0 0;padding:6px 20px;border-radius:18px;
  background:linear-gradient(180deg,rgba(255,255,255,.045),rgba(255,255,255,.015));
  border:1px solid rgba(255,255,255,.075);
  box-shadow:inset 0 1px 0 rgba(255,255,255,.08)}
.kv > div{display:grid;grid-template-columns:190px minmax(0,1fr);gap:18px;padding:13px 0}
.kv > div + div{border-top:1px solid rgba(255,255,255,.055)}
.kv dt{margin:0;font-size:12.5px;letter-spacing:.02em;color:rgba(255,255,255,.45);padding-top:2px}
.kv dd{margin:0;font-size:14px;line-height:1.8;color:rgba(240,240,245,.78)}

/* ---------- footer ---------- */
footer{position:relative;z-index:2;border-top:1px solid rgba(255,255,255,.07);margin-top:40px;padding:44px clamp(20px,4vw,44px) 64px;
  text-align:center;color:var(--faint);font-size:12.5px;line-height:2}
footer .fbrand{color:rgba(255,255,255,.7);font-size:13.5px;letter-spacing:.02em}
footer a{color:rgba(255,255,255,.6);text-decoration:none}
footer a:hover{color:#fff}

/* ---------- reveal ---------- */
.reveal{opacity:0;transform:translateY(22px);transition:opacity .9s cubic-bezier(.2,.8,.2,1),transform .9s cubic-bezier(.2,.8,.2,1)}
.reveal.in{opacity:1;transform:none}

@media (max-width:900px){
  table{min-width:520px}
  .split{grid-template-columns:1fr}
  .split.flip .split-media{order:0}
  .cards{grid-template-columns:1fr}
  .kv > div{grid-template-columns:1fr;gap:4px}
  .topnav{display:none}
  th,td{padding:12px 14px}
  td:first-child{white-space:normal}
}
@media (prefers-reduced-motion:reduce){
  .reveal{opacity:1;transform:none;transition:none}
  .scroll-cue::after{animation:none}
  html{scroll-behavior:auto}
}
</style>
</head>
<body>
<div class="aurora"><i class="a1"></i><i class="a2"></i><i class="a3"></i></div>
<div class="grain"></div>
<div class="vignette"></div>
<div class="progress" id="progress"></div>

<header class="topbar" id="topbar">
  <div class="brand"><span class="mark">A</span>Aico <small>1.5 · 使用说明书</small></div>
  <nav class="topnav" id="topnav">
    ${navItems.map(([id, label]) => `<a href="#${id}" data-id="${id}">${label}</a>`).join("")}
  </nav>
</header>

<section class="hero">
  <div class="kicker">${meta.version} · ${meta.platform}</div>
  <h1>${meta.title}</h1>
  <p class="sub">${meta.subtitle}</p>
  <div class="chips">${meta.chips.map((c) => `<span class="chip">${c}</span>`).join("")}<span class="chip">${meta.shots}</span></div>
  <div class="hero-stage">
    <div class="device"><img src="${dataUri(meta.hero)}" alt="Aico 首页"></div>
  </div>
  <div class="scroll-cue" aria-hidden="true"></div>
</section>

<main>
${body}
</main>

<footer>
  <div class="fbrand">Aico 1.5 · 本地优先的创作工作台</div>
  <div>本说明书基于 Aico 1.5.0 实机界面编写 · 截图与文字以当前版本为准</div>
  <div>默认壁纸来自 <a href="#">@是古手梨花sama</a> · 数据默认保存在 %LOCALAPPDATA%\\com.aico.desktop</div>
</footer>

<script>
(function(){
  var reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  var io = new IntersectionObserver(function(entries){
    entries.forEach(function(e){
      if (e.isIntersecting) { e.target.classList.add('in'); io.unobserve(e.target); }
    });
  }, { rootMargin: '0px 0px -8% 0px', threshold: 0.08 });
  document.querySelectorAll('.reveal').forEach(function(el, i){
    el.style.transitionDelay = (Math.min(i % 4, 3) * 60) + 'ms';
    io.observe(el);
  });

  var progress = document.getElementById('progress');
  var topbar = document.getElementById('topbar');
  var links = Array.prototype.slice.call(document.querySelectorAll('#topnav a'));
  var targets = links.map(function(a){ return document.getElementById(a.dataset.id); });

  function onScroll(){
    var h = document.documentElement;
    var max = h.scrollHeight - h.clientHeight;
    var y = h.scrollTop || document.body.scrollTop;
    progress.style.width = (max > 0 ? (y / max) * 100 : 0) + '%';
    topbar.style.background = y > 40
      ? 'linear-gradient(180deg,rgba(10,10,12,.86),rgba(10,10,12,.62))'
      : 'linear-gradient(180deg,rgba(12,12,14,.72),rgba(12,12,14,.36))';

    var current = 0;
    for (var i = 0; i < targets.length; i++) {
      if (targets[i] && targets[i].getBoundingClientRect().top < 180) current = i;
    }
    links.forEach(function(a, i){ a.classList.toggle('on', i === current); });
  }

  var ticking = false;
  window.addEventListener('scroll', function(){
    if (ticking) return;
    ticking = true;
    requestAnimationFrame(function(){ onScroll(); ticking = false; });
  }, { passive: true });
  onScroll();

  if (window.IntersectionObserver === undefined) {
    document.querySelectorAll('.reveal').forEach(function(el){ el.classList.add('in'); });
  }

  if (!reduce) {
    var stage = document.querySelector('.hero-stage');
    window.addEventListener('scroll', function(){
      var y = window.scrollY;
      if (y < 900 && stage) stage.style.transform = 'translateY(' + (y * 0.06) + 'px)';
    }, { passive: true });
  }
})();
</script>
</body>
</html>
`;

fs.writeFileSync(path.join(root, "Aico 1.5 使用说明书.html"), html, "utf8");

const nl = String.fromCharCode(10);

function mdBlock(b) {
  switch (b.t) {
    case "h": return `### ${b.text}`;
    case "p": return b.text;
    case "shot": return `![${b.caption || ""}](screenshots/${b.src})`;
    case "split": return `![${b.media}](screenshots/${b.media})` + nl + nl + b.body.map(mdBlock).join(nl + nl);
    case "cards": return b.items.map((it) => `- **${it.title}**${it.tag ? `（${it.tag}）` : ""}：${it.text}`).join(nl);
    case "steps": return b.items.map((it, i) => `${i + 1}. **${it.title}**：${it.text}`).join(nl);
    case "table": return [`| ${b.head.join(" | ")} |`, `| ${b.head.map(() => "---").join(" | ")} |`]
      .concat(b.rows.map((r) => `| ${r.join(" | ")} |`)).join(nl);
    case "note": return `> ${b.title ? `**${b.title}** — ` : ""}${b.text}`;
    case "kv": return b.rows.map(([k, v]) => `- **${k}**：${v}`).join(nl);
    default: return "";
  }
}

const markdown = [
  `# ${meta.title}`,
  "",
  `> ${meta.subtitle}`,
  `> ${meta.version} · ${meta.platform} · ${meta.shots}`,
  "",
  "![首页](screenshots/" + meta.hero + ")",
  "",
  "## 目录",
  "",
  ...sections.map((s) => `${s.no}. [${s.title}](#${s.id})`),
  "",
  ...sections.map((s) => [
    `<a id="${s.id}"></a>`,
    "",
    `## ${s.no} ${s.title}`,
    "",
    s.lead,
    "",
    ...s.body.map(mdBlock),
    "",
    "---",
    "",
  ].join(nl)),
  "*本说明书基于 Aico 1.5.0 实机界面编写；默认壁纸来自 @是古手梨花sama。*",
].join(nl);

fs.writeFileSync(path.join(root, "Aico 1.5 使用说明书.md"), markdown, "utf8");

console.log("sections:", sections.length, "blocks:", sections.reduce((n, s) => n + s.body.length, 0));
console.log("size KB:", Math.round(fs.statSync(path.join(root, "Aico 1.5 使用说明书.html")).size / 1024));
