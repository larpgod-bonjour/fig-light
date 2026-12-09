//! The WebView2 engine for a profile, started by FIG Light itself rather than by wry, so it can
//! turn on "custom crash reporting": crash dumps then stay in the profile's Crashpad folder on
//! this PC instead of being uploaded to Microsoft. Everything else matches what wry would set.
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2Environment, ICoreWebView2EnvironmentOptions,
};
use webview2_com::{CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler};
use windows::core::{HSTRING, PCWSTR};

thread_local! {
    static ENGINES: RefCell<HashMap<PathBuf, ICoreWebView2Environment>> = RefCell::new(HashMap::new());
}

fn language() -> String {
    use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName, LOCALE_ALLOW_NEUTRAL_NAMES};
    let mut buf = [0u16; 85];
    let n = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, buf.as_mut_ptr(), buf.len() as i32, LOCALE_ALLOW_NEUTRAL_NAMES) };
    String::from_utf16_lossy(&buf[..(n.max(1) - 1) as usize])
}

fn create(dir: &Path, args: &str) -> Option<ICoreWebView2Environment> {
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        options.set_additional_browser_arguments(args.to_string());
        options.set_language(language());
        options.set_is_custom_crash_reporting_enabled(true); // no crash uploads to Microsoft
    }
    let (tx, rx) = std::sync::mpsc::channel();
    unsafe {
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(dir.as_os_str()),
            &ICoreWebView2EnvironmentOptions::from(options),
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |err, env| {
                let _ = tx.send(err.ok().and(env));
                Ok(())
            })),
        )
        .ok()?;
    }
    webview2_com::wait_with_pump(rx).ok().flatten()
}

/// The shared engine for this profile folder (one per folder: WebView2 refuses mixed options).
/// None if it can't be started; wry then starts its own, as before.
pub fn for_profile(dir: Option<&Path>, args: &str) -> Option<ICoreWebView2Environment> {
    let dir = dir?.to_path_buf();
    ENGINES.with(|e| {
        if let Some(env) = e.borrow().get(&dir) { return Some(env.clone()); }
        let env = create(&dir, args)?;
        e.borrow_mut().insert(dir, env.clone());
        Some(env)
    })
}

/// Use the profile's engine for this webview, if it could be started.
pub fn on<'a>(b: wry::WebViewBuilder<'a>, env: Option<ICoreWebView2Environment>) -> wry::WebViewBuilder<'a> {
    use wry::WebViewBuilderExtWindows;
    match env { Some(env) => b.with_environment(env), None => b }
}
