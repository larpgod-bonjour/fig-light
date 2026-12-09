//! The taskbar button "ping": the icon pulses with a coloured glow when a notification comes in
//! (blue for Facebook, orange to purple for Instagram) and keeps a soft glow until the window is opened.

const S: usize = 48; // taskbar icon size
const L: usize = 36; // logo size while glowing, leaving room for the glow around it
const LOGO: &[u8] = include_bytes!("../assets/logo48.rgba");
const SMALL: &[u8] = include_bytes!("../assets/logo36.rgba");

/// Glow strength for each animation frame: two quick pulses, then a softer glow that stays.
pub const STEPS: &[f32] = &[0.3, 0.65, 1.0, 1.0, 0.7, 0.35, 0.2, 0.5, 0.85, 1.0, 1.0, 0.7, 0.35, 0.2, 0.5, 0.85, 1.0, 1.0, 0.85, 0.75, HOLD];
pub const HOLD: f32 = 0.7;
pub const FRAME_MS: u64 = 70;

pub fn size() -> u32 { S as u32 }

/// The normal icon.
pub fn rest() -> Vec<u8> { LOGO.to_vec() }

/// One frame: the logo with a glow of strength `k` (0..1) around it.
pub fn frame(k: f32, ig: bool) -> Vec<u8> {
    if k <= 0.0 { return rest(); }
    let off = (S - L) / 2;
    // The logo's outline, blurred into a soft halo.
    let mut a = vec![0f32; S * S];
    for y in 0..L { for x in 0..L { a[(y + off) * S + x + off] = SMALL[(y * L + x) * 4 + 3] as f32 / 255.0; } }
    for _ in 0..3 { a = blur(&a, 4); }
    let mut px = vec![0u8; S * S * 4];
    for y in 0..S {
        for x in 0..S {
            let g = (a[y * S + x] * 4.0).min(1.0) * k;
            let c = colour(x, y, ig);
            // Logo on top of the glow.
            let (lr, lg, lb, la) = if (off..off + L).contains(&x) && (off..off + L).contains(&y) {
                let i = ((y - off) * L + x - off) * 4;
                (SMALL[i] as f32, SMALL[i + 1] as f32, SMALL[i + 2] as f32, SMALL[i + 3] as f32 / 255.0)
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
    #[test]
    fn frames_have_the_right_size() {
        assert_eq!(super::frame(1.0, true).len(), 48 * 48 * 4);
        assert_eq!(super::frame(0.0, false), super::rest());
    }
}

#[cfg(test)]
#[test]
fn dump_frames() {
    if let Ok(dir) = std::env::var("GLOW_DUMP") {
        for (name, k, ig) in [("rest", 0.0, false), ("fb1", 1.0, false), ("fbhold", HOLD, false), ("ig1", 1.0, true), ("ighold", HOLD, true)] {
            std::fs::write(format!("{dir}/{name}.rgba"), frame(k, ig)).unwrap();
        }
        for (i, k) in STEPS.iter().enumerate() {
            std::fs::write(format!("{dir}/seq-fb-{i}.rgba"), frame(*k, false)).unwrap();
            std::fs::write(format!("{dir}/seq-ig-{i}.rgba"), frame(*k, true)).unwrap();
        }
    }
}
