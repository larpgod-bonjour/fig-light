//! The unread count as a taskbar overlay badge. Windows takes the button's main icon from the
//! Start menu shortcut (same app id), so a live window icon never shows there; overlays do.
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{ITaskbarList3, TaskbarList};
use windows::Win32::UI::WindowsAndMessaging::HICON;

/// Pre-drawn badges "1".."9", "9+" per small-icon size (see tools/faces.py).
const SIZES: [(i32, &[u8]); 5] = [
    (16, include_bytes!("../assets/overlay16.rgba")),
    (20, include_bytes!("../assets/overlay20.rgba")),
    (24, include_bytes!("../assets/overlay24.rgba")),
    (32, include_bytes!("../assets/overlay32.rgba")),
    (40, include_bytes!("../assets/overlay40.rgba")),
];

/// The badge size to use for a small-icon size: the smallest drawn one that is at least as big.
pub fn pick(want: i32) -> (i32, &'static [u8]) {
    SIZES.iter().copied().find(|(n, _)| *n >= want).unwrap_or(SIZES[SIZES.len() - 1])
}

/// RGBA of the badge for `count` (1.., anything over 9 is "9+") at size `n`.
pub fn badge(count: usize, want: i32) -> (i32, &'static [u8]) {
    let (n, all) = pick(want);
    let i = count.clamp(1, 10) - 1;
    let len = (n * n * 4) as usize;
    (n, &all[i * len..(i + 1) * len])
}

fn make_icon(rgba: &[u8], n: i32) -> Option<HICON> {
    use windows_sys::Win32::UI::WindowsAndMessaging::CreateIcon;
    let bgra: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
    let and_mask = vec![0u8; (n * n / 8).max(1) as usize];
    let h = unsafe { CreateIcon(std::ptr::null_mut(), n, n, 1, 32, and_mask.as_ptr(), bgra.as_ptr()) };
    (!h.is_null()).then(|| HICON(h as _))
}

#[derive(Default)]
pub struct Overlay {
    list: Option<ITaskbarList3>,
    /// What the taskbar shows now; None = unknown, so the next `set` applies it again.
    shown: Option<(usize, i32)>,
}

impl Overlay {
    /// Forget what was shown, so the next `set` re-applies it (Explorer drops overlays when it restarts).
    pub fn refresh(&mut self) { self.shown = None; }

    pub fn set(&mut self, hwnd: isize, count: usize) {
        use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
        use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, SM_CXSMICON};
        let want = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(hwnd as _).max(96)) };
        let key = (count.min(10), want);
        if self.shown == Some(key) { return; }
        if self.list.is_none() {
            self.list = unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER).ok().filter(|l| l.HrInit().is_ok())
            };
        }
        let Some(list) = &self.list else { return };
        let hwnd = HWND(hwnd as _);
        let ok = if count == 0 {
            unsafe { list.SetOverlayIcon(hwnd, HICON::default(), PCWSTR::null()) }.is_ok()
        } else {
            let (n, px) = badge(count, want);
            let Some(icon) = make_icon(px, n) else { return };
            let text = HSTRING::from(if count > 9 { "More than 9 unread".to_string() } else { format!("{count} unread") });
            let r = unsafe { list.SetOverlayIcon(hwnd, icon, &text) }.is_ok();
            unsafe { DestroyIcon(icon.0 as _) }; // the taskbar keeps its own copy
            r
        };
        // Before the taskbar button exists the call fails; leave `shown` unset and try again next time.
        if ok { self.shown = Some(key); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Manual check: OVERLAY_HWND=<window handle> OVERLAY_COUNT=<n> cargo test -- --ignored overlay_on_window
    #[test]
    #[ignore]
    fn overlay_on_window() {
        let hwnd: isize = std::env::var("OVERLAY_HWND").unwrap().parse().unwrap();
        let count: usize = std::env::var("OVERLAY_COUNT").unwrap().parse().unwrap();
        let mut o = Overlay::default();
        o.set(hwnd, count);
        assert!(o.shown.is_some(), "the taskbar refused the overlay");
    }
    #[test]
    fn badges_cover_every_size_and_count() {
        for (n, all) in SIZES { assert_eq!(all.len(), (n * n * 4 * 10) as usize, "overlay{n}"); }
        assert_eq!(pick(16).0, 16);
        assert_eq!(pick(18).0, 20);
        assert_eq!(pick(64).0, 40);
        let (n, px) = badge(42, 24);
        assert_eq!((n, px.len()), (24, 24 * 24 * 4));
        assert_eq!(badge(42, 24).1, badge(10, 24).1);
        assert!(make_icon(px, n).is_some());
    }
}
