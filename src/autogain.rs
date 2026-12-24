//! Auto-gain, as in MULTI's DIODE strip: a fixed gain from the knobs (never from the signal), so
//! turning Drive, the diodes, Bias, the caps, Blend or the harmonics drive keeps about the loudness
//! of the default sound. It scales the fuzzed sound only (before Mix); the fuzz itself is untouched.
//!
//! The tables are measured on a drum + chord clip, as MULTI's are:
//!   cargo test --release --lib autogain_table -- --ignored --nocapture
//! It prints each table as it is now plus what is still off, ready to paste back.

use crate::autogain_odd as odd;
use crate::autogain_sliders::{POWER, SHARED};

/// Drive steps the tables are measured at (dB).
const DRIVE_STEP: f32 = 6.;
/// Cap values measured (nF), on a log scale between.
pub const CAPS: [f32; 5] = [1., 5., 22., 68., 150.];

// How it works: Blend mixes two sounds, the diodes and the harmonics. Each side's level comes from
// a table, the two are added as signals (with how alike they are, measured), and the gain is what
// brings that sum back to the default sound's level.

/// The default sound's level (dB RMS) on the clip, with no auto-gain.
pub const REF: f32 = -16.95;
/// Diode side alone (Blend 0), dB RMS, per up diode x down diode (silicon, germanium, LED) x Drive
/// (0, 6 .. 60 dB: past 36 only with BOOST), at the default caps and no bias.
pub const DIODE: [[[f32; 11]; 3]; 3] = [
    [[-25.05, -19.20, -14.32, -10.90, -8.78, -7.49, -6.63, -6.00, -5.48, -5.03, -4.62] /* SI·SI */, [-23.35, -18.09, -13.71, -10.60, -8.64, -7.39, -6.51, -5.80, -5.20, -4.66, -4.17] /* SI·GE */, [-30.86, -24.94, -19.50, -14.62, -10.82, -8.36, -7.07, -6.39, -5.96, -5.65, -5.39] /* SI·LED */],
    [[-23.43, -18.17, -13.78, -10.64, -8.66, -7.41, -6.51, -5.81, -5.21, -4.67, -4.17] /* GE·SI */, [-19.83, -15.86, -12.82, -10.55, -8.82, -7.45, -6.32, -5.36, -4.51, -3.75, -3.05] /* GE·GE */, [-31.05, -25.70, -20.43, -15.15, -10.95, -8.32, -7.00, -6.33, -5.91, -5.60, -5.33] /* GE·LED */],
    [[-30.86, -24.92, -19.44, -14.56, -10.76, -8.34, -7.05, -6.38, -5.96, -5.65, -5.38] /* LED·SI */, [-30.96, -25.58, -20.28, -15.04, -10.87, -8.29, -6.97, -6.32, -5.91, -5.59, -5.32] /* LED·GE */, [-34.30, -28.30, -22.30, -16.42, -11.83, -8.92, -7.38, -6.62, -6.18, -5.90, -5.68] /* LED·LED */],
];
/// Bias at -100, -50, +50, +100 %: dB added to the diode side, per up x down x Drive.
pub const BIAS: [[[[f32; 4]; 11]; 3]; 3] = [
    [[[-4.97, -0.64, -0.59, -4.84], [-7.54, -1.45, -1.48, -7.52], [-5.66, -1.36, -1.40, -5.79], [-2.96, -0.79, -0.83, -3.05], [-1.14, -0.30, -0.32, -1.16], [-0.32, -0.07, -0.09, -0.34], [-0.07, -0.02, -0.02, -0.08], [-0.02, -0.01, -0.00, -0.02], [-0.01, -0.00, 0.00, -0.00], [-0.00, -0.00, 0.00, 0.00], [-0.00, -0.00, 0.00, 0.00]], [[-13.00, -11.45, 1.12, -3.15], [-16.36, -9.04, 0.72, -5.17], [-11.06, -4.72, 0.46, -3.30], [-5.09, -2.06, 0.23, -1.42], [-1.89, -0.71, 0.09, -0.44], [-0.55, -0.19, 0.03, -0.09], [-0.14, -0.05, 0.01, -0.01], [-0.04, -0.01, 0.01, 0.00], [-0.01, -0.01, 0.00, 0.00], [-0.01, -0.00, 0.00, 0.00], [-0.00, -0.00, 0.00, 0.00]], [[1.52, 0.41, -0.59, -4.84], [0.50, 0.18, -1.55, -7.58], [0.72, 0.55, -1.93, -6.42], [0.94, 0.76, -1.62, -4.20], [0.70, 0.55, -0.94, -2.17], [0.30, 0.23, -0.36, -0.84], [0.08, 0.06, -0.11, -0.26], [0.02, 0.01, -0.02, -0.06], [0.00, 0.00, -0.01, -0.01], [-0.00, 0.00, -0.00, -0.00], [-0.00, -0.00, 0.00, 0.00]]],
    [[[-3.21, 1.15, -11.31, -12.79], [-5.11, 0.80, -9.24, -16.21], [-3.19, 0.54, -4.80, -11.45], [-1.35, 0.27, -2.11, -5.23], [-0.40, 0.12, -0.72, -1.88], [-0.07, 0.04, -0.20, -0.57], [-0.01, 0.01, -0.05, -0.14], [-0.00, 0.00, -0.01, -0.04], [-0.00, 0.00, -0.00, -0.01], [-0.00, 0.00, -0.00, -0.00], [0.00, 0.00, -0.00, -0.00]], [[-10.96, -9.32, -9.27, -10.83], [-12.99, -6.31, -6.38, -12.93], [-8.10, -2.92, -3.00, -8.12], [-3.47, -1.02, -1.04, -3.58], [-1.13, -0.28, -0.30, -1.15], [-0.29, -0.07, -0.08, -0.31], [-0.07, -0.02, -0.02, -0.07], [-0.02, -0.01, -0.00, -0.02], [-0.01, -0.00, -0.00, -0.00], [-0.00, -0.00, 0.00, 0.00], [-0.00, -0.00, 0.00, 0.00]], [[3.25, 2.15, -11.32, -12.79], [2.81, 2.39, -9.33, -16.30], [3.09, 2.40, -5.41, -12.39], [2.46, 1.72, -2.77, -6.24], [1.39, 0.93, -1.29, -2.80], [0.52, 0.33, -0.46, -1.03], [0.14, 0.09, -0.14, -0.32], [0.03, 0.02, -0.03, -0.07], [0.01, 0.01, -0.01, -0.02], [0.00, 0.00, -0.00, -0.01], [-0.00, -0.00, -0.00, -0.00]]],
    [[[-4.98, -0.65, 0.52, 1.69], [-7.63, -1.54, 0.21, 0.58], [-6.33, -1.89, 0.55, 0.70], [-4.08, -1.57, 0.74, 0.89], [-2.12, -0.91, 0.52, 0.65], [-0.85, -0.36, 0.22, 0.27], [-0.25, -0.10, 0.06, 0.07], [-0.06, -0.02, 0.01, 0.02], [-0.01, -0.01, 0.00, 0.01], [-0.00, -0.00, 0.00, 0.00], [-0.00, -0.00, 0.00, 0.00]], [[-13.00, -11.45, 2.17, 3.33], [-16.49, -9.16, 2.35, 2.80], [-11.96, -5.27, 2.34, 3.01], [-5.98, -2.69, 1.69, 2.40], [-2.74, -1.27, 0.89, 1.33], [-1.05, -0.47, 0.33, 0.50], [-0.31, -0.13, 0.09, 0.13], [-0.07, -0.03, 0.02, 0.03], [-0.02, -0.01, 0.01, 0.01], [-0.01, -0.00, 0.00, 0.01], [-0.00, -0.00, 0.00, 0.00]], [[1.52, 0.40, 0.51, 1.68], [0.41, 0.09, 0.15, 0.52], [0.08, 0.02, 0.04, 0.12], [-0.32, -0.07, -0.09, -0.35], [-0.39, -0.09, -0.12, -0.44], [-0.24, -0.06, -0.06, -0.25], [-0.08, -0.02, -0.03, -0.10], [-0.02, -0.00, -0.01, -0.02], [-0.00, -0.00, -0.00, -0.00], [-0.00, -0.00, 0.00, -0.00], [-0.00, -0.00, 0.00, 0.00]]],
];
/// The up cap and the down cap at `CAPS`: dB added to the diode side (averaged over the pairs).
pub const CAP_UP: [f32; 5] = [0.00, 0.01, 0.00, -0.05, -0.20];
pub const CAP_DOWN: [f32; 5] = [0.00, 0.01, 0.00, -0.05, -0.21];
/// Harmonics side alone (Blend 100), dB RMS, at harmonics drive 0, 2 .. 24 dB.
pub const HARM: [f32; 13] = [-32.78, -32.53, -32.42, -30.13, -24.52, -19.95, -17.21, -15.16, -12.88, -11.30, -10.08, -9.18, -8.42];
/// How alike the two sides are (-1..1), per up x down x Drive, from a Blend 50 measurement at the
/// default harmonics drive (12 dB).
pub const ALIKE: [[[f32; 11]; 3]; 3] = [
    [[0.54, 0.53, 0.42, 0.29, 0.22, 0.19, 0.17, 0.16, 0.16, 0.15, 0.15], [0.51, 0.47, 0.38, 0.28, 0.22, 0.19, 0.18, 0.17, 0.16, 0.16, 0.16], [0.54, 0.54, 0.48, 0.43, 0.32, 0.21, 0.18, 0.16, 0.15, 0.14, 0.14]],
    [[0.50, 0.47, 0.38, 0.27, 0.22, 0.19, 0.18, 0.17, 0.16, 0.16, 0.16], [0.45, 0.37, 0.30, 0.26, 0.23, 0.21, 0.19, 0.19, 0.18, 0.17, 0.17], [0.50, 0.47, 0.46, 0.45, 0.33, 0.22, 0.18, 0.16, 0.15, 0.14, 0.14]],
    [[0.54, 0.54, 0.49, 0.44, 0.32, 0.22, 0.18, 0.16, 0.15, 0.14, 0.14], [0.51, 0.48, 0.47, 0.46, 0.34, 0.22, 0.18, 0.16, 0.15, 0.15, 0.14], [0.54, 0.54, 0.54, 0.54, 0.37, 0.23, 0.18, 0.16, 0.15, 0.14, 0.14]],
];

