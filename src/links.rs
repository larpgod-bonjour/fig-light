// Facebook links from other apps and browsers → the running FIG Light.
//
// * FIG Light registers the `fblite://open?u=<facebook url>` link type for the current user (no admin rights).
// * Only one FIG Light runs at a time. A second launch (from a link, a shortcut, or the browser extension)
//   hands its link to the running app over a local named pipe and exits.
// * The browser extension in `extension/` turns Facebook links opened in Edge/Chrome/Brave/Opera into
//   fblite:// links. Its files are built into the exe and written out from the tray menu.

use std::{io::Write, path::Path, ptr::null, ptr::null_mut, time::Duration};

use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{ReadFile, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND},
    System::{
        Pipes::{ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT},
        Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ},
    },
    UI::WindowsAndMessaging::{AllowSetForegroundWindow, MessageBoxW, ASFW_ANY, MB_ICONINFORMATION},
};

use crate::{is_blocked, percent_decode};

pub const EXTENSION_FILES: &[(&str, &str)] = &[
    ("manifest.json", include_str!("../extension/manifest.json")),
    ("background.js", include_str!("../extension/background.js")),
    ("go.html", include_str!("../extension/go.html")),
    ("go.js", include_str!("../extension/go.js")),
    ("README.txt", include_str!("../extension/README.txt")),
];

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// A developer test run. Only builds made with `--features dev` look at FBLITE_TEST at all, so a
/// release build can never be switched into test mode (remote debugging, other engine switches).
pub fn is_test() -> bool {
    cfg!(feature = "dev") && std::env::var_os("FBLITE_TEST").is_some()
}

/// One pipe per Windows user, local machine only.
fn pipe_name() -> String {
    let user: String = std::env::var("USERNAME").unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    // Developer runs (FBLITE_TEST) live beside the user's copy instead of handing over to it.
    let test = if is_test() { "-test" } else { "" };
    format!(r"\\.\pipe\fblite-{user}{test}")
}

/// The pipe that marks this process as the one running FIG Light.
pub struct Server(HANDLE);
unsafe impl Send for Server {}
impl Server {
    fn handle(self) -> HANDLE {
        self.0
    }
}

/// Become the running FIG Light. `None` when another FIG Light already owns the pipe.
pub fn claim() -> Option<Server> {
    let name = wide(&pipe_name());
    // Inbound only and first-instance only: nobody else can take over the name, and the pipe's default
    // security lets only this user (and admins/SYSTEM) write to it.
    let h = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            0,
            8192,
            0,
            null(),
        )
    };
    (h != INVALID_HANDLE_VALUE && !h.is_null()).then_some(Server(h))
}

/// Read messages from later launches on a background thread.
pub fn serve(srv: Server, on_msg: impl Fn(String) + Send + 'static) {
    std::thread::spawn(move || {
        let h = srv.handle(); // a method call moves the whole (Send) wrapper into the thread
        loop {
            let ok = unsafe { ConnectNamedPipe(h, null_mut()) } != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
            if ok {
                let (mut buf, mut chunk) = (Vec::new(), [0u8; 4096]);
                loop {
                    let mut n = 0u32;
                    let r = unsafe { ReadFile(h, chunk.as_mut_ptr(), chunk.len() as u32, &mut n, null_mut()) };
                    if r == 0 || n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&chunk[..n as usize]);
                    if buf.len() > 16 * 1024 {
                        buf.clear();
                        break;
                    }
                }
                if let Ok(s) = String::from_utf8(buf) {
                    on_msg(s);
                }
            }
            unsafe { DisconnectNamedPipe(h) };
            if !ok {
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    });
}

/// Hand a message to the running FIG Light. False if none is running.
pub fn send_to_running(msg: &str) -> bool {
    // We were just launched by the user's click, so we may bring a window to the front: pass that on.
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    for _ in 0..30 {
        match std::fs::OpenOptions::new().write(true).open(pipe_name()) {
            Ok(mut f) => return f.write_all(msg.as_bytes()).is_ok(),
            // 231 = ERROR_PIPE_BUSY: the app is reading another message right now.
            Err(e) if e.raw_os_error() == Some(231) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => return false,
        }
    }
    false
}

/// Yes/No question. True for Yes.
pub fn ask(text: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONWARNING, MB_YESNO};
    let (t, c) = (wide(text), wide("FIG Light"));
    unsafe { MessageBoxW(null_mut(), t.as_ptr(), c.as_ptr(), MB_YESNO | MB_ICONWARNING) == IDYES }
}

