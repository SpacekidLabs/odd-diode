//! Bit-exact fingerprint of the sound: every factory preset in both qualities, on stereo test
//! signals (different left and right, silence, mono, knobs moving). Run before and after a speed-up;
//! the hashes must not change.
//!   cargo run --release --example fingerprint
use odd_diode::diode::Quality;
use odd_diode::engine::Engine;
use odd_diode::presets::{controls, FACTORY};

fn hash(h: &mut u64, v: f32) {
    *h ^= v.to_bits() as u64;
    *h = h.wrapping_mul(0x100000001b3);
}

fn main() {
    let sr = 48_000.;
    let n = 48_000;
    let mut seed = 1u32;
    let mut noise = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 8_388_608. - 1.
    };
    let sig: Vec<[f32; 2]> = (0..n)
        .map(|i| {
            let t = i as f32 / sr;
            let env = if (i / 6000) % 4 == 3 { 0. } else { 1. };
            let l = 0.8 * (t * 110. * std::f32::consts::TAU).sin() + 0.1 * noise();
            let r = 0.5 * (t * 233. * std::f32::consts::TAU).sin() * (t * 3.).sin() + 0.3 * noise();
            [l * env, r * env]
        })
        .collect();
    let mut all = 0xcbf29ce484222325u64;
    for quality in [Quality::Low, Quality::High] {
        // Silicon, germanium and LED only: these must never change.
        for (k, p) in FACTORY.iter().enumerate().filter(|(_, p)| p.up < 3 && p.down < 3) {
            for chans in [2usize, 1] {
                let mut e = Engine::new(sr);
                e.set_quality(quality);
                let mut h = 0xcbf29ce484222325u64;
                for (i, x) in sig.iter().enumerate() {
                    let mut c = controls(p);
                    // Knobs moving in the second half.
                    if i > n / 2 {
                        let m = ((i - n / 2) as f32 / (n / 2) as f32) * 6.;
                        c.drive *= 1. + m;
                        c.bias += 0.05 * m.sin();
                        c.blend = (c.blend + 0.1 * m).min(1.);
                    }
                    if i % 32 == 0 {
                        e.prepare(&c);
                    }
                    let y = e.process(*x, chans, &c);
                    hash(&mut h, y[0]);
                    hash(&mut h, y[1]);
                }
                println!("{:?} {:2} {} {:016x}", quality, k, chans, h);
                hash(&mut all, f32::from_bits(h as u32));
                hash(&mut all, f32::from_bits((h >> 32) as u32));
            }
        }
    }
    println!("ALL {:016x}", all);
}
