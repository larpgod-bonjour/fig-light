// The start-up logo: F, IG, Light pop in and glow while the browser engine starts behind it.
// It is a small native window of its own, kept exactly over the app and drawn from its own thread. So it
// runs from the first moment and stays smooth while WebView2 starts (which takes most of a second), and
// the app underneath loads as usual until the logo fades away to reveal it.

use std::{
    sync::{Arc, atomic::{AtomicBool, Ordering}},
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, ClientToScreen, CreateSolidBrush, DIB_RGB_COLORS, GetDC, ReleaseDC, SetDIBitsToDevice, UpdateWindow,
    },
    UI::WindowsAndMessaging::*,
};

/// Seconds at which F, IG and Light appear (sound.rs plays its notes at the same moments).
pub const BEATS: [f32; 3] = [0.06, 0.34, 0.62];
const HOLD: f32 = 1.3; // earliest end
const HOLD_MAX: f32 = 1.7; // latest end, if the app isn't ready at HOLD
const FADE: f32 = 0.15;
const BG: [f32; 3] = [13.0, 15.0, 19.0];
/// Made by tools/logo.py: per layer its shape and its glow as 8-bit masks.
const ART: &[u8] = include_bytes!("../assets/logo.bin");

struct Mask {
    w: usize,
    h: usize,
    px: &'static [u8],
}

impl Mask {
    fn at(&self, x: f32, y: f32) -> f32 {
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let g = |x: f32, y: f32| {
            let (x, y) = (x as i32, y as i32);
            if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h { 0.0 } else { self.px[y as usize * self.w + x as usize] as f32 }
        };
        let top = g(x0, y0) * (1.0 - fx) + g(x0 + 1.0, y0) * fx;
        let bottom = g(x0, y0 + 1.0) * (1.0 - fx) + g(x0 + 1.0, y0 + 1.0) * fx;
        (top * (1.0 - fy) + bottom * fy) / 255.0
    }
}

struct Layer {
    /// Centre, relative to the logo's centre.
    cx: f32,
    cy: f32,
    shape: Mask,
    glow: Mask,
    glow_step: f32,
}

fn layers() -> Vec<Layer> {
    let mut at = 0;
    let num = |at: &mut usize| {
        let v = i16::from_le_bytes([ART[*at], ART[*at + 1]]);
        *at += 2;
        v
    };
    (0..3)
        .map(|_| {
            let [w, h, cx, cy, gw, gh, step] = std::array::from_fn(|_| num(&mut at));
            let mut mask = |w: i16, h: i16| {
                let (w, h) = (w as usize, h as usize);
                let px = &ART[at..at + w * h];
                at += w * h;
                Mask { w, h, px }
            };
            let shape = mask(w, h);
            let glow = mask(gw, gh);
            Layer { cx: cx as f32, cy: cy as f32, shape, glow, glow_step: step as f32 }
        })
        .collect()
}

/// Colour of a layer at `x` (0 = left edge, 1 = right edge).
fn color(layer: usize, x: f32) -> [f32; 3] {
    const IG: [[f32; 3]; 3] = [[139.0, 61.0, 255.0], [225.0, 48.0, 108.0], [255.0, 154.0, 61.0]];
    match layer {
        0 => [45.0, 136.0, 255.0],
        1 => {
            let x = x.clamp(0.0, 1.0) * 2.0;
            let (a, b, k) = if x < 1.0 { (IG[0], IG[1], x) } else { (IG[1], IG[2], x - 1.0) };
            std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
        }
        _ => [255.0; 3],
    }
}

/// Size while popping in: tiny → a bit too big → settles.
fn pop(t: f32) -> f32 {
    const K: [(f32, f32); 4] = [(0.0, 0.15), (0.17, 1.22), (0.28, 0.95), (0.40, 1.0)];
    for w in K.windows(2) {
        let ((t0, a), (t1, b)) = (w[0], w[1]);
        if t < t1 {
            let k = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            return a + (b - a) * k * k * (3.0 - 2.0 * k);
        }
    }
    1.0
}

fn flare(t: f32) -> f32 {
    if t < 0.12 { t / 0.12 * 1.5 } else { 0.55 + 0.95 * (-(t - 0.12) / 0.22).exp() }
}