/// What harmonics drive (0, 2 .. 24 dB) adds to `ALIKE` (averaged over the pairs at Drive 18). At
/// low drive the harmonics side is mostly the input upside down (T3 is about -3u), so it cancels.
pub const ALIKE_H: [f32; 13] = [-1.14, -1.11, -1.08, -0.88, -0.49, -0.16, 0.00, 0.14, 0.29, 0.38, 0.45, 0.48, 0.50];

/// How many diodes the tables above know; the odd ones (hot, open, snap) have `autogain_odd`'s.
const PLAIN: usize = 3;

fn diode_row(up: usize, down: usize) -> &'static [f32; 11] {
    if up < PLAIN && down < PLAIN { &DIODE[up][down] } else { &odd::DIODE[up][down] }
}

fn bias_row(up: usize, down: usize) -> &'static [[f32; 4]; 11] {
    if up < PLAIN && down < PLAIN { &BIAS[up][down] } else { &odd::BIAS[up][down] }
}

fn alike_row(up: usize, down: usize) -> &'static [f32; 11] {
    if up < PLAIN && down < PLAIN { &ALIKE[up][down] } else { &odd::ALIKE[up][down] }
}

fn alike_h_row(up: usize, down: usize) -> &'static [f32; 13] {
    if up < PLAIN && down < PLAIN { &ALIKE_H } else { &odd::ALIKE_H[up][down] }
}

