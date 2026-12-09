//! The taskbar button. Its face shows what is open (F for Facebook, IG for Instagram, FIG
//! otherwise), a red badge counts unread messages and notifications, and it pulses with a
//! coloured glow when a notification comes in (blue for Facebook, orange to purple for Instagram),
//! keeping a soft glow until the window is opened.

const S: usize = 48; // taskbar icon size
const L: usize = 36; // logo size while glowing, leaving room for the glow around it
const B: usize = 26; // badge size, in the top right corner
const BADGES: &[u8] = include_bytes!("../assets/badges.rgba"); // 1..9, then 9+

/// What the icon shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Face { Fig, Facebook, Instagram }

impl Face {
    fn logo(self) -> (&'static [u8], &'static [u8]) {
        match self {
            Face::Fig => (include_bytes!("../assets/logo48.rgba"), include_bytes!("../assets/logo36.rgba")),
            Face::Facebook => (include_bytes!("../assets/f48.rgba"), include_bytes!("../assets/f36.rgba")),
            Face::Instagram => (include_bytes!("../assets/ig48.rgba"), include_bytes!("../assets/ig36.rgba")),
        }
    }
}

/// Glow strength for each animation frame: two quick pulses, then a softer glow that stays.
pub const STEPS: &[f32] = &[0.3, 0.65, 1.0, 1.0, 0.7, 0.35, 0.2, 0.5, 0.85, 1.0, 1.0, 0.7, 0.35, 0.2, 0.5, 0.85, 1.0, 1.0, 0.85, 0.75, HOLD];
pub const HOLD: f32 = 0.7;
pub const FRAME_MS: u64 = 70;

pub fn size() -> u32 { S as u32 }

/// The icon's state; `draw` gives new pixels only when something visible changed.
pub struct Taskbar {
    pub face: Face,
    pub glow: f32,
    pub ig_glow: bool,
    pub badge: u32,
    shown: Option<(Face, u32, bool, u32)>,
}

impl Taskbar {
    pub fn new() -> Self { Self { face: Face::Fig, glow: 0.0, ig_glow: false, badge: 0, shown: None } }
    pub fn draw(&mut self) -> Option<Vec<u8>> {
        let key = (self.face, (self.glow.max(0.0) * 100.0) as u32, self.ig_glow, self.badge.min(10));
        if self.shown == Some(key) { return None; }
        self.shown = Some(key);
        Some(frame(self.face, self.glow, self.ig_glow, self.badge))
    }
}

/// One frame: the face, with a glow of strength `k` (0..1) around it and the unread badge.
pub fn frame(face: Face, k: f32, ig: bool, badge: u32) -> Vec<u8> {
    let mut px = if k <= 0.0 { face.logo().0.to_vec() } else { glowing(face.logo().1, k, ig) };
    if badge > 0 {
        let i = (badge.min(10) - 1) as usize;
        let src = &BADGES[i * B * B * 4..(i + 1) * B * B * 4];
        for y in 0..B {
            for x in 0..B {
                let s = (y * B + x) * 4;
                let a = src[s + 3] as f32 / 255.0;
                if a == 0.0 { continue; }
                let o = (y * S + x + S - B) * 4;
                let da = px[o + 3] as f32 / 255.0;
                let oa = a + da * (1.0 - a);
                for j in 0..3 {
                    px[o + j] = ((src[s + j] as f32 * a + px[o + j] as f32 * da * (1.0 - a)) / oa).round() as u8;
                }
                px[o + 3] = (oa * 255.0).round() as u8;
            }
        }
    }
    px
}

