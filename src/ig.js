// Injected into Instagram pages: sidebar navigation, badges, sign-in detection and the FIG Light look.
(() => {
  if (window !== window.top || window.__fblIg || location.hostname !== 'www.instagram.com') return;
  window.__fblIg = true;
  const send = (o) => { try { window.ipc.postMessage(JSON.stringify(o)); } catch (_) {} };
  const uid = () => (/(?:^|;\s*)ds_user_id=(\d+)/.exec(document.cookie) || [])[1] || '';

  const CSS = `
  .__fb-dark-mode, .__fb-dark-mode:root { --ig-primary-background: 13,15,19 !important; --ig-secondary-background: 22,25,32 !important;
    --ig-elevated-background: 26,30,38 !important; --ig-separator: 38,43,53 !important; }
  html.fbl-igsearch .fbl-iggrid { display: none !important; }
  ::-webkit-scrollbar { width: 10px; height: 10px; } ::-webkit-scrollbar-track { background: transparent; }
  ::-webkit-scrollbar-thumb { background: rgba(128,140,160,.35); border-radius: 8px; border: 2px solid transparent; background-clip: padding-box; }
  @media (prefers-color-scheme: dark) { html, #splash-screen { background: #0d0f13 !important; } }
  #splash-screen > * { opacity: 0 !important; }
  #splash-screen::after { content: ""; position: fixed; left: 50%; top: 42%; width: 54px; height: 54px; margin: -27px 0 0 -27px; border-radius: 50%;
    border: 2px solid rgba(225,48,108,.15); border-top-color: #ff9a3d; animation: fbl-spin .9s linear infinite; }
  @keyframes fbl-spin { to { transform: rotate(360deg); } }
  .fbl-ignav:has(a[href="/reels/"]) { display: none !important; }
  .fbl-igroom { margin-left: 0 !important; padding-left: 0 !important; }
  html { --nav-narrow-width: 0px !important; --nav-medium-width: 0px !important; --nav-wide-width: 0px !important; }
  html.fbl-iglogin footer { display: none !important; }
  #fbl-igbar { position: fixed; z-index: 2147483647; top: 14px; left: 14px; padding: 9px 14px; border-radius: 12px; cursor: default; border: 0;
    background: rgba(28,31,38,.9); color: #eef2f8; font: 600 14px "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif; box-shadow: 0 6px 20px rgba(0,0,0,.35); }
  #fbl-igbar:hover { background: rgba(48,53,64,.95); }
  `;
  const style = () => {
    if (document.getElementById('fbl-ig-css') || !document.documentElement) return;
    const s = document.createElement('style'); s.id = 'fbl-ig-css'; s.textContent = CSS;
    (document.head || document.documentElement).appendChild(s);
  };

  // ---- Instagram's own menu: kept (its links drive the app) but not shown ----
  const path = (a) => { try { const u = new URL(a.href); return u.hostname === 'www.instagram.com' ? u.pathname : ''; } catch (_) { return ''; } };
  let menu = null, mePath = '';
  const findMenu = () => {
    if (menu && menu.isConnected) return menu;
    menu = null;
    const inbox = [...document.querySelectorAll('a[href^="/direct/inbox"]')];
    for (const a of inbox) {
      let el = a.parentElement;
      while (el && el !== document.body) {
        const has = (p) => el.querySelector('a[href^="' + p + '"]');
        if (has('/reels/') && has('/explore/') && el.querySelector('a[href="/"]')) { menu = el; return el; }
        el = el.parentElement;
      }
    }
    return null;
  };
  const tidy = () => {
    const m = findMenu();
    if (!m) return;
    // Hide just the strip of links. Its neighbour, the notifications panel, must stay visible.
    let col = m, e = m;
    while (e && e !== document.body && !e.querySelector('main')) { if (getComputedStyle(e).position === 'absolute') { col = e; break; } e = e.parentElement; }
    col.classList.add('fbl-ignav');
    const me = profileLink();
    if (me) mePath = path(me);
  };
  // Messages reserves room for the hidden menu.
  const unpad = () => {
    if (!/^\/direct\//.test(location.pathname)) return;
    const main = document.querySelector('main');
    if (!main) return;
    for (const d of [...main.querySelectorAll('div')].slice(0, 15)) {
      const l = parseFloat(getComputedStyle(d).paddingLeft);
      if (l >= 56 && l <= 90 && d.getBoundingClientRect().width > innerWidth - 40) { d.classList.add('fbl-igroom'); break; }
    }
  };
  const menuLink = (test) => { const m = findMenu(); return m && [...m.querySelectorAll('a[href]')].find(test); };
  const byIcon = (re) => { const m = findMenu(); const i = m && [...m.querySelectorAll('svg[aria-label]')].find((s) => re.test(s.getAttribute('aria-label'))); return i && (i.closest('a, [role="button"], button') || i.parentElement); };
  const FIXED = /^\/($|reels\/|explore\/|direct\/|accounts\/|stories\/|p\/|reel\/)/;
  const profileLink = () => menuLink((a) => /^\/[\w.]+\/$/.test(path(a)) && !FIXED.test(path(a)));

  // Instagram swaps its menu for the notifications panel while that is open.
  const panel = () => { const p = document.querySelector('.fbl-ignav'); return p && !p.querySelector('a[href="/reels/"]') && p.querySelector('[role="button"] svg, button svg') ? p : null; };
  // "Create" lives in Instagram's own (hidden) menu: press it for the sidebar's Create button.
  window.fblCreate = () => {
    // Already open: pressing again must not stack another one.
    const up = [...document.querySelectorAll('[role="dialog"]')].some((d) => d.getBoundingClientRect().height > 0 && d.querySelector('input[type="file"]'));
    if (up) return;
    const open = panel();
    const press = () => { const el = byIcon(/^(new post|create)$/i); if (el) el.click(); else location.assign('/create/select/'); };
    if (open) { open.querySelector('[role="button"] svg, button svg').closest('[role="button"], button').click(); setTimeout(press, 300); } else press();
  };
  window.fblGo = (key, url) => {
    const open = panel();
    if (open) {
      if (key === 'ig:notifs') return;
      const x = open.querySelector('[role="button"] svg, button svg').closest('[role="button"], button');
      x.click();
      setTimeout(() => go(key, url), 300);
    } else go(key, url);
  };
  const go = (key, url) => {
    const t = new URL(url, location.origin);
    let el = null;
    // Search: Instagram's search lives on the Explore page. Show only the box and its
    // recent searches / results (the Explore grid is hidden), with the cursor in the box.
    if (key === 'ig:search') {
      searching(true);
      const focus = (n) => { const i = searchBox(); if (i) { i.focus(); i.click(); } else if (n) setTimeout(() => focus(n - 1), 150); };
      const onExplore = /^\/explore\//.test(location.pathname);
      const b = onExplore ? null : byIcon(/^search$/i);
      if (b) b.click(); else if (!onExplore) location.assign(t.href);
      focus(20);
      return;
    }
    searching(false);
    if (key === 'ig:explore') { const i = searchBox(); if (i && document.activeElement === i) i.blur(); }
    if (key === 'ig:profile') el = profileLink();
    else if (key === 'ig:notifs') el = byIcon(/^notifications$/i);
    else if (t.pathname === location.pathname) { window.scrollTo({ top: 0, behavior: 'smooth' }); return; }
    else el = menuLink((a) => path(a) === t.pathname);
    if (el) { el.click(); if (key === 'ig:notifs') send({ t: 'route', key }); return; }
    if (key === 'ig:profile') { if (mePath) location.assign(mePath); } else if (key !== 'ig:notifs') location.assign(t.href);
  };

  // Get the other sections ready in the background, so opening them is instant.
  let warmTries = 0;
  const warm = () => {
    if (!uid()) return;
    let ctx = null, d = null;
    try { ctx = window.require('CometRouterDispatcherContext'); } catch (_) {}
    const mount = document.querySelector('[id^="mount_"]');
    const ck = mount && Object.getOwnPropertyNames(mount).find((k) => k.startsWith('__reactContainer'));
    const stack = ctx && ck ? [mount[ck]] : [];
    for (let n = 0; stack.length && n < 60000 && !d; n++) {
      const f = stack.pop();
      if ((f.type === ctx || (f.type && f.type._context === ctx)) && f.memoizedProps && f.memoizedProps.value && f.memoizedProps.value.preloadRouteCode) d = f.memoizedProps.value;
      if (f.sibling) stack.push(f.sibling);
      if (f.child) stack.push(f.child);
    }
    if (!d) { if (warmTries++ < 15) setTimeout(warm, 1000); return; }
    ['/direct/inbox/', '/explore/', '/reels/', '/'].filter((u) => u !== location.pathname).forEach((u, i) => setTimeout(() => {
      try { d.preloadRouteCode(u, {}); } catch (_) {}
      if (u !== '/reels/') try { d.prefetchRouteQueries(u, {}, {}); } catch (_) {}
    }, i * 250));
    window.__fblWarm = true;
  };

  // ---- which section, badges, sign-in ----
  let lastPath = null, lastCounts = '', lastAuth = '', lastAvatar = '';
  let wasOpen = false;
  // Search mode: on the Explore page but showing only search.
  let searchOn = false;
  const searchBox = () => [...document.querySelectorAll('input')].find((x) => /search/i.test(x.placeholder || x.getAttribute('aria-label') || ''));
  const searching = (on) => { searchOn = on; lastPath = null; document.documentElement.classList.toggle('fbl-igsearch', on); };
  const markGrid = () => {
    if (!searchOn) return;
    const box = searchBox(), main = document.querySelector('main');
    const post = main && main.querySelector('a[href*="/p/"], a[href*="/reel/"]');
    if (!box || !post || post.closest('.fbl-iggrid')) return;
    // The biggest block holding the posts but not the search box.
    let e = post;
    while (e.parentElement && e.parentElement !== main && !e.parentElement.contains(box)) e = e.parentElement;
    if (!e.contains(box)) e.classList.add('fbl-iggrid');
  };
  const route = () => {
    if (/^\/explore\/search/.test(location.pathname) && !searchOn) searching(true);
    else if (searchOn && !/^\/explore\//.test(location.pathname)) searching(false);
    markGrid();
    const p = location.pathname, open = !!panel();
    if (wasOpen && !open) lastPath = null; // panel closed: back to highlighting the page itself
    wasOpen = open;
    if (open) return;
    if (p === lastPath) return;
    lastPath = p;
    const k = p === '/' ? 'ig:feed' : /^\/direct\//.test(p) ? 'ig:chats' : /^\/reels\//.test(p) ? 'ig:reels' : searchOn ? 'ig:search' : /^\/explore\//.test(p) ? 'ig:explore' : mePath === p ? 'ig:profile' : '';
    if (k) send({ t: 'route', key: k });
  };
  const num = (el) => {
    if (!el) return 0;
    for (const x of [el, ...el.querySelectorAll('[aria-label], span, div')]) {
      const s = x.children.length ? (x.getAttribute('aria-label') || '') : (x.textContent || x.getAttribute('aria-label') || '');
      const m = /(?:^|\s)(\d{1,3})\+?(?:\s|$)/.exec(s.trim());
      if (m) return +m[1];
    }
    return 0;
  };
  // Instagram marks new activity with a small red dot instead of a number.
  const hasDot = (el) => {
    if (!el) return false;
    for (const x of [el, ...el.querySelectorAll('div, span')]) {
      if (x.querySelector('svg, img') || (x.textContent || '').trim()) continue;
      const r = x.getBoundingClientRect();
      if (r.width < 3 || r.width > 20 || r.height < 3 || r.height > 20 || Math.abs(r.width - r.height) > 3) continue;
      const m = /rgba?\((\d+),\s*(\d+),\s*(\d+)/.exec(getComputedStyle(x).backgroundColor);
      if (m && +m[1] > 190 && +m[2] < 110 && +m[3] < 130) return true;
    }
    return false;
  };
  const badges = () => {
    if (!findMenu()) return;
    const bell = byIcon(/^notifications/i);
    const msgs = num(menuLink((a) => /^\/direct\//.test(path(a)))), notifs = num(bell), dot = !notifs && hasDot(bell);
    const k = msgs + '|' + notifs + '|' + dot;
    if (k !== lastCounts) { lastCounts = k; send({ t: 'counts', ig: true, msgs, notifs, dot, friends: 0, extra: {} }); }
    const im = profileLink(), src = im && im.querySelector('img') && im.querySelector('img').src;
    if (src && src !== lastAvatar) { lastAvatar = src; send({ t: 'igavatar', url: src }); }
  };
  const auth = () => {
    const id = uid();
    const login = !id && (/^\/(accounts\/(login|onetap).*)?$/.test(location.pathname) && !findMenu() || !!document.querySelector('input[type="password"], input[name="login_credential_type"], input[name="password"]'));
    const k = id + '|' + login;
    if (k !== lastAuth) { lastAuth = k; send({ t: 'igauth', uid: id, login }); }
    document.documentElement.classList.toggle('fbl-iglogin', login);
    const bar = document.getElementById('fbl-igbar');
    if (login && !bar && document.body) {
      const b = document.createElement('button'); b.id = 'fbl-igbar'; b.textContent = '‹ Accounts'; b.onclick = () => send({ t: 'accounts' });
      document.body.appendChild(b);
    } else if (!login && bar) bar.remove();
  };

  const KEYS = ['ig:feed', 'ig:chats', 'ig:reels', 'ig:explore', 'ig:notifs', 'ig:profile'];
  window.addEventListener('keydown', (e) => {
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key >= '1' && e.key <= '6') { e.preventDefault(); send({ t: 'nav', key: KEYS[+e.key - 1] }); }
  }, true);

  const start = () => {
    let queued = false;
    const pulse = () => { queued = false; style(); if (!document.body) return; tidy(); unpad(); route(); };
    pulse(); auth(); setTimeout(warm, 1200);
    new MutationObserver(() => { if (!queued) { queued = true; setTimeout(pulse, document.readyState === 'complete' ? 120 : 16); } }).observe(document.documentElement, { childList: true, subtree: true });
    setInterval(() => { auth(); badges(); }, 2000);
  };
  // Start as soon as the page has a root, so Instagram's own menu never shows.
  if (document.documentElement) start();
  else { const o = new MutationObserver(() => { if (document.documentElement) { o.disconnect(); start(); } }); o.observe(document, { childList: true }); }
})();
