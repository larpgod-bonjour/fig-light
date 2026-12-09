// Offline mode: what you looked at while online stays readable without internet, also after a restart.
//
// * offline.js (inside Facebook pages) sends a cleaned copy of the page on screen, then its pictures.
// * Everything lands in <profile>/offline, encrypted for this Windows user (DPAPI), so it is tied to
//   the account's profile folder and disappears with it.
// * Without internet the page area shows http://fbloff.localhost/p?u=<facebook path>, served from here.
//   Saved pages can't run scripts (stripped when saving, and blocked again by the CSP below).

use std::{
    borrow::Cow,
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{mpsc, Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB},
};
use wry::http::{Request, Response};

use crate::{host_of, percent_decode};

pub const SCHEME: &str = "fbloff";
pub const ORIGIN: &str = "http://fbloff.localhost/";
const VIEWER_JS: &str = include_str!("viewer.js");
const VIEWER_CSS: &str = include_str!("viewer.css");
const MAX_PAGES: usize = 80;
const MAX_HTML: usize = 16 << 20;
const MAX_ASSET: usize = 8 << 20;
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
font-src 'self' data:; connect-src https://www.facebook.com; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct Page {
    saved: u64,
    len: usize,
    css: String,
    assets: Vec<String>,
    html_class: String,
    html_style: String,
    body_class: String,
    body_style: String,
    lang: String,
    dir: String,
    /// Times in a row a much emptier version was refused (a half-loaded page must not replace a good one).
    refused: u8,
}

type Index = BTreeMap<String, Page>;

pub struct Store {
    dir: PathBuf,
    index: Mutex<Index>,
}

impl Store {
    pub fn open(profile: &Path) -> Self {
        let dir = profile.join("offline");
        let index = read(&dir.join("index.dat")).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { dir, index: Mutex::new(index) }
    }

    pub fn has(&self, url: &str) -> bool {
        key_of(url).is_some_and(|k| self.index.lock().is_ok_and(|i| i.contains_key(&k)))
    }

    /// Forget one app's pages (signed out of Instagram / Facebook).
    pub fn wipe(&self, ig: bool) {
        let Ok(mut index) = self.index.lock() else { return };
        index.retain(|k, _| {
            let keep = k.starts_with("ig:") != ig;
            if !keep {
                let _ = std::fs::remove_file(self.dir.join(page_file(k)));
            }
            keep
        });
        if index.is_empty() {
            let _ = std::fs::remove_dir_all(&self.dir);
            return;
        }
        if let Ok(b) = serde_json::to_vec(&*index) {
            write(&self.dir.join("index.dat"), &b);
        }
        self.prune(&index);
    }

    /// Store a page copy; returns the pictures/styles that still have to be sent.
    fn save_page(&self, v: &Value) -> Option<Vec<String>> {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let me = v.get("me").and_then(Value::as_bool) == Some(true);
        let mut key = key_of(&s("url"))?;
        if me {
            key = if key.starts_with("ig:") { "ig:/me" } else { "/me" }.into();
        }
        let html = s("html");
        let len = v.get("len").and_then(Value::as_u64)? as usize;
        if html.is_empty() || html.len() > MAX_HTML {
            return None;
        }
        let css = s("css");
        if !valid_id(&css) {
            return None;
        }
        let mut assets: Vec<String> =
            v.get("assets")?.as_array()?.iter().filter_map(Value::as_str).filter(|a| valid_id(a)).map(Into::into).collect();
        assets.push(css.clone());
        let mut index = self.index.lock().ok()?;
        if let Some(old) = index.get_mut(&key) {
            if old.len > 600 && len * 10 < old.len * 3 && old.refused < 3 {
                old.refused += 1;
                return None;
            }
        }
        // Only create our own folder: a removed account's profile must not come back to life.
        let _ = std::fs::create_dir(&self.dir);
        if !write(&self.dir.join(page_file(&key)), html.as_bytes()) {
            return None;
        }
        let page = Page {
            saved: now(),
            len,
            css,
            assets,
            refused: 0,
            lang: s("lang"),
            dir: s("dir"),
            html_class: s("hc"),
            html_style: s("hs"),
            body_class: s("bc"),
            body_style: s("bs"),
        };
        let missing = page.assets.iter().filter(|a| !self.asset_path(a).exists()).cloned().collect();
        index.insert(key, page);
        while index.len() > MAX_PAGES {
            let oldest = index.iter().filter(|(k, _)| !is_section(k)).min_by_key(|(_, p)| p.saved).map(|(k, _)| k.clone());
            let Some(old) = oldest else { break };
            let _ = std::fs::remove_file(self.dir.join(page_file(&old)));
            index.remove(&old);
        }
        if let Ok(b) = serde_json::to_vec(&*index) {
            write(&self.dir.join("index.dat"), &b);
        }
        self.prune(&index);
        Some(missing)
    }

