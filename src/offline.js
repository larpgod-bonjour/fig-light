// Offline mode, part 1 (inside live Facebook pages): save what is on screen, notice when the internet goes.
(() => {
  if (window !== window.top || window.__fblOff || !/^www\.(facebook|instagram)\.com$/.test(location.hostname)) return;
  const IG = location.hostname === 'www.instagram.com';
  window.__fblOff = true;
  const send = (o) => { try { window.ipc.postMessage(JSON.stringify(o)); } catch (_) {} };
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));

  // ---- connection ---------------------------------------------------------------------------
  const rawFetch = window.fetch.bind(window);
  let off = false, checking = false, lastSuspect = 0;
  const probe = async () => {
    const c = new AbortController(), t = setTimeout(() => c.abort(), 8000);
    try { await rawFetch('/' + (IG ? 'robots.txt' : 'favicon.ico') + '?fbl=' + Date.now(), { method: 'HEAD', cache: 'no-store', credentials: 'omit', signal: c.signal }); return true; }
    catch (_) { return false; } finally { clearTimeout(t); }
  };
  const check = async () => {
    if (checking) return;
    checking = true;
    try {
      let ok = await probe();
      if (!ok && !off) { await wait(1500); ok = await probe(); } // one hiccup is not "offline"
      if (ok === off) {
        off = !ok;
        send({ t: 'net', on: ok });
      }
    } finally { checking = false; }
  };
  const suspect = () => { if (!off && Date.now() - lastSuspect > 8000) { lastSuspect = Date.now(); check(); } };
  window.addEventListener('offline', check);
  window.addEventListener('online', check);
  setInterval(() => { if (off || !navigator.onLine) check(); }, 4000);
  const f0 = window.fetch;
  window.fetch = function () {
    const p = f0.apply(this, arguments);
    try { p.catch((e) => { if (e instanceof TypeError) suspect(); }); } catch (_) {}
    return p;
  };
  const s0 = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.send = function () { try { this.addEventListener('error', suspect); } catch (_) {} return s0.apply(this, arguments); };

  // Offline, links open their saved copy (Facebook itself would only show an error).
  window.addEventListener('click', (e) => {
    if (!off) return;
    const a = e.target.closest && e.target.closest('a[href]');
    if (!a || a.getAttribute('href').startsWith('#')) return;
    e.preventDefault(); e.stopImmediatePropagation();
    send({ t: 'offopen', url: a.href });
  }, true);
  window.fblOffToast = (text) => {
    let t = document.getElementById('fbl-toast');
    if (!t) {
      t = document.createElement('div'); t.id = 'fbl-toast';
      t.style.cssText = 'position:fixed;z-index:2147483647;left:50%;bottom:28px;transform:translateX(-50%);padding:12px 18px;border-radius:14px;background:#1d2129;color:#eef2f8;font:14px "Segoe UI",system-ui;box-shadow:0 10px 40px rgba(0,0,0,.5);transition:opacity .3s;pointer-events:none';
      document.body.appendChild(t);
    }
    t.textContent = text; t.style.opacity = 1; clearTimeout(t._h); t._h = setTimeout(() => { t.style.opacity = 0; }, 2600);
  };

  // ---- copying a page -----------------------------------------------------------------------
  const hash = (s) => { // cyrb53
    let a = 0xdeadbeef, b = 0x41c6ce57;
    for (let i = 0; i < s.length; i++) { const c = s.charCodeAt(i); a = Math.imul(a ^ c, 2654435761); b = Math.imul(b ^ c, 1597334677); }
    a = Math.imul(a ^ (a >>> 16), 2246822507) ^ Math.imul(b ^ (b >>> 13), 3266489909);
    b = Math.imul(b ^ (b >>> 16), 2246822507) ^ Math.imul(a ^ (a >>> 13), 3266489909);
    return ((b >>> 0).toString(36) + (a >>> 0).toString(36)).padStart(8, '0');
  };
  const sources = new Map(); // asset id → where to get it
  const asset = (u) => {
    if (!u) return '';
    if (/^data:image\/svg/i.test(u)) return u;
    let id;
    try {
      const x = new URL(u, location.href);
      if (!/^(https:|blob:|data:)$/.test(x.protocol)) return '';
      // Facebook re-signs picture links all the time; path + size stays the same for the same picture.
      if (x.protocol === 'https:') id = 'i' + hash(x.pathname + '|' + (x.searchParams.get('stp') || '') + '|' + (/\.(fbcdn\.net|cdninstagram\.com)$/.test(x.hostname) ? '' : x.host + x.search));
      else id = 'b' + hash(u);
      sources.set(id, x.href);
    } catch (_) { return ''; }
    return '/a/' + id;
  };
  const cssUrls = (t, base) => t.replace(/url\(\s*(["']?)(?!#|data:|\/a\/)([^"')]+)\1\s*\)/g, (m, q, u) => {
    try { const a = asset(new URL(u, base).href); return a ? 'url("' + a + '")' : 'none'; } catch (_) { return 'none'; }
  });
  const DROP = new Set(['SCRIPT', 'STYLE', 'LINK', 'META', 'BASE', 'NOSCRIPT', 'IFRAME', 'FRAME', 'OBJECT', 'EMBED', 'TEMPLATE', 'AUDIO', 'SOURCE', 'TRACK', 'PORTAL']);
  const still = (v) => { // a picture instead of a video
    let src = '';
    try {
      if (v.videoWidth && v.readyState >= 2) {
        const c = document.createElement('canvas'), k = Math.min(1, 720 / v.videoWidth);
        c.width = v.videoWidth * k; c.height = v.videoHeight * k; c.getContext('2d').drawImage(v, 0, 0, c.width, c.height);
        src = c.toDataURL('image/jpeg', .72);
      }
    } catch (_) {}
    src = src || v.poster;
    const im = document.createElement('img');
    im.className = v.className; im.style.cssText = v.style.cssText + ';width:100%;height:100%;object-fit:contain';
    im.setAttribute('data-fbl-video', '');
    const a = asset(src); if (a) im.setAttribute('src', a);
    return im;
  };
  const POST = IG ? 'main article' : '[aria-posinset]';
  let feed = null; // { list, units: Map(position → saved post) }: Facebook empties posts you scrolled past
  const copy = (n) => {
    if (n.nodeType === 3) return document.createTextNode(n.data);
    if (n.nodeType !== 1) return null;
    const tag = n.tagName.toUpperCase();
    if (DROP.has(tag) || /^fbl-(search|bar|toast)$/.test(n.id) || n.getAttribute('role') === 'banner') return null;
    if (tag === 'INPUT' && n.type === 'password') return null;
    if (n instanceof HTMLElement && !n.getClientRects().length && getComputedStyle(n).display === 'none') return null;
    if (tag === 'VIDEO') return still(n);
    if (tag === 'CANVAS') {
      const im = document.createElement('img'); im.className = n.className; im.style.cssText = n.style.cssText;
      try { im.setAttribute('src', asset(n.toDataURL('image/png'))); } catch (_) {}
      return im;
    }
    const c = n.cloneNode(false);
    for (const { name, value } of [...n.attributes]) {
      if (/^on|^(nonce|srcset|imagesrcset|sizes|target|ping|autofocus|srcdoc|contenteditable|autoplay|integrity|formaction|action)$/i.test(name)) c.removeAttribute(name);
      else if (/^(xlink:)?href$/i.test(name) && tag !== 'IMAGE' && tag !== 'A' && !value.startsWith('#')) c.removeAttribute(name);
      else if (name === 'style' && value.includes('url(')) c.setAttribute('style', cssUrls(value, location.href));
    }
    if (tag === 'IMG') {
      const a = asset(n.currentSrc || n.src);
      c.removeAttribute('loading'); c.removeAttribute('crossorigin');
      if (a) c.setAttribute('src', a); else c.removeAttribute('src');
    } else if (tag === 'IMAGE') {
      const a = asset(n.getAttribute('href') || n.getAttribute('xlink:href'));
      c.removeAttribute('href'); c.removeAttribute('xlink:href'); if (a) c.setAttribute('href', a);
    } else if (tag === 'A') {
      const h = typeof n.href === 'string' ? n.href : '';
      if (/^https?:/.test(h)) c.setAttribute('href', h); else c.removeAttribute('href');
    } else if (/^(INPUT|TEXTAREA|SELECT)$/.test(tag)) {
      c.setAttribute('disabled', ''); c.removeAttribute('value');
      if (tag === 'TEXTAREA') return c; // never keep unsent drafts
    }
    if (n.getAttribute('role') === 'textbox') return c;
    if (n.scrollTop && n !== document.body) c.setAttribute('data-fbl-st', Math.round(n.scrollTop));
    if (feed && n === feed.list) {
      c.style.paddingTop = c.style.paddingBottom = '0px'; // room for posts that aren't there
      for (const k of n.children) if (!k.querySelector(POST) && !k.matches(POST) && k.textContent.trim()) { const x = copy(k); if (x) c.appendChild(x); }
      for (const [, u] of [...feed.units].sort((a, b) => a[0] - b[0])) c.appendChild(u.node.cloneNode(true));
      return c;
    }
    for (const k of n.childNodes) { const x = copy(k); if (x) c.appendChild(x); }
    return c;
  };

  // Keep every post as it was when last fully on the page.
  const FEEDY = /^\/(home\.php)?$|^\/groups\/|^\/[\w.]+\/?$/;
  const order = new Map(); // Instagram posts have no position: number them as they appear
  const posOf = (p) => {
    if (!IG) return +p.getAttribute('aria-posinset');
    const a = p.querySelector('a[href*="/p/"], a[href*="/reel/"]');
    if (!a) return 0;
    const k = (/\/(?:p|reel)\/([\w-]+)/.exec(a.pathname) || [])[1];
    if (!k) return 0;
    if (!order.has(k)) order.set(k, order.size + 1);
    return order.get(k);
  };
  const collect = () => {
    if (!FEEDY.test(location.pathname)) { feed = null; return; }
    const ps = [...document.querySelectorAll(POST)].filter((p) => p.getClientRects().length && !p.parentElement.closest(POST));
    if (ps.length < 2) return;
    let list = ps[0].parentElement;
    while (list && !list.contains(ps[1])) list = list.parentElement;
    if (!list) return;
    if (!feed || feed.list !== list) feed = { list, units: new Map() };
    for (const p of ps) {
      if (!list.contains(p) || p.textContent.trim().length < 20 || p.querySelector('[data-virtualized] > [hidden]')) continue;
      const pos = posOf(p); if (!pos) continue;
      const sig = p.textContent.length + '|' + p.querySelectorAll('img').length, had = feed.units.get(pos);
      if (had && had.sig === sig) continue;
      let u = p; while (u.parentElement !== list) u = u.parentElement;
      const node = copy(u);
      if (node) feed.units.set(pos, { sig, node });
    }
    if (feed.units.size > 60) for (const k of [...feed.units.keys()].sort((a, b) => a - b).slice(0, feed.units.size - 60)) feed.units.delete(k);
  };

  let cssId = '', cssText = '', cssRules = -1;
  const styles = () => {
    const sheets = [...document.styleSheets, ...document.adoptedStyleSheets].map((s) => { try { return [s, s.cssRules]; } catch (_) { return null; } }).filter(Boolean);
    const n = sheets.reduce((t, [, r]) => t + r.length, 0);
    if (n !== cssRules) {
      cssRules = n; cssText = '';
      for (const [s, rules] of sheets) {
        if (s.disabled) continue;
        const base = s.href || location.href;
        for (const r of rules) if (r.type !== 3) cssText += cssUrls(r.cssText, base) + '\n';
      }
      cssId = 'c' + hash(cssText);
    }
    return cssId;
  };

  const NEVER = /^\/(login|checkpoint|recover|two_factor|two_step|settings|privacy|security|ads|adsmanager|business|accountscenter|fbpay|pay|payments|dialog|help|logout|confirmemail|identity|search|accounts|challenge|oidc|oauth|v\d+\.\d+)\b/i;
  let meAt = 0, mePath = '';
  // Instagram's notifications are a panel without an address: give it one.
  const inPanel = () => { const p = IG && document.querySelector('.fbl-ignav'); return !!p && !p.querySelector('a[href="/reels/"]'); };
  const here = () => location.pathname + (inPanel() ? '#notifs' : '');
  // Remember which address "Profile" leads to (it redirects to your own name).
  const hookGo = () => {
    const g = window.fblGo;
    if (!g || g.__off) return;
    window.fblGo = (k, u) => { if (/\/me\/?$/.test(u)) meAt = Date.now(); return g(k, u); };
    window.fblGo.__off = true;
  };
  let lastKey = '', keyAt = 0, savedAt = 0, savedKey = '', dirty = true;
  const snapshot = () => {
    if (off || !/(?:^|;\s*)(c_user|ds_user_id)=\d+/.test(document.cookie) || NEVER.test(location.pathname) || !document.body) return;
    const root = document.documentElement;
    if (root.classList.contains('fbl-login') || root.classList.contains('fbl-loading') || document.querySelector('input[type="password"]')) return;
    if (document.body.innerText.length < 80) return;
    collect();
    const box = document.createElement('div');
    for (const k of document.body.childNodes) { const x = copy(k); if (x) box.appendChild(x); }
    const html = box.innerHTML, css = styles();
    const assets = [...new Set((html + cssText).match(/\/a\/[a-z0-9]{6,40}/g) || [])].map((x) => x.slice(3));
    const cls = (e) => (typeof e.className === 'string' ? e.className : '').replace(/\bfbl-(loading|swap)\b/g, '');
    const msg = { t: 'offpage', url: inPanel() ? 'https://www.instagram.com/notifications/' : location.href, len: box.textContent.length, html, css, assets, lang: root.lang, dir: root.dir,
      hc: cls(root), hs: root.getAttribute('style') || '', bc: cls(document.body), bs: document.body.getAttribute('style') || '' };
    send(msg);
    if (here() === mePath) send({ ...msg, me: true });
    savedAt = Date.now(); savedKey = here(); dirty = false;
  };
  // FIG Light asks for the pictures it doesn't have yet (they come out of the browser's own cache).
  window.fblOffNeed = async (ids) => {
    const todo = [...ids];
    const worker = async () => {
      for (let id; (id = todo.shift());) {
        if (id === cssId) { send({ t: 'offasset', id, data: 'css:' + cssText }); continue; }
        const src = sources.get(id);
        if (!src) continue;
        try {
          if (src.startsWith('data:')) { send({ t: 'offasset', id, data: src }); continue; }
          const r = await rawFetch(src, { cache: 'force-cache', credentials: 'omit' });
          const b = await r.blob();
          if (!r.ok || !/^image\//.test(b.type) || b.size > 5e6) continue;
          const data = await new Promise((res, rej) => { const f = new FileReader(); f.onload = () => res(f.result); f.onerror = rej; f.readAsDataURL(b); });
          send({ t: 'offasset', id, data });
        } catch (_) {}
      }
    };
    await Promise.all([worker(), worker(), worker(), worker()]);
  };

  // ---- when to save: 4 s after a page settles, then at most every 25 s while it changes ------------
  const idle = window.requestIdleCallback ? (f) => requestIdleCallback(f, { timeout: 3000 }) : (f) => setTimeout(f, 50);
  const tick = () => {
    try {
      collect();
      const k = here(), t = Date.now();
      if (meAt) {
        if (t - meAt > 15000) meAt = 0;
        else if (t - meAt > 2500 && FEEDY.test(k) && k !== '/' && !/^\/(messages|friends|notifications|marketplace|bookmarks|stories|reels?|groups|watch|explore|direct)\b/.test(k)) { mePath = k; meAt = 0; dirty = true; savedKey = ''; }
      }
      if (k !== lastKey) { lastKey = k; keyAt = t; dirty = true; }
      if (dirty && t - keyAt > 4000 && (k !== savedKey || t - savedAt > 25000)) snapshot();
    } catch (_) {}
  };
  const start = () => {
    new MutationObserver(() => { dirty = true; }).observe(document.documentElement, { childList: true, subtree: true });
    setInterval(() => { hookGo(); if (!off && !document.hidden) idle(tick); }, 2000);
    document.addEventListener('visibilitychange', () => { if (document.hidden && dirty && !off) try { snapshot(); } catch (_) {} });
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start, { once: true }); else start();
})();
