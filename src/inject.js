// Injected into every Facebook page before its own scripts run.
(() => {
  if (window.__fblite) return;
  window.__fblite = true;
  if (!/(^|\.)(facebook\.com|messenger\.com|instagram\.com)$/.test(location.hostname)) return;

  const send = (o) => { try { window.ipc.postMessage(JSON.stringify(o)); } catch (_) {} };
  const onReady = (fn) => (document.readyState === 'loading' ? document.addEventListener('DOMContentLoaded', fn, { once: true }) : fn());
  const addStyle = (id, css) => {
    let s = document.getElementById(id);
    if (!s) { s = document.createElement('style'); s.id = id; (document.head || document.documentElement).appendChild(s); }
    s.textContent = css;
  };

  // =====================================================================================
  // 1. Drop telemetry / tracking calls (fire-and-forget logging only)
  // =====================================================================================
  const BLOCK = [
    /\/ajax\/bz(\?|$|\/)/, /\/ajax\/bnzai/, /\/ajax\/logging\//, /\/common\/scribe_endpoint/,
    /\/security\/hsts-pixel/, /facebook\.com\/tr[\/?]/, /connect\.facebook\.net\/.*(fbevents|signals)/,
    /\/ajax\/webstorage\/process_keys/, /\/ajax\/navigation_metrics/, /\/ajax\/qm\//,
  ];
  // Nothing is held back while signed out: sign-in pages must work exactly as Facebook made them.
  const blocked = (u) => { if (!/(?:^|;\s*)(c_user|ds_user_id)=\d/.test(document.cookie)) return false; try { u = String(u && u.url || u); return BLOCK.some((r) => r.test(u)); } catch (_) { return false; } };
  const ofetch = window.fetch;
  window.fetch = function (input) {
    if (blocked(input)) return Promise.resolve(new Response('', { status: 204 }));
    return ofetch.apply(this, arguments);
  };
  if (navigator.sendBeacon) {
    const ob = navigator.sendBeacon.bind(navigator);
    navigator.sendBeacon = (u, d) => (blocked(u) ? true : ob(u, d));
  }
  const XO = XMLHttpRequest.prototype.open, XS = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.open = function (m, u) { this.__fblBlocked = blocked(u); return XO.apply(this, arguments); };
  XMLHttpRequest.prototype.send = function () {
    if (!this.__fblBlocked) return XS.apply(this, arguments);
    const x = this;
    for (const [k, v] of [['readyState', 4], ['status', 204], ['responseText', ''], ['response', '']])
      Object.defineProperty(x, k, { value: v, configurable: true });
    setTimeout(() => {
      for (const ev of ['readystatechange', 'load', 'loadend']) {
        const h = x['on' + ev]; if (typeof h === 'function') try { h.call(x, new Event(ev)); } catch (_) {}
        try { x.dispatchEvent(new Event(ev)); } catch (_) {}
      }
    }, 0);
  };

  // =====================================================================================
  // 2. Bandwidth focus: video only plays where you asked for it
  //    Feed videos don't autoplay (they are the biggest bandwidth hog); Reels / Stories / Watch
  //    play normally, and a click on any video plays it. Everything pauses when FIG Light is hidden.
  // =====================================================================================
  const mediaRoute = () => /^\/(reel|reels|stories|watch|videos|live)\b/.test(location.pathname) || /\/videos\//.test(location.pathname);
  const oplay = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function () {
    const user = navigator.userActivation && navigator.userActivation.isActive;
    if (this instanceof HTMLVideoElement && !user && !mediaRoute() && !this.__fblUserPlayed) {
      return Promise.resolve();
    }
    if (user) this.__fblUserPlayed = true;
    return oplay.apply(this, arguments);
  };
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) document.querySelectorAll('video, audio').forEach((m) => { if (!m.paused && !mediaRoute()) m.pause(); });
  });

  // =====================================================================================
  // 3. Web notifications → native Windows toasts
  // =====================================================================================
  function FblNotification(title, opts) {
    opts = opts || {};
    send({ t: 'notify', title: String(title || ''), body: String(opts.body || '') });
    this.title = title; this.body = opts.body || ''; this.onclick = null; this.onclose = null;
  }
  FblNotification.prototype.close = function () {};
  FblNotification.prototype.addEventListener = function () {};
  FblNotification.prototype.removeEventListener = function () {};
  FblNotification.permission = 'granted';
  FblNotification.requestPermission = (cb) => { if (cb) cb('granted'); return Promise.resolve('granted'); };
  try { Object.defineProperty(window, 'Notification', { value: FblNotification, configurable: true, writable: true }); } catch (_) {}

  // Instagram's own look is in ig.js; Facebook's "log in to another app" pages stay exactly as they are.
  if (window !== window.top || /(^|\.)instagram\.com$/.test(location.hostname) || /^\/(v\d+\.\d+|dialog|oidc|oauth)\b/.test(location.pathname)) return;

  // Everything below touches the page itself. WebView2 runs this script before <html> exists,
  // so wait for it (the network/video/notification patches above are already active).
  const whenRoot = (fn) => {
    if (document.documentElement) return fn();
    const o = new MutationObserver(() => { if (document.documentElement) { o.disconnect(); fn(); } });
    o.observe(document, { childList: true });
  };
  whenRoot(() => {
  const root = document.documentElement;
  // Facebook keeps pages you visited mounted but hidden; always work on the one actually on screen.
  const curMain = () => {
    const all = document.querySelectorAll('[role="main"]');
    for (const m of all) { const r = m.getBoundingClientRect(); if (r.width > 0 && r.height > 0) return m; }
    return all[0] || null;
  };

  // =====================================================================================
  // 4. FIG Light look: loader, no top bar, no shortcuts column, wide feed, Vision theme
  // =====================================================================================
  const THEME = `
  /* ---- Vision palette (works with Facebook's own light/dark setting) ---- */
  .__fb-dark-mode, .__fb-dark-mode:root {
    --web-wash: #0d0f13 !important; --card-background: rgba(28,31,38,.92) !important; --surface-background: #161920 !important;
    --card-background-flat: #1d2129 !important; --comment-background: #232833 !important; --divider: rgba(255,255,255,.07) !important;
    --primary-text: #eef2f8 !important; --secondary-text: #9aa4b5 !important;
    --accent: #8fd3ff !important; --primary-button-background: #e9eef6 !important; --primary-button-text: #0b0d12 !important;
    --primary-button-icon: #0b0d12 !important; --popover-card-background: #1a1e26 !important; --nav-bar-background: transparent !important;
  }
  :root, .__fb-light-mode, .__fb-light-mode:root {
    --web-wash: #eef1f6 !important; --card-background: rgba(255,255,255,.94) !important; --divider: rgba(10,20,40,.08) !important;
    --accent: #2f6bd8 !important; --primary-button-background: #10131a !important; --primary-button-text: #ffffff !important;
    --primary-button-icon: #ffffff !important; --nav-bar-background: transparent !important;
  }
  :root { --card-corner-radius: 20px !important; --card-large-corner-radius: 24px !important; --card-small-corner-radius: 14px !important;
    --comment-bubble: 18px !important; --nav-list-cell-corner-radius: 12px !important; }
  :root, .__fb-dark-mode, .__fb-light-mode { --header-height: var(--fbl-top, 0px) !important; }
  html.__fb-dark-mode body { background:
    radial-gradient(900px 520px at 78% -8%, rgba(143,211,255,.10), transparent 62%),
    radial-gradient(700px 480px at 8% 108%, rgba(186,160,255,.07), transparent 60%), #0d0f13 !important; background-attachment: fixed !important; }
  html.__fb-light-mode body { background:
    radial-gradient(900px 520px at 78% -8%, rgba(47,107,216,.10), transparent 62%), #eef1f6 !important; background-attachment: fixed !important; }

  /* ---- Facebook's own top bar is replaced by the FIG Light sidebar ---- */
  div[role="banner"] { display: none !important; }
  /* Shortcuts column and right rail on Home */
  html.fbl-home [role="navigation"][aria-label="Shortcuts"], html.fbl-home div[role="complementary"] { display: none !important; }
  div[role="complementary"] { display: none !important; }

  /* ---- Wider feed column ---- */
  html.fbl-home .fbl-feedcol { width: min(var(--fbl-feed-w, 860px), calc(100vw - 48px)) !important; max-width: none !important; }
  html.fbl-home .fbl-wide { width: 100% !important; max-width: none !important; }
  html, body { overflow-x: clip !important; }

  /* ---- Feed cards: softer, glassier, animated in ---- */
  [aria-posinset] { animation: fbl-rise .5s cubic-bezier(.2,.75,.2,1) both; }
  html.__fb-dark-mode [aria-posinset] > div { box-shadow: 0 0 0 1px rgba(255,255,255,.05), 0 18px 40px -18px rgba(0,0,0,.6) !important; border-radius: 20px; }
  @keyframes fbl-rise { from { opacity: 0; transform: translateY(14px) scale(.985); filter: blur(3px); } to { opacity: 1; transform: none; filter: none; } }
  html.fbl-swap [role="main"] { animation: fbl-swap .38s cubic-bezier(.2,.75,.2,1) both; }
  @keyframes fbl-swap { from { opacity: 0; transform: translateY(8px); } to { opacity: 1; transform: none; } }
  a[href*="/gaming"], a[href*="/games"], a[href*="fb.gg/"], a[href*="/instantgames"], a[href*="/playables"] { display: none !important; }
  ::-webkit-scrollbar { width: 10px; height: 10px; } ::-webkit-scrollbar-thumb { background: rgba(140,150,170,.28); border-radius: 10px; border: 3px solid transparent; background-clip: padding-box; }
  ::-webkit-scrollbar-track { background: transparent; }

  /* ---- Floating search ---- */
  #fbl-search { position: fixed; z-index: 2147483000; top: 10px; left: var(--fbl-search-x, 50%); transform: translateX(-50%);
    width: var(--fbl-search-w, 560px); height: 46px; display: flex; align-items: center; gap: 10px; padding: 0 8px 0 16px; box-sizing: border-box;
    border-radius: 23px; font: 15px "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif; color: var(--primary-text);
    background: var(--card-background); border: 1px solid var(--divider);
    transition: top .32s cubic-bezier(.2,.75,.2,1), width .32s cubic-bezier(.2,.75,.2,1), box-shadow .32s, background .32s, backdrop-filter .32s; }
  #fbl-search.floating { top: 14px; width: calc(var(--fbl-search-w, 560px) - 80px); backdrop-filter: blur(22px) saturate(1.6);
    background: color-mix(in srgb, var(--card-background) 72%, transparent);
    box-shadow: 0 0 0 1px rgba(143,211,255,.18), 0 14px 40px -10px rgba(0,0,0,.55), 0 0 32px -6px rgba(143,211,255,.25); }
  #fbl-search svg { width: 18px; height: 18px; flex: none; fill: none; stroke: var(--secondary-text); stroke-width: 2; stroke-linecap: round; }
  #fbl-search input { all: unset; flex: 1; min-width: 0; color: var(--primary-text); }
  #fbl-search input::placeholder { color: var(--secondary-text); }
  #fbl-search kbd { font: 11px "Segoe UI",system-ui; color: var(--secondary-text); border: 1px solid var(--divider); border-radius: 6px; padding: 2px 6px; }
  #fbl-search:focus-within { box-shadow: 0 0 0 2px var(--accent), 0 14px 40px -10px rgba(0,0,0,.45); }
  html.fbl-nosearch #fbl-search { display: none; }

  /* ---- Route progress bar ---- */
  html.fbl-loading body::after { content: ""; position: fixed; z-index: 2147483647; top: 0; left: 0; height: 3px; width: 40%;
    background: linear-gradient(90deg, transparent, #cfeaff, #8fd3ff, transparent); box-shadow: 0 0 12px #8fd3ff;
    animation: fbl-bar 1.1s cubic-bezier(.4,0,.2,1) infinite; }
  html.fbl-loading [role="main"] { opacity: .55; transition: opacity .25s; filter: saturate(.8); }
  @keyframes fbl-bar { from { transform: translateX(-100%); } to { transform: translateX(260%); } }

  /* ---- Loader (replaces Facebook's splash on full page loads) ---- */
  html:not(.fbl-ready)::before { content: ""; position: fixed; inset: 0; z-index: 2147483646;
    background: radial-gradient(600px 400px at 50% 40%, rgba(143,211,255,.12), transparent 70%), #0d0f13; }
  html:not(.fbl-ready)::after { content: ""; position: fixed; z-index: 2147483647; left: 50%; top: 42%; width: 54px; height: 54px; margin: -27px 0 0 -27px;
    border-radius: 50%; border: 2px solid rgba(143,211,255,.12); border-top-color: #cfeaff; box-shadow: 0 0 24px rgba(143,211,255,.35);
    animation: fbl-spin .9s linear infinite; }
  html.fbl-light:not(.fbl-ready)::before { background: radial-gradient(600px 400px at 50% 40%, rgba(47,107,216,.10), transparent 70%), #eef1f6; }
  @keyframes fbl-spin { to { transform: rotate(360deg); } }
  `;
  // Facebook's light/dark class isn't there yet at document start; guess from the OS for the loader.
  if (!matchMedia('(prefers-color-scheme: dark)').matches) root.classList.add('fbl-light');
  addStyle('fbl-theme', THEME);
  const ready = () => root.classList.add('fbl-ready');
  setTimeout(ready, 5000); // never let the loader hang

  // ---- routes ----
  const routeClass = () => {
    const p = location.pathname;
    root.classList.toggle('fbl-home', p === '/' || p === '/home.php');
    const noSearch = /^\/(messages|reel|reels|stories|watch\/live|login|checkpoint|recover)\b/.test(p) || root.classList.contains('fbl-login') || root.classList.contains('fbl-out');
    root.classList.toggle('fbl-nosearch', noSearch);
    root.style.setProperty('--fbl-top', noSearch ? '0px' : '68px');
  };
  let lastPath = location.pathname;
  const onRoute = () => {
    if (location.pathname === lastPath) return;
    lastPath = location.pathname;
    routeClass();
    requestAnimationFrame(placeSearch);
    root.classList.remove('fbl-swap'); void root.offsetWidth; root.classList.add('fbl-swap');
    sendRoute();
  };
  for (const k of ['pushState', 'replaceState']) {
    const o = history[k];
    history[k] = function () { const r = o.apply(this, arguments); setTimeout(onRoute, 0); return r; };
  }
  window.addEventListener('popstate', () => setTimeout(onRoute, 0));
  const ROUTE_KEYS = [['chats', /^\/messages/], ['stories', /^\/stories/], ['reels', /^\/(reel|reels|watch)/], ['market', /^\/marketplace/],
    ['groups', /^\/groups/], ['friends', /^\/friends/], ['notifs', /^\/notifications/], ['menu', /^\/bookmarks/], ['feed', /^\/(home\.php)?$/]];
  const sendRoute = () => { const k = ROUTE_KEYS.find(([, r]) => r.test(location.pathname)); send({ t: 'route', key: k ? k[0] : '' }); };
  routeClass();

  // ---- instant section switching through Facebook's own router ----
  // 1) click Facebook's own link for that route if one exists (fastest),
  // 2) otherwise ask Facebook's router (found in its React tree) to go there,
  // 3) otherwise a normal page load.
  let dispatcher = null;
  const findDispatcher = () => {
    let ctx; try { ctx = window.require && window.require('CometRouterDispatcherContext'); } catch (_) { return null; }
    const mount = document.querySelector('[id^="mount_"]');
    const ck = mount && Object.getOwnPropertyNames(mount).find((k) => k.startsWith('__reactContainer'));
    if (!ctx || !ck) return null;
    const stack = [mount[ck]]; let n = 0;
    while (stack.length && n++ < 80000) {
      const f = stack.pop();
      if (!f) continue;
      if (f.type && (f.type === ctx || f.type._context === ctx) && f.memoizedProps && f.memoizedProps.value && typeof f.memoizedProps.value.go === 'function') return f.memoizedProps.value;
      if (f.sibling) stack.push(f.sibling);
      if (f.child) stack.push(f.child);
    }
    return null;
  };
  const ALT = { '/groups/feed': ['/groups'], '/reel': ['/reels', '/watch'] };
  let loadTimer = 0, navFrom = '', navSig = '', navMain = null, routeAt = 0;
  const mainSig = () => { const m = curMain(); return m ? m.innerText.slice(0, 160) : ''; };
  const loading = (on) => {
    clearTimeout(loadTimer);
    root.classList.toggle('fbl-loading', on);
    if (on) { navFrom = location.pathname; navSig = mainSig(); navMain = curMain(); routeAt = 0; loadTimer = setTimeout(() => root.classList.remove('fbl-loading'), 12000); }
  };
  // Called on every DOM change: stop the progress bar once the new route has drawn real content.
  const checkLoaded = () => {
    if (!root.classList.contains('fbl-loading') || location.pathname === navFrom) return;
    if (!routeAt) { routeAt = Date.now(); setTimeout(checkLoaded, 1500); }
    const m = curMain();
    // Drawn = a different page area is on screen, or its content changed, or 1.5 s after the address changed.
    if (!m || m !== navMain || mainSig() !== navSig || Date.now() - routeAt >= 1500) loading(false);
  };

  // Prefetch: load a page's code + data before it is clicked (sidebar hover), so the click is instant.
  const prefetched = new Map();
  window.fblPrefetch = (url, codeOnly) => {
    if (window.__fblDebugMode === 'noprefetch') return;
    try {
      const t = new URL(url, location.origin);
      const path = t.pathname + t.search;
      if (t.pathname.replace(/\/$/, '') === location.pathname.replace(/\/$/, '')) return;
      const k = path + (codeOnly ? '#code' : '');
      if (Date.now() - (prefetched.get(k) || 0) < 45000) return;
      prefetched.set(k, Date.now());
      if (!dispatcher) dispatcher = findDispatcher();
      if (!dispatcher) return;
      try { dispatcher.preloadRouteCode(path, {}); } catch (_) {}
      if (!codeOnly) try { dispatcher.prefetchRouteQueries(path, {}, {}); } catch (_) {}
    } catch (_) {}
  };
  // When idle after start-up, fetch the code (not data) for every sidebar section once.
  const warmCode = () => ['/messages/', '/notifications/', '/marketplace/', '/friends/', '/groups/feed/', '/reel/', '/stories/', '/bookmarks/', '/']
    .forEach((u, i) => setTimeout(() => window.fblPrefetch(u, true), i * 130));
  window.fblGo = (key, url) => {
    const target = new URL(url, location.origin);
    const want = target.pathname.replace(/\/$/, '') || '/';
    const here = location.pathname.replace(/\/$/, '') || '/';
    if (here === want && !target.search) { window.scrollTo({ top: 0, behavior: 'smooth' }); return; }
    loading(true);
    if (!target.search) {
      const wants = [want, ...(ALT[want] || [])];
      const match = (a) => { try { const u = new URL(a.href); return /(^|\.)facebook\.com$/.test(u.hostname) && wants.includes(u.pathname.replace(/\/$/, '') || '/'); } catch (_) { return false; } };
      const a = [...document.querySelectorAll('[role="banner"] a[href], [role="navigation"] a[href]')].find(match);
      if (a) { a.click(); return; }
    }
    try {
      if (!dispatcher) dispatcher = findDispatcher();
      if (dispatcher) { dispatcher.go(target.pathname + target.search, {}); return; }
    } catch (_) { dispatcher = null; }
    location.assign(target.href);
  };

  // ---- floating search ----
  const mountSearch = () => {
    if (document.getElementById('fbl-search') || !document.body) return;
    const box = document.createElement('form');
    box.id = 'fbl-search';
    box.innerHTML = '<svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg><input type="search" placeholder="Search Facebook" spellcheck="false" autocomplete="off"><kbd>Ctrl K</kbd>';
    box.addEventListener('submit', (e) => {
      e.preventDefault();
      const q = box.querySelector('input').value.trim();
      if (q) { window.fblGo('search', '/search/top/?q=' + encodeURIComponent(q)); box.querySelector('input').blur(); }
    });
    document.body.appendChild(box);
  };
  const placeSearch = () => {
    const main = curMain();
    const col = document.querySelector('.fbl-feedcol');
    const ref = (root.classList.contains('fbl-home') && col) || main;
    const r0 = ref && ref.getBoundingClientRect();
    if (!r0 || r0.width < 200) {
      root.style.setProperty('--fbl-search-x', Math.round(window.innerWidth / 2) + 'px');
      root.style.setProperty('--fbl-search-w', Math.round(Math.max(280, Math.min(680, window.innerWidth - 48))) + 'px');
    } else {
      const r = r0;
      root.style.setProperty('--fbl-search-x', Math.round(r.left + r.width / 2) + 'px');
      root.style.setProperty('--fbl-search-w', Math.round(Math.max(280, Math.min(680, r.width - 24))) + 'px');
    }
    const s = document.getElementById('fbl-search');
    if (s) s.classList.toggle('floating', (document.scrollingElement || root).scrollTop > 12);
  };
  window.addEventListener('scroll', () => requestAnimationFrame(placeSearch), { passive: true });
  window.addEventListener('resize', () => requestAnimationFrame(placeSearch));
  window.addEventListener('keydown', (e) => {
    if (e.ctrlKey && (e.key === 'k' || e.key === 'K')) { const i = document.querySelector('#fbl-search input'); if (i) { e.preventDefault(); i.focus(); i.select(); } }
  }, true);

  // ---- widen the feed: the column is the first ancestor of a post that is narrower than its parent ----
  // The column is the first ancestor of a post that is narrower than its parent. Inside it, Facebook
  // gives every wrapper the same fixed width as the posts, so those get stretched too.
  let postW = 0;
  const widenPost = (post, col) => {
    for (let el = post; el && el !== col; el = el.parentElement) {
      if (Math.abs(el.getBoundingClientRect().width - postW) <= 2) el.classList.add('fbl-wide');
    }
    post.classList.add('fbl-wide', 'fbl-seen');
  };
  const widenTree = (col) => {
    const q = [[col, 0]];
    while (q.length) {
      const [el, d] = q.shift();
      for (const c of el.children) {
        if (Math.abs(c.getBoundingClientRect().width - postW) <= 2) c.classList.add('fbl-wide');
        if (c.hasAttribute('aria-posinset')) { c.classList.add('fbl-seen'); continue; }
        if (d < 9) q.push([c, d + 1]);
      }
    }
  };
  const markFeed = () => {
    if (!root.classList.contains('fbl-home')) return;
    const main = curMain();
    let col = document.querySelector('.fbl-feedcol');
    if (col && !(col.isConnected && main && main.contains(col))) { col.classList.remove('fbl-feedcol'); col = null; }
    if (!col) {
      let el = main && main.querySelector('[aria-posinset]');
      if (!el) return;
      postW = Math.round(el.getBoundingClientRect().width);
      while (el && el !== main) {
        const p = el.parentElement;
        if (!p) return;
        if (p.getBoundingClientRect().width > el.getBoundingClientRect().width + 40) { col = el; break; }
        el = p;
      }
      if (!col || postW < 300) return;
      widenTree(col);           // measure while still narrow…
      col.classList.add('fbl-feedcol'); // …then let it grow
      return;
    }
    // Posts loaded by infinite scroll
    for (const post of col.querySelectorAll('[aria-posinset]:not(.fbl-seen)')) widenPost(post, col);
  };

  // =====================================================================================
  // 5. Badges + profile picture, read from Facebook's (hidden) top bar and nav links
  // =====================================================================================
  const num = (s) => { const m = /(\d+)\+?/.exec(s || ''); return m ? Math.min(+m[1], 999) : 0; };
  const badgeIn = (el) => {
    if (!el) return 0;
    const fromLabel = num(el.getAttribute('aria-label'));
    if (fromLabel) return fromLabel;
    for (const sp of el.querySelectorAll('span, div')) {
      const t = (sp.textContent || '').trim();
      if (/^\d{1,3}\+?$/.test(t) && sp.children.length === 0) return num(t);
    }
    return 0;
  };
  const linkBadge = (re) => {
    let best = 0;
    for (const a of document.querySelectorAll('[role="navigation"] a[href], [role="banner"] a[href]')) {
      try { if (re.test(new URL(a.href).pathname)) best = Math.max(best, badgeIn(a)); } catch (_) {}
    }
    return best;
  };
  let lastCounts = '', lastAvatar = '';
  const scanBadges = () => {
    const banner = document.querySelector('[role="banner"]');
    if (!banner) return;
    let msgs = 0, notifs = 0;
    for (const el of banner.querySelectorAll('[aria-label]')) {
      const l = el.getAttribute('aria-label') || '';
      if (/^(Messenger|Chats)/i.test(l)) msgs = Math.max(msgs, badgeIn(el));
      else if (/^Notifications/i.test(l)) notifs = Math.max(notifs, badgeIn(el));
    }
    const extra = { friends: linkBadge(/^\/friends/), groups: linkBadge(/^\/groups/), market: linkBadge(/^\/marketplace/), reels: linkBadge(/^\/(reel|watch)/) };
    const k = JSON.stringify([msgs, notifs, extra]);
    if (k !== lastCounts) { lastCounts = k; send({ t: 'counts', msgs, notifs, friends: extra.friends, extra }); }
    const img = banner.querySelector('svg[aria-label="Your profile"] image, [aria-label*="your profile" i] image');
    const src = img && (img.getAttribute('xlink:href') || img.getAttribute('href'));
    if (src && src !== lastAvatar) { lastAvatar = src; send({ t: 'avatar', url: src }); }
  };

  // =====================================================================================
  // 6. Sign-in detection + FIG Light sign-in screen (never reads what you type)
  // =====================================================================================
  const acct = window.__fblAccount || { name: '', color: 0 };
  const COLORS = ['#6366f1', '#0ea5e9', '#10b981', '#f59e0b', '#ef4444', '#ec4899', '#8b5cf6', '#64748b'];
  const uid = () => (/(?:^|;\s*)c_user=(\d+)/.exec(document.cookie) || [])[1] || '';
  const hasPassword = () => !!document.querySelector('input[type="password"], input[name="pass"]');
  let lastAuth = '', bareSince = 0;
  // Facebook's old-style error page after a failed "Continue": go to the normal sign-in form (once a minute at most).
  const leaveError = () => {
    if (!legacyBar() || !/something went wrong/i.test(document.body.innerText)) return;
    try {
      if (Date.now() - +(sessionStorage.fblErr || 0) < 60000) return;
      sessionStorage.fblErr = Date.now();
    } catch (_) { return; }
    location.replace('https://www.facebook.com/login/');
  };
  const legacyBar = () => document.querySelector('#blueBarDOMInspector, #pagelet_bluebar, .loggedout_menubar, .menu_login_container');
  const checkAuth = () => {
    const id = uid();
    const pass = !id && hasPassword();
    // Signed-out pages without a password box ("Continue as…"): no sign-in cookie for a while on a page that has loaded.
    const bare = !id && !pass && location.hostname === 'www.facebook.com' && document.readyState !== 'loading' && document.body && document.body.innerText.trim().length > 20;
    if (!bare) bareSince = 0; else if (!bareSince) { bareSince = Date.now(); setTimeout(checkAuth, 1600); }
    const out = !!bare && Date.now() - bareSince >= 1500;
    const login = pass || out;
    const k = id + '|' + login;
    if (k !== lastAuth) { lastAuth = k; send({ t: 'auth', uid: id, login }); }
    const was = root.classList.contains('fbl-login') || root.classList.contains('fbl-out');
    root.classList.toggle('fbl-login', pass);
    root.classList.toggle('fbl-out', out);
    if (was !== login) routeClass();
    if (login) { mountLoginChrome(); ready(); leaveError(); }
    else if (was) { const bar = document.getElementById('fbl-bar'); if (bar) bar.remove(); }
  };
  const loginCss = `
    html.fbl-login, html.fbl-login body { background: radial-gradient(900px 500px at 50% -10%, rgba(143,211,255,.16), transparent 60%), #f2f2f7 !important; }
    html.fbl-login body, html.fbl-out body { padding-top: 64px !important; }
    html.fbl-login #fbl-search, html.fbl-out #fbl-search { display: none !important; }
    #fbl-bar { position: fixed; inset: 0 0 auto 0; height: 64px; z-index: 2147483647; display: flex; align-items: center; gap: 12px;
      padding: 0 20px; background: rgba(255,255,255,.82); backdrop-filter: saturate(1.6) blur(18px);
      border-bottom: 1px solid rgba(0,0,0,.07); font: 15px/1.2 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif; color: #1c1c1e; }
    #fbl-bar .fbl-back { all: unset; cursor: default; display: flex; align-items: center; gap: 6px; color: #2f6bd8; font-weight: 600; padding: 8px 10px; border-radius: 10px; }
    #fbl-bar .fbl-back:hover { background: rgba(47,107,216,.08); }
    #fbl-bar .fbl-mid { flex: 1; display: flex; justify-content: center; align-items: center; gap: 10px; }
    #fbl-bar .fbl-av { width: 30px; height: 30px; border-radius: 50%; color: #fff; display: grid; place-items: center; font-weight: 700; font-size: 13px; }
    #fbl-bar .fbl-t b { display: block; font-size: 15px; } #fbl-bar .fbl-t span { font-size: 12px; color: #8e8e93; }
    #fbl-bar .fbl-lock { display: flex; align-items: center; gap: 6px; font-size: 12px; color: #8e8e93; max-width: 240px; }
    #fbl-bar svg { width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; flex: none; }
    html.fbl-login .fbl-card { background: #fff !important; border-radius: 24px !important; padding: 28px 28px 22px !important;
      width: auto !important; max-width: calc(100% - 32px) !important; margin: 28px auto !important;
      box-shadow: 0 1px 3px rgba(0,0,0,.06), 0 16px 40px rgba(0,0,0,.08) !important; box-sizing: border-box; }
    html.fbl-login .fbl-card input[type="text"], html.fbl-login .fbl-card input[type="email"],
    html.fbl-login .fbl-card input[type="tel"], html.fbl-login .fbl-card input[type="password"] { border-radius: 14px !important; }
    html.fbl-login .fbl-card * { max-width: 100% !important; box-sizing: border-box !important; }
    html.fbl-out footer, html.fbl-out [role="contentinfo"], html.fbl-login footer, html.fbl-login [role="contentinfo"], html.fbl-login .fbl-hide { display: none !important; }
    @media (prefers-color-scheme: dark) {
      html.fbl-login, html.fbl-login body { background: radial-gradient(900px 500px at 50% -10%, rgba(143,211,255,.18), transparent 60%), #0d0f13 !important; }
      #fbl-bar { background: rgba(20,22,28,.82); color: #f2f2f7; border-bottom-color: rgba(255,255,255,.08); }
      #fbl-bar .fbl-back { color: #8fd3ff; }
    }`;
  function mountLoginChrome() {
    if (!document.body) return;
    addStyle('fbl-login-css', loginCss);
    if (!document.getElementById('fbl-bar')) {
      const bar = document.createElement('div'); bar.id = 'fbl-bar';
      const initials = (acct.name || '?').trim().split(/\s+/).slice(0, 2).map((w) => [...w][0] || '').join('').toUpperCase() || '?';
      bar.innerHTML = `
        <button class="fbl-back"><svg viewBox="0 0 24 24"><path d="M15 5l-7 7 7 7"/></svg>Accounts</button>
        <div class="fbl-mid"><div class="fbl-av"></div><div class="fbl-t"><b></b><span>Sign in to Facebook</span></div></div>
        <div class="fbl-lock"><svg viewBox="0 0 24 24"><rect x="5" y="10" width="14" height="10" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/></svg>
          <span>You're on facebook.com. FIG Light never sees your password.</span></div>`;
      bar.querySelector('.fbl-av').textContent = initials;
      bar.querySelector('.fbl-av').style.background = COLORS[(acct.color || 0) % 8];
      bar.querySelector('b').textContent = acct.name || 'New account';
      bar.querySelector('.fbl-back').onclick = () => send({ t: 'accounts' });
      document.body.appendChild(bar);
    }
    const pw = document.querySelector('input[type="password"], input[name="pass"]');
    const form = pw && (pw.closest('form') || pw.parentElement);
    if (form && !legacyBar() && !document.querySelector('.fbl-card')) {
      let card = form;
      for (let i = 0; i < 4 && card.parentElement && card.parentElement !== document.body; i++) {
        const p = card.parentElement;
        if (p.getBoundingClientRect().width > 640) break;
        card = p;
      }
      card.classList.add('fbl-card');
    }
    document.querySelectorAll('body a[href*="/intl/save_locale"], body a[href*="locale="]').forEach((a) => {
      const box = a.closest('div:not(.fbl-card)'); if (box && !box.querySelector('input')) box.classList.add('fbl-hide');
    });
  }

  // =====================================================================================
  // 7. Wire it up
  // =====================================================================================
  let tick = 0;
  const pulse = () => {
    tick = 0;
    checkAuth();
    if (document.querySelector('[role="main"], [role="navigation"], [role="dialog"]') || (document.body && document.body.innerText.length > 300)) ready();
    if (uid() && !root.classList.contains('fbl-login')) { mountSearch(); markFeed(); placeSearch(); }
    onRoute();
    checkLoaded();
  };
  // Next frame when visible; the timer covers windows that are hidden/covered (frames are paused there).
  const schedule = () => {
    if (tick) return;
    tick = 1;
    let done = false;
    const run = () => { if (!done) { done = true; pulse(); } };
    requestAnimationFrame(run);
    setTimeout(run, 250);
  };
  onReady(() => {
    pulse();
    sendRoute();
    new MutationObserver(schedule).observe(root, { childList: true, subtree: true });
    setInterval(() => { scanBadges(); checkAuth(); }, 3000);
    setTimeout(scanBadges, 1500);
    // Get every section ready as soon as the first page is up: their code first, then what they show.
    let tries = 0;
    const warm = () => {
      if (!uid()) return;
      if (!dispatcher) dispatcher = findDispatcher();
      if (!dispatcher || !curMain()) { if (tries++ < 40) setTimeout(warm, 400); return; }
      warmCode();
      ['/messages/', '/notifications/', '/friends/', '/groups/feed/', '/marketplace/'].forEach((u, i) => setTimeout(() => window.fblPrefetch(u), 1600 + i * 350));
    };
    setTimeout(warm, 500);
  });

  // Ctrl+1..9 switch sections
  const KEYS = ['feed', 'chats', 'stories', 'reels', 'market', 'groups', 'friends', 'notifs', 'profile'];
  window.addEventListener('keydown', (e) => {
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key >= '1' && e.key <= '9') {
      e.preventDefault(); send({ t: 'nav', key: KEYS[+e.key - 1] });
    }
  }, true);
  }); // whenRoot
})();
