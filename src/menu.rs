//! The right-click menu on Facebook/Instagram pages: the useful browser items, plus "Download photo/video".
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use webview2_com::{
    ContextMenuRequestedEventHandler, CustomItemSelectedEventHandler,
    Microsoft::Web::WebView2::Win32::*, take_pwstr,
};
use windows_core::{HSTRING, Interface, PWSTR};
use wry::{WebView, WebViewExtWindows};

/// Browser items worth keeping. Everything else (Inspect, Print, "Import passwords", Back/Reload, …) goes.
const KEEP: &[&str] = &[
    "emoji", "undo", "redo", "cut", "copy", "paste", "pasteAndMatchStyle", "selectAll",
    "copyLinkLocation", "copyImage", "copyImageLocation", "saveImageAs", "copyVideoLocation",
    "spellCheck", "spellingSuggestion", "addToDictionary",
];

fn keep(name: &str, label: &str) -> bool {
    // Spelling suggestions have no fixed name: keep any item that isn't a known browser extra.
    let extras = ["importPasswords", "writingDirection", "moreTools", "inspectElement", "print", "saveAs", "back", "forward",
        "reload", "createQrCode", "share", "webCapture", "openLinkInNewWindow", "saveLinkAs", "readAloud", "translate",
        "searchWeb", "openLinkInProfile", "saveMediaAs", "pictureInPicture", "loop", "showAllControls", "copyLinkToHighlight"];
    if extras.contains(&name) { return false; }
    // Some extras only have the generic name "other", so check the words too, before the keep list.
    let l = label.to_ascii_lowercase().replace('&', "");
    if l.contains("password") || l.contains("writing direction") || l.contains("more tools") || l.contains("inspect") {
        return false;
    }
    KEEP.contains(&name) || name == "other"
}

/// What the page last said is under the mouse: (video?, file address). Empty when nothing.
pub type Under = Arc<Mutex<Option<(std::time::Instant, bool, String)>>>;

pub fn install(page: &WebView, under: Under, on_download: impl Fn(String, bool) + Clone + 'static, log: Option<PathBuf>) {
    let _ = (|| -> windows_core::Result<()> {
        let wv = page.webview();
        let env9 = unsafe { wv.cast::<ICoreWebView2_2>()?.Environment()?.cast::<ICoreWebView2Environment9>()? };
        let handler = ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let items = unsafe { args.MenuItems()? };
            tidy(&items, log.as_deref())?;
            // Only an answer from this very right-click counts.
            let Some((_, video, url)) = under.lock().ok().and_then(|mut u| u.take()).filter(|u| u.0.elapsed().as_millis() < 1500) else { return Ok(()) };
            let ok = url.starts_with("https://");
            let label = match (video, ok) {
                (true, true) => "Download video",
                (true, false) => "This video can't be downloaded",
                (false, _) => "Download photo",
            };
            let item = unsafe { env9.CreateContextMenuItem(&HSTRING::from(label), None, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND)? };
            if ok {
                let f = on_download.clone();
                let pick = CustomItemSelectedEventHandler::create(Box::new(move |_, _| { f(url.clone(), video); Ok(()) }));
                let mut token = Default::default();
                unsafe { item.add_CustomItemSelected(&pick, &mut token)? };
            } else {
                unsafe { item.SetIsEnabled(false)? };
            }
            let mut n = 0;
            unsafe { items.Count(&mut n)? };
            if n > 0 {
                let sep = unsafe { env9.CreateContextMenuItem(&HSTRING::new(), None, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR)? };
                unsafe { items.InsertValueAtIndex(0, &sep)? };
            }
            unsafe { items.InsertValueAtIndex(0, &item)? };
            if let Some(t) = &log { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(t) { let _ = writeln!(f, "added: {label}"); } }
            Ok(())
        }));
        let mut token = Default::default();
        unsafe { wv.cast::<ICoreWebView2_11>()?.add_ContextMenuRequested(&handler, &mut token)? };
        Ok(())
    })();
}

/// Drop the browser extras, then any separators left doubled or at the ends.
fn tidy(items: &ICoreWebView2ContextMenuItemCollection, log: Option<&Path>) -> windows_core::Result<()> {
    let mut n = 0;
    unsafe { items.Count(&mut n)? };
    let mut seen = Vec::new();
    let mut i = 0;
    while i < n {
        let it = unsafe { items.GetValueAtIndex(i)? };
        let (mut name, mut label, mut kind) = (PWSTR::null(), PWSTR::null(), COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND::default());
        unsafe { it.Name(&mut name)?; it.Label(&mut label)?; it.Kind(&mut kind)?; }
        let (name, label) = (take_pwstr(name), take_pwstr(label));
        seen.push(format!("{name}={label}"));
        if kind != COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR && !keep(&name, &label) {
            unsafe { items.RemoveValueAtIndex(i)? };
            n -= 1;
        } else {
            i += 1;
        }
    }
    // separators
    let is_sep = |i: u32| -> bool {
        let mut k = COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND::default();
        unsafe { items.GetValueAtIndex(i).and_then(|it| it.Kind(&mut k)).is_ok() && k == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR }
    };
    let mut i = 0;
    while i < n {
        if is_sep(i) && (i == 0 || i + 1 == n || is_sep(i + 1)) {
            unsafe { items.RemoveValueAtIndex(i)? };
            n -= 1;
        } else {
            i += 1;
        }
    }
    if let Some(log) = log {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log) { let _ = writeln!(f, "{}", seen.join(" | ")); }
    }
    Ok(())
}

/// Saves a photo or video into Downloads\FIG Light, named by time and real file type. Runs off the UI thread.
pub fn download(url: String, video: bool, done: impl FnOnce(Result<PathBuf, ()>) + Send + 'static) {
    std::thread::spawn(move || {
        let dir = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join("Downloads").join("FIG Light");
        let _ = std::fs::create_dir_all(&dir);
        let mut t = unsafe { std::mem::zeroed() };
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
        let t: windows_sys::Win32::Foundation::SYSTEMTIME = t;
        let stem = format!("FIG Light {} {:04}-{:02}-{:02} {:02}-{:02}-{:02}", if video { "video" } else { "photo" },
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
        let part = dir.join(format!("{stem}.part"));
        let ok = unsafe {
            windows_sys::Win32::System::Com::Urlmon::URLDownloadToFileW(
                std::ptr::null_mut(), HSTRING::from(url.as_str()).as_ptr(), HSTRING::from(part.as_os_str()).as_ptr(), 0, std::ptr::null_mut()) == 0
        };
        let head = std::fs::read(&part).ok().map(|b| b[..b.len().min(16)].to_vec()).unwrap_or_default();
        let ext = match head.as_slice() {
            [0xFF, 0xD8, ..] => "jpg",
            [0x89, b'P', b'N', b'G', ..] => "png",
            [b'G', b'I', b'F', ..] => "gif",
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
            [_, _, _, _, b'f', b't', b'y', b'p', ..] => "mp4",
            _ => "",
        };
        if !ok || ext.is_empty() {
            let _ = std::fs::remove_file(&part);
            done(Err(()));
            return;
        }
        let mut target = dir.join(format!("{stem}.{ext}"));
        for i in 2..100 { if !target.exists() { break; } target = dir.join(format!("{stem} ({i}).{ext}")); }
        done(std::fs::rename(&part, &target).map(|_| target).map_err(|_| ()));
    });
}
