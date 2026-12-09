// Finds the photo or video under the mouse for "Download" in the right-click menu (Facebook and Instagram).
(() => {
  if (window !== window.top || window.__fblMedia || !/^www\.(facebook|instagram)\.com$/.test(location.hostname)) return;
  window.__fblMedia = true;
  const IG = location.hostname === 'www.instagram.com';
  let last = null;
  // Tell FIG Light what is under the mouse before the menu opens.
  addEventListener('contextmenu', (e) => {
    last = { x: e.clientX, y: e.clientY };
    let m = '';
    try { m = window.__fblMediaAt(); } catch (_) {}
    try { window.ipc.postMessage(JSON.stringify({ t: 'media', m })); } catch (_) {}
  }, true);

  // Video files, learnt from the data the site already loads: Facebook video id / Instagram code → file.
  const vids = new Map();
  const put = (k, url) => { if (k && url && !vids.has(String(k))) vids.set(String(k), url); };
  const walk = (root) => {
    const stack = [root];
    for (let n = 0; stack.length && n < 300000; n++) {
      const o = stack.pop();
      if (!o || typeof o !== 'object') continue;
      if (Array.isArray(o.progressive_urls)) {
        const list = o.progressive_urls.filter((p) => p && p.progressive_url);
        const best = list.find((p) => p.metadata && p.metadata.quality === 'HD') || list[0];
        let id = o.videoId || o.video_id || o.id;
        if (!id && Array.isArray(o.dash_manifest_urls)) { const m = /[?&]v=(\d+)/.exec((o.dash_manifest_urls[0] || {}).manifest_url || ''); id = m && m[1]; }
        if (best) put(id, best.progressive_url);
      }
      if (Array.isArray(o.video_versions) && o.video_versions.length) {
        const best = o.video_versions.reduce((a, b) => ((b.width || 0) > (a.width || 0) ? b : a));
        put(o.code, best.url); put(o.pk, best.url); put(o.id, best.url);
      }
      for (const k in o) { const v = o[k]; if (v && typeof v === 'object') stack.push(v); }
    }
  };
  const scan = (text) => {
    if (typeof text !== 'string' || !(text.includes('progressive_url') || text.includes('video_versions'))) return;
    for (const part of text.split(/\n(?=[{\[])/)) {
      try { walk(JSON.parse(part.replace(/^for \(;;\);/, ''))); } catch (_) {}
    }
  };
  const ofetch = window.fetch;
  window.fetch = function () {
    const p = ofetch.apply(this, arguments);
    p.then((r) => { try { if (/json|javascript|text/.test(r.headers.get('content-type') || '')) r.clone().text().then(scan, () => {}); } catch (_) {} }, () => {});
    return p;
  };
  const XS = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.send = function () {
    this.addEventListener('load', () => { try { if (!this.responseType || this.responseType === 'text') scan(this.responseText); } catch (_) {} });
    return XS.apply(this, arguments);
  };
  let scanned = new WeakSet();
  const scanPage = () => document.querySelectorAll('script[type="application/json"]').forEach((s) => { if (!scanned.has(s)) { scanned.add(s); scan(s.textContent); } });

  // Ids/codes that a video on screen belongs to.
  const keysFor = (el) => {
    const out = [];
    const add = (v) => { if ((typeof v === 'string' || typeof v === 'number') && /^[\w-]{5,40}$/.test(String(v))) out.push(String(v)); };
    for (let e = el, i = 0; e && i < 25; e = e.parentElement, i++) {
      for (const k of Object.keys(e)) {
        if (!k.startsWith('__reactProps') && !k.startsWith('__reactFiber')) continue;
        let f = e[k];
        for (let j = 0; f && j < 6; j++) {
          const p = k.startsWith('__reactProps') ? f : f.memoizedProps;
          if (p && typeof p === 'object') ['videoID', 'videoId', 'video_id', 'videoFBID', 'code', 'shortcode', 'mediaId', 'postId', 'pk'].forEach((n) => add(p[n]));
          if (k.startsWith('__reactProps')) break;
          f = f.return;
        }
      }
      if (e.tagName === 'A') { const m = /\/(?:p|reel|reels|videos|watch\/\?v=)\/?([\w-]+)/.exec(e.getAttribute('href') || ''); if (m) add(m[1]); }
      const a = e.querySelectorAll && e.querySelectorAll('a[href*="/p/"], a[href*="/reel/"], a[href*="/videos/"]');
      if (a && a.length && a.length < 6) a.forEach((x) => { const m = /\/(?:p|reel|videos)\/([\w-]+)/.exec(x.getAttribute('href')); if (m) add(m[1]); });
      if (out.length > 30) break;
    }
    const m = /\/(?:reel|reels|p|videos)\/([\w-]+)/.exec(location.pathname) || /[?&]v=(\d+)/.exec(location.search);
    if (m) out.push(m[1]);
    return out;
  };
  const biggest = (img) => {
    let best = img.currentSrc || img.src, w = 0;
    (img.getAttribute('srcset') || '').split(',').forEach((c) => { const [u, d] = c.trim().split(/\s+/); const n = parseFloat(d) || 0; if (u && n > w) { w = n; best = u; } });
    return best;
  };
  const inside = (el, x, y) => { const r = el.getBoundingClientRect(); return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom; };

  // Called by FIG Light when the right-click menu opens.
  window.__fblMediaAt = () => {
    if (!last) return '';
    const { x, y } = last;
    const els = document.elementsFromPoint(x, y);
    let video = els.find((e) => e.tagName === 'VIDEO');
    if (!video) video = [...document.querySelectorAll('video')].find((v) => inside(v, x, y));
    if (video) {
      scanPage();
      const direct = /^https:/.test(video.currentSrc || '') ? video.currentSrc : '';
      const url = direct || keysFor(video).map((k) => vids.get(k)).find(Boolean) || '';
      return JSON.stringify({ kind: 'video', url });
    }
    const ok = (e) => e.getBoundingClientRect().width >= 80 && /^https:/.test(e.currentSrc || e.src);
    // Instagram lays a see-through layer over its pictures, so also look by position.
    const img = els.find((e) => e.tagName === 'IMG' && ok(e)) || [...document.images].reverse().find((e) => ok(e) && inside(e, x, y) && getComputedStyle(e).visibility !== 'hidden');
    if (img) return JSON.stringify({ kind: 'photo', url: biggest(img) });
    return '';
  };
})();
