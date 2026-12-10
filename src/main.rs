// FIG Light — a lightweight desktop shell for Facebook.
// One native window, one WebView2 browser process per active account, one Facebook page at a time.
#![windows_subsystem = "windows"]

mod call;
mod trackers;
mod engine;
mod overlay;
mod glow;
mod links;
mod menu;
mod offline;
mod sound;
mod shortcut;
mod signin;
mod splash;

use std::{
    path::{Path, PathBuf},
    sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget},
    platform::windows::WindowBuilderExtWindows,
    window::{Icon as WinIcon, Window, WindowBuilder},
};
use tray_icon::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    Icon as TrayIco, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
use wry::{
    MemoryUsageLevel, NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
};

const SIDEBAR_HTML: &str = include_str!("sidebar.html");
/// Shown on first start; raise TERMS_VERSION when the text changes so everyone is asked again.
const TERMS: &str = include_str!("../TERMS.md");
const TERMS_VERSION: u32 = 1;
const WIDGET_HTML: &str = include_str!("widget.html");
const INJECT_JS: &str = include_str!("inject.js");
const SCHEME_JS: &str = include_str!("scheme.js");
const OFFLINE_JS: &str = include_str!("offline.js");
const IG_JS: &str = include_str!("ig.js");
const MEDIA_JS: &str = include_str!("media.js");
const DEBUG_JS: &str = include_str!("debug.js");

const SIDEBAR_FULL: f64 = 232.0;
const SIDEBAR_RAIL: f64 = 72.0;
const AUTO_RAIL_BELOW: f64 = 960.0;

/// Same args for every webview so they share ONE WebView2 browser process per profile.
/// Graphics, network and audio run inside that browser process instead of as separate helper
/// processes. Page (renderer) processes stay separate: that is Chromium's security sandbox.
const BROWSER_ARGS: &str = "--disable-background-networking --disable-component-update \
--disable-domain-reliability --disable-sync --disable-default-apps --no-pings \
--disable-features=Translate,MediaRouter,OptimizationHints,AutofillServerCommunication,msSmartScreenProtection,msEdgeShoppingAssistant,AudioServiceOutOfProcess,CalculateNativeWinOcclusion \
--enable-features=NetworkServiceInProcess2 \
--js-flags=--optimize-for-size";

/// Graphics acceleration (the tray option). Off by default: drawing pages without the graphics card
/// roughly halves the engine's memory, and keeps graphics-driver code out of reach of web pages.
static GRAPHICS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Developer runs can add switches (e.g. to simulate being offline); normal runs never do.
fn browser_args() -> String {
    if let (true, Ok(raw)) = (links::is_test(), std::env::var("FBLITE_RAWARGS")) {
        return raw; // developer runs: replace the switches entirely, to test them one by one
    }
    let base = if GRAPHICS.load(std::sync::atomic::Ordering::Relaxed) { BROWSER_ARGS.to_string() } else { format!("{BROWSER_ARGS} --disable-gpu") };
    match std::env::var("FBLITE_ARGS") {
        Ok(extra) if links::is_test() => format!("{base} {extra}"),
        _ => base,
    }
}

/// Sidebar sections → Facebook desktop routes. Switching uses Facebook's own in-page router.
const SECTIONS: &[(&str, &str)] = &[
    ("feed", "https://www.facebook.com/"),
    ("chats", "https://www.facebook.com/messages/"),
    ("stories", "https://www.facebook.com/stories/"),
    ("reels", "https://www.facebook.com/reel/"),
    ("market", "https://www.facebook.com/marketplace/"),
    ("groups", "https://www.facebook.com/groups/feed/"),
    ("friends", "https://www.facebook.com/friends/"),
    ("notifs", "https://www.facebook.com/notifications/"),
    ("profile", "https://www.facebook.com/me/"),
    ("menu", "https://www.facebook.com/bookmarks/"),
    // Instagram ("me" and "notifications" have no address of their own: ig.js opens them).
    ("ig:feed", IG_HOME),
    ("ig:chats", "https://www.instagram.com/direct/inbox/"),
    ("ig:reels", "https://www.instagram.com/reels/"),
    ("ig:explore", "https://www.instagram.com/explore/"),
    ("ig:search", "https://www.instagram.com/explore/search/"),
    ("ig:notifs", "https://www.instagram.com/notifications/"),
    ("ig:profile", "https://www.instagram.com/me/"),
];
const IG_HOME: &str = "https://www.instagram.com/";

/// Is this section key / web address Instagram's?
fn is_ig(key: &str) -> bool {
    key.starts_with("ig:") || host_matches(host_of(key), "instagram.com")
}

/// The address to load for a section from scratch.
fn load_address(key: &str) -> &'static str {
    match key {
        "ig:notifs" | "ig:profile" => IG_HOME,
        k => section_url(k).unwrap_or("https://www.facebook.com/"),
    }
}

#[derive(Debug)]
enum UserEvent {
    Ready,
    Section(String),
    Url(String),
    /// A call window's page hung up (window.close()).
    CallClosed(tao::window::WindowId),
    Title(String),
    Counts { ig: bool, msgs: u32, notifs: u32, dot: bool, friends: u32, extra: String },
    Route(String),
    Prefetch(String),
    /// The page sent a notification (its text is not used: pop-ups only say which app).
    WebNotify,
    WebNotifyDue(u64),
    /// Taskbar glow animation: (which ping, frame number).
    Glow(u32, usize),
    Auth { ig: bool, login_page: bool, uid: Option<String> },
    /// Switch between Facebook (false) and Instagram (true).
    SwitchApp(bool),
    IgAvatar(String),
    External(String),
    /// A Facebook link handed over by another app, browser or a second launch.
    OpenLink(String),
    ExtensionSetup,
    /// The internet came back (true) or went away (false).
    Net(bool),
    /// A Facebook page couldn't be loaded because there is no connection.
    NavFailed(String),
    /// A Facebook page finished loading from the internet.
    NavOk,
    /// Save a photo/video file (from the right-click menu or a site's own "Download").
    /// `post: None` asks the page which post is open first.
    Download { url: String, video: bool, post: Option<menu::Post> },
    /// First-start setup: terms accepted, sign-in step reached, theme, where account data lives, quit.
    AcceptTerms,
    SetupReady,
    SetTheme(String),
    PickStore,
    StorePicked(Option<PathBuf>),
    StoreDefault,
    Quit,
    /// Make Desktop / Start menu shortcuts.
    Shortcuts { desktop: bool, start: bool },
    ShortcutsMade(bool),
    Downloaded(Option<String>),
    /// Pictures the offline copy still needs (JSON list of ids).
    OfflineNeed(String),
    /// A link clicked while offline.
    OfflineOpen(String),
    NetRefresh,
    NetDismiss,
    ToggleWidget,
    CloseWidget,
    WidgetDrag,
    ToggleSidebar,
    Avatar(String),
    ShowMain,
    Reload,
    Back,
    ShowAccounts,
    CloseAccounts,
    SwitchAccount(String),
    AddAccount { name: String, ig: bool },
    RenameAccount(String, String),
    RemoveAccount(String),
    Tray(TrayIconEvent),
    Menu(MenuEvent),
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Account {
    id: String,
    name: String,
    color: usize,
    #[serde(default)]
    uid: Option<String>,
    #[serde(default)]
    signed_in: bool,
    #[serde(default)]
    avatar: Option<String>,
    /// Signed in to Instagram in this account.
    #[serde(default)]
    ig_in: bool,
}

impl Account {
    fn any_in(&self) -> bool {
        self.signed_in || self.ig_in
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Settings {
    last: String,
    /// Where the other app (Facebook/Instagram) was left.
    other: String,
    widget: bool,
    toasts: bool,
    rail: bool,
    /// Play the start-up sound.
    sound: bool,
    accounts: Vec<Account>,
    active: String,
    pending_delete: Vec<String>,
    /// Version of the terms the user accepted (0 = not yet).
    terms: u32,
    /// "system", "dark" or "light".
    theme: String,
    /// First-start setup got to the sign-in step.
    setup_done: bool,
    /// Keep a sign-in Facebook meant to end when the browser closes (off unless the user turns it on:
    /// Facebook hands those out on purpose, for example on shared computers).
    stay_signed_in: bool,
    /// Draw with the graphics card: smoother video, about twice the memory. Applies at next start.
    graphics: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            last: "feed".into(),
            other: String::new(),
            widget: false,
            toasts: true,
            rail: false,
            sound: true,
            accounts: vec![],
            active: String::new(),
            pending_delete: vec![],
            terms: 0,
            theme: "system".into(),
            setup_done: false,
            stay_signed_in: false,
            graphics: false,
        }
    }
}

impl Settings {
    /// The save file. If it is missing or damaged: its backup, then whatever account folders exist.
    fn load(dir: &Path) -> Self {
        let parse = |f: &str| {
            let s = std::fs::read_to_string(dir.join(f)).ok()?;
            serde_json::from_str::<Self>(s.trim_start_matches('\u{feff}')).ok()
        };
        parse("settings.json").or_else(|| parse("settings.bak")).unwrap_or_else(|| Self::recover(dir))
    }
    fn recover(dir: &Path) -> Self {
        let mut st = Self::default();
        let mut ids: Vec<String> = std::fs::read_dir(dir.join("profiles"))
            .map(|d| d.flatten().filter(|e| e.path().join("EBWebView").is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
            .unwrap_or_default();
        ids.sort();
        for (n, id) in ids.into_iter().enumerate() {
            let name = if n == 0 { "My account".to_string() } else { format!("Account {}", n + 1) };
            st.accounts.push(Account { id, name, color: n % 8, uid: None, signed_in: true, avatar: None, ig_in: false });
        }
        st
    }
    fn save(&self, dir: &Path) {
        let Ok(new) = serde_json::to_string_pretty(self) else { return };
        let path = dir.join("settings.json");
        // Keep the last good version as a backup, never a damaged one.
        if let Ok(old) = std::fs::read_to_string(&path) {
            if old == new {
                return;
            }
            if serde_json::from_str::<Self>(old.trim_start_matches('\u{feff}')).is_ok() {
                write_atomic(&dir.join("settings.bak"), old.as_bytes());
            }
        }
        write_atomic(&path, new.as_bytes());
    }
    /// Make `key` the current section, remembering where the other app was left.
    fn go(&mut self, key: &str) {
        if is_ig(key) != is_ig(&self.last) {
            self.other = std::mem::take(&mut self.last);
        }
        self.last = key.to_string();
    }
    /// Start in an app the active account is signed in to.
    fn fit_app(&mut self) {
        let Some(a) = self.active() else { return };
        let (fb, ig) = (a.signed_in, a.ig_in);
        if is_ig(&self.last) && !ig && fb {
            self.go("feed");
        } else if !is_ig(&self.last) && !fb && ig {
            self.go("ig:feed");
        }
    }
    fn active(&self) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == self.active)
    }
    fn active_mut(&mut self) -> Option<&mut Account> {
        let id = self.active.clone();
        self.accounts.iter_mut().find(|a| a.id == id)
    }
    fn new_account(&mut self, name: &str) -> String {
        let id = format!("a{}", SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0));
        let used: Vec<usize> = self.accounts.iter().map(|a| a.color).collect();
        let color = (0..8).find(|c| !used.contains(c)).unwrap_or(self.accounts.len() % 8);
        let name = clean_name(name).unwrap_or_else(|| format!("Account {}", self.accounts.len() + 1));
        self.accounts.push(Account { id: id.clone(), name, color, uid: None, signed_in: false, avatar: None, ig_in: false });
        id
    }
}