    fn save_asset(&self, v: &Value) {
        let get = |k: &str| v.get(k).and_then(Value::as_str);
        let (Some(id), Some(data)) = (get("id"), get("data")) else { return };
        if !valid_id(id) || !self.dir.exists() {
            return;
        }
        // "data:image/jpeg;base64,…" for pictures, "css:…" for styles.
        let (mime, bytes) = if let Some(css) = data.strip_prefix("css:") {
            ("text/css", css.as_bytes().to_vec())
        } else if let Some((mime, b64)) = data.strip_prefix("data:").and_then(|d| d.split_once(";base64,")) {
            let mime = mime.split(';').next().unwrap_or("");
            let plain = mime.bytes().all(|c| c.is_ascii_alphanumeric() || b"/+.-".contains(&c));
            if !mime.starts_with("image/") || mime.len() > 40 || !plain {
                return;
            }
            let Some(b) = base64(b64) else { return };
            (mime, b)
        } else {
            return;
        };
        if bytes.len() > MAX_ASSET {
            return;
        }
        let mut out = format!("{mime}\n").into_bytes();
        out.extend(bytes);
        write(&self.asset_path(id), &out);
    }

    fn asset_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("a_{id}.dat"))
    }

    /// Delete pictures no saved page uses any more.
    fn prune(&self, index: &Index) {
        let used: HashSet<&str> = index.values().flat_map(|p| p.assets.iter().map(String::as_str)).collect();
        let Ok(files) = std::fs::read_dir(&self.dir) else { return };
        for f in files.flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let Some(id) = name.strip_prefix("a_").and_then(|n| n.strip_suffix(".dat")) else { continue };
            if !used.contains(id) {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }

    /// Serve http://fbloff.localhost/…
    pub fn respond(&self, req: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
        match req.uri().path() {
            "/p" => {
                let query = req.uri().query().unwrap_or("");
                let u = query.split('&').find_map(|kv| kv.strip_prefix("u=")).map(percent_decode).unwrap_or_default();
                reply(200, "text/html; charset=utf-8", self.page_html(&u).into_bytes())
            }
            "/viewer.js" => reply(200, "text/javascript; charset=utf-8", VIEWER_JS.as_bytes().to_vec()),
            "/viewer.css" => reply(200, "text/css; charset=utf-8", VIEWER_CSS.as_bytes().to_vec()),
            p => {
                let file = p.strip_prefix("/a/").filter(|id| valid_id(id)).and_then(|id| read(&self.asset_path(id)));
                let Some(mut b) = file else { return reply(404, "text/plain", vec![]) };
                let Some(i) = b.iter().position(|c| *c == b'\n') else { return reply(404, "text/plain", vec![]) };
                let body = b.split_off(i + 1);
                let mime = String::from_utf8_lossy(&b[..i]).into_owned();
                reply(200, if mime == "text/css" { "text/css; charset=utf-8" } else { &mime }, body)
            }
        }
    }

    fn page_html(&self, url: &str) -> String {
        let key = key_of(url).unwrap_or_else(|| "/".into());
        let page = self.index.lock().ok().and_then(|i| i.get(&key).cloned());
        let html = page.as_ref().and_then(|_| read(&self.dir.join(page_file(&key)))).and_then(|b| String::from_utf8(b).ok());
        let meta = serde_json::json!({ "saved": page.as_ref().map(|p| p.saved) });
        let tail = format!("<script type=\"application/json\" id=\"fbl-meta\">{meta}</script><script src=\"/viewer.js\"></script></body></html>");
        match (page, html) {
            (Some(p), Some(html)) => format!(
                "<!doctype html><html class=\"{} fbl-offline\" style=\"{}\" lang=\"{}\" dir=\"{}\"><head><meta charset=\"utf-8\"><title>Facebook</title>\
                 <link rel=\"stylesheet\" href=\"/a/{}\"><link rel=\"stylesheet\" href=\"/viewer.css\"></head><body class=\"{}\" style=\"{}\">{html}{tail}",
                esc(&p.html_class), esc(&p.html_style), esc(&p.lang), esc(&p.dir), p.css, esc(&p.body_class), esc(&p.body_style)
            ),
            _ => format!(
                "<!doctype html><html class=\"fbl-offline\"><head><meta charset=\"utf-8\"><title>Facebook</title>\
                 <link rel=\"stylesheet\" href=\"/viewer.css\"></head><body class=\"fbl-empty\"><main>\
                 <svg viewBox=\"0 0 24 24\"><path d=\"M3 3l18 18M5 12.5a10 10 0 0 1 4-2.4M19 12.5a10 10 0 0 0-5-2.7M8.5 16a5 5 0 0 1 6-.7M2 9a15 15 0 0 1 4.5-2.8M22 9a15 15 0 0 0-11-3.9M12 20h.01\"/></svg>\
                 <h1>Nothing saved here yet</h1><p>You're offline. Pages you open while online are saved, so you can read them here later.</p></main>{tail}"
            ),
        }
    }
}

