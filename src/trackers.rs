//! Meta's background analytics calls, answered inside FIG Light with an empty "204 No Content"
//! so they never leave the PC. These carry what the page measures about you (impressions, clicks,
//! timings, scroll), browser error reports and lists of stored keys; the pages work without them.
//! Not blocked: anything a page needs to show content, sign in, send messages or link accounts.
use std::sync::atomic::{AtomicUsize, Ordering};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::WebResourceRequestedEventHandler;
use windows::core::{Interface, HSTRING, PWSTR};

/// Paths on Facebook, Messenger and Instagram whose only job is logging.
const PATHS: &[&str] = &[
    "/ajax/bz",                       // "Banzai": the main analytics log
    "/ajax/bnzai",                    // older name of the same
    "/ajax/qm/",                      // performance measurements
    "/ajax/falco/",                   // event logging
    "/logging/falco",                 // event logging (Instagram)
    "/ajax/browser_error_reports/",   // browser error reports
    "/error/ig_web_error_reports/",   // browser error reports (Instagram)
    "/ajax/webstorage/process_keys/", // reports what the site stored on this PC
];
const HOSTS: &[&str] = &["facebook.com", "messenger.com", "instagram.com"];

const OK_BODY: &[u8] = br#"for (;;);{"__ar":1,"payload":null}"#;

static BLOCKED: AtomicUsize = AtomicUsize::new(0);

/// Page script for the calls sent while a page closes (navigator.sendBeacon, keep-alive fetch):
/// those can slip past the request hook, so the page drops them itself.
pub fn page_script() -> String {
    let paths: Vec<String> = PATHS.iter().map(|p| format!("{:?}", p.trim_end_matches('/'))).collect();
    format!(r#"(() => {{
  const paths = [{}];
  const hit = (u) => {{ try {{
    const x = new URL(String(u), location.href);
    return x.protocol === 'https:' && /(^|\.)(facebook|messenger|instagram)\.com$/.test(x.hostname) && paths.some((p) => x.pathname === p || x.pathname.startsWith(p + '/'));
  }} catch (e) {{ return false; }} }};
  const beacon = navigator.sendBeacon && navigator.sendBeacon.bind(navigator);
  if (beacon) navigator.sendBeacon = function (u, d) {{ return hit(u) ? true : beacon(u, d); }};
  const f = window.fetch && window.fetch.bind(window);
  if (f) window.fetch = function (r, o) {{
    const u = r && typeof r === 'object' && 'url' in r ? r.url : r;
    return hit(u) ? Promise.resolve(new Response('for (;;);{{"__ar":1,"payload":null}}', {{ status: 200, headers: {{ 'Content-Type': 'text/javascript' }} }})) : f(r, o);
  }};
}})();"#, paths.join(", "))
}

/// How many calls were blocked since FIG Light started.
pub fn blocked() -> usize { BLOCKED.load(Ordering::Relaxed) }

/// Whether `url` is one of the logging calls.
pub fn is_tracker(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let host = host.to_ascii_lowercase();
    if !HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}"))) { return false; }
    let path = path.split(['?', '#']).next().unwrap_or("");
    PATHS.iter().any(|p| {
        let p = p.trim_end_matches('/');
        path == p || path.starts_with(&format!("{p}/"))
    })
}

/// Start answering the logging calls of this webview.
pub fn block(core: &ICoreWebView2) {
    let Ok(env) = core.cast::<ICoreWebView2_2>().and_then(|c| unsafe { c.Environment() }) else { return };
    unsafe {
        for p in PATHS {
            let filter = HSTRING::from(format!("*{}*", p.trim_end_matches('/')));
            // Also catch calls from workers and frames where the engine supports it.
            let ok = core.cast::<ICoreWebView2_22>().ok().map(|c| {
                c.AddWebResourceRequestedFilterWithRequestSourceKinds(&filter, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL).is_ok()
            });
            if ok != Some(true) { let _ = core.AddWebResourceRequestedFilter(&filter, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL); }
        }
    }
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut uri = PWSTR::null();
        unsafe { args.Request()?.Uri(&mut uri)? };
        if is_tracker(&webview2_com::take_pwstr(uri)) {
            // The answer Facebook's own server gives these calls, so the page sees success and
            // doesn't start retrying or checking the connection.
            let body = unsafe { windows::Win32::UI::Shell::SHCreateMemStream(Some(OK_BODY)) };
            let response = unsafe {
                env.CreateWebResourceResponse(body.as_ref(), 200, &HSTRING::from("OK"), &HSTRING::from("Content-Type: text/javascript; charset=utf-8"))?
            };
            unsafe { args.SetResponse(&response)? };
            BLOCKED.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }));
    let mut token = Default::default();
    let _ = unsafe { core.add_WebResourceRequested(&handler, &mut token) };
}

#[cfg(test)]
mod tests {
    use super::is_tracker;
    #[test]
    fn matches_only_logging_calls() {
        for u in ["https://www.facebook.com/ajax/bz", "https://www.facebook.com/ajax/bz?__a=1", "https://www.instagram.com/ajax/bz",
            "https://www.facebook.com/ajax/qm/?x", "https://www.instagram.com/error/ig_web_error_reports/", "https://web.facebook.com/ajax/webstorage/process_keys/",
            "https://www.messenger.com/ajax/bz", "https://www.instagram.com/logging/falco"] {
            assert!(is_tracker(u), "{u}");
        }
        for u in ["https://www.facebook.com/", "https://www.facebook.com/ajax/bzz", "https://www.facebook.com/api/graphql/", "https://www.instagram.com/ajax/bulk-route-definitions/",
            "https://www.facebook.com/ig_xsite_user_info/", "https://evil.com/ajax/bz", "https://facebook.com.evil.com/ajax/bz", "http://www.facebook.com/ajax/bz",
            "https://www.facebook.com/groups/ajax/bz"] {
            assert!(!is_tracker(u), "{u}");
        }
    }
}

#[cfg(test)]
#[test]
fn dump_page_script() {
    if let Ok(p) = std::env::var("TRACKER_JS") { std::fs::write(p, page_script()).unwrap(); }
}
