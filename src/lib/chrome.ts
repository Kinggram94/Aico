// WebView2 原生右键菜单与 title 悬停提示跟随 Windows 系统深浅色，与应用主题脱节；
// 这里在全局层接管：屏蔽原生右键菜单（提供主题化的复制/粘贴菜单），
// 并把原生 title 提示换成主题化浮层（600ms 悬停延时，与原生 title 手感一致；
// 标记 data-no-tooltip 的元素——如启动动画 iframe——不显示提示）。

const TOOLTIP_ID = "aico-native-tooltip";
const MENU_ID = "aico-native-context-menu";
const TOOLTIP_DELAY_MS = 600;

let tooltipTimer = 0;
let activeHolder: HTMLElement | null = null;
let lastX = 0;
let lastY = 0;

function clearTooltipTimer() {
  if (tooltipTimer) {
    window.clearTimeout(tooltipTimer);
    tooltipTimer = 0;
  }
}

function tooltipEl(): HTMLDivElement {
  let el = document.getElementById(TOOLTIP_ID) as HTMLDivElement | null;
  if (!el) {
    el = document.createElement("div");
    el.id = TOOLTIP_ID;
    el.className =
      "pointer-events-none fixed z-[220] hidden max-w-[320px] whitespace-pre-line rounded-md border border-border bg-popover px-2 py-1 text-[11px] leading-snug text-popover-foreground shadow-lift";
    document.body.appendChild(el);
  }
  return el;
}

function showTooltip(text: string, x: number, y: number) {
  if (!text) return;
  const el = tooltipEl();
  el.textContent = text;
  el.classList.remove("hidden");
  const rect = el.getBoundingClientRect();
  el.style.left = `${Math.min(x + 12, window.innerWidth - rect.width - 8)}px`;
  el.style.top = `${Math.min(y + 16, window.innerHeight - rect.height - 8)}px`;
}

function hideTooltip() {
  tooltipEl().classList.add("hidden");
}

function suppressed(target: Element | null | undefined): boolean {
  return Boolean(target?.closest?.("[data-no-tooltip]"));
}

function onMouseOver(event: MouseEvent) {
  const target = event.target as Element | null;
  if (suppressed(target)) {
    clearTooltipTimer();
    hideTooltip();
    activeHolder = null;
    return;
  }
  const titled = target?.closest?.("[title]") as HTMLElement | null;
  if (!titled) {
    // 仍在当前提示元素内部（子元素间移动）时不熄灭
    if (!(activeHolder && target && activeHolder.contains(target))) {
      clearTooltipTimer();
      hideTooltip();
      activeHolder = null;
    }
    return;
  }
  lastX = event.clientX;
  lastY = event.clientY;
  const text = titled.getAttribute("title") ?? "";
  titled.removeAttribute("title");
  titled.dataset.nativeTitle = text;
  if (titled === activeHolder) {
    // React 重渲染把 title 写回来了：保持可见即可
    return;
  }
  clearTooltipTimer();
  hideTooltip();
  tooltipTimer = window.setTimeout(() => {
    tooltipTimer = 0;
    activeHolder = titled;
    showTooltip(titled.dataset.nativeTitle ?? "", lastX, lastY);
  }, TOOLTIP_DELAY_MS);
}

function onMouseMove(event: MouseEvent) {
  lastX = event.clientX;
  lastY = event.clientY;
  if (activeHolder && !tooltipEl().classList.contains("hidden")) {
    showTooltip(activeHolder.dataset.nativeTitle ?? "", lastX, lastY);
  }
}

function hideTooltipAll() {
  clearTooltipTimer();
  hideTooltip();
  activeHolder = null;
}

type MenuEntry = { label: string; run: () => void };