fn cap_up_row(up: usize) -> &'static [f32; 5] {
    if up < PLAIN { &CAP_UP } else { &odd::CAP_UP[up - PLAIN] }
}

fn cap_down_row(down: usize) -> &'static [f32; 5] {
    if down < PLAIN { &CAP_DOWN } else { &odd::CAP_DOWN[down - PLAIN] }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn cap_db(table: &[f32; 5], nf: f32) -> f32 {
    let c = nf.clamp(CAPS[0], CAPS[4]);
    let i = (0..4).rev().find(|&i| c >= CAPS[i]).unwrap_or(0);
    let t = (c / CAPS[i]).ln() / (CAPS[i + 1] / CAPS[i]).ln();
    lerp(table[i], table[i + 1], t)
}

fn bias_db(table: &[[f32; 4]; 11], d: f32, bias_pct: f32) -> f32 {
    let di = (d.floor() as usize).min(9);
    let at = |i: usize, j: usize| match j {
        0 => table[i][0],
        1 => table[i][1],
        2 => 0.,
        3 => table[i][2],
        _ => table[i][3],
    };
    let p = ((bias_pct + 100.) / 50.).clamp(0., 4.);
    let pi = (p.floor() as usize).min(3);
    let row = |i: usize| lerp(at(i, pi), at(i, pi + 1), p - pi as f32);
    lerp(row(di), row(di + 1), d - di as f32)
}

/// The two sides' levels (dB) and how alike they are, for the knobs as they show.
#[allow(clippy::too_many_arguments)]
fn sides(up: usize, down: usize, drive_db: f32, up_cap: f32, down_cap: f32, bias_pct: f32, h_drive_db: f32) -> (f32, f32, f32) {
    let (up, down) = (up.min(5), down.min(5));
    let d = (drive_db / DRIVE_STEP).clamp(0., 10.);
    let di = (d.floor() as usize).min(9);
    let by_drive = |t: &[f32; 11]| lerp(t[di], t[di + 1], d - di as f32);
    let diode = by_drive(diode_row(up, down)) + bias_db(bias_row(up, down), d, bias_pct) + cap_db(cap_up_row(up), up_cap) + cap_db(cap_down_row(down), down_cap);
    let h = (h_drive_db / 2.).clamp(0., 12.);
    let hi = (h.floor() as usize).min(11);
    let harm = lerp(HARM[hi], HARM[hi + 1], h - hi as f32);
    let alike = by_drive(alike_row(up, down)) + lerp(alike_h_row(up, down)[hi], alike_h_row(up, down)[hi + 1], h - hi as f32);
    (diode, harm, alike.clamp(-1., 1.))
}

/// The level (dB) Blend makes of two sides at `diode` and `harm` dB that are `alike`.
fn blended(diode: f32, harm: f32, alike: f32, blend: f32) -> f32 {
    let a = (1. - blend) * 10f32.powf(diode / 20.);
    let c = blend * 10f32.powf(harm / 20.);
    let p = (a * a + c * c + 2. * alike * a * c).max(1e-12);
    10. * p.log10()
}

/// How much louder than it should be the sound may get before `over` turns it down (dB).
const SLACK: f32 = 1.5;

/// The tables above know the harmonic sliders only as they start (80, 70, 60, 45, 35 %). Set
/// otherwise, at a low harmonics drive and a high Blend, the sound came out up to 20 dB too loud.
/// This works the level out again with the sliders as they are (`levels`, 0..1) and gives how far
/// `gain` (dB) would then overshoot. Only that is taken off: a sound that was fine keeps its level.
fn over(gain: f32, diode: f32, drive_db: f32, h_drive_db: f32, blend: f32, levels: &[f32; 5]) -> f32 {
    let spot = |v: f32, most: usize| {
        let i = (v.floor() as usize).min(most - 1);
        (i, (v - i as f32).clamp(0., 1.))
    };
    let (di, dt) = spot((drive_db / DRIVE_STEP).max(0.), 10);
    let (hi, ht) = spot((h_drive_db / 2.).max(0.), 12);
    // As `diode::harmonics` mixes them: half of the tone itself, then the five, over their sum.
    let l = [0.5, levels[0], levels[1], levels[2], levels[3], levels[4]];
    let sum: f32 = l.iter().sum();
    let (mut harm, mut shared, mut n) = (0., 0., 0);
    for i in 0..6 {
        for j in i..6 {
            harm += l[i] * l[j] * if i == j { 1. } else { 2. } * lerp(POWER[hi][n], POWER[hi + 1][n], ht);
            n += 1;
        }
        let at = |d: usize| lerp(SHARED[d][hi][i], SHARED[d][hi + 1][i], ht);
        shared += l[i] * lerp(at(di), at(di + 1), dt);
    }
    let a = (1. - blend) * 10f32.powf(diode / 20.);
    let p = a * a + blend * blend * harm / (sum * sum) + 2. * a * blend * shared / sum;
    (10. * p.max(1e-12).log10() + gain - REF - SLACK).max(0.)
}

/// The auto-gain in dB for the knobs as they show (`up`/`down`: 0 silicon, 1 germanium, 2 LED, 3 hot, 4 open, 5 snap).
#[allow(clippy::too_many_arguments)]
pub fn auto_db(up: usize, down: usize, drive_db: f32, blend_pct: f32, up_cap: f32, down_cap: f32, bias_pct: f32, h_drive_db: f32, levels: &[f32; 5]) -> f32 {
    let (diode, harm, alike) = sides(up, down, drive_db, up_cap, down_cap, bias_pct, h_drive_db);
    let blend = (blend_pct / 100.).clamp(0., 1.);
    let gain = (REF - blended(diode, harm, alike, blend)).clamp(-24., 24.);
    gain - over(gain, diode, drive_db, h_drive_db, blend, levels)
}

