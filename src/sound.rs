// The start-up sound: one note each for "F", "IG" and "Light", made here so the exe needs no audio file.

use std::f32::consts::TAU;

use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

const RATE: f32 = 44100.0;
const LEN: f32 = 1.6;

/// (start, frequency, attack, decay, loudness) in seconds / Hz. Starts match splash::BEATS.
const NOTES: &[(f32, f32, f32, f32, f32)] = &[
    // F
    (0.06, 261.6, 0.004, 0.16, 0.30),
    (0.06, 523.3, 0.004, 0.18, 0.26),
    // IG
    (0.34, 392.0, 0.004, 0.16, 0.26),
    (0.34, 659.3, 0.004, 0.20, 0.24),
    (0.39, 784.0, 0.004, 0.18, 0.16),
    // Light
    (0.62, 523.3, 0.010, 0.40, 0.18),
    (0.62, 1046.5, 0.010, 0.42, 0.20),
    (0.66, 1568.0, 0.015, 0.40, 0.11),
    (0.70, 2093.0, 0.020, 0.38, 0.08),
    (0.75, 3136.0, 0.030, 0.34, 0.04),
];

fn wav() -> Vec<u8> {
    let n = (RATE * LEN) as usize;
    let mut out = Vec::with_capacity(44 + n * 2);
    let bytes = (n * 2) as u32;
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes()); // PCM
    out.extend(1u16.to_le_bytes()); // mono
    out.extend((RATE as u32).to_le_bytes());
    out.extend((RATE as u32 * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    for i in 0..n {
        let t = i as f32 / RATE;
        let mut v = 0.0;
        for &(start, f, attack, decay, gain) in NOTES {
            let d = t - start;
            if d >= 0.0 {
                let env = (d / attack).min(1.0) * (-d / decay).exp();
                v += gain * env * ((TAU * f * d).sin() + 0.18 * (TAU * f * 2.0 * d).sin());
            }
        }
        // A soft "pop" under each note (a quick falling tone).
        for start in crate::splash::BEATS {
            let d = t - start;
            if d >= 0.0 {
                v += 0.28 * (-d / 0.045).exp() * (TAU * (70.0 * d + 7.0 * (1.0 - (-d / 0.03).exp()))).sin();
            }
        }
        let fade = ((LEN - t) / 0.25).min(1.0);
        out.extend((((v * 0.55 * fade).tanh() * 30000.0) as i16).to_le_bytes());
    }
    out
}

pub fn play() {
    let wav: &'static [u8] = Box::leak(wav().into_boxed_slice());
    unsafe { PlaySoundW(wav.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}
