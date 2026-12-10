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
  // Who posted it and its caption, from the same data: post code / id → { author, caption }.
  const posts = new Map();
  const postOf = (o) => {
    const u = o.user || o.owner || (Array.isArray(o.actors) && o.actors[0]) || null;
    const author = u && typeof u === 'object' ? String(u.username || u.name || u.full_name || '') : '';
    let caption = '';
    if (o.caption && typeof o.caption === 'object') caption = o.caption.text || '';
    else if (typeof o.caption === 'string') caption = o.caption;
    if (!caption && o.edge_media_to_caption) caption = ((((o.edge_media_to_caption.edges || [])[0]) || {}).node || {}).text || '';
    return author || caption ? { author, caption: String(caption) } : null;
  };
  const putPost = (o) => {
    if (!(o.image_versions2 || o.video_versions || o.display_url || o.carousel_media || o.edge_media_to_caption)) return;
    const p = postOf(o);
    if (!p) return;
    [o.code, o.shortcode, o.pk, o.id].forEach((k) => { if (k && !posts.has(String(k))) posts.set(String(k), p); });
  };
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
      if (o.code || o.shortcode || o.pk) putPost(o);
      if (Array.isArray(o.video_versions) && o.video_versions.length) {
        const best = o.video_versions.reduce((a, b) => ((b.width || 0) > (a.width || 0) ? b : a));
        put(o.code, best.url); put(o.pk, best.url); put(o.id, best.url);
      }
      for (const k in o) { const v = o[k]; if (v && typeof v === 'object') stack.push(v); }
    }
  };
  const scan = (text) => {
    if (typeof text !== 'string' || !/progressive_url|video_versions|image_versions2|edge_media_to_caption/.test(text)) return;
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

  // ---- who posted it, and the caption (for the file name) ----
  const text = (e) => (e ? (e.innerText || e.textContent || '') : '');
  const firstLine = (s) => s.split('\n').map((l) => l.trim()).find(Boolean) || '';
  // Drop the "… See more" / "… more" that cut-off captions end with.
  const tidy = (s) => String(s || '').replace(/\s*(?:(?:…|\.\.\.)\s*(?:See more|more)|See more|See less)\s*$/i, '').trim();
  const fromFacebook = (el) => {
    // Comments are articles too: use the one that has the post's author.
    let box = el.closest('[role="article"]');
    while (box && !box.querySelector('[data-ad-rendering-role="profile_name"], h2, h3, h4')) box = box.parentElement && box.parentElement.closest('[role="article"]');
    box = box || el.closest('[role="dialog"]');
    if (!box) return null;
    const who = box.querySelector('[data-ad-rendering-role="profile_name"]') || box.querySelector('h2, h3, h4');
    const cap = box.querySelector('[data-ad-rendering-role="story_message"], [data-ad-preview="message"], [data-ad-comet-preview="message"]');
    const author = firstLine(text(who));
    return author || cap ? { author, caption: text(cap) } : null;
  };
  // Instagram's own page details, only while they still describe the page on screen.
  const fromPageInfo = () => {
    const meta = (n) => (document.querySelector(`meta[property="${n}"], meta[name="${n}"]`) || {}).content || '';
    const here = location.pathname.match(/\/(?:p|reel|reels)\/([\w-]+)/);
    if (!here || !meta('og:url').includes(here[1])) return null;
    const title = meta('og:title');
    const user = /- ([\w.]+) on /.exec(meta('og:description'));
    const cap = /: "([\s\S]*)"\s*$/.exec(title);
    return { author: user ? user[1] : title.split(' on Instagram')[0], caption: cap ? cap[1] : '' };
  };
  const postFor = (el) => {
    let p = IG ? null : fromFacebook(el);
    if (!p || !p.caption) {
      scanPage();
      const d = keysFor(el).map((k) => posts.get(k)).find(Boolean);
      if (d) p = { author: (p && p.author) || d.author, caption: d.caption };
    }
    if (IG && (!p || !p.caption)) { const m = fromPageInfo(); if (m) p = { author: (p && p.author) || m.author, caption: (p && p.caption) || m.caption }; }
    if (IG && (!p || !p.author)) { const m = /^\/([\w.]+)\/(?:p|reel)\//.exec(location.pathname); if (m) p = { author: m[1], caption: (p && p.caption) || '' }; }
    // Not in a post (a profile or cover picture): the profile or page it is on, from the tab title.
    if (!p || !p.author) {
      const t = document.title.replace(/^\(\d+\+?\)\s*/, '');
      const who = IG ? ((/\(@([\w.]+)\)/.exec(t) || [])[1] || '') : t.replace(/\s*\|\s*Facebook$/, '');
      if (who && !/^(Facebook|Instagram|Messenger)$/.test(who)) p = { author: who, caption: (p && p.caption) || '' };
    }
    return { author: tidy((p && p.author) || ''), caption: tidy((p && p.caption) || ''), site: IG ? 'Instagram' : 'Facebook' };
  };
  // For downloads that didn't come from a right-click (Facebook's own Download button): the post open on screen.
  window.__fblPostNow = () => {
    const area = (e) => { const r = e.getBoundingClientRect(); return r.width * r.height; };
    const big = (box) => [...box.querySelectorAll('video, img')].filter((e) => e.getBoundingClientRect().width >= 200).sort((a, b) => area(b) - area(a))[0];
    // The photo viewer is a dialog; sign-in prompts are dialogs too, but without a big picture.
    const boxes = [...document.querySelectorAll('[role="dialog"]')].reverse().concat([document.querySelector('[role="main"], main'), document.body].filter(Boolean));
    const media = boxes.map(big).find(Boolean);
    return media ? postFor(media) : { author: '', caption: '', site: IG ? 'Instagram' : 'Facebook' };
  };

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
      return JSON.stringify({ kind: 'video', url, post: postFor(video) });
    }
    const ok = (e) => e.getBoundingClientRect().width >= 80 && /^https:/.test(e.currentSrc || e.src);
    // Instagram lays a see-through layer over its pictures, so also look by position.
    const img = els.find((e) => e.tagName === 'IMG' && ok(e)) || [...document.images].reverse().find((e) => ok(e) && inside(e, x, y) && getComputedStyle(e).visibility !== 'hidden');
    if (img) return JSON.stringify({ kind: 'photo', url: biggest(img), post: postFor(img) });
    return '';
  };
})();
