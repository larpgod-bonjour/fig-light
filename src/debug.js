// Developer probe: only included when the FBLITE_DEBUG environment variable is set.
// A/B timing of section switches: time from click until the target page is on screen and the progress bar is gone.
// FBLITE_DEBUG=noprefetch disables hover-prefetch/code warm-up for the comparison run.
(() => {
  if (!/(^|\.)facebook\.com$/.test(location.hostname)) return;
  const out = (o) => { try { window.ipc.postMessage(JSON.stringify({ t: 'debug', data: JSON.stringify(o) })); } catch (_) {} };
  out({ tag: 'doc-start', path: location.pathname, mode: window.__fblDebugMode });
  if (sessionStorage.getItem('fblAbDone')) return;
  const html = () => document.documentElement;
  const visMain = () => [...document.querySelectorAll('[role="main"]')].find((m) => { const r = m.getBoundingClientRect(); return r.width > 0 && r.height > 0; });
  const SEQ = [['chats', '/messages'], ['feed', ''], ['notifs', '/notifications'], ['feed', ''], ['friends', '/friends'], ['feed', ''],
    ['stories', '/stories'], ['feed', ''], ['menu', '/bookmarks'], ['feed', ''], ['chats', '/messages'], ['feed', '']];
  let i = 0;
  const go = (key, path, pre) => {
    const t0 = performance.now();
    const paths = [];
    window.fblGo(key, 'https://www.facebook.com' + path + '/');
    let urlAt = 0;
    const iv = setInterval(() => {
      const t = Math.round(performance.now() - t0);
      const here = location.pathname.replace(/\/$/, '');
      if (paths[paths.length - 1] !== here) paths.push(here);
      const atTarget = here === path || here.startsWith(path + '/');
      if (atTarget && !urlAt) urlAt = t;
      const m = visMain();
      const shown = atTarget && !html().classList.contains('fbl-loading') && (m ? m.innerText.length > 30 : document.body.innerText.length > 300);
      if (shown || t > 8000) {
        clearInterval(iv);
        out({ tag: 'drawn', key, prefetched: pre, ms: shown ? t : null, urlAt, paths, loading: html().classList.contains('fbl-loading') });
      }
    }, 20);
  };
  const step = () => {
    if (i >= SEQ.length) { sessionStorage.setItem('fblAbDone', '1'); out({ tag: 'done' }); return; }
    const [key, path] = SEQ[i++];
    const pre = key !== 'feed' && window.__fblDebugMode !== 'noprefetch';
    if (pre) { window.fblPrefetch('https://www.facebook.com' + path + '/'); setTimeout(() => go(key, path, true), 1500); }
    else setTimeout(() => go(key, path, false), 1500);
    setTimeout(step, 9500);
  };
  setTimeout(step, 13000);
})();
