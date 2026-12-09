// The browser was about to open a Facebook page: hand it to FIG Light through the fblite:// link type.
(async () => {
  const $ = (id) => document.getElementById(id);
  const raw = location.hash.slice(1);
  let url = null;
  try { url = new URL(raw); } catch (_) {}
  if (!url || !/^https?:$/.test(url.protocol)) { $('title').textContent = 'Nothing to open'; return; }
  $('u').textContent = url.host + url.pathname + url.search;

  const launch = () => { location.href = 'fblite://open?u=' + encodeURIComponent(url.href); };
  $('again').onclick = launch;
  $('here').onclick = async () => {
    // Let this one tab use Facebook in the browser for the rest of the browser session.
    const tab = await chrome.tabs.getCurrent();
    await chrome.declarativeNetRequest.updateSessionRules({
      removeRuleIds: [tab.id],
      addRules: [{ id: tab.id, priority: 3, action: { type: 'allow' }, condition: { tabIds: [tab.id], resourceTypes: ['main_frame'] } }],
    });
    location.replace(url.href);
  };

  // Auto-close is opt-in: closing too early would also close the browser's "Open FIG Light?" prompt.
  const { autoClose = false } = await chrome.storage.local.get('autoClose');
  $('auto').checked = autoClose;
  $('auto').onchange = () => chrome.storage.local.set({ autoClose: $('auto').checked });
  $('hint').hidden = autoClose;
  launch();
  if (!autoClose) return;
  setTimeout(async () => {
    if (!$('auto').checked) return;
    if (history.length > 1) history.back();
    else { const tab = await chrome.tabs.getCurrent(); chrome.tabs.remove(tab.id); }
  }, 1500);
})();