fn draw(buf: &mut [f32], w: i32, h: i32, layers: &[Layer], size: f32, t: f32) {
    for px in buf.chunks_exact_mut(3) {
        px.copy_from_slice(&BG);
    }
    // All glows first, so no glow washes over a neighbour's letters.
    for glowing in [true, false] {
        for (n, l) in layers.iter().enumerate() {
            let since = t - BEATS[n];
            if since < 0.0 {
                continue;
            }
            let mask = if glowing { &l.glow } else { &l.shape };
            let scale = size * if glowing { pop(since).max(0.6) * l.glow_step } else { pop(since) };
            let strength = if glowing { flare(since) } else { (since / 0.08).min(1.0) };
            let (cx, cy) = (w as f32 / 2.0 + l.cx * size, h as f32 / 2.0 + l.cy * size);
            let (hw, hh) = (mask.w as f32 * scale / 2.0, mask.h as f32 * scale / 2.0);
            let letter = l.shape.w as f32 * size;
            for y in ((cy - hh) as i32).max(0)..((cy + hh) as i32 + 1).min(h) {
                let my = (y as f32 - cy) / scale + mask.h as f32 / 2.0;
                for x in ((cx - hw) as i32).max(0)..((cx + hw) as i32 + 1).min(w) {
                    let a = mask.at((x as f32 - cx) / scale + mask.w as f32 / 2.0, my) * strength;
                    if a < 0.004 {
                        continue;
                    }
                    let c = color(n, (x as f32 - cx) / letter + 0.5);
                    let o = (y * w + x) as usize * 3;
                    for i in 0..3 {
                        let p = &mut buf[o + i];
                        *p = if glowing { *p + c[i] * a * 0.6 } else { *p + (c[i] - *p) * a.min(1.0) };
                    }
                }
            }
        }
    }
}

/// Play the logo over the window `owner`. `ready` says the app behind it has started.
pub fn run(owner: isize, ready: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let owner = owner as HWND;
        let hwnd = create(owner);
        if hwnd.is_null() {
            return;
        }
        let layers = layers();
        let (mut buf, mut out): (Vec<f32>, Vec<u32>) = (vec![], vec![]);
        let start = Instant::now();
        let mut end: Option<f32> = None;
        loop {
            let t = start.elapsed().as_secs_f32();
            if end.is_none() && (t >= HOLD_MAX || (t >= HOLD && ready.load(Ordering::Relaxed))) {
                end = Some(t);
            }
            let out_k = end.map_or(0.0, |e| (t - e) / FADE);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            unsafe {
                // Keep it exactly over the app, also when that is moved or resized.
                let mut at = POINT { x: 0, y: 0 };
                if GetClientRect(owner, &mut rc) == 0 {
                    break;
                }
                ClientToScreen(owner, &mut at);
                SetWindowPos(hwnd, std::ptr::null_mut(), at.x, at.y, rc.right, rc.bottom, SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER);
                let mut msg = std::mem::zeroed();
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                }
                SetLayeredWindowAttributes(hwnd, 0, (255.0 * (1.0 - out_k.clamp(0.0, 1.0))) as u8, LWA_ALPHA);
            }
            if rc.right > 50 && rc.bottom > 50 {
                // The logo fills about half of the window's width.
                let size = (rc.right as f32 * 0.5 / 900.0).clamp(0.2, 1.4) * (1.0 + 0.1 * out_k.clamp(0.0, 1.0));
                let w = rc.right.min((1500.0 * size) as i32);
                let h = rc.bottom.min((760.0 * size) as i32);
                buf.resize((w * h * 3) as usize, 0.0);
                out.resize((w * h) as usize, 0);
                draw(&mut buf, w, h, &layers, size, t);
                for (o, p) in out.iter_mut().zip(buf.chunks_exact(3)) {
                    let b = |v: f32| v.clamp(0.0, 255.0) as u32;
                    *o = b(p[0]) << 16 | b(p[1]) << 8 | b(p[2]);
                }
                blit(hwnd, (rc.right - w) / 2, (rc.bottom - h) / 2, w, h, &out);
            }
            if out_k >= 1.0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(6));
        }
        unsafe { DestroyWindow(hwnd) };
    });
}

fn create(owner: HWND) -> HWND {
    let class: Vec<u16> = "FigSplash ".encode_utf16().collect();
    unsafe {
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(DefWindowProcW);
        wc.lpszClassName = class.as_ptr();
        wc.hbrBackground = CreateSolidBrush(BG[0] as u32 | (BG[1] as u32) << 8 | (BG[2] as u32) << 16);
        RegisterClassW(&wc);
        let (mut rc, mut at) = (RECT { left: 0, top: 0, right: 0, bottom: 0 }, POINT { x: 0, y: 0 });
        GetClientRect(owner, &mut rc);
        ClientToScreen(owner, &mut at);
        let ex = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let null = std::ptr::null_mut();
        let hwnd = CreateWindowExW(ex, class.as_ptr(), class.as_ptr(), WS_POPUP, at.x, at.y, rc.right, rc.bottom, owner, null, null, null);
        if !hwnd.is_null() {
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            UpdateWindow(hwnd);
        }
        hwnd
    }
}

fn blit(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, px: &[u32]) {
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h; // top row first
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let dc = GetDC(hwnd);
        if !dc.is_null() {
            SetDIBitsToDevice(dc, x, y, w as u32, h as u32, 0, 0, 0, h as u32, px.as_ptr().cast(), &info, DIB_RGB_COLORS);
            ReleaseDC(hwnd, dc);
        }
    }
}