/// Saves run on their own thread so the window never stutters. `need` gets the JSON list of missing pictures.
pub fn saver(store: Arc<Store>, need: impl Fn(String) + Send + 'static) -> mpsc::Sender<Value> {
    let (tx, rx) = mpsc::channel::<Value>();
    std::thread::spawn(move || {
        for v in rx {
            if v.get("t").and_then(Value::as_str) == Some("offasset") {
                store.save_asset(&v);
            } else if let Some(list) = store.save_page(&v) {
                if !list.is_empty() {
                    need(serde_json::json!(list).to_string());
                }
            }
        }
    });
    tx
}

/// Where the saved copy of a Facebook URL is shown.
pub fn view_url(url: &str) -> String {
    let key = key_of(url).unwrap_or_else(|| "/".into());
    let mut out = format!("{ORIGIN}p?u=");
    for b in key.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The Facebook URL behind a viewer URL.
pub fn live_from_view(view: &str) -> Option<String> {
    let q = view.strip_prefix(ORIGIN)?.strip_prefix("p?u=")?;
    let key = key_of(&percent_decode(q.split('#').next()?))?;
    Some(match key.strip_prefix("ig:") {
        Some("/me" | "/notifications") => crate::IG_HOME.into(), // no address of their own
        Some(path) => format!("https://www.instagram.com{path}"),
        None => format!("https://www.facebook.com{key}"),
    })
}

/// One key per Facebook page: path without trailing slash; the query only where it picks the content.
fn key_of(url: &str) -> Option<String> {
    let ig = url.strip_prefix("ig:").or_else(|| {
        let h = host_of(url);
        if h != "instagram.com" && h != "www.instagram.com" {
            return None;
        }
        url.strip_prefix("https://")?.strip_prefix(h)
    });
    if let Some(rest) = ig {
        let path = match rest.split(['?', '#']).next().unwrap_or("").trim_end_matches('/') {
            "" => "/",
            p if p.starts_with("/reels/") => "/reels",
            p if p.starts_with("/stories/") => "/stories",
            p => p,
        };
        return (path.starts_with('/') && path.len() <= 400).then(|| format!("ig:{path}"));
    }
    let rest = if url.starts_with('/') {
        url
    } else {
        let h = host_of(url);
        if h != "facebook.com" && h != "www.facebook.com" {
            return None;
        }
        url.strip_prefix("https://")?.strip_prefix(h)?
    };
    let rest = rest.split('#').next().unwrap_or("");
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let path = match path.trim_end_matches('/') {
        "" | "/home.php" => "/",
        "/groups" => "/groups/feed",
        p if p == "/reels" || p.starts_with("/reel/") || p.starts_with("/reels/") => "/reel",
        p if p.starts_with("/stories/") => "/stories",
        p => p,
    };
    let mut key = path.to_string();
    if ["/profile.php", "/story.php", "/permalink.php", "/photo", "/photo.php", "/watch"].contains(&path) {
        let picks = ["id=", "fbid=", "story_fbid=", "v=", "set="];
        let keep: Vec<&str> = query.split('&').filter(|kv| picks.iter().any(|p| kv.starts_with(p))).collect();
        if !keep.is_empty() {
            key = format!("{path}?{}", keep.join("&"));
        }
    }
    (key.len() <= 400).then_some(key)
}

fn is_section(key: &str) -> bool {
    crate::SECTIONS.iter().any(|s| key_of(s.1).as_deref() == Some(key))
}

fn valid_id(id: &str) -> bool {
    (6..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

fn page_file(key: &str) -> String {
    // FNV-1a, 64 bit: stable across runs and versions.
    let h = key.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("p_{h:016x}.dat")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs()
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
}

fn reply(status: u16, mime: &str, body: Vec<u8>) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(status)
        .header("Content-Type", mime)
        .header("Content-Security-Policy", CSP)
        .header("X-Content-Type-Options", "nosniff")
        .header("Cross-Origin-Resource-Policy", "same-origin")
        .header("Cache-Control", "no-store")
        .body(Cow::Owned(body))
        .unwrap_or_default()
}

fn base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

// ---- encrypted files ----

fn crypt(data: &[u8], lock: bool) -> Option<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    unsafe {
        let ok = if lock {
            CryptProtectData(&input, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };
        if ok == 0 || out.pbData.is_null() {
            return None;
        }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Some(v)
    }
}

fn read(path: &Path) -> Option<Vec<u8>> {
    crypt(&std::fs::read(path).ok()?, false)
}

fn write(path: &Path, data: &[u8]) -> bool {
    crypt(data, true).is_some_and(|enc| crate::write_atomic(path, &enc))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(len: usize, html: &str) -> Value {
        serde_json::json!({ "url": "https://www.facebook.com/", "len": len, "html": html, "css": "csscss1", "assets": ["img0001", "../evil"] })
    }

    #[test]
    fn keys() {
        let k = |u: &str| key_of(u).unwrap_or_default();
        assert_eq!(k("https://www.facebook.com"), "/");
        assert_eq!(k("https://www.facebook.com/?ref=x"), "/");
        assert_eq!(k("https://www.facebook.com/messages/t/12/"), "/messages/t/12");
        assert_eq!(k("https://www.facebook.com/reel/123/?s=1"), "/reel");
        assert_eq!(k("https://www.facebook.com/profile.php?id=5&ref=z"), "/profile.php?id=5");
        assert_eq!(key_of("https://evil.com/"), None);
        assert_eq!(k("https://www.instagram.com/direct/t/5/?x=1"), "ig:/direct/t/5");
        assert_eq!(k("ig:/me"), "ig:/me");
        let g = "https://www.instagram.com/explore";
        assert_eq!(live_from_view(&view_url(g)).as_deref(), Some(g));
        let u = "https://www.facebook.com/profile.php?id=5";
        assert_eq!(live_from_view(&view_url(u)).as_deref(), Some(u));
    }

    #[test]
    fn save_reopen_wipe() {
        let root = std::env::temp_dir().join(format!("fbl-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let st = Store::open(&root);
        assert_eq!(st.save_page(&page(2000, "<p>secret hello</p>")).unwrap(), vec!["img0001", "csscss1"]);
        st.save_asset(&serde_json::json!({ "id": "img0001", "data": "data:image/png;base64,aGk=" }));
        st.save_asset(&serde_json::json!({ "id": "bad0001", "data": "data:text/html;base64,aGk=" }));
        // A half-empty copy must not replace a good one.
        assert!(st.save_page(&page(50, "<p>broken</p>")).is_none());
        // Nothing readable on disk.
        for f in std::fs::read_dir(root.join("offline")).unwrap().flatten() {
            assert!(!String::from_utf8_lossy(&std::fs::read(f.path()).unwrap()).contains("secret"));
        }
        let st = Store::open(&root); // "restart"
        assert!(st.has("https://www.facebook.com/home.php") && !st.has("https://www.facebook.com/friends/"));
        assert!(st.page_html("/").contains("secret hello"));
        assert!(st.page_html("/friends").contains("Nothing saved"));
        assert_eq!(&read(&st.asset_path("img0001")).unwrap(), b"image/png\nhi");
        assert!(!st.asset_path("bad0001").exists());
        st.wipe(true); // signing out of Instagram leaves Facebook alone
        assert!(st.page_html("/").contains("secret hello"));
        st.wipe(false);
        assert!(!st.has("https://www.facebook.com/") && !root.join("offline").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
