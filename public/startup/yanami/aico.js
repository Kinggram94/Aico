(() => {
  document.addEventListener('pointerdown', (event) => {
    const target = event.target;
    if (target instanceof Element && target.closest('button, dialog, input, label, a')) return;
    if (window.launcherUI?.skip) window.launcherUI.skip();
  }, true);
})();