fn glowing(small: &[u8], k: f32, ig: bool) -> Vec<u8> {
    let off = (S - L) / 2;
    // The logo's outline, blurred into a soft halo.
    let mut a = vec![0f32; S * S];
    for y in 0..L { for x in 0..L { a[(y + off) * S + x + off] = small[(y * L + x) * 4 + 3] as f32 / 255.0; } }
    for _ in 0..3 { a = blur(&a, 4); }
    let mut px = vec![0u8; S * S * 4];
    for y in 0..S {
        for x in 0..S {
            let g = (a[y * S + x] * 4.0).min(1.0) * k;
            let c = colour(x, y, ig);
            // Logo on top of the glow.
            let (lr, lg, lb, la) = if (off..off + L).contains(&x) && (off..off + L).contains(&y) {
                let i = ((y - off) * L + x - off) * 4;
                (small[i] as f32, small[i + 1] as f32, small[i + 2] as f32, small[i + 3] as f32 / 255.0)
            } else { (0.0, 0.0, 0.0, 0.0) };
            let oa = la + g * (1.0 - la);
            let o = (y * S + x) * 4;
            if oa > 0.0 {
                for (j, (l, cc)) in [(lr, c[0]), (lg, c[1]), (lb, c[2])].into_iter().enumerate() {
                    px[o + j] = ((l * la + cc * g * (1.0 - la)) / oa).round() as u8;
                }
            }
            px[o + 3] = (oa * 255.0).round() as u8;
        }
    }
    px
}

fn colour(x: usize, y: usize, ig: bool) -> [f32; 3] {
    if !ig { return [40.0, 130.0, 255.0]; }
    // Instagram: orange at the bottom left, through pink, to purple at the top right.
    let t = (x as f32 + (S - 1 - y) as f32) / (2.0 * (S - 1) as f32);
    let stops = [[255.0, 160.0, 30.0], [235.0, 45.0, 120.0], [140.0, 55.0, 220.0]];
    let (a, b, u) = if t < 0.5 { (stops[0], stops[1], t * 2.0) } else { (stops[1], stops[2], t * 2.0 - 1.0) };
    [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u]
}

fn blur(a: &[f32], r: isize) -> Vec<f32> {
    let n = S as isize;
    let pass = |src: &[f32], horiz: bool| {
        let mut out = vec![0f32; S * S];
        for y in 0..n { for x in 0..n {
            let mut s = 0.0;
            for d in -r..=r {
                let (xx, yy) = if horiz { (x + d, y) } else { (x, y + d) };
                if (0..n).contains(&xx) && (0..n).contains(&yy) { s += src[(yy * n + xx) as usize]; }
            }
            out[(y * n + x) as usize] = s / (2 * r + 1) as f32;
        }}
        out
    };
    pass(&pass(a, true), false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_have_the_right_size() {
        for face in [Face::Fig, Face::Facebook, Face::Instagram] {
            assert_eq!(frame(face, 1.0, true, 3).len(), 48 * 48 * 4);
            assert_eq!(frame(face, 0.0, false, 0), face.logo().0);
        }
        assert_eq!(BADGES.len(), 10 * B * B * 4);
    }
    #[test]
    fn draws_only_on_change() {
        let mut t = Taskbar::new();
        assert!(t.draw().is_some());
        assert!(t.draw().is_none());
        t.badge = 2;
        assert!(t.draw().is_some());
        t.badge = 40; t.draw(); t.badge = 41;
        assert!(t.draw().is_none()); // both show 9+
    }
}

#[cfg(test)]
#[test]
fn dump_frames() {
    if let Ok(dir) = std::env::var("GLOW_DUMP") {
        for (name, face, k, ig, n) in [("fig", Face::Fig, 0.0, false, 0), ("fb", Face::Facebook, 0.0, false, 0), ("fb-glow-2", Face::Facebook, 1.0, false, 2),
            ("ig", Face::Instagram, 0.0, true, 0), ("ig-glow-12", Face::Instagram, 1.0, true, 12), ("ig-hold-5", Face::Instagram, HOLD, true, 5)] {
            std::fs::write(format!("{dir}/{name}.rgba"), frame(face, k, ig, n)).unwrap();
        }
    }
}
