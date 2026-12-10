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

/// What the page last said is under the mouse: (when, video?, file address, its post). Empty when nothing.
pub type Under = Arc<Mutex<Option<(std::time::Instant, bool, String, Post)>>>;

pub fn install(page: &WebView, under: Under, on_download: impl Fn(String, bool, Post) + Clone + 'static, log: Option<PathBuf>) {
    let _ = (|| -> windows_core::Result<()> {
        let wv = page.webview();
        let env9 = unsafe { wv.cast::<ICoreWebView2_2>()?.Environment()?.cast::<ICoreWebView2Environment9>()? };
        let handler = ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let items = unsafe { args.MenuItems()? };
            tidy(&items, log.as_deref())?;
            // Only an answer from this very right-click counts.
            let Some((_, video, url, post)) = under.lock().ok().and_then(|mut u| u.take()).filter(|u| u.0.elapsed().as_millis() < 1500) else { return Ok(()) };
            let ok = url.starts_with("https://");
            let label = match (video, ok) {
                (true, true) => "Download video",
                (true, false) => "This video can't be downloaded",
                (false, _) => "Download photo",
            };
            let item = unsafe { env9.CreateContextMenuItem(&HSTRING::from(label), None, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND)? };
            if ok {
                let f = on_download.clone();
                let pick = CustomItemSelectedEventHandler::create(Box::new(move |_, _| { f(url.clone(), video, post.clone()); Ok(()) }));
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

/// Saves a photo or video into Downloads\FIG Light as "<stem>.<real file type>". Runs off the UI thread.
pub fn download(url: String, stem: String, done: impl FnOnce(Result<PathBuf, ()>) + Send + 'static) {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    std::thread::spawn(move || {
        let dir = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join("Downloads").join("FIG Light");
        let _ = std::fs::create_dir_all(&dir);
        // Several photos of one post download at once under the same name: each gets its own part file.
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let part = dir.join(format!(".download-{}-{n}.part", std::process::id()));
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

/// Who posted a photo or video, and its caption, as the page reported them. Untrusted: only ever used
/// through [`file_stem`], which cleans them.
#[derive(Default, Clone, Debug)]
pub struct Post {
    pub author: String,
    pub caption: String,
    /// "Facebook" or "Instagram".
    pub site: String,
}

impl Post {
    pub fn from_json(v: &serde_json::Value) -> Post {
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").chars().take(2000).collect::<String>();
        Post { author: s("author"), caption: s("caption"), site: s("site") }
    }
}

/// The file name (without extension) for a download: "Name - caption", or whichever of the two
/// exists, else "Facebook photo" / "Instagram video". Safe for Windows: no path characters, no
/// invisible or direction-flipping characters, no links, not too long, never a reserved device name.
pub fn file_stem(p: &Post, video: bool) -> String {
    // A caption's first line is its headline; the rest (hashtags, credits, long text) would only clutter.
    let first = p.caption.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let (author, caption) = (clean(&p.author, 60), clean(first, 90));
    let stem = match (author.is_empty(), caption.is_empty()) {
        (false, false) => format!("{author} - {caption}"),
        (false, true) => author,
        (true, false) => caption,
        (true, true) => format!("{} {}", if p.site == "Instagram" { "Instagram" } else { "Facebook" }, if video { "video" } else { "photo" }),
    };
    let base = stem.split('.').next().unwrap_or("").trim().to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.as_bytes()[3].is_ascii_digit());
    if reserved { format!("{stem} {}", if video { "video" } else { "photo" }) } else { stem }
}

/// One line of words, at most `max` characters, cut between words.
fn clean(s: &str, max: usize) -> String {
    let mut out = String::new();
    for w in s.split_whitespace() {
        let l = w.to_ascii_lowercase();
        if l.starts_with("http://") || l.starts_with("https://") || l.starts_with("www.") {
            continue;
        }
        let w: String = w.chars().filter(|&c| !bad_char(c)).collect();
        if w.is_empty() {
            continue;
        }
        let len = out.chars().count() + usize::from(!out.is_empty()) + w.chars().count();
        if len > max {
            if out.is_empty() { out = w.chars().take(max).collect(); }
            break;
        }
        if !out.is_empty() { out.push(' '); }
        out.push_str(&w);
    }
    out.trim_matches(|c: char| matches!(c, '.' | ' ' | '-' | '…' | ',' | ';')).to_string()
}

fn bad_char(c: char) -> bool {
    c.is_control()
        || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        // Invisible and text-direction characters (they can disguise a name), keeping the joiner emoji use.
        || matches!(c as u32, 0x200B | 0x200C | 0x200E | 0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xFEFF | 0xFFF9..=0xFFFB)
}

#[cfg(test)]
mod tests {
    use super::{file_stem, Post};
    fn post(author: &str, caption: &str) -> Post { Post { author: author.into(), caption: caption.into(), site: "Facebook".into() } }
    #[test]
    fn names() {
        assert_eq!(file_stem(&post("Jane Doe", "Sunset at the beach 🌅"), false), "Jane Doe - Sunset at the beach 🌅");
        assert_eq!(file_stem(&post("nasa", ""), true), "nasa");
        assert_eq!(file_stem(&post("", "Just a caption."), false), "Just a caption");
        assert_eq!(file_stem(&post("", ""), true), "Facebook video");
        assert_eq!(file_stem(&Post { site: "Instagram".into(), ..Default::default() }, false), "Instagram photo");
        assert_eq!(file_stem(&post("A", "line one\t https://example.com/x more\n\nline two #tag"), false), "A - line one more");
    }
    #[test]
    fn unsafe_page_text_is_cleaned() {
        assert_eq!(file_stem(&post("..\\..\\Windows", "a/b:c*d?e\"f<g>h|i"), false), "Windows - abcdefghi");
        assert_eq!(file_stem(&post("x\u{202E}gpj.exe", ""), false), "xgpj.exe");
        assert_eq!(file_stem(&post("CON", ""), false), "CON photo");
        assert_eq!(file_stem(&post("com1.txt", ""), false), "com1.txt photo");
        let long = "word ".repeat(100);
        let s = file_stem(&post(&long, &long), false);
        assert!(s.chars().count() <= 60 + 3 + 90, "{s}");
        assert!(!s.ends_with(' '));
        assert_eq!(file_stem(&post(&"x".repeat(300), ""), false).len(), 60);
    }
}