/// Write next to the file, then swap: a crash or power cut leaves the old version, never half a file.
pub fn write_atomic(path: &Path, data: &[u8]) -> bool {
    use std::io::Write;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let ok = std::fs::File::create(&tmp).and_then(|mut f| f.write_all(data).and_then(|_| f.sync_data())).is_ok();
    ok && std::fs::rename(&tmp, path).is_ok()
}

fn clean_name(s: &str) -> Option<String> {
    let s: String = s.chars().filter(|c| !c.is_control()).take(40).collect();
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    App,
    Accounts,
    Login,
}

/// Unread counts of one site (Facebook or Instagram), as its page last showed them.
#[derive(Default, Clone, Copy)]
struct SiteCounts {
    msgs: u32,
    notifs: u32,
    /// "Something new" without a number (Instagram's notifications dot).
    dot: bool,
    title_total: u32,
    /// What was already announced (pinged or popped up).
    shown: (u32, u32),
    last_toast: Option<Instant>,
}

impl SiteCounts {
    /// Badge counts when we have them; else the "(N) Facebook" title count. A dot counts as one.
    fn effective(&self) -> (u32, u32) {
        let notifs = self.notifs.max(self.title_total.saturating_sub(self.msgs)).max(u32::from(self.dot));
        (self.msgs, notifs)
    }
    fn toasted_lately(&self) -> bool {
        self.last_toast.is_some_and(|t| t.elapsed() < Duration::from_secs(6))
    }
}

struct Counts {
    fb: SiteCounts,
    ig: SiteCounts,
    friends: u32,
    extra: String,
    /// A notification the page itself sent: (which, Instagram?, counts then). Popped up a moment later,
    /// once the counts tell whether it was a message.
    web_notify: Option<(u64, bool, (u32, u32))>,
    web_gen: u64,
}

impl Counts {
    fn new() -> Self {
        Self { fb: SiteCounts::default(), ig: SiteCounts::default(), friends: 0, extra: "{}".into(), web_notify: None, web_gen: 0 }
    }
    fn site(&mut self, ig: bool) -> &mut SiteCounts {
        if ig { &mut self.ig } else { &mut self.fb }
    }
    /// Both sites together (taskbar, tray, window title).
    fn effective(&self) -> (u32, u32) {
        let ((a, b), (c, d)) = (self.fb.effective(), self.ig.effective());
        (a + c, b + d)
    }
    /// The user looked: nothing new to announce.
    fn seen(&mut self) {
        self.fb.shown = self.fb.effective();
        self.ig.shown = self.ig.effective();
    }
}

/// The simple pop-up: just which app, and whether it's a message.
fn site_toast(settings: &Settings, ig: bool, what: &str) {
    let body = match settings.active() {
        Some(a) if settings.accounts.len() > 1 => format!("{what} for {}", a.name),
        _ => what.to_string(),
    };
    toast(if ig { "Instagram" } else { "Facebook" }.into(), body);
}

/// Everything tied to one account's browser profile. Field order = drop order:
/// webviews go first, the WebContext (profile) last.
struct Session {
    widget: Option<(Window, WebView)>,
    fb: WebView,
    sidebar: WebView,
    ctx: WebContext,
    offline: Arc<offline::Store>,
}

/// The usual home of FIG Light's data. It also holds location.txt when the user chose another folder.
fn default_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("fbLite")
}

/// The folder picked during setup, if any.
fn custom_dir() -> Option<PathBuf> {
    let s = std::fs::read_to_string(default_dir().join("location.txt")).ok()?;
    let p = PathBuf::from(s.trim().trim_start_matches('\u{feff}'));
    p.is_absolute().then_some(p)
}

fn app_dir() -> PathBuf {
    let dir = custom_dir().unwrap_or_else(default_dir);
    let _ = std::fs::create_dir_all(dir.join("profiles"));
    dir
}

/// Same folder, or one inside the other: keeping data there would mix or delete it.
fn overlaps(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().to_lowercase().trim_end_matches('\\').to_string() + "\\";
    let (a, b) = (norm(a), norm(b));
    a.starts_with(&b) || b.starts_with(&a)
}

/// Windows' folder picker, on its own thread so the app keeps drawing.
fn pick_folder(owner: isize, proxy: EventLoopProxy<UserEvent>) {
    std::thread::spawn(move || {
        use windows_sys::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
        use windows_sys::Win32::UI::Shell::{SHBrowseForFolderW, SHGetPathFromIDListW, BROWSEINFOW, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS};
        let title: Vec<u16> = "Choose where FIG Light keeps your accounts. A \"FIG Light data\" folder is made inside it.".encode_utf16().chain(Some(0)).collect();
        let picked = unsafe {
            CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
            let mut bi: BROWSEINFOW = std::mem::zeroed();
            bi.hwndOwner = owner as _;
            bi.lpszTitle = title.as_ptr();
            bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
            let pidl = SHBrowseForFolderW(&bi);
            if pidl.is_null() {
                None
            } else {
                let mut buf = [0u16; 1024];
                let ok = SHGetPathFromIDListW(pidl, buf.as_mut_ptr()) != 0;
                CoTaskMemFree(pidl as _);
                let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
                (ok && n > 0).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n])))
            }
        };
        let _ = proxy.send_event(UserEvent::StorePicked(picked));
    });
}

fn wry_theme(t: &str) -> wry::Theme {
    match t { "dark" => wry::Theme::Dark, "light" => wry::Theme::Light, _ => wry::Theme::Auto }
}

fn tao_theme(t: &str) -> Option<tao::window::Theme> {
    match t { "dark" => Some(tao::window::Theme::Dark), "light" => Some(tao::window::Theme::Light), _ => None }
}

/// Background shown before a page paints, so switching never flashes the wrong colour.
fn backdrop(theme: &str, window: &Window) -> (u8, u8, u8, u8) {
    let dark = match theme { "dark" => true, "light" => false, _ => window.theme() == tao::window::Theme::Dark };
    if dark { (13, 15, 19, 255) } else { (238, 241, 246, 255) }
}

fn profile_dir(app: &Path, id: &str) -> PathBuf {
    app.join("profiles").join(id)
}

fn section_url(key: &str) -> Option<&'static str> {
    SECTIONS.iter().find(|s| s.0 == key).map(|s| s.1)
}

/// Only accept profile pictures served from Facebook's own image CDN over https.
fn valid_avatar(url: &str) -> bool {
    url.starts_with("https://") && url.len() < 2000 && (host_matches(host_of(url), "fbcdn.net") || host_matches(host_of(url), "cdninstagram.com"))
}

fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map(|x| x.1).unwrap_or(url);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..end];
    let host = host.rsplit_once('@').map(|x| x.1).unwrap_or(host);
    host.split(':').next().unwrap_or(host)
}

