// FIG Light links: Facebook pages opened in this browser are sent to the FIG Light app instead.
// Sign-in dialogs, "Log in with Facebook", share buttons, ads/business tools and help pages stay in the browser.
const FB = '^(https?://(?:(?:www|m|web|mbasic|touch)\\.)?(?:facebook|messenger|fb)\\.com(?:[/?#].*)?)$';
const DOMAINS = ['facebook.com', 'messenger.com', 'fb.com'];
const KEEP = ['dialog/', 'v*/dialog/', 'login', 'logout', 'oauth', 'x/oauth', 'plugins/', 'sharer', 'share.php', 'checkpoint',
  'recover', 'privacy', 'tr/', 'tr?', 'ads/', 'business', 'security', 'help', 'policies', 'legal', 'cookie', 'settings', 'flx/', 'l.php'];

async function apply() {
  const { off } = await chrome.storage.local.get('off');
  const go = chrome.runtime.getURL('go.html');
  const addRules = [];
  if (!off) {
    addRules.push({ id: 1, priority: 1, action: { type: 'redirect', redirect: { regexSubstitution: go + '#\\1' } },
      condition: { regexFilter: FB, isUrlFilterCaseSensitive: true, resourceTypes: ['main_frame'] } });
    for (const d of DOMAINS) for (const k of KEEP) {
      addRules.push({ id: addRules.length + 1, priority: 2, action: { type: 'allow' }, condition: { urlFilter: `||${d}/${k}`, resourceTypes: ['main_frame'] } });
    }
  }
  const old = await chrome.declarativeNetRequest.getDynamicRules();
  await chrome.declarativeNetRequest.updateDynamicRules({ removeRuleIds: old.map((r) => r.id), addRules });
  await chrome.action.setBadgeText({ text: off ? 'off' : '' });
  await chrome.action.setTitle({ title: off ? 'FIG Light links: off (click to turn on)' : 'FIG Light links: on (click to turn off)' });
}

chrome.runtime.onInstalled.addListener(apply);
chrome.runtime.onStartup.addListener(apply);
chrome.action.onClicked.addListener(async () => {
  const { off } = await chrome.storage.local.get('off');
  await chrome.storage.local.set({ off: !off });
  await apply();
});
