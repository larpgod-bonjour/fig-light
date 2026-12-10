// Facebook, Messenger and Instagram follow their own account's appearance setting, not the system's.
// Keep the page's light/dark mode matching FIG Light's theme (System, Dark or Light), live.
(() => {
  if (window !== window.top || window.__fblScheme) return;
  window.__fblScheme = true;
  const dark = matchMedia('(prefers-color-scheme: dark)');
  const start = () => {
    const root = document.documentElement;
    const apply = () => {
      const want = dark.matches ? '__fb-dark-mode' : '__fb-light-mode';
      const other = dark.matches ? '__fb-light-mode' : '__fb-dark-mode';
      // Only the page root: Facebook also marks single parts dark or light on purpose.
      if (root.classList.contains(other) || !root.classList.contains(want)) {
        root.classList.remove(other);
        root.classList.add(want);
      }
      if (root.classList.contains('fbl-light') === dark.matches) root.classList.toggle('fbl-light', !dark.matches);
    };
    apply();
    new MutationObserver(apply).observe(root, { attributes: true, attributeFilter: ['class'] });
    dark.addEventListener('change', apply);
  };
  // WebView2 runs this before <html> exists: wait for it.
  if (document.documentElement) start();
  else {
    const o = new MutationObserver(() => { if (document.documentElement) { o.disconnect(); start(); } });
    o.observe(document, { childList: true });
  }
})();
