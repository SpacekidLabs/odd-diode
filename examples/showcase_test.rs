//! Dev only (showcase ear test): a stereo 16-bit WAV through ODD DIODE: 4 s dry, then four presets
//! of 9 s, each with one knob moving, every part loudness-matched to the dry sound.
//!   cargo run --release --example showcase_test -- in.wav out.wav
use odd_diode::diode::Quality;
use odd_diode::engine::Engine;
use odd_diode::presets::{controls, Preset, FACTORY};

fn preset(name: &str) -> Preset {
    FACTORY.iter().find(|p| p.name == name).expect("preset").clone()
}

fn read(path: &str) -> (Vec<[f32; 2]>, u32) {
    let b = std::fs::read(path).expect("read");
    let sr = u32::from_le_bytes(b[24..28].try_into().unwrap());
    let ch = u16::from_le_bytes(b[22..24].try_into().unwrap()) as usize;
    let mut i = 12;
    while &b[i..i + 4] != b"data" {
        i += 8 + u32::from_le_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize;
    }
    let d = &b[i + 8..];
    let s: Vec<f32> = d.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.).collect();
    (s.chunks_exact(ch).map(|f| [f[0], f[ch - 1]]).collect(), sr)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (x, sr) = read(&a[1]);
    let srf = sr as f32;
    let (dry_s, part_s) = (4.0f32, 9.0f32);
    let part = |t: f32| if t < dry_s { 0 } else { (((t - dry_s) / part_s) as usize + 1).min(4) };
    let pos = |t: f32| ((t - dry_s) / part_s).fract();
    let mut e = Engine::new(srf);
    e.set_quality(Quality::Low);
    let mut y = vec![[0f32; 2]; x.len()];
    let mut c = controls(&preset("Warm Edge"));
    for (i, s) in x.iter().enumerate() {
        let t = i as f32 / srf;
        if i % 32 == 0 {
            let k = pos(t);
            let q = match part(t) {
                0 => Preset { mix: 0., ..preset("Warm Edge") },
                1 => Preset { drive: 8. + 22. * k, ..preset("Warm Edge") },
                2 => Preset { bias: 40. * k, ..preset("Germanium Fuzz") },
                3 => Preset { blend: 100. * k, ..preset("Odd Ladder") },
                _ => preset("Broken Radio"),
            };
            c = controls(&q);
            e.prepare(&c);
        }
        y[i] = e.process(*s, 2, &c);
    }
    // Loudness match: each part's RMS to the dry part's, gain glides over 30 ms.
    let rms = |v: &[[f32; 2]], p: usize| {
        let (mut sum, mut n) = (0f64, 0usize);
        for (i, s) in v.iter().enumerate() {
            if part(i as f32 / srf) == p {
                sum += (s[0] * s[0] + s[1] * s[1]) as f64;
                n += 2;
            }
        }
        (sum / n.max(1) as f64).sqrt() as f32
    };
    let dry = rms(&x, 0).max(1e-6);
    let gains: Vec<f32> = (0..5).map(|p| dry / rms(&y, p).max(1e-6)).collect();
    println!("gains dB {:?}", gains.iter().map(|g| (20. * g.log10() * 10.).round() / 10.).collect::<Vec<_>>());
    let mut g = gains[0];
    let a30 = 1. - (-1. / (0.03 * srf)).exp();
    for (i, s) in y.iter_mut().enumerate() {
        g += (gains[part(i as f32 / srf)] - g) * a30;
        s[0] *= g;
        s[1] *= g;
    }
    let peak = y.iter().fold(0f32, |m, s| m.max(s[0].abs()).max(s[1].abs())).max(1e-6);
    let k = 0.891 / peak;
    let n = (y.len() * 4) as u32;
    let mut w = Vec::new();
    w.extend(b"RIFF");
    w.extend((36 + n).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend(2u16.to_le_bytes());
    w.extend(sr.to_le_bytes());
    w.extend((sr * 4).to_le_bytes());
    w.extend(4u16.to_le_bytes());
    w.extend(16u16.to_le_bytes());
    w.extend(b"data");
    w.extend(n.to_le_bytes());
    for s in &y {
        for v in s {
            w.extend((((v * k).clamp(-1., 1.) * 32767.) as i16).to_le_bytes());
        }
    }
    std::fs::write(&a[2], w).expect("write");
}