fn host_matches(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

/// Sites whose pages Meta writes itself, and their subdomains: the only pages that load inside
/// FIG Light. Meta's file and sandbox domains (fbcdn.net, fbsbx.com, facebook.net, cdninstagram.com)
/// are left out on purpose: they carry content Meta doesn't write, so those pages open in the browser
/// (pictures and videos are downloaded instead).
const APP_SITES: &[&str] = &["facebook.com", "messenger.com", "instagram.com"];
/// Exact hosts that also belong to Facebook's and Instagram's own sign-in.
const APP_HOSTS: &[&str] = &["fb.com", "www.fb.com", "accounts.meta.com"];
/// The pages FIG Light's own scripts run on: the only senders it takes messages from, and the only
/// pages that get camera and microphone without asking.
const MAIN_HOSTS: &[&str] = &["www.facebook.com", "web.facebook.com", "m.facebook.com", "www.messenger.com", "www.instagram.com"];

/// Lower-case host of an http(s) URL; None for any other scheme.
fn web_host(url: &str, https_only: bool) -> Option<String> {
    let lower = url.get(..8)?.to_ascii_lowercase();
    if !(lower == "https://" || (!https_only && lower.starts_with("http://"))) {
        return None;
    }
    Some(host_of(url).to_ascii_lowercase())
}

/// A Facebook, Messenger or Instagram page that may load inside FIG Light.
fn is_app_page(url: &str) -> bool {
    web_host(url, false).is_some_and(|h| APP_SITES.iter().any(|d| host_matches(&h, d)) || APP_HOSTS.contains(&h.as_str()))
}

/// One of the main Facebook / Messenger / Instagram pages, over https.
fn is_main_page(url: &str) -> bool {
    web_host(url, true).is_some_and(|h| MAIN_HOSTS.contains(&h.as_str()))
}

/// A photo/video file itself (as opposed to a page), e.g. a site's own "Download" button.
fn is_media_file(url: &str) -> bool {
    let h = host_of(url);
    let path = url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    (host_matches(h, "fbcdn.net") || host_matches(h, "cdninstagram.com")) && url.starts_with("https://")
        && (url.contains("dl=1") || [".mp4", ".jpg", ".jpeg", ".png", ".webp", ".gif"].iter().any(|e| path.ends_with(e)))
}

fn is_video_file(url: &str) -> bool {
    url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase().ends_with(".mp4")
}

/// A Facebook or Messenger call window (or the blank window Facebook opens before pointing it at one).
fn is_call_window(url: &str) -> bool {
    if url == "about:blank" || url.is_empty() {
        return true;
    }
    if !is_main_page(url) {
        return false;
    }
    let u = url.to_ascii_lowercase();
    ["/groupcall", "/videocall", "/rtc/", "/calls/", "call_id=", "instagram.com/call"].iter().any(|p| u.contains(p))
}

fn blocked_label(n: usize) -> String {
    match n { 0 => "No Meta trackers blocked yet".into(), 1 => "1 Meta tracker blocked".into(), n => format!("{n} Meta trackers blocked") }
}

fn is_blocked(url: &str) -> bool {
    let u = url.to_ascii_lowercase();
    let u = u.split(['?', '#']).next().unwrap_or("");
    ["/gaming", "/games", "/instantgames", "fb.gg/", "/playables"].iter().any(|p| u.contains(p))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
        match b[i] {
            b'%' if i + 2 < b.len() => match (hex(b[i + 1]), hex(b[i + 2])) {
                (Some(h), Some(l)) => { out.push(h * 16 + l); i += 3; }
                _ => { out.push(b'%'); i += 1; }
            },
            b'+' => { out.push(b' '); i += 1; }
            c => { out.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// l.facebook.com/l.php?u=<real url>  → the real URL, skipping Facebook's click tracking.
fn unwrap_link_shim(url: &str) -> Option<String> {
    let h = host_of(url);
    if !["l.facebook.com", "lm.facebook.com", "l.instagram.com"].contains(&h) {
        return None;
    }
    let query = url.split_once('?')?.1;
    query.split('&').find_map(|kv| kv.strip_prefix("u=")).map(percent_decode)
}

/// A plain web link that is safe to hand to Windows: http(s), a real host, and nothing (spaces, quotes,
/// control characters) that a program reading it as a command line could split into something else.
fn safe_web_link(url: &str) -> bool {
    url.len() <= 8192
        && web_host(url, false).is_some_and(|h| !h.is_empty() && h.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.[]:".contains(&b)))
        && !url.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '<' | '>' | '\\' | '^' | '`' | '|'))
}

fn open_external(url: &str) {
    // Straight to Windows' own link handler, for safe http(s) links only: no command line in between.
    if !safe_web_link(url) {
        return;
    }
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (verb, file) = (wide("open"), wide(url));
    unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
}

/// A picture or video on Meta's own file servers (what right-click Save may fetch). Downloading is
/// safe from all of them: the file is only kept if it really is a picture or video.
fn is_media_host(url: &str) -> bool {
    web_host(url, true).is_some_and(|h| ["fbcdn.net", "cdninstagram.com", "fbsbx.com"].iter().any(|d| host_matches(&h, d)))
}

fn toast(title: String, body: String) {
    std::thread::spawn(move || {
        let _ = notify_rust::Notification::new().summary(&title).body(&body).show();
    });
}

/// Delete a profile folder; WebView2 may still be shutting down, so retry for a while.
fn delete_profile_later(dir: PathBuf) {
    std::thread::spawn(move || {
        for _ in 0..20 {
            if !dir.exists() || std::fs::remove_dir_all(&dir).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

/// App icon (32×32, assets/icon32.rgba), with an optional red unread dot.
fn icon_rgba(badge: bool) -> Vec<u8> {
    let mut px = include_bytes!("../assets/icon32.rgba").to_vec();
    for i in 0..if badge { 32 * 32 } else { 0 } {
        let (x, y) = (i % 32, i / 32);
        if (x - 25i32).pow(2) + (y - 6i32).pow(2) <= 36 {
            let o = i as usize * 4;
            px[o..o + 4].copy_from_slice(&[239, 68, 68, 255]);
        }
    }
    px
}

fn rect(x: f64, w: f64, h: f64) -> Rect {
    Rect { position: LogicalPosition::new(x, 0.0).into(), size: LogicalSize::new(w.max(0.0), h).into() }
}

/// Returns (sidebar rect, page rect, rail?) for the current mode.
fn layout(window: &Window, settings: &Settings, mode: Mode) -> (Rect, Rect, bool) {
    let size = window.inner_size().to_logical::<f64>(window.scale_factor());
    match mode {
        Mode::Accounts => (rect(0.0, size.width, size.height), rect(0.0, 0.0, size.height), false),
        Mode::Login => (rect(0.0, 0.0, size.height), rect(0.0, size.width, size.height), false),
        Mode::App => {
            let w = if settings.rail || size.width < AUTO_RAIL_BELOW { SIDEBAR_RAIL } else { SIDEBAR_FULL };
            (rect(0.0, w, size.height), rect(w, size.width - w, size.height), w <= SIDEBAR_RAIL)
        }
    }
}

fn send(proxy: &EventLoopProxy<UserEvent>, e: UserEvent) {
    let _ = proxy.send_event(e);
}

/// Messages from our own UI (sidebar / accounts screen / widget).
fn handle_ui_ipc(proxy: &EventLoopProxy<UserEvent>, msg: &str) {
    let e = match msg {
        "ready" => UserEvent::Ready,
        "widget" => UserEvent::ToggleWidget,
        "closewidget" => UserEvent::CloseWidget,
        "drag" => UserEvent::WidgetDrag,
        "rail" => UserEvent::ToggleSidebar,
        "reload" => UserEvent::Reload,
        "back" => UserEvent::Back,
        "show" => UserEvent::ShowMain,
        "accounts" => UserEvent::ShowAccounts,
        "closeaccounts" => UserEvent::CloseAccounts,
        "netrefresh" => UserEvent::NetRefresh,
        "netdismiss" => UserEvent::NetDismiss,
        "setup:terms" => UserEvent::AcceptTerms,
        "setup:ready" => UserEvent::SetupReady,
        "setup:quit" => UserEvent::Quit,
        "store:pick" => UserEvent::PickStore,
        "store:default" => UserEvent::StoreDefault,
        "shortcuts:desktop,start" => UserEvent::Shortcuts { desktop: true, start: true },
        "shortcuts:desktop" => UserEvent::Shortcuts { desktop: true, start: false },
        "shortcuts:start" => UserEvent::Shortcuts { desktop: false, start: true },
        m => {
            if let Some(t) = m.strip_prefix("theme:") {
                UserEvent::SetTheme(t.to_string())
            } else if let Some(k) = m.strip_prefix("hover:") {
                UserEvent::Prefetch(k.to_string())
            } else if let Some(k) = m.strip_prefix("nav:") {
                UserEvent::Section(k.to_string())
            } else if let Some(a) = m.strip_prefix("app:") {
                UserEvent::SwitchApp(a == "ig")
            } else if let Some(id) = m.strip_prefix("acct:switch:") {
                UserEvent::SwitchAccount(id.to_string())
            } else if let Some(name) = m.strip_prefix("acct:add:") {
                UserEvent::AddAccount { name: name.to_string(), ig: false }
            } else if let Some(name) = m.strip_prefix("acct:addig:") {
                UserEvent::AddAccount { name: name.to_string(), ig: true }
            } else if let Some(id) = m.strip_prefix("acct:remove:") {
                UserEvent::RemoveAccount(id.to_string())
            } else if let Some(rest) = m.strip_prefix("acct:rename:") {
                let Some((id, name)) = rest.split_once(':') else { return };
                UserEvent::RenameAccount(id.to_string(), name.to_string())
            } else {
                return;
            }
        }
    };
    send(proxy, e);
}

/// Messages from the injected script inside Facebook pages. Account management is NOT accepted here.
fn handle_fb_ipc(proxy: &EventLoopProxy<UserEvent>, saver: &mpsc::Sender<serde_json::Value>, msg: &str) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(msg) else { return };
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").chars().take(300).collect::<String>();
    let n = |k: &str| v.get(k).and_then(|x| x.as_u64()).unwrap_or(0).min(999) as u32;
    match v.get("t").and_then(|t| t.as_str()) {
        Some("counts") => {
            // Only small numbers for known sidebar keys get through to the sidebar.
            let mut extra = serde_json::Map::new();
            if let Some(obj) = v.get("extra").and_then(|x| x.as_object()) {
                for k in ["friends", "groups", "market", "reels"] {
                    let c = obj.get(k).and_then(|x| x.as_u64()).unwrap_or(0).min(999);
                    extra.insert(k.into(), c.into());
                }
            }
            let flag = |k: &str| v.get(k).and_then(|x| x.as_bool()).unwrap_or(false);
            send(proxy, UserEvent::Counts { ig: flag("ig"), msgs: n("msgs"), notifs: n("notifs"), dot: flag("dot"), friends: n("friends"),
                extra: serde_json::Value::Object(extra).to_string() });
        }
        Some("route") => {
            let k = s("key");
            if section_url(&k).is_some() { send(proxy, UserEvent::Route(k)); }
        }
        Some("avatar") => {
            let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string();
            if valid_avatar(&url) { send(proxy, UserEvent::Avatar(url)); }
        }
        Some("debug") => {
            if cfg!(feature = "dev") && std::env::var_os("FBLITE_DEBUG").is_some() {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(app_dir().join("debug.log")) {
                    let _ = writeln!(f, "{}", v.get("data").and_then(|x| x.as_str()).unwrap_or(""));
                }
            }
        }
        Some("notify") => send(proxy, UserEvent::WebNotify),
        Some("nav") => send(proxy, UserEvent::Section(s("key"))),
        Some("igavatar") => {
            let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string();
            if valid_avatar(&url) { send(proxy, UserEvent::IgAvatar(url)); }
        }
        Some(t @ ("auth" | "igauth")) => {
            let uid = s("uid");
            let uid = (!uid.is_empty() && uid.chars().all(|c| c.is_ascii_digit())).then_some(uid);
            let login_page = v.get("login").and_then(|x| x.as_bool()).unwrap_or(false);
            send(proxy, UserEvent::Auth { ig: t == "igauth", login_page, uid });
        }
        Some("accounts") => send(proxy, UserEvent::ShowAccounts),
        Some("net") => send(proxy, UserEvent::Net(v.get("on").and_then(|x| x.as_bool()).unwrap_or(true))),
        Some("offopen") => send(proxy, UserEvent::OfflineOpen(v.get("url").and_then(|x| x.as_str()).unwrap_or("").into())),
        Some("offpage" | "offasset") => { let _ = saver.send(v); }
        _ => {}
    }
}

fn build_fb(
    ctx: &mut WebContext,
    window: &Window,
    proxy: &EventLoopProxy<UserEvent>,
    bounds: Rect,
    url: &str,
    account: Option<&Account>,
    store: &Arc<offline::Store>,
    theme: &str,
) -> wry::Result<WebView> {
    let (p_ipc, p_title, p_nav, p_new) = (proxy.clone(), proxy.clone(), proxy.clone(), proxy.clone());
    let p_call = proxy.clone();
    let p_dl = proxy.clone();
    let under: menu::Under = Default::default();
    let under_ipc = under.clone();
    let acct = serde_json::json!({
        "name": account.map(|a| a.name.as_str()).unwrap_or(""),
        "color": account.map(|a| a.color).unwrap_or(0),
    });
    let debug = match std::env::var("FBLITE_DEBUG") {
        Ok(m) if cfg!(feature = "dev") => format!("window.__fblDebugMode={m:?};
{DEBUG_JS}"),
        _ => String::new(),
    };
    let init = format!("window.__fblAccount={acct};\n{SCHEME_JS}\n{INJECT_JS}\n{IG_JS}\n{OFFLINE_JS}\n{MEDIA_JS}\n{debug}");
    let p_need = proxy.clone();
    let saver = offline::saver(store.clone(), move |list| send(&p_need, UserEvent::OfflineNeed(list)));
    let store_web = store.clone();
    let last_nav = Arc::new(Mutex::new(url.to_string()));
    let nav_to = last_nav.clone();
    let engine = engine::for_profile(ctx.data_directory(), &browser_args());
    let b = engine::on(WebViewBuilder::new_with_web_context(ctx), engine)
        .with_url(url)
        .with_background_color((13, 15, 19, 255))
        .with_theme(wry_theme(theme))
        .with_bounds(bounds)
        .with_additional_browser_args(browser_args())
        .with_initialization_script(init)
        .with_initialization_script_for_main_only(trackers::page_script(), false)
        .with_custom_protocol(offline::SCHEME.into(), move |_, req| store_web.respond(&req))
        .with_ipc_handler(move |req| {
            // Only FIG Light's own scripts on the main pages, and the offline viewer, may talk to the app.
            let from = req.uri().to_string();
            if !is_main_page(&from) && !from.starts_with(offline::ORIGIN) {
                return;
            }
            if req.body().starts_with("{\"t\":\"media\"") {
                // What is under the mouse for the right-click menu that is about to open.
                let v: serde_json::Value = serde_json::from_str(req.body()).unwrap_or_default();
                let m: serde_json::Value = v["m"].as_str().and_then(|m| serde_json::from_str(m).ok()).unwrap_or_default();
                let url = m["url"].as_str().unwrap_or("").to_string();
                let found = m["kind"].as_str().map(|k| (std::time::Instant::now(), k == "video", url, menu::Post::from_json(&m["post"])));
                if let Ok(mut u) = under_ipc.lock() { *u = found; }
                return;
            }
            handle_fb_ipc(&p_ipc, &saver, req.body())
        })
        .with_document_title_changed_handler(move |t| send(&p_title, UserEvent::Title(t)))
        .with_navigation_handler(move |url| {
            if url.starts_with(offline::ORIGIN) {
                return true;
            }
            if let Some(real) = unwrap_link_shim(&url) {
                send(&p_nav, UserEvent::External(real));
                return false;
            }
            if is_blocked(&url) {
                return false;
            }
            if is_media_file(&url) {
                send(&p_nav, UserEvent::Download { video: is_video_file(&url), url, post: None });
                return false;
            }
            if is_app_page(&url) {
                if url.starts_with("https://") {
                    if let Ok(mut l) = nav_to.lock() { *l = url; }
                }
                return true;
            }
            send(&p_nav, UserEvent::External(url));
            false
        })
        .with_new_window_req_handler(move |url, features| {
            // Voice and video calls run in their own window, in this profile (signed in, camera
            // and microphone prompts work). Facebook opens it blank first, then points it at the call.
            if is_call_window(&url) {
                return call::open(features, &p_call);
            }
            if let Some(real) = unwrap_link_shim(&url) {
                send(&p_new, UserEvent::External(real));
            } else if is_media_file(&url) {
                send(&p_new, UserEvent::Download { video: is_video_file(&url), url, post: None });
            } else if is_app_page(&url) && !is_blocked(&url) {
                send(&p_new, UserEvent::Url(url));
            } else if !is_blocked(&url) {
                send(&p_new, UserEvent::External(url));
            }
            NewWindowResponse::Deny
        });
    let fb = b.build_as_child(window)?;
    call::allow_camera_and_mic(&fb.webview());
    trackers::block(&fb.webview());
    let menu_log = links::is_test().then(|| app_dir().join("menu.log"));
    menu::install(&fb, under, move |url, video, post| if is_media_host(&url) { send(&p_dl, UserEvent::Download { url, video, post: Some(post) }) }, menu_log);
    watch_navigation(&fb, proxy.clone(), last_nav);
    Ok(fb)
}

/// Tell "no internet" apart from everything else when a page finishes loading.
fn watch_navigation(fb: &WebView, proxy: EventLoopProxy<UserEvent>, last_nav: Arc<Mutex<String>>) {
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler};
    const NO_INTERNET: [COREWEBVIEW2_WEB_ERROR_STATUS; 7] = [
        COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED,
        COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED,
        COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT,
        COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE,
        COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT,
        COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED,
        COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET,
    ];
    let handler = NavigationCompletedEventHandler::create(Box::new(move |view, args| {
        let (Some(view), Some(args)) = (view, args) else { return Ok(()) };
        let mut ok = Default::default();
        let mut status = COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;
        let mut source = Default::default();
        unsafe {
            args.IsSuccess(&mut ok)?;
            args.WebErrorStatus(&mut status)?;
            view.Source(&mut source)?;
        }
        let source = webview2_com::take_pwstr(source);
        if ok.as_bool() {
            if source.starts_with("https://") { send(&proxy, UserEvent::NavOk); }
        } else if NO_INTERNET.contains(&status) && !source.starts_with(offline::ORIGIN) {
            let url = last_nav.lock().map(|l| l.clone()).unwrap_or_default();
            send(&proxy, UserEvent::NavFailed(url));
        }
        Ok(())
    }));
    let mut token = Default::default();
    let _ = unsafe { fb.webview().add_NavigationCompleted(&handler, &mut token) };
}

fn build_session(
    app: &Path,
    window: &Window,
    proxy: &EventLoopProxy<UserEvent>,
    settings: &Settings,
    mode: Mode,
    start: Option<&str>,
) -> wry::Result<Session> {
    let mut ctx = WebContext::new(Some(profile_dir(app, &settings.active)));
    let (side_rect, page_rect, _) = layout(window, settings, mode);
    // The page first, so it is already loading while the rest is put together.
    // A new Instagram-only account goes straight to the sign-in form (the home page only advertises the app).
    let new_ig = is_ig(&settings.last) && !settings.active().is_some_and(|a| a.any_in());
    let url = start.unwrap_or(if new_ig { "https://www.instagram.com/accounts/login/" } else { load_address(&settings.last) });
    let offline = Arc::new(offline::Store::open(&profile_dir(app, &settings.active)));
    let fb = build_fb(&mut ctx, window, proxy, page_rect, url, settings.active(), &offline, &settings.theme)?;
    let p = proxy.clone();
    let engine = engine::for_profile(ctx.data_directory(), &browser_args());
    let sidebar = engine::on(WebViewBuilder::new_with_web_context(&mut ctx), engine)
        .with_html(SIDEBAR_HTML)
        .with_background_color(backdrop(&settings.theme, window))
        .with_theme(wry_theme(&settings.theme))
        .with_bounds(side_rect)
        .with_additional_browser_args(browser_args())
        .with_default_context_menus(false)
        .with_ipc_handler(move |req| handle_ui_ipc(&p, req.body()))
        .build_as_child(window)?;
    if mode == Mode::Accounts {
        let _ = fb.set_visible(false);
    }
    Ok(Session { widget: None, fb, sidebar, ctx, offline })
}

fn build_widget(
    target: &EventLoopWindowTarget<UserEvent>,
    ctx: &mut WebContext,
    proxy: &EventLoopProxy<UserEvent>,
) -> Option<(Window, WebView)> {
    let (w, h) = (300.0, 168.0);
    let mut pos = LogicalPosition::new(100.0, 100.0);
    if let Some(m) = target.primary_monitor() {
        let s = m.size().to_logical::<f64>(m.scale_factor());
        pos = LogicalPosition::new(s.width - w - 24.0, s.height - h - 72.0);
    }
    let win = WindowBuilder::new()
        .with_title("FIG Light widget")
        .with_inner_size(LogicalSize::new(w, h))
        .with_position(pos)
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top(true)
        .with_skip_taskbar(true)
        .with_undecorated_shadow(true)
        .build(target)
        .ok()?;
    let p = proxy.clone();
    let engine = engine::for_profile(ctx.data_directory(), &browser_args());
    let wv = engine::on(WebViewBuilder::new_with_web_context(ctx), engine)
        .with_html(WIDGET_HTML)
        .with_additional_browser_args(browser_args())
        .with_default_context_menus(false)
        .with_ipc_handler(move |req| handle_ui_ipc(&p, req.body()))
        .build(&win)
        .ok()?;
    Some((win, wv))
}

/// Internet state as shown in the sidebar.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Net {
    On,
    Off,
    /// Back online, but the page may still be the saved one: offer a refresh.
    Back,
}

fn push_net(s: &Session, net: Net) {
    let n = match net { Net::On => "on", Net::Off => "off", Net::Back => "back" };
    let _ = s.sidebar.evaluate_script(&format!("window.fbl&&fbl.net({n:?})"));
}

/// Some(real Facebook URL) while a saved page is on screen.
fn saved_page(s: &Session) -> Option<String> {
    offline::live_from_view(&s.fb.url().ok()?)
}

/// Nobody has signed in yet: a brand-new user.
fn first_run(settings: &Settings) -> bool {
    !settings.accounts.iter().any(|a| a.any_in())
}

/// The setup screens replace the accounts screen until the terms are accepted (and, for new users, until sign-in).
fn needs_setup(settings: &Settings, mode: Mode) -> bool {
    mode == Mode::Accounts && (settings.terms < TERMS_VERSION || first_run(settings))
}

/// Push the whole UI state (mode, active section, accounts) to the sidebar page.
fn push_ui_state(s: &Session, window: &Window, settings: &Settings, mode: Mode) {
    let (_, _, rail) = layout(window, settings, mode);
    let state = serde_json::json!({
        "mode": match mode { Mode::App => "app", Mode::Accounts => "accounts", Mode::Login => "login" },
        "active": settings.last,
        "rail": rail,
        "account": settings.active().map(|a| a.id.clone()),
        "canClose": settings.active().is_some_and(|a| a.any_in()) && settings.terms >= TERMS_VERSION,
        "theme": settings.theme,
        "setup": needs_setup(settings, mode).then(|| serde_json::json!({
            "terms": settings.terms < TERMS_VERSION,
            "first": first_run(settings),
            "done": settings.setup_done,
            "termsText": TERMS,
            "store": app_dir().display().to_string(),
            "custom": custom_dir().is_some(),
        })),
        "accounts": settings.accounts.iter().map(|a| serde_json::json!({
            "id": a.id, "name": a.name, "color": a.color, "signedIn": a.any_in(), "fb": a.signed_in, "ig": a.ig_in, "avatar": a.avatar,
        })).collect::<Vec<_>>(),
    });
    let _ = s.sidebar.evaluate_script(&format!("window.fbl&&fbl.state({state})"));
}

fn apply_layout(s: &Session, window: &Window, settings: &Settings, mode: Mode) {
    let (side, page, _) = layout(window, settings, mode);
    let _ = s.sidebar.set_bounds(side);
    let _ = s.fb.set_bounds(page);
    if window.is_visible() && !window.is_minimized() {
        let _ = s.sidebar.set_visible(mode != Mode::Login);
        let _ = s.fb.set_visible(mode != Mode::Accounts);
        let _ = s.fb.set_memory_usage_level(MemoryUsageLevel::Normal);
        let _ = s.sidebar.set_memory_usage_level(MemoryUsageLevel::Normal);
    } else {
        pages_hidden(s);
    }
    push_ui_state(s, window, settings, mode);
}

/// The window is in the tray or minimized: tell the engine nobody is looking. Pages marked hidden stop
/// drawing and give back their graphics memory, and the engine trims what it can. They keep running
/// (like a background tab), so messages, notifications and unread counts still arrive.
fn pages_hidden(s: &Session) {
    let _ = s.fb.set_visible(false);
    let _ = s.sidebar.set_visible(false);
    let _ = s.fb.set_memory_usage_level(MemoryUsageLevel::Low);
    let _ = s.sidebar.set_memory_usage_level(MemoryUsageLevel::Low);
}

/// Pick the starting account and clean up profiles of removed accounts.
fn prepare_accounts(app: &Path, settings: &mut Settings) {
    settings.pending_delete.retain(|id| {
        let d = profile_dir(app, id);
        d.exists() && std::fs::remove_dir_all(&d).is_err()
    });
    // Migrate the single profile from the first version of FIG Light.
    let legacy = app.join("webview");
    if settings.accounts.is_empty() && legacy.exists() {
        let id = settings.new_account("My account");
        if std::fs::rename(&legacy, profile_dir(app, &id)).is_ok() {
            if let Some(a) = settings.accounts.last_mut() {
                a.signed_in = true;
            }
        }
    }
    if settings.accounts.is_empty() {
        settings.new_account("");
    }
    if settings.active().is_none() {
        settings.active = settings.accounts[0].id.clone();
    }
}

fn main() -> wry::Result<()> {
    // A link from another app/browser, e.g. fblite://open?u=https%3A%2F%2Fwww.facebook.com%2F...
    let link = std::env::args().nth(1).and_then(|a| links::from_arg(&a));
    // Only one FIG Light at a time: a second launch hands its link (or just "show") to the running one.
    let server = links::claim();
    if server.is_none() {
        let msg = link.as_ref().map_or_else(|| "show".to_string(), |u| format!("open {u}"));
        // Let the running copy come to the front: Windows only allows that when the app the user just started agrees.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX) };
        if links::send_to_running(&msg) {
            return Ok(());
        }
    }
    if wry::webview_version().is_err() {
        links::message_box(
            "FIG Light needs the Microsoft Edge WebView2 Runtime, which is missing on this PC.

             Click OK to open Microsoft's download page, install it, then start FIG Light again.",
        );
        open_external("https://developer.microsoft.com/microsoft-edge/webview2/consumer/");
        return Ok(());
    }
    shortcut::set_app_id();
    links::register_protocol();
    if let Some(dir) = custom_dir() {
        if !dir.join("profiles").is_dir() {
            let msg = format!("FIG Light keeps your accounts in\n{}\nbut that folder can't be found right now (for example, a USB drive that isn't plugged in).\n\nClick Yes to start fresh in the usual place instead, or No to quit and try again later.", dir.display());
            if !links::ask(&msg) {
                return Ok(());
            }
            let _ = std::fs::remove_file(default_dir().join("location.txt"));
        } else {
            // Leftovers from before the folder was chosen.
            let d = default_dir();
            let _ = std::fs::remove_dir_all(d.join("profiles"));
            for f in ["settings.json", "settings.bak"] { let _ = std::fs::remove_file(d.join(f)); }
        }
    }
    let mut app = app_dir();
    let mut settings = Settings::load(&app);
    GRAPHICS.store(settings.graphics, std::sync::atomic::Ordering::Relaxed);
    if section_url(&settings.last).is_none() {
        settings.last = "feed".into();
    }
    prepare_accounts(&app, &mut settings);
    settings.fit_app();
    settings.save(&app);

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("FIG Light")
        .with_background_color((13, 15, 19, 255))
        .with_theme(tao_theme(&settings.theme))
        .with_inner_size(LogicalSize::new(1180.0, 820.0))
        .with_min_inner_size(LogicalSize::new(420.0, 480.0))
        .with_window_icon(WinIcon::from_rgba(icon_rgba(false), 32, 32).ok())
        .with_visible(false)
        .build(&event_loop)
        .expect("window");
    // Its own taskbar id, set before it first shows, so the taskbar draws its live icon (F, IG, glow).
    { use tao::platform::windows::WindowExtWindows; shortcut::set_window_id(window.hwnd()); }
    window.set_visible(true);

    // The logo plays while everything below starts up.
    let ready = Arc::new(AtomicBool::new(false));
    {
        use tao::platform::windows::WindowExtWindows;
        if settings.sound {
            std::thread::spawn(sound::play);
        }
        splash::run(window.hwnd(), ready.clone());
    }

    // Never-signed-in account → start on the welcome / accounts screen.
    // Terms not accepted yet → the setup screens come first.
    let mut mode = if settings.active().is_some_and(|a| a.any_in()) && settings.terms >= TERMS_VERSION { Mode::App } else { Mode::Accounts };
    // Signed in → open the link straight away; otherwise keep it until sign-in.
    let mut pending_link = if mode == Mode::App { None } else { link.clone() };
    let start = if mode == Mode::App { link.as_deref() } else { None };
    // Right after a crash the old browser engine may still be closing and hold the profile: try again.
    let mut tries = 0;
    let mut session = loop {
        match build_session(&app, &window, &proxy, &settings, mode, start) {
            Ok(s) => break Some(s),
            Err(_) if tries < 4 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(1500));
            }
            Err(e) => {
                links::message_box(&format!("FIG Light couldn't start. Please try again in a moment.

{e}"));
                return Err(e);
            }
        }
    };
    ready.store(true, Ordering::Relaxed);
    if let Some(srv) = server {
        let p = proxy.clone();
        links::serve(srv, move |msg| {
            let ev = match msg.strip_prefix("open ").and_then(|u| links::normalize(u.trim())) {
                Some(url) => UserEvent::OpenLink(url),
                None => UserEvent::ShowMain,
            };
            let _ = p.send_event(ev);
        });
    }

    // Tray
    let menu = Menu::new();
    let mi_show = MenuItem::new("Open FIG Light", true, None);
    let mi_accounts = MenuItem::new("Switch account…", true, None);
    let mi_widget = MenuItem::new("Toggle widget", true, None);
    let mi_toasts = MenuItem::new(if settings.toasts { "Mute notifications" } else { "Unmute notifications" }, true, None);
    let mi_sound = MenuItem::new(if settings.sound { "Mute start-up sound" } else { "Unmute start-up sound" }, true, None);
    let mi_stay = CheckMenuItem::new("Stay signed in after quitting", true, settings.stay_signed_in, None);
    let mi_gpu = CheckMenuItem::new("Graphics acceleration (uses more memory)", true, settings.graphics, None);
    let mi_links = MenuItem::new("Open Facebook links from browsers…", true, None);
    let mi_shortcuts = MenuItem::new("Add to Desktop and Start menu", true, None);
    let mi_quit = MenuItem::new("Quit", true, None);
    // Shows how many of Meta's analytics calls were answered inside FIG Light (see trackers.rs).
    let mi_blocked = MenuItem::new(blocked_label(0), false, None);
    let mut blocked_shown = 0;
    let _ = menu.append_items(&[&mi_show, &mi_accounts, &mi_widget, &mi_toasts, &mi_sound, &mi_stay, &mi_gpu, &mi_links, &mi_shortcuts, &PredefinedMenuItem::separator(), &mi_blocked, &PredefinedMenuItem::separator(), &mi_quit]);
    let tray: TrayIcon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("FIG Light")
        .with_icon(TrayIco::from_rgba(icon_rgba(false), 32, 32).expect("icon"))
        .build()
        .expect("tray");
    let tp = Mutex::new(proxy.clone());
    TrayIconEvent::set_event_handler(Some(move |e| {
        if let Ok(p) = tp.lock() { let _ = p.send_event(UserEvent::Tray(e)); }
    }));
    let mp = Mutex::new(proxy.clone());
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        if let Ok(p) = mp.lock() { let _ = p.send_event(UserEvent::Menu(e)); }
    })));

    let mut counts = Counts::new();
    let mut tray_badge = false;
    let mut want_widget = settings.widget;
    let mut net = Net::On;

    // Taskbar ping: which animation is current (a newer one, or opening the window, cancels it).
    let mut glow_gen: u32 = 0;
    let mut glow_ig = false;
    let mut last_ping: Option<Instant> = None;
    let ping = {
        let proxy = proxy.clone();
        move |generation: u32| {
            let proxy = proxy.clone();
            std::thread::spawn(move || {
                for i in 0..glow::STEPS.len() {
                    if proxy.send_event(UserEvent::Glow(generation, i)).is_err() { return; }
                    std::thread::sleep(Duration::from_millis(glow::FRAME_MS));
                }
            });
        }
    };
    let set_taskbar = |window: &Window, px: Vec<u8>| {
        use tao::platform::windows::WindowExtWindows;
        // Never hand Windows "no icon": a frame that can't be made keeps the one already showing.
        if let Ok(icon) = WinIcon::from_rgba(px, glow::size(), glow::size()) { window.set_taskbar_icon(Some(icon)); }
    };
    let mut tb = glow::Taskbar::new();
    if let Some(px) = tb.draw() { set_taskbar(&window, px); }
    let mut badge = overlay::Overlay::default();

    event_loop.run(move |event, target, control_flow| {
        *control_flow = ControlFlow::Wait;
        call::remember(target);
        if let Event::LoopDestroyed = event {
            session = None; // close the pages properly, so everything they hold is written down
            return;
        }
        let Some(s) = session.as_mut() else {
            if let Event::UserEvent(UserEvent::Menu(e)) = &event {
                if e.id == *mi_quit.id() { *control_flow = ControlFlow::Exit; }
            }
            return;
        };

        if want_widget && mode == Mode::App && s.widget.is_none() {
            want_widget = false;
            s.widget = build_widget(target, &mut s.ctx, &proxy);
        }

        let show_main = |window: &Window, s: &Session| {
            window.set_visible(true);
            window.set_minimized(false);
            window.set_focus();
            let _ = s.fb.set_memory_usage_level(MemoryUsageLevel::Normal);
            let _ = s.fb.set_visible(true); // the layout (on focus) then settles which pages show
            let _ = s.sidebar.set_visible(true);
        };

        let mut refresh_counts = false;
        let mut new_mode: Option<Mode> = None;
        let mut rebuild = false;

        match event {
            Event::WindowEvent { window_id, event, .. } if window_id == window.id() => match event {
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => apply_layout(s, &window, &settings, mode),
                WindowEvent::CloseRequested => {
                    // Keep running in the tray for notifications, using as little as possible.
                    signin::keep(&s.fb, app.join("signin.log"), settings.stay_signed_in);
                    window.set_visible(false);
                    pages_hidden(s);
                }
                WindowEvent::Focused(true) => {
                    apply_layout(s, &window, &settings, mode); // back from the tray: pages visible again
                    // Seen: the glow goes away.
                    if tb.glow > 0.0 { glow_gen += 1; tb.glow = 0.0; }
                    badge.refresh();
                    counts.seen();
                }
                _ => {}
            },
            Event::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. } if call::is_call(window_id) => call::close(window_id),
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                s.widget = None;
                settings.widget = false;
                settings.save(&app);
            }
            Event::UserEvent(ue) => match ue {
                UserEvent::Ready => {
                    push_ui_state(s, &window, &settings, mode);
                    push_net(s, net);
                }
                UserEvent::Net(on) => {
                    let next = match (on, net) { (false, _) => Net::Off, (true, Net::Off) => Net::Back, (true, n) => n };
                    if next != net {
                        net = next;
                        push_net(s, net);
                    }
                    // Waiting on a saved page outside the normal app (e.g. sign-in): just continue.
                    if on && mode != Mode::App {
                        if let Some(url) = saved_page(s) { let _ = s.fb.load_url(&url); }
                    }
                }
                UserEvent::NavFailed(url) => {
                    net = Net::Off;
                    push_net(s, net);
                    let _ = s.fb.load_url(&offline::view_url(&url));
                }
                UserEvent::Download { url, video, post: Some(post) } => {
                    let p = proxy.clone();
                    menu::download(url, menu::file_stem(&post, video), move |r| send(&p, UserEvent::Downloaded(r.ok().map(|f| f.display().to_string()))));
                }
                UserEvent::Download { url, video, post: None } => {
                    // Facebook's own Download button: name it after the post open on screen.
                    let p = proxy.clone();
                    let u = url.clone();
                    let asked = s.fb.evaluate_script_with_callback("window.__fblPostNow ? __fblPostNow() : null", move |r| {
                        let v: serde_json::Value = serde_json::from_str(&r).unwrap_or_default();
                        send(&p, UserEvent::Download { url: u.clone(), video, post: Some(menu::Post::from_json(&v)) });
                    });
                    if asked.is_err() { send(&proxy, UserEvent::Download { url, video, post: Some(menu::Post::default()) }); }
                }
                UserEvent::Downloaded(file) => match file {
                    Some(f) => toast("Saved to Downloads › FIG Light".into(), std::path::Path::new(&f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(f)),
                    None => toast("Download failed".into(), "FIG Light couldn't save that file. Check your internet and try again.".into()),
                },
                UserEvent::NavOk => {
                    signin::keep(&s.fb, app.join("signin.log"), settings.stay_signed_in);
                    if net != Net::On {
                        net = Net::On;
                        push_net(s, net);
                    }
                }
                UserEvent::OfflineNeed(list) => { let _ = s.fb.evaluate_script(&format!("window.fblOffNeed&&fblOffNeed({list})")); }
                UserEvent::OfflineOpen(url) => {
                    if s.offline.has(&url) {
                        let _ = s.fb.load_url(&offline::view_url(&url));
                    } else {
                        let _ = s.fb.evaluate_script("window.fblOffToast&&fblOffToast(\"That page isn't saved for offline yet.\")");
                    }
                }
                UserEvent::NetRefresh => {
                    match saved_page(s) {
                        Some(url) => { let _ = s.fb.load_url(&url); }
                        None => { let _ = s.fb.evaluate_script("location.reload()"); }
                    }
                    net = Net::On;
                    push_net(s, net);
                }
                UserEvent::NetDismiss => {
                    net = Net::On;
                    push_net(s, net);
                }
                UserEvent::Section(key) => {
                    // Not a page: opens Instagram's "Create new post" window over the current one.
                    if key == "ig:create" {
                        let _ = s.fb.evaluate_script("window.fblCreate&&fblCreate()");
                        show_main(&window, s);
                        return;
                    }
                    let Some(url) = section_url(&key) else { return };
                    // In-page navigation through Facebook's own router: no full reload, no splash screen.
                    if net == Net::Off {
                        let _ = s.fb.load_url(&offline::view_url(url));
                    } else if !is_ig(&key) && !settings.active().is_some_and(|a| a.signed_in) {
                        // Signed out: the sections only lead to error pages, so offer the sign-in page.
                        let _ = s.fb.load_url("https://www.facebook.com/");
                    } else if saved_page(s).is_some() || s.fb.url().is_ok_and(|u| is_ig(&u) != is_ig(&key)) {
                        let _ = s.fb.load_url(load_address(&key));
                    } else {
                        let js = format!("window.fblGo?fblGo({key:?},{url:?}):location.assign({url:?})");
                        if s.fb.evaluate_script(&js).is_err() { let _ = s.fb.load_url(url); }
                        // Typing goes to the page's search box, not the sidebar that was clicked.
                        if key == "ig:search" { let _ = s.fb.focus(); }
                    }
                    if is_ig(&key) != is_ig(&settings.last) {
                        refresh_counts = true; // the other site's counts stay as it last showed them
                    }
                    settings.go(&key);
                    settings.save(&app);
                    if mode == Mode::Accounts { new_mode = Some(Mode::App); }
                    push_ui_state(s, &window, &settings, mode);
                    show_main(&window, s);
                }
                UserEvent::SwitchApp(ig) => {
                    if is_ig(&settings.last) != ig {
                        let home = if ig { "ig:feed" } else { "feed" };
                        let key = if is_ig(&settings.other) == ig && section_url(&settings.other).is_some() { settings.other.clone() } else { home.into() };
                        let _ = proxy.send_event(UserEvent::Section(key));
                    }
                }
                UserEvent::IgAvatar(url) => {
                    // Facebook's picture wins when the account has both.
                    if let Some(a) = settings.active_mut() {
                        if !a.signed_in && a.avatar.as_deref() != Some(&url) {
                            a.avatar = Some(url);
                            settings.save(&app);
                            push_ui_state(s, &window, &settings, mode);
                        }
                    }
                }
                UserEvent::Url(url) => { let _ = s.fb.load_url(&url); }
                UserEvent::CallClosed(id) => call::close(id),
                UserEvent::External(url) => open_external(&url),
                UserEvent::OpenLink(url) => {
                    show_main(&window, s);
                    if mode == Mode::Login || !settings.active().is_some_and(|a| a.signed_in) {
                        pending_link = Some(url);
                    } else {
                        let js = format!("window.fblGo?fblGo('link',{url:?}):location.assign({url:?})");
                        if saved_page(s).is_some() || s.fb.url().is_ok_and(|u| is_ig(&u) != is_ig(&url)) || s.fb.evaluate_script(&js).is_err() { let _ = s.fb.load_url(&url); }
                        if mode == Mode::Accounts { new_mode = Some(Mode::App); }
                    }
                }
                UserEvent::ExtensionSetup => match links::write_extension(&app) {
                    Ok(dir) => {
                        let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                        toast(
                            "Open Facebook links in FIG Light".into(),
                            "In Edge or Chrome open the Extensions page, turn on Developer mode, click \"Load unpacked\" and pick the folder that just opened.".into(),
                        );
                    }
                    Err(_) => toast("FIG Light".into(), "Couldn't write the browser extension files.".into()),
                },
                UserEvent::Reload => match saved_page(s) {
                    Some(url) => { let _ = s.fb.load_url(&url); } // try the real page again
                    None => { let _ = s.fb.evaluate_script("location.reload()"); }
                },
                UserEvent::Back => { let _ = s.fb.evaluate_script("history.back()"); }
                UserEvent::ToggleSidebar => {
                    settings.rail = !settings.rail;
                    settings.save(&app);
                    apply_layout(s, &window, &settings, mode);
                }
                UserEvent::Prefetch(key) => {
                    if mode == Mode::App && net == Net::On && !is_ig(&key) && !is_ig(&settings.last) {
                        if let Some(url) = section_url(&key) {
                            let _ = s.fb.evaluate_script(&format!("window.fblPrefetch&&fblPrefetch({url:?})"));
                        }
                    }
                }
                UserEvent::Route(key) => {
                    if key != settings.last {
                        if is_ig(&key) != is_ig(&settings.last) {
                            refresh_counts = true;
                        }
                        settings.go(&key);
                        settings.save(&app);
                        push_ui_state(s, &window, &settings, mode);
                    }
                }
                UserEvent::Avatar(url) => {
                    if let Some(a) = settings.active_mut() {
                        if a.avatar.as_deref() != Some(&url) {
                            a.avatar = Some(url);
                            settings.save(&app);
                            push_ui_state(s, &window, &settings, mode);
                        }
                    }
                }
                UserEvent::Title(t) => {
                    counts.site(s.fb.url().is_ok_and(|u| is_ig(&u))).title_total = t
                        .strip_prefix('(')
                        .and_then(|r| r.split_once(')'))
                        .and_then(|(n, _)| n.trim_end_matches('+').parse::<u32>().ok())
                        .unwrap_or(0)
                        .min(999); // the title comes from the page: keep it a sane number
                    refresh_counts = true;
                }
                UserEvent::Counts { ig, msgs, notifs, dot, friends, extra } => {
                    let site = counts.site(ig);
                    site.msgs = msgs;
                    site.notifs = notifs;
                    site.dot = dot;
                    if !ig {
                        counts.friends = friends;
                        counts.extra = extra;
                    }
                    refresh_counts = true;
                    signin::keep(&s.fb, app.join("signin.log"), settings.stay_signed_in); // Facebook renews the sign-in now and then
                }
                UserEvent::Glow(generation, i) => {
                    if generation != glow_gen { return; }
                    let last = i + 1 == glow::STEPS.len();
                    // Already looking at it: pulse, then back to normal.
                    let k = if last && window.is_visible() && window.is_focused() { 0.0 } else { glow::STEPS[i] };
                    tb.glow = k;
                    tb.ig_glow = glow_ig;
                }
                UserEvent::WebNotify => {
                    if !last_ping.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
                        last_ping = Some(Instant::now());
                        glow_gen += 1;
                        glow_ig = is_ig(&settings.last);
                        ping(glow_gen);
                    }
                    // One waiting at a time: a page sending many notifications can't pile up work.
                    if settings.toasts && counts.web_notify.is_none() {
                        let ig = s.fb.url().is_ok_and(|u| is_ig(&u));
                        counts.web_gen += 1;
                        let (generation, before) = (counts.web_gen, counts.site(ig).effective());
                        counts.web_notify = Some((generation, ig, before));
                        let p = proxy.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(2500));
                            send(&p, UserEvent::WebNotifyDue(generation));
                        });
                    }
                }
                UserEvent::WebNotifyDue(generation) => {
                    if let Some((_, ig, before)) = counts.web_notify.take_if(|w| w.0 == generation) {
                        let site = counts.site(ig);
                        if !site.toasted_lately() {
                            site.last_toast = Some(Instant::now());
                            let (m, n) = site.effective();
                            // Facebook's own notifications are mostly chats; a notification only if just that count rose.
                            site_toast(&settings, ig, if n > before.1 && m <= before.0 { "New notification" } else { "New message" });
                        }
                    }
                }
                UserEvent::Auth { ig, login_page, uid } => {
                    if let Some(uid) = uid {
                        signin::keep(&s.fb, app.join("signin.log"), settings.stay_signed_in);
                        let changed = settings.active().is_none_or(|a| if ig { !a.ig_in } else { !a.signed_in || a.uid.as_deref() != Some(&uid) });
                        if let Some(a) = settings.active_mut() {
                            if ig {
                                a.ig_in = true;
                            } else {
                                a.signed_in = true;
                                a.uid = Some(uid);
                            }
                        }
                        if changed {
                            settings.save(&app);
                            push_ui_state(s, &window, &settings, mode);
                        }
                        // (Signing in to Instagram may pass through a Facebook page: don't cut that short.)
                        if mode == Mode::Login && ig == is_ig(&settings.last) {
                            new_mode = Some(Mode::App);
                            let ev = match pending_link.take() {
                                Some(url) => Some(UserEvent::OpenLink(url)),
                                None if ig => None, // Instagram continues to its own home page
                                None => Some(UserEvent::Section(settings.last.clone())),
                            };
                            if let Some(ev) = ev { let _ = proxy.send_event(ev); }
                        }
                    } else if login_page {
                        if let Some(a) = settings.active_mut() {
                            let was = if ig { &mut a.ig_in } else { &mut a.signed_in };
                            if std::mem::take(was) {
                                s.offline.wipe(ig); // signed out: its saved pages go too
                            }
                        }
                        settings.save(&app);
                        push_ui_state(s, &window, &settings, mode);
                        // Signed in to neither app → full-window sign-in.
                        if mode == Mode::App && !settings.active().is_some_and(|a| a.any_in()) { new_mode = Some(Mode::Login); }
                    }
                }
                UserEvent::ShowAccounts => {
                    new_mode = Some(Mode::Accounts);
                    show_main(&window, s);
                }
                UserEvent::AcceptTerms => {
                    settings.terms = TERMS_VERSION;
                    settings.save(&app);
                    if settings.active().is_some_and(|a| a.any_in()) { new_mode = Some(Mode::App); } else { push_ui_state(s, &window, &settings, mode); }
                }
                UserEvent::SetupReady => {
                    if !settings.setup_done { settings.setup_done = true; settings.save(&app); }
                }
                UserEvent::SetTheme(t) => {
                    if !["system", "dark", "light"].contains(&t.as_str()) { return; }
                    settings.theme = t;
                    settings.save(&app);
                    let th = wry_theme(&settings.theme);
                    let _ = s.fb.set_theme(th);
                    let _ = s.sidebar.set_theme(th);
                    if let Some((_, wv)) = &s.widget { let _ = wv.set_theme(th); }
                    window.set_theme(tao_theme(&settings.theme));
                    push_ui_state(s, &window, &settings, mode);
                }
                UserEvent::PickStore => {
                    use tao::platform::windows::WindowExtWindows;
                    if first_run(&settings) { pick_folder(window.hwnd(), proxy.clone()); }
                }
                UserEvent::StorePicked(dir) => {
                    // Only before anyone signs in: nothing has to be moved yet.
                    let Some(dir) = dir else { return };
                    if !first_run(&settings) { return; }
                    let target = dir.join("FIG Light data");
                    let ok = !overlaps(&target, &default_dir())
                        && std::fs::create_dir_all(target.join("profiles")).is_ok()
                        && write_atomic(&default_dir().join("location.txt"), target.to_string_lossy().as_bytes());
                    if ok {
                        app = target;
                        settings.save(&app);
                        push_ui_state(s, &window, &settings, mode);
                    } else {
                        links::message_box("FIG Light can't keep its data in that folder. Please pick another one, for example a folder on another drive.");
                    }
                }
                UserEvent::StoreDefault => {
                    if !first_run(&settings) || custom_dir().is_none() { return; }
                    let _ = std::fs::remove_file(default_dir().join("location.txt"));
                    app = app_dir();
                    settings.save(&app);
                    push_ui_state(s, &window, &settings, mode);
                }
                UserEvent::Quit => *control_flow = ControlFlow::Exit,
                UserEvent::Shortcuts { desktop, start } => {
                    let p = proxy.clone();
                    std::thread::spawn(move || { let _ = p.send_event(UserEvent::ShortcutsMade(shortcut::create(desktop, start))); });
                }
                UserEvent::ShortcutsMade(ok) => {
                    let _ = s.sidebar.evaluate_script(&format!("window.fbl&&fbl.shortcuts&&fbl.shortcuts({ok})"));
                    if !ok {
                        links::message_box("FIG Light couldn't make all of the shortcuts. You can try again from the tray icon menu.");
                    } else if mode != Mode::Accounts {
                        toast("Added to Desktop and Start menu".into(), "To pin it to the taskbar, right-click FIG Light on the taskbar and choose Pin to taskbar.".into());
                    }
                }
                UserEvent::CloseAccounts => {
                    if settings.active().is_some_and(|a| a.any_in()) { new_mode = Some(Mode::App); }
                }
                UserEvent::SwitchAccount(id) => {
                    if !settings.accounts.iter().any(|a| a.id == id) { return; }
                    if id == settings.active {
                        let signed_in = settings.active().is_some_and(|a| a.any_in());
                        new_mode = Some(if signed_in { Mode::App } else { Mode::Login });
                    } else {
                        settings.active = id;
                        settings.save(&app);
                        rebuild = true;
                    }
                }
                UserEvent::AddAccount { name, ig } => {
                    settings.go(if ig { "ig:feed" } else { "feed" });
                    // Reuse a fresh never-signed-in active account instead of piling up empty ones.
                    let reuse = settings.active().is_some_and(|a| !a.any_in() && a.uid.is_none());
                    if reuse {
                        if let (Some(n), Some(a)) = (clean_name(&name), settings.active_mut()) { a.name = n; }
                        settings.save(&app);
                        rebuild = true; // so the sign-in page shows the new name
                    } else {
                        let id = settings.new_account(&name);
                        settings.active = id;
                        settings.save(&app);
                        rebuild = true;
                    }
                }
                UserEvent::RenameAccount(id, name) => {
                    if let (Some(n), Some(a)) = (clean_name(&name), settings.accounts.iter_mut().find(|a| a.id == id)) {
                        a.name = n;
                        settings.save(&app);
                        push_ui_state(s, &window, &settings, mode);
                    }
                }
                UserEvent::RemoveAccount(id) => {
                    if !settings.accounts.iter().any(|a| a.id == id) { return; }
                    settings.accounts.retain(|a| a.id != id);
                    let dir = profile_dir(&app, &id);
                    if id == settings.active {
                        if settings.accounts.is_empty() { settings.new_account(""); }
                        settings.active = settings.accounts[0].id.clone();
                        settings.pending_delete.push(id);
                        rebuild = true; // the removed profile's browser must close before deleting
                    }
                    delete_profile_later(dir);
                    settings.save(&app);
                    if !rebuild { push_ui_state(s, &window, &settings, mode); }
                }
                UserEvent::ToggleWidget => {
                    if s.widget.take().is_none() {
                        s.widget = build_widget(target, &mut s.ctx, &proxy);
                        refresh_counts = true;
                    }
                    settings.widget = s.widget.is_some();
                    settings.save(&app);
                }
                UserEvent::CloseWidget => {
                    s.widget = None;
                    settings.widget = false;
                    settings.save(&app);
                }
                UserEvent::WidgetDrag => {
                    if let Some((w, _)) = &s.widget { let _ = w.drag_window(); }
                }
                UserEvent::ShowMain => show_main(&window, s),
                UserEvent::Tray(TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }) => {
                    if window.is_visible() && window.is_focused() {
                        window.set_visible(false);
                        pages_hidden(s);
                    } else {
                        show_main(&window, s);
                    }
                }
                UserEvent::Tray(_) => {}
                UserEvent::Menu(e) => {
                    if e.id == *mi_show.id() {
                        show_main(&window, s);
                    } else if e.id == *mi_accounts.id() {
                        new_mode = Some(Mode::Accounts);
                        show_main(&window, s);
                    } else if e.id == *mi_widget.id() {
                        let _ = proxy.send_event(UserEvent::ToggleWidget);
                    } else if e.id == *mi_toasts.id() {
                        settings.toasts = !settings.toasts;
                        settings.save(&app);
                        mi_toasts.set_text(if settings.toasts { "Mute notifications" } else { "Unmute notifications" });
                    } else if e.id == *mi_sound.id() {
                        settings.sound = !settings.sound;
                        settings.save(&app);
                        mi_sound.set_text(if settings.sound { "Mute start-up sound" } else { "Unmute start-up sound" });
                    } else if e.id == *mi_gpu.id() {
                        settings.graphics = mi_gpu.is_checked();
                        settings.save(&app);
                        toast("Applies next time FIG Light starts".into(), "Quit FIG Light from the tray icon, then open it again.".into());
                    } else if e.id == *mi_stay.id() {
                        settings.stay_signed_in = mi_stay.is_checked();
                        settings.save(&app);
                        if settings.stay_signed_in { signin::keep(&s.fb, app.join("signin.log"), true); }
                    } else if e.id == *mi_shortcuts.id() {
                        let _ = proxy.send_event(UserEvent::Shortcuts { desktop: true, start: true });
                    } else if e.id == *mi_links.id() {
                        let _ = proxy.send_event(UserEvent::ExtensionSetup);
                    } else if e.id == *mi_quit.id() {
                        *control_flow = ControlFlow::Exit;
                    }
                }
            },
            _ => {}
        }

        if rebuild {
            // Close the old profile completely, then open the new one.
            let had_widget = s.widget.is_some();
            session = None;
            counts = Counts::new();
            net = Net::On;
            refresh_counts = true;
            settings.fit_app();
            let signed_in = settings.active().is_some_and(|a| a.any_in());
            // Not signed in yet → go straight to Facebook's sign-in page for this profile.
            mode = if signed_in { Mode::App } else { Mode::Login };
            let start = if signed_in { pending_link.take() } else { None };
            match build_session(&app, &window, &proxy, &settings, mode, start.as_deref()) {
                Ok(ns) => session = Some(ns),
                Err(_) => { *control_flow = ControlFlow::Exit; return; }
            }
            want_widget = had_widget;
            new_mode = None;
        }
        let Some(s) = session.as_mut() else { return };

        // Nothing gets past the setup screens until the terms are accepted.
        if settings.terms < TERMS_VERSION && new_mode.is_some_and(|m| m != Mode::Accounts) {
            new_mode = None;
        }
        if let Some(m) = new_mode {
            if m != mode {
                mode = m;
                if mode != Mode::App { s.widget = None; want_widget = settings.widget; }
                apply_layout(s, &window, &settings, mode);
            }
        }
        if rebuild { apply_layout(s, &window, &settings, mode); }

        if refresh_counts {
            let ((fm, fnn), (im, inn)) = (counts.fb.effective(), counts.ig.effective());
            let (m, n) = (fm + im, fnn + inn);
            let total = m + n;
            let ig_dot = counts.ig.dot && counts.ig.notifs == 0;
            let js = format!("window.fbl&&fbl.counts({fm},{fnn},{},{},{im},{inn},{ig_dot})", counts.extra, is_ig(&settings.last));
            let _ = s.sidebar.evaluate_script(&js);
            if let Some((_, wv)) = &s.widget { let _ = wv.evaluate_script(&js); }
            window.set_title(&if total > 0 { format!("({total}) FIG Light") } else { "FIG Light".into() });
            let who = settings.active().map(|a| a.name.clone()).unwrap_or_default();
            let _ = tray.set_tooltip(Some(format!("FIG Light · {who}\n{m} messages, {n} notifications")));
            if (total > 0) != tray_badge {
                tray_badge = total > 0;
                let _ = tray.set_icon(TrayIco::from_rgba(icon_rgba(tray_badge), 32, 32).ok());
            }
            let app_active = window.is_visible() && window.is_focused();
            for ig in [false, true] {
                let site = counts.site(ig);
                let (sm, sn) = site.effective();
                let (pm, pn) = site.shown;
                site.shown = (sm, sn);
                if sm <= pm && sn <= pn {
                    continue;
                }
                // Taskbar ping on every new message or notification.
                if !last_ping.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
                    last_ping = Some(Instant::now());
                    glow_gen += 1;
                    glow_ig = ig;
                    ping(glow_gen);
                }
                // Pop-up when nobody is looking, once per burst.
                if settings.toasts && !app_active && !site.toasted_lately() {
                    site.last_toast = Some(Instant::now());
                    site_toast(&settings, ig, if sm > pm { "New message" } else { "New notification" });
                }
            }
        }
        // Taskbar button: F or IG for what is open, the glow, and the unread overlay.
        tb.face = if mode != Mode::App { glow::Face::Fig } else if is_ig(&settings.last) { glow::Face::Instagram } else { glow::Face::Facebook };
        if let Some(px) = tb.draw() { set_taskbar(&window, px); }
        let unread = { let (m, n) = counts.effective(); (m + n) as usize };
        { use tao::platform::windows::WindowExtWindows; badge.set(window.hwnd(), unread); }
        let b = trackers::blocked();
        if b != blocked_shown { blocked_shown = b; mi_blocked.set_text(blocked_label(b)); }
    });
}