/// The same, as a gain.
#[allow(clippy::too_many_arguments)]
pub fn auto_gain(up: usize, down: usize, drive_db: f32, blend_pct: f32, up_cap: f32, down_cap: f32, bias_pct: f32, h_drive_db: f32, levels: &[f32; 5]) -> f32 {
    10f32.powf(auto_db(up, down, drive_db, blend_pct, up_cap, down_cap, bias_pct, h_drive_db, levels) / 20.)
}

/// Drums and a chord at 48 kHz (`len` samples): what levels are measured on (MULTI's clip).
pub fn drums_and_chord(len: usize) -> Vec<f32> {
    let mut seed = 1u64;
    (0..len)
        .map(|n| {
            let tt = n as f32 / 48_000.;
            let b = (tt / 0.25) as u64;
            let u = tt % 0.25;
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let h = (seed >> 40) as f32 / (1u64 << 24) as f32 * 2. - 1.;
            let kick = if b % 4 == 0 { (std::f32::consts::TAU * (50. * u + 2.7 * (1. - (-u / 0.03).exp()))).sin() * (-u / 0.18).exp() } else { 0. };
            let snare = if b % 4 == 2 { h * (-u * 11.).exp() * 0.45 } else { 0. };
            let chord: f32 = [220., 277.2, 329.6].iter().map(|f| 0.07 * (std::f32::consts::TAU * f * tt).sin()).sum();
            0.6 * (0.7 * kick + snare) + chord
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use crate::DiodeParam;

    /// Knobs as they show: up, down, drive dB, blend %, up cap, down cap, bias %, h drive dB.
    #[derive(Clone, Copy)]
    struct K(usize, usize, f32, f32, f32, f32, f32, f32);
    const DEF: K = K(1, 2, 18., 35., 22., 22., 0., 12.);
    /// The harmonic sliders as they start.
    const STARTS: [f32; 5] = [0.8, 0.7, 0.6, 0.45, 0.35];

    /// Output level (dB RMS), with the auto-gain (`auto`) or without.
    fn level_with(x: &[f32], k: K, auto: bool) -> f32 {
        let c = crate::controls(DiodeParam::from_index(k.0), DiodeParam::from_index(k.1), k.2, k.4, k.5, k.6, [80., 70., 60., 45., 35.], k.7, k.3, 8_200., 100., 1.);
        // Past 36 dB is BOOST's, so solved its way.
        let c = crate::engine::Controls { hot: k.2 > 36., ..c };
        let mut e = Engine::new(48_000.);
        if auto {
            e.trim = auto_gain(k.0, k.1, k.2, k.3, k.4, k.5, k.6, k.7, &STARTS);
        }
        e.prepare(&c);
        let mut s = 0f64;
        for &v in x {
            let y = e.process([v, 0.], 1, &c)[0];
            s += (y * y) as f64;
        }
        10. * (s / x.len() as f64).log10() as f32
    }

    fn level(x: &[f32], k: K) -> f32 {
        level_with(x, k, true)
    }

    #[test]
    fn default_knobs_get_no_gain() {
        let K(u, d, dr, b, uc, dc, bi, h) = DEF;
        assert!(auto_db(u, d, dr, b, uc, dc, bi, h, &STARTS).abs() < 0.6);
    }

    #[test]
    fn every_setting_stays_near_the_default_level() {
        let x = drums_and_chord(48_000);
        let reference = level(&x, DEF);
        for up in 0..3 {
            for down in 0..3 {
                for drive in [0., 9., 21., 33., 45., 57.] {
                    for blend in [0., 40., 100.] {
                        let e = level(&x, K(up, down, drive, blend, 22., 22., 0., 12.)) - reference;
                        assert!(e.abs() < 2., "up {up} down {down} drive {drive} blend {blend}: {e:+.1} dB");
                    }
                }
            }
        }
    }

    /// `f` for every item, on all cores, in order.
    fn each<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let n = std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(2).max(1));
        let mut out: Vec<(usize, R)> = std::thread::scope(|s| {
            let work: Vec<_> = (0..n)
                .map(|_| {
                    s.spawn(|| {
                        let mut mine = Vec::new();
                        loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some(item) = items.get(i) else { return mine };
                            mine.push((i, f(item)));
                        }
                    })
                })
                .collect();
            work.into_iter().flat_map(|w| w.join().unwrap()).collect()
        });
        out.sort_by_key(|x| x.0);
        out.into_iter().map(|x| x.1).collect()
    }

    /// Every up x down with an odd diode in it.
    fn odd_pairs() -> Vec<(usize, usize)> {
        (0..36).map(|i| (i / 6, i % 6)).filter(|&(u, d)| u >= PLAIN || d >= PLAIN).collect()
    }

    /// Hot chokes on a loud input and not on a quiet one, so no fixed gain is right for both: its
    /// tables are set for the middle of these, against germanium at the same knobs.
    const INPUTS: [f32; 3] = [1., 0.5, 0.25];
    const HOT: usize = 3;

    fn at_inputs(x: &[f32]) -> [Vec<f32>; 3] {
        INPUTS.map(|g| x.iter().map(|v| v * g).collect())
    }

    /// How far a setting is from where its level should be (dB).
    fn off(xs: &[Vec<f32>; 3], reference: f32, k: K) -> f32 {
        if k.0 == HOT || k.1 == HOT {
            let ge = K(1, 1, k.2, k.3, k.4, k.5, 0., k.7);
            xs.iter().map(|x| level(x, k) - level(x, ge)).sum::<f32>() / 3.
        } else {
            level(&xs[0], k) - reference
        }
    }

    #[test]
    fn the_odd_diodes_stay_near_the_default_level() {
        let xs = at_inputs(&drums_and_chord(48_000));
        let reference = level(&xs[0], DEF);
        let mut all = Vec::new();
        for (up, down) in odd_pairs() {
            for drive in [0., 9., 21., 33., 45., 57.] {
                for blend in [0., 40., 100.] {
                    all.push(K(up, down, drive, blend, 22., 22., 0., 12.));
                }
            }
        }
        for (K(up, down, drive, blend, ..), e) in all.iter().zip(each(&all, |&k| off(&xs, reference, k))) {
            // Quiet harmonics sink faster than the diodes, so with Hot a blend strays more over the inputs
            // (silicon, germanium and LED do too, measured this way).
            let limit = if (*up == HOT || *down == HOT) && *blend > 0. { 4. } else { 2. };
            assert!(e.abs() < limit, "up {up} down {down} drive {drive} blend {blend}: {e:+.1} dB");
        }
    }

    /// `n` presses of the Random button (the ranges of `editor::random`): how far each is from the
    /// default sound's level (dB) with the auto-gain, and what `over` took off.
    fn random_presses(n: usize, boost: bool, input: f32) -> Vec<(K, [f32; 5], f32, f32)> {
        let x: Vec<f32> = drums_and_chord(48_000).iter().map(|v| v * input).collect();
        let mut seed = 99u32;
        let mut r = |a: f32, b: f32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            a + (b - a) * ((seed >> 8) as f32 / 16_777_216.)
        };
        let all: Vec<(K, [f32; 5])> = (0..n)
            .map(|_| {
                let (up, down) = (r(0., 5.999) as usize, r(0., 5.999) as usize);
                let bias = if r(0., 1.) < 0.4 { r(-50., 50.) } else { 0. };
                let levels = [0; 5].map(|_| if r(0., 1.) < 0.7 { r(0.1, 0.9) } else { 0. });
                let blend = if r(0., 1.) < 0.3 { 0. } else { r(10., 90.) };
                (K(up, down, crate::boosted(r(6., 32.), boost), blend, r(6., 80.), r(6., 80.), bias, r(4., 20.)), levels)
            })
            .collect();
        let play = |k: K, levels: [f32; 5], gain: f32| {
            let c = crate::controls(DiodeParam::from_index(k.0), DiodeParam::from_index(k.1), k.2, k.4, k.5, k.6, levels.map(|l| l * 100.), k.7, k.3, 8_200., 100., 1.);
            let mut e = Engine::new(48_000.);
            e.trim = 10f32.powf(gain / 20.);
            e.prepare(&crate::engine::Controls { hot: boost, ..c });
            let s: f64 = x.iter().map(|&v| (e.process([v, 0.], 1, &c)[0] as f64).powi(2)).sum();
            10. * (s / x.len() as f64).log10() as f32
        };
        let K(u, d, dr, b, uc, dc, bi, h) = DEF;
        let reference = play(DEF, STARTS, auto_db(u, d, dr, b, uc, dc, bi, h, &STARTS));
        each(&all, |&(k, levels)| {
            let K(u, d, dr, b, uc, dc, bi, h) = k;
            let gain = auto_db(u, d, dr, b, uc, dc, bi, h, &levels);
            let (diode, harm, alike) = sides(u, d, dr, uc, dc, bi, h);
            let before = (REF - blended(diode, harm, alike, b / 100.)).clamp(-24., 24.);
            (k, levels, play(k, levels, gain) - reference, before - gain)
        })
    }

    #[test]
    fn random_is_never_far_too_loud() {
        for (k, levels, off, _) in random_presses(300, false, 1.) {
            assert!(off < 6., "{off:+.1} dB: {}/{} drive {} blend {} h {} levels {levels:?}", k.0, k.1, k.2, k.3, k.7);
        }
    }

    /// cargo test --release --lib random_spread -- --ignored --nocapture
    #[test]
    #[ignore]
    fn random_spread() {
        for (boost, input) in [(false, 1.), (false, 0.4), (true, 1.)] {
            let v = random_presses(1200, boost, input);
            let line = |name: &str, f: &dyn Fn(&(K, [f32; 5], f32, f32)) -> f32| {
                let mut l: Vec<f32> = v.iter().map(f).collect();
                l.sort_by(f32::total_cmp);
                println!("  {name:7} quietest {:+5.1}  5% {:+5.1}  half {:+5.1}  95% {:+5.1}  loudest {:+5.1} dB, over +6 dB: {}", l[0], l[60], l[600], l[1140], l[1199], l.iter().filter(|x| **x > 6.).count());
            };
            println!("BOOST {boost}, input x{input}");
            line("before", &|r| r.2 + r.3);
            line("now", &|r| r.2);
            println!("  turned down: {} of 1200; of the ones under +3 dB before: {}, by at most {:.1} dB", v.iter().filter(|r| r.3 > 0.05).count(), v.iter().filter(|r| r.3 > 0.05 && r.2 + r.3 < 3.).count(), v.iter().filter(|r| r.2 + r.3 < 3.).fold(0f32, |a, r| a.max(r.3)));
            let mut w: Vec<_> = v.iter().collect();
            w.sort_by(|a, b| b.2.total_cmp(&a.2));
            for (k, l, off, less) in w.iter().take(3) {
                println!("  {off:+.1} (was {:+.1}): {}/{} drive {:.0} blend {:.0} caps {:.0} {:.0} bias {:.0} h {:.0} levels {l:.1?}", off + less, k.0, k.1, k.2, k.3, k.4, k.5, k.6, k.7);
            }
        }
        for q in crate::presets::FACTORY {
            let (diode, harm, alike) = sides(q.up, q.down, crate::boosted(q.drive, q.boost), q.up_cap, q.down_cap, q.bias, q.h_drive);
            let before = (REF - blended(diode, harm, alike, q.blend / 100.)).clamp(-24., 24.);
            println!("  {:16} turned down {:.2} dB", q.name, before - 20. * crate::presets::trim(q).log10());
        }
    }

    /// Writes src/autogain_sliders.rs: cargo test --release --lib slider_table -- --ignored
    #[test]
    #[ignore]
    fn slider_table() {
        use crate::dsp::{Biquad, Kind};
        let x = drums_and_chord(72_000);
        // Each harmonic by itself (and the tone), with the engine's DC block and Tone, late as it is.
        let part = |k: usize, h_db: f32| -> Vec<f32> {
            let mut tone = Biquad::flat();
            tone.set(Kind::Lp, 48_000., 8_200., 0.707, 0.);
            let (g, r, mut px, mut py) = (10f32.powf(h_db / 20.), 1. - std::f32::consts::TAU * 10. / 48_000., 0., 0.);
            let late = std::iter::repeat_n(0., crate::diode::LATENCY).chain(x.iter().copied()).take(x.len());
            late.map(|v| {
                let u = ((1.3 * v * g).tanh() / 1.3f32.tanh()).clamp(-1., 1.);
                let y = 0.5 * crate::diode::cheby(k, u);
                py = y - px + r * py;
                px = y;
                tone.run(py)
            })
            .collect()
        };
        let dot = |a: &[f32], b: &[f32]| (a.iter().zip(b).map(|(a, b)| (a * b) as f64).sum::<f64>() / a.len() as f64) as f32;
        let parts: Vec<Vec<Vec<f32>>> = (0..13).map(|h| [1, 3, 5, 7, 9, 11].iter().map(|&k| part(k, h as f32 * 2.)).collect()).collect();
        let power: Vec<Vec<f32>> = parts.iter().map(|p| (0..6).flat_map(|i| (i..6).map(move |j| (i, j))).map(|(i, j)| dot(&p[i], &p[j])).collect()).collect();
        // What each has in common with the diode side at a level of 1, averaged over the pairs.
        let pairs: Vec<(usize, usize)> = (0..36).map(|i| (i / 6, i % 6)).collect();
        let shared: Vec<Vec<Vec<f32>>> = (0..11)
            .map(|di| {
                let all = each(&pairs, |&(u, d)| {
                    let drive = di as f32 * DRIVE_STEP;
                    let c = crate::controls(DiodeParam::from_index(u), DiodeParam::from_index(d), drive, 22., 22., 0., [0.; 5], 12., 0., 8_200., 100., 1.);
                    let c = crate::engine::Controls { hot: drive > 36., ..c };
                    let mut e = Engine::new(48_000.);
                    e.prepare(&c);
                    let y: Vec<f32> = x.iter().map(|&v| e.process([v, 0.], 1, &c)[0]).collect();
                    let level = dot(&y, &y).sqrt();
                    parts.iter().map(|p| p.iter().map(|b| dot(&y, b) / level).collect::<Vec<f32>>()).collect::<Vec<_>>()
                });
                (0..13).map(|h| (0..6).map(|k| all.iter().map(|a| a[h][k]).sum::<f32>() / 36.).collect()).collect()
            })
            .collect();
        let list = |v: &[f32]| format!("[{}]", v.iter().map(|v| format!("{v:.5}")).collect::<Vec<_>>().join(", "));
        let mut s = String::from("//! What `autogain::over` needs to know about the harmonic sliders. Measured and written by\n//!   cargo test --release --lib slider_table -- --ignored\n\n");
        s += &format!("/// Per harmonics drive (0, 2 .. 24 dB): the power of each two of the tone, 3rd, 5th, 7th, 9th and 11th together.\npub const POWER: [[f32; 21]; 13] = [\n{}];\n", power.iter().map(|p| format!("    {},\n", list(p))).collect::<String>());
        s += &format!("/// Per Drive (0, 6 .. 60 dB) and harmonics drive: what each has in common with the diode side.\npub const SHARED: [[[f32; 6]; 13]; 11] = [\n{}];\n", shared.iter().map(|d| format!("    [\n{}    ],\n", d.iter().map(|h| format!("        {},\n", list(h))).collect::<String>())).collect::<String>());
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/src/autogain_sliders.rs"), s).unwrap();
    }

    /// Writes src/autogain_odd.rs: cargo test --release --lib odd_table -- --ignored --nocapture
    #[test]
    #[ignore]
    fn odd_table() {
        let x = drums_and_chord(72_000);
        let xs = at_inputs(&x);
        // The level; with Hot, germanium's plus what Hot adds over the inputs (see INPUTS).
        let raw = |k: K| {
            if k.0 != HOT && k.1 != HOT {
                return level_with(&x, k, false);
            }
            let ge = K(1, 1, k.2, k.3, 22., 22., 0., k.7);
            let ge = xs.each_ref().map(|x| level_with(x, ge, false));
            ge[0] + xs.iter().zip(ge).map(|(x, ge)| level_with(x, k, false) - ge).sum::<f32>() / 3.
        };
        let drive = |di: usize| di as f32 * DRIVE_STEP;
        let pairs = odd_pairs();
        let harm = HARM[6];
        // How alike the two sides are, from their levels and their sum's (dB).
        let rho = |l50: f32, a: f32, c: f32| {
            let (a, c) = (0.5 * 10f32.powf(a / 20.), 0.5 * 10f32.powf(c / 20.));
            (10f32.powf(l50 / 10.) - a * a - c * c) / (2. * a * c)
        };
        // Per pair: the diode side, how alike, bias, how alike by harmonics drive.
        let rows = each(&pairs, |&(u, d)| {
            let diode: Vec<f32> = (0..11).map(|di| raw(K(u, d, drive(di), 0., 22., 22., 0., 12.))).collect();
            let alike: Vec<f32> = (0..11)
                .map(|di| rho(raw(K(u, d, drive(di), 50., 22., 22., 0., 12.)), diode[di], harm).clamp(-1., 1.))
                .collect();
            // Between Drive 18 and 30, where the odd ones are at work.
            let by_h: Vec<f32> = (0..13).map(|i| (3..6).map(|di| rho(raw(K(u, d, drive(di), 50., 22., 22., 0., i as f32 * 2.)), diode[di], HARM[i])).sum::<f32>() / 3.).collect();
            let by_h: Vec<f32> = by_h.iter().map(|v| v - by_h[6]).collect();
            let bias: Vec<[f32; 4]> = (0..11).map(|di| [-100f32, -50., 50., 100.].map(|b| raw(K(u, d, drive(di), 0., 22., 22., b, 12.)) - diode[di])).collect();
            (diode, alike, bias, by_h)
        });
        let of = |u: usize, d: usize| pairs.iter().position(|&p| p == (u, d)).map(|i| &rows[i]);
        let list = |v: &[f32]| format!("[{}]", v.iter().map(|v| format!("{v:.2}")).collect::<Vec<_>>().join(", "));
        let table = |cell: &dyn Fn(usize, usize) -> String| (0..6).map(|u| format!("    [{}],\n", (0..6).map(|d| cell(u, d)).collect::<Vec<_>>().join(", "))).collect::<String>();
        let mut s = String::from("//! `autogain`'s tables for pairs with an odd diode (3 hot, 4 open, 5 snap). Measured and written by\n//!   cargo test --release --lib odd_table -- --ignored --nocapture\n//! NONE: a pair of the first three, which `autogain` has itself.\n\nconst NONE: [f32; 11] = [0.; 11];\nconst NO_BIAS: [[f32; 4]; 11] = [[0.; 4]; 11];\nconst NO_H: [f32; 13] = [0.; 13];\n\n");
        s += &format!("pub const DIODE: [[[f32; 11]; 6]; 6] = [\n{}];\n", table(&|u, d| of(u, d).map_or("NONE".into(), |r| list(&r.0))));
        s += &format!("pub const ALIKE: [[[f32; 11]; 6]; 6] = [\n{}];\n", table(&|u, d| of(u, d).map_or("NONE".into(), |r| list(&r.1))));
        s += &format!("pub const BIAS: [[[[f32; 4]; 11]; 6]; 6] = [\n{}];\n", table(&|u, d| of(u, d).map_or("NO_BIAS".into(), |r| format!("[{}]", r.2.iter().map(|b| list(b)).collect::<Vec<_>>().join(", ")))));
        s += &format!("pub const ALIKE_H: [[[f32; 13]; 6]; 6] = [\n{}];\n", table(&|u, d| of(u, d).map_or("NO_H".into(), |r| list(&r.3))));
        for up in [true, false] {
            let caps: Vec<(usize, f32)> = (3..6).flat_map(|k| CAPS.map(|c| (k, c))).collect();
            // Averaged over the other side's diodes.
            let v = each(&caps, |&(k, c)| {
                (0..6).map(|o| if up { raw(K(k, o, 18., 0., c, 22., 0., 12.)) - of(k, o).unwrap().0[3] } else { raw(K(o, k, 18., 0., 22., c, 0., 12.)) - of(o, k).unwrap().0[3] }).sum::<f32>() / 6.
            });
            s += &format!("/// {} Cap at `CAPS`, for hot, open and snap there.\npub const CAP_{}: [[f32; 5]; 3] = [{}];\n", if up { "Up's" } else { "Down's" }, if up { "UP" } else { "DOWN" }, v.chunks(5).map(list).collect::<Vec<_>>().join(", "));
        }
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/src/autogain_odd.rs"), s).unwrap();
    }

    /// How far the level strays over a spread of settings in between (after `odd_table`).
    #[test]
    #[ignore]
    fn odd_spread() {
        let xs = at_inputs(&drums_and_chord(48_000));
        let reference = level(&xs[0], DEF);
        let mut all = Vec::new();
        for (up, down) in odd_pairs() {
            for drive in [3., 15., 27., 33., 39., 45., 57.] {
                for blend in [0., 25., 75., 100.] {
                    for (cap, bias, h) in [(22., 0., 12.), (5., 60., 6.), (100., -35., 20.)] {
                        all.push(K(up, down, drive, blend, cap, cap, bias, h));
                    }
                }
            }
        }
        let mut old: Vec<f32> = each(&all.iter().filter(|k| k.0 == HOT && k.1 >= PLAIN).copied().collect::<Vec<_>>(), |&k| {
            let k = K(k.1 - PLAIN, 2, k.2, k.3, k.4, k.5, k.6, k.7);
            xs.iter().map(|x| level(x, k) - level(x, K(1, 1, k.2, k.3, k.4, k.5, 0., k.7))).sum::<f32>().abs() / 3.
        });
        old.sort_by(f32::total_cmp);
        println!("// silicon, germanium, LED against LED by Hot's yardstick: median {:.1} dB, worst {:.1} dB", old[old.len() / 2], old[old.len() - 1]);
        let e = each(&all, |&k| off(&xs, reference, k));
        for (K(u, d, dr, b, c, _, bi, h), e) in all.iter().zip(&e).filter(|x| x.1.abs() > 2.5) {
            println!("OFF {e:+5.1} dB  {u}/{d} drive {dr} blend {b} cap {c} bias {bi} h {h}");
        }
        println!("// {} settings: mean {:.2} dB off, worst {:.1} dB", e.len(), e.iter().map(|e| e.abs()).sum::<f32>() / e.len() as f32, e.iter().fold(0f32, |a, e| a.max(e.abs())));
    }

    #[test]
    #[ignore]
    fn autogain_table() {
        let x = drums_and_chord(72_000);
        let raw = |k: K| level_with(&x, k, false);
        let f = |v: f32| format!("{:.2}", v);
        let names = ["SI", "GE", "LED"];
        let avg_pairs = |g: &dyn Fn(usize, usize) -> f32| (0..9).map(|i| g(i / 3, i % 3)).sum::<f32>() / 9.;
        println!("pub const REF: f32 = {};", f(raw(DEF)));
        let mut diode = [[[0f32; 11]; 3]; 3];
        println!("pub const DIODE: [[[f32; 11]; 3]; 3] = [");
        for up in 0..3 {
            let rows: Vec<String> = (0..3)
                .map(|down| {
                    for di in 0..11 {
                        diode[up][down][di] = raw(K(up, down, di as f32 * DRIVE_STEP, 0., 22., 22., 0., 12.));
                    }
                    format!("[{}] /* {}·{} */", diode[up][down].map(f).join(", "), names[up], names[down])
                })
                .collect();
            println!("    [{}],", rows.join(", "));
        }
        println!("];");
        let harm: Vec<f32> = (0..13).map(|i| raw(K(1, 2, 18., 100., 22., 22., 0., i as f32 * 2.))).collect();
        println!("pub const HARM: [f32; 13] = [{}];", harm.iter().map(|&v| f(v)).collect::<Vec<_>>().join(", "));
        println!("pub const ALIKE: [[[f32; 11]; 3]; 3] = [");
        for up in 0..3 {
            let rows: Vec<String> = (0..3)
                .map(|down| {
                    let v: Vec<String> = (0..11)
                        .map(|di| {
                            let l50 = raw(K(up, down, di as f32 * DRIVE_STEP, 50., 22., 22., 0., 12.));
                            let a = 0.5 * 10f32.powf(diode[up][down][di] / 20.);
                            let c = 0.5 * 10f32.powf(harm[6] / 20.);
                            f(((10f32.powf(l50 / 10.) - a * a - c * c) / (2. * a * c)).clamp(-1., 1.))
                        })
                        .collect();
                    format!("[{}]", v.join(", "))
                })
                .collect();
            println!("    [{}],", rows.join(", "));
        }
        println!("];");
        // ALIKE_H: rho at each harmonics drive, minus rho at 12 dB, averaged over the pairs (Drive 18).
        let rho = |u: usize, d: usize, hd: f32, hl: f32| {
            let l50 = raw(K(u, d, 18., 50., 22., 22., 0., hd));
            let a = 0.5 * 10f32.powf(diode[u][d][3] / 20.);
            let c = 0.5 * 10f32.powf(hl / 20.);
            (10f32.powf(l50 / 10.) - a * a - c * c) / (2. * a * c)
        };
        let base = avg_pairs(&|u, d| rho(u, d, 12., harm[6]));
        let ah: Vec<String> = (0..13).map(|i| f(avg_pairs(&|u, d| rho(u, d, i as f32 * 2., harm[i])) - base)).collect();
        println!("pub const ALIKE_H: [f32; 13] = [{}];", ah.join(", "));
        println!("pub const BIAS: [[[[f32; 4]; 11]; 3]; 3] = [");
        for up in 0..3 {
            let rows: Vec<String> = (0..3)
                .map(|down| {
                    let v: Vec<String> = (0..11)
                        .map(|di| {
                            let drive = di as f32 * DRIVE_STEP;
                            let v: Vec<String> = [-100f32, -50., 50., 100.].iter().map(|&b| f(raw(K(up, down, drive, 0., 22., 22., b, 12.)) - diode[up][down][di])).collect();
                            format!("[{}]", v.join(", "))
                        })
                        .collect();
                    format!("[{}]", v.join(", "))
                })
                .collect();
            println!("    [{}],", rows.join(", "));
        }
        println!("];");
        let avg = |g: &dyn Fn(usize, usize) -> f32| (0..9).map(|i| g(i / 3, i % 3)).sum::<f32>() / 9.;
        let cu: Vec<String> = CAPS.iter().map(|&c| f(avg(&|u, d| raw(K(u, d, 18., 0., c, 22., 0., 12.)) - diode[u][d][3]))).collect();
        println!("pub const CAP_UP: [f32; 5] = [{}];", cu.join(", "));
        let cd: Vec<String> = CAPS.iter().map(|&c| f(avg(&|u, d| raw(K(u, d, 18., 0., 22., c, 0., 12.)) - diode[u][d][3]))).collect();
        println!("pub const CAP_DOWN: [f32; 5] = [{}];", cd.join(", "));
        let reference = level(&x, DEF);
        // How far the level strays over a spread of settings in between, with the tables as they are.
        let (mut worst, mut n, mut sum) = (0f32, 0, 0f32);
        for up in 0..3 {
            for down in 0..3 {
                for drive in [3., 15., 27., 33., 39., 45., 57.] {
                    for blend in [0., 25., 75., 100.] {
                        for (cap, bias, h) in [(22., 0., 12.), (5., 60., 6.), (100., -35., 20.)] {
                            let e = level(&x, K(up, down, drive, blend, cap, cap, bias, h)) - reference;
                            worst = worst.max(e.abs());
                            sum += e.abs();
                            n += 1;
                            if e.abs() > 2.5 {
                                println!("OFF {e:+5.1} dB  {}·{} drive {drive} blend {blend} cap {cap} bias {bias} h {h}", names[up], names[down]);
                            }
                        }
                    }
                }
            }
        }
        println!("// {n} settings: mean {:.2} dB off, worst {:.1} dB", sum / n as f32, worst);
    }

}