pub fn message_box(text: &str) {
    let (t, c) = (wide(text), wide("FIG Light"));
    unsafe { MessageBoxW(null_mut(), t.as_ptr(), c.as_ptr(), MB_ICONINFORMATION) };
}

/// Register `fblite://` for the current user, pointing at this exe. Cheap and idempotent.
pub fn register_protocol() {
    if is_test() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.to_string_lossy();
    let set = |key: &str, name: Option<&str>, val: &str| {
        let (k, v) = (wide(key), wide(val));
        let n = name.map(wide);
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                k.as_ptr(),
                n.as_ref().map_or(null(), |n| n.as_ptr()),
                REG_SZ,
                v.as_ptr().cast(),
                (v.len() * 2) as u32,
            );
        }
    };
    let root = r"Software\Classes\fblite";
    set(root, None, "URL:FIG Light link");
    set(root, Some("URL Protocol"), "");
    set(&format!(r"{root}\shell\open\command"), None, &format!("\"{exe}\" \"%1\""));
}

/// A command-line argument (fblite:// link or plain Facebook web link) → a Facebook URL FIG Light may open.
pub fn from_arg(arg: &str) -> Option<String> {
    let arg = arg.trim();
    if arg.len() > 8192 {
        return None;
    }
    if arg.get(..7).is_some_and(|p| p.eq_ignore_ascii_case("fblite:")) {
        let query = arg[7..].split_once('?')?.1;
        let u = query.split('&').find_map(|kv| kv.strip_prefix("u="))?;
        return normalize(&percent_decode(u));
    }
    normalize(arg)
}

/// Accept only Facebook / Messenger web links and rewrite them to the desktop site FIG Light uses.
pub fn normalize(url: &str) -> Option<String> {
    let rest = ["https://", "http://"]
        .iter()
        .find_map(|p| url.get(..p.len()).filter(|s| s.eq_ignore_ascii_case(p)).map(|_| &url[p.len()..]))?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..end].to_ascii_lowercase();
    let mut path = rest[end..].split('#').next().unwrap_or("").to_string();
    if !path.starts_with('/') {
        path.insert(0, '/');
    }
    if path.chars().any(|c| c.is_control() || c.is_whitespace() || c == '\\') {
        return None;
    }
    let path = match host.as_str() {
        "facebook.com" | "www.facebook.com" | "m.facebook.com" | "web.facebook.com" | "mbasic.facebook.com"
        | "touch.facebook.com" | "fb.com" | "www.fb.com" => path,
        "messenger.com" | "www.messenger.com" => {
            if path.starts_with("/t/") || path.starts_with("/e2ee/t/") { format!("/messages{path}") } else { "/messages/".into() }
        }
        _ => return None,
    };
    let url = format!("https://www.facebook.com{path}");
    (!is_blocked(&url)).then_some(url)
}

/// Write the browser extension next to the app data and return its folder.
pub fn write_extension(app: &Path) -> std::io::Result<std::path::PathBuf> {
    let dir = app.join("browser-extension");
    std::fs::create_dir_all(&dir)?;
    for (name, body) in EXTENSION_FILES {
        std::fs::write(dir.join(name), body)?;
    }
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        assert_eq!(from_arg("fblite://open?u=https%3A%2F%2Fm.facebook.com%2Fstory.php%3Fid%3D1%26x%3D2").as_deref(),
            Some("https://www.facebook.com/story.php?id=1&x=2"));
        assert_eq!(from_arg("https://facebook.com").as_deref(), Some("https://www.facebook.com/"));
        assert_eq!(from_arg("https://www.messenger.com/t/123").as_deref(), Some("https://www.facebook.com/messages/t/123"));
        assert_eq!(from_arg("HTTPS://WWW.FACEBOOK.COM/groups/1#x").as_deref(), Some("https://www.facebook.com/groups/1"));
        assert_eq!(from_arg("https://evil.com/?https://www.facebook.com/"), None);
        assert_eq!(from_arg("https://www.facebook.com.evil.com/"), None);
        assert_eq!(from_arg("https://www.facebook.com@evil.com/"), None);
        assert_eq!(from_arg("javascript:alert(1)"), None);
        assert_eq!(from_arg("fblite://open?u=javascript%3Aalert(1)"), None);
        assert_eq!(from_arg("https://www.facebook.com/gaming/x"), None);
    }
}