#[cfg(test)]
mod trust_tests {
    use super::{is_app_page, is_main_page, is_media_host, safe_web_link};
    #[test]
    fn only_meta_written_pages_load_inside() {
        for u in ["https://www.facebook.com/", "https://WWW.FACEBOOK.COM/x", "https://business.facebook.com/", "http://www.facebook.com/",
            "https://www.instagram.com/p/1/", "https://www.messenger.com/t/1", "https://accounts.meta.com/login"] {
            assert!(is_app_page(u), "{u}");
        }
        for u in ["https://abc.apps.fbsbx.com/game/", "https://cdn.fbsbx.com/x.html", "https://scontent.xx.fbcdn.net/a.html", "https://connect.facebook.net/",
            "https://scontent.cdninstagram.com/x", "data:text/html,<b>x</b>", "about:srcdoc", "javascript:alert(1)", "https://facebook.com.evil.com/",
            "https://evil.com/?https://www.facebook.com/", "https://www.facebook.com@evil.com/", "file:///C:/Windows/", "https://www.meta.com/"] {
            assert!(!is_app_page(u), "{u}");
        }
    }
    #[test]
    fn outside_links_and_saves() {
        assert!(safe_web_link("https://example.com/a?b=c&d=%22e%22#f"));
        assert!(safe_web_link("http://[::1]:8080/x"));
        for u in ["file:///C:/Windows/System32/calc.exe", "ms-msdt:/id", "https://a.com/\" \"C:\\calc.exe", "https://a.com/ x", "https:///x",
            "https://a.com/\u{0}", "search-ms:query=x", "https://a.com|calc", "https://a.com/^x"] {
            assert!(!safe_web_link(u), "{u}");
        }
        assert!(is_media_host("https://scontent.xx.fbcdn.net/v/a.jpg"));
        assert!(is_media_host("https://scontent.cdninstagram.com/v/a.mp4"));
        assert!(is_media_host("https://cdn.fbsbx.com/v/t59/a.jpg"));
        for u in ["file:///C:/x.png", "http://192.168.1.1/reboot", "https://evil.com/fbcdn.net/a.jpg", "http://scontent.xx.fbcdn.net/a.jpg"] {
            assert!(!is_media_host(u), "{u}");
        }
    }
    #[test]
    fn only_main_pages_get_camera_and_messages() {
        for u in ["https://www.facebook.com/groupcall/ROOM:1/", "https://www.messenger.com/", "https://www.instagram.com/direct/"] {
            assert!(is_main_page(u), "{u}");
        }
        for u in ["http://www.facebook.com/", "https://business.facebook.com/", "https://x.apps.fbsbx.com/", "https://developers.facebook.com/",
            "https://www.facebook.com.evil.com/", "about:blank", "http://fbloff.localhost/p"] {
            assert!(!is_main_page(u), "{u}");
        }
    }
}

#[cfg(test)]
mod call_tests {
    #[test]
    fn call_windows() {
        assert!(super::is_call_window("about:blank"));
        assert!(super::is_call_window("https://www.facebook.com/groupcall/ROOM:123/?call_id=9"));
        assert!(super::is_call_window("https://www.messenger.com/groupcall/ROOM:1/"));
        assert!(!super::is_call_window("https://www.facebook.com/messages/t/123"));
        assert!(!super::is_call_window("https://example.com/groupcall/"));
    }
}