function showMenu(
  x: number,
  y: number,
  entries: MenuEntry[],
  anchor?: HTMLElement | null,
) {
  hideMenu();
  const menu = document.createElement("div");
  menu.id = MENU_ID;
  menu.style.pointerEvents = "auto";
  menu.className =
    "fixed z-[220] min-w-[132px] overflow-hidden rounded-lg border border-border bg-popover p-1 text-popover-foreground shadow-lift";
  for (const entry of entries) {
    const item = document.createElement("button");
    item.type = "button";
    item.className =
      "block w-full rounded-md px-2.5 py-1.5 text-left text-[12.5px] transition-colors hover:bg-muted";
    item.textContent = entry.label;
    item.addEventListener("click", () => {
      hideMenu();
      entry.run();
    });
    menu.appendChild(item);
  }
  // Radix Dialog 会把 body 设为 pointer-events:none，并把菜单当成“外部点击”关闭弹窗；
  // 挂在弹窗内容层里既能点击，也不会触发关闭。
  const dialog = anchor?.closest?.('[role="dialog"]') as HTMLElement | null;
  const container = dialog ?? document.body;
  menu.style.position = dialog ? "absolute" : "fixed";
  if (dialog) menu.style.zIndex = "230";
  menu.addEventListener("pointerdown", (event) => event.stopPropagation());
  container.appendChild(menu);
  const rect = menu.getBoundingClientRect();
  if (dialog) {
    const box = dialog.getBoundingClientRect();
    const left = Math.max(
      8,
      Math.min(x - box.left + dialog.scrollLeft, dialog.clientWidth - rect.width - 8),
    );
    const top = Math.max(
      8,
      Math.min(y - box.top + dialog.scrollTop, dialog.clientHeight - rect.height - 8),
    );
    menu.style.left = `${left}px`;
    menu.style.top = `${top}px`;
  } else {
    menu.style.left = `${Math.min(x, window.innerWidth - rect.width - 8)}px`;
    menu.style.top = `${Math.min(y, window.innerHeight - rect.height - 8)}px`;
  }
}

function hideMenu() {
  document.getElementById(MENU_ID)?.remove();
}

function copyText(text: string) {
  void navigator.clipboard?.writeText(text).catch(() => undefined);
}

function onContextMenu(event: MouseEvent) {
  event.preventDefault();
  if (document.getElementById(MENU_ID)) hideMenu();
  const target = event.target as HTMLElement | null;
  const selection = window.getSelection()?.toString() ?? "";
  const editable = target?.closest?.(
    "input, textarea, [contenteditable]",
  ) as HTMLElement | null;
  const entries: MenuEntry[] = [];
  if (selection) {
    entries.push({ label: "复制", run: () => copyText(selection) });
  }
  if (editable) {
    entries.push({
      label: "粘贴",
      run: () => {
        const insert = (text: string) => {
          if (!text || !editable) return;
          if (
            editable instanceof HTMLInputElement ||
            editable instanceof HTMLTextAreaElement
          ) {
            const start = editable.selectionStart ?? editable.value.length;
            const end = editable.selectionEnd ?? start;
            editable.setRangeText(text, start, end, "end");
            editable.dispatchEvent(new Event("input", { bubbles: true }));
            editable.focus();
          } else {
            editable.focus();
            document.execCommand("insertText", false, text);
          }
        };
        // WebView2 的异步剪贴板读常被权限策略拒绝：走后端 Win32 读取，失败再退回前端 API
        void (async () => {
          try {
            const { invoke } = await import("@tauri-apps/api/core");
            insert(await invoke<string>("read_clipboard_text"));
          } catch {
            try {
              insert((await navigator.clipboard?.readText()) ?? "");
            } catch {
              /* 无可粘贴内容 */
            }
          }
        })();
      },
    });
    entries.push({
      label: "全选",
      run: () => {
        if (
          editable instanceof HTMLInputElement ||
          editable instanceof HTMLTextAreaElement
        ) {
          editable.select();
        } else {
          const range = document.createRange();
          range.selectNodeContents(editable);
          window.getSelection()?.removeAllRanges();
          window.getSelection()?.addRange(range);
        }
      },
    });
  }
  if (entries.length === 0) return;
  showMenu(event.clientX, event.clientY, entries, target);
}

export function installWebChrome() {
  document.addEventListener("mouseover", onMouseOver, true);
  document.addEventListener("mousemove", onMouseMove, true);
  document.addEventListener(
    "mousedown",
    (event) => {
      // 菜单内部按下不关闭，否则 click 永远不会触发（粘贴/复制失效的根因）
      if ((event.target as Element | null)?.closest?.(`#${MENU_ID}`)) return;
      hideMenu();
      hideTooltipAll();
    },
    true,
  );
  document.addEventListener("scroll", hideTooltipAll, true);
  document.addEventListener("keydown", hideTooltipAll, true);
  document.addEventListener("contextmenu", onContextMenu, true);
}
