//! Facebook sometimes hands out a sign-in that only lasts until the "browser" closes, which here means
//! signing in again after every quit. Only when the user turns on "Stay signed in after quitting" is
//! it kept like a normal one; otherwise it is left as Facebook made it.
//! Cookie values never leave the browser engine. `signin.log` gets names and kinds only.
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use webview2_com::{GetCookiesCompletedHandler, Microsoft::Web::WebView2::Win32::*, take_pwstr};
use windows_core::{Interface, PCWSTR, PWSTR};
use wry::{WebView, WebViewExtWindows};

const YEAR: f64 = 365.0 * 86400.0;

/// The cookies that make up a sign-in.
fn is_signin(domain: &str, name: &str) -> bool {
    match domain.trim_start_matches('.') {
        "facebook.com" | "www.facebook.com" => matches!(name, "c_user" | "xs"),
        "instagram.com" | "www.instagram.com" => matches!(name, "ds_user_id" | "sessionid"),
        _ => false,
    }
}

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// Asks the browser engine for the sign-in cookies, logs their kinds, and (with `extend`) makes the
/// temporary ones last.
pub fn keep(page: &WebView, log: PathBuf, extend: bool) {
    let _ = (|| -> windows_core::Result<()> {
        let mgr = unsafe { page.webview().cast::<ICoreWebView2_2>()?.CookieManager()? };
        let m = mgr.clone();
        let done = GetCookiesCompletedHandler::create(Box::new(move |res, list| {
            res?;
            let Some(list) = list else { return Ok(()) };
            let mut count = 0;
            unsafe { list.Count(&mut count)? };
            let mut seen = Vec::new();
            for i in 0..count {
                let (mut name, mut domain, mut expires) = (PWSTR::null(), PWSTR::null(), 0.0);
                let c = unsafe { list.GetValueAtIndex(i)? };
                unsafe {
                    c.Name(&mut name)?;
                    c.Domain(&mut domain)?;
                    c.Expires(&mut expires)?;
                }
                let (name, domain) = (take_pwstr(name), take_pwstr(domain));
                if !is_signin(&domain, &name) {
                    continue;
                }
                let temporary = expires <= 0.0;
                if temporary && extend {
                    unsafe {
                        c.SetExpires(now() + YEAR)?;
                        m.AddOrUpdateCookie(&c)?;
                    }
                }
                seen.push(format!("{name}:{}", match (temporary, extend) { (true, true) => "temporary->kept", (true, false) => "temporary", _ => "lasting" }));
            }
            seen.sort();
            note(&log, &seen.join(" "));
            Ok(())
        }));
        unsafe { mgr.GetCookies(PCWSTR::null(), &done) }
    })();
}

/// One line per change, so a lost sign-in can be traced.
fn note(log: &PathBuf, state: &str) {
    static LAST: Mutex<Option<String>> = Mutex::new(None);
    let Ok(mut last) = LAST.lock() else { return };
    if last.as_deref() == Some(state) {
        return;
    }
    *last = Some(state.to_string());
    if std::fs::metadata(log).is_ok_and(|m| m.len() > 64 * 1024) {
        let _ = std::fs::remove_file(log);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
        let _ = writeln!(f, "{} {}", now() as u64, if state.is_empty() { "signed out" } else { state });
    }
}
