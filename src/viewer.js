// Offline mode, part 2: runs on saved pages only.
(() => {
  const meta = JSON.parse(document.getElementById('fbl-meta').textContent);
  const send = (o) => { try { window.ipc.postMessage(JSON.stringify(o)); } catch (_) {} };

  const restore = () => document.querySelectorAll('[data-fbl-st]').forEach((e) => { e.scrollTop = +e.dataset.fblSt; });
  restore();
  // Grey "loading" boxes and emptied posts: nothing more is coming, so take them out.
  const bare = (e) => !e.textContent.trim() && !e.querySelector('img, image, input, textarea, [role="textbox"]');
  document.querySelectorAll('[data-visualcompletion="loading-state"], [data-virtualized]').forEach((e) => {
    if (!e.isConnected || !bare(e)) return;
    while (e.parentElement && !e.parentElement.matches('body, [role]') && bare(e.parentElement)) e = e.parentElement;
    e.remove();
  });
  window.addEventListener('load', restore);
  // Videos need the internet: say so on their still picture.
  document.querySelectorAll('[data-fbl-video]').forEach((v) => { if (v.parentElement) v.parentElement.setAttribute('data-fbl-novideo', ''); });
  document.querySelectorAll('img').forEach((i) => {
    const hide = () => { i.style.visibility = 'hidden'; };
    i.addEventListener('error', hide);
    if (i.complete && !i.naturalWidth) hide();
  });

  if (meta.saved) {
    const tag = document.createElement('div');
    tag.id = 'fbl-saved';
    const ago = () => {
      const s = Math.max(0, Date.now() / 1000 - meta.saved);
      const f = (n, w) => n + ' ' + w + (n === 1 ? '' : 's') + ' ago';
      return s < 60 ? 'just now' : s < 3600 ? f(Math.floor(s / 60), 'minute') : s < 86400 ? f(Math.floor(s / 3600), 'hour') : f(Math.floor(s / 86400), 'day');
    };
    const up = () => { tag.textContent = 'Saved ' + ago(); };
    up(); setInterval(up, 30000);
    document.body.appendChild(tag);
  }

  const toast = document.createElement('div'); toast.id = 'fbl-toast'; document.body.appendChild(toast);
  let h = 0;
  window.fblOffToast = (t) => { toast.textContent = t; toast.classList.add('on'); clearTimeout(h); h = setTimeout(() => toast.classList.remove('on'), 2600); };

  let online = null;
  window.addEventListener('click', (e) => {
    const a = e.target.closest('a[href]');
    const b = e.target.closest('[role="button"], button, [data-fbl-novideo], input, textarea, [role="textbox"]');
    if (!a && !b) return;
    e.preventDefault(); e.stopPropagation();
    if (a && online) location.href = a.href;
    else if (a) send({ t: 'offopen', url: a.href });
    else window.fblOffToast(online ? "You're back online. Refresh to use this." : 'You need internet for that.');
  }, true);
  window.addEventListener('submit', (e) => e.preventDefault(), true);
  const KEYS = /[?&]u=ig/.test(location.search) ? ['ig:feed', 'ig:chats', 'ig:reels', 'ig:explore', 'ig:notifs', 'ig:profile'] : ['feed', 'chats', 'stories', 'reels', 'market', 'groups', 'friends', 'notifs', 'profile'];
  window.addEventListener('keydown', (e) => {
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key >= '1' && e.key <= '9' && KEYS[+e.key - 1]) { e.preventDefault(); send({ t: 'nav', key: KEYS[+e.key - 1] }); }
  }, true);

  // Watch for the internet coming back.
  const probe = async () => {
    const c = new AbortController(), t = setTimeout(() => c.abort(), 8000);
    let ok = false;
    try { await fetch('https://www.facebook.com/favicon.ico?fbl=' + Date.now(), { mode: 'no-cors', cache: 'no-store', credentials: 'omit', signal: c.signal }); ok = true; } catch (_) {}
    clearTimeout(t);
    if (ok !== online) { online = ok; send({ t: 'net', on: ok }); }
  };
  probe();
  setInterval(probe, 4000);
})();
