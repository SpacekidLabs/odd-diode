//! Dev only (showcase ear test round 2): a looped break played through ODD DIODE as a performance.
//!   cargo run --release --example showcase_r2 -- in.wav out.wav SEG_S MODE(knobs|presets|random|mixed) [SEED]
//! The first segment is dry; every later segment is one move, a preset change or a Random hit, starting on
//! a loop boundary. Each segment is loudness-matched to the dry one (as Output would be set by hand).
use odd_diode::diode::Quality;
use odd_diode::dsp::Rng;
use odd_diode::engine::Engine;
use odd_diode::presets::{controls, Preset, FACTORY};

fn preset(name: &str) -> Preset {
    FACTORY.iter().find(|p| p.name == name).expect("preset").clone()
}

/// The plugin's own Random (editor.rs), Mix and Out left alone.
fn random(r: &mut Rng) -> Preset {
    let up = (r.uniform() * 3.) as usize % 3;
    let down = (r.uniform() * 3.) as usize % 3;
    let caps = [r.range(6., 80.), r.range(6., 80.)];
    let bias = if r.chance(0.4) { r.range(-50., 50.) } else { 0. };
    let levels = [0; 5].map(|_| if r.chance(0.7) { r.range(10., 90.) } else { 0. });
    Preset {
        name: "",
        up,
        down,
        drive: r.range(6., 32.),
        boost: false,
        up_cap: caps[0],
        down_cap: caps[1],
        bias,
        levels,
        h_drive: r.range(4., 20.),
        blend: if r.chance(0.3) { 0. } else { r.range(10., 90.) },
        tone: r.range(3_000., 14_000.),
        mix: 100.,
        output_db: -3.,
    }
}

fn smooth(k: f32) -> f32 {
    k * k * (3. - 2. * k)
}

/// One knob move over a segment, k = 0..1.
fn knob(i: usize, k: f32) -> Preset {
    let b = preset("Germanium Fuzz");
    let s = smooth(k);
    match i {
        0 => Preset { drive: 6. + 26. * s, ..b },
        1 => Preset { drive: 26., tone: 14_000. * (1_500f32 / 14_000.).powf((2. * s).min(2. - 2. * s).min(1.)), ..b },
        2 => Preset { drive: 24., bias: -60. + 120. * s, ..b },
        3 => Preset { drive: 24., up: 1, down: 2, up_cap: 6. + 94. * s, down_cap: 100. - 94. * s, ..b },
        4 => Preset { up: 0, down: if k < 0.5 { 1 } else { 2 }, drive: 24., ..b },
        5 => {
            // The harmonic ladder walks up: 3rd, 5th, 7th, 9th, 11th.
            let mut levels = [0f32; 5];
            for (j, l) in levels.iter_mut().enumerate() {
                *l = 90. * (1. - ((k * 4. - j as f32).abs()).min(1.));
            }
            Preset { blend: 100., levels, h_drive: 16., ..b }
        }
        6 => Preset { drive: 24., blend: 100. * s, levels: [80., 70., 60., 50., 40.], ..b },
        _ => Preset { drive: 30., mix: 100. * (1. - s), ..b },
    }
}

fn read(path: &str) -> (Vec<[f32; 2]>, u32) {
    let b = std::fs::read(path).expect("read");
    let sr = u32::from_le_bytes(b[24..28].try_into().unwrap());
    let ch = u16::from_le_bytes(b[22..24].try_into().unwrap()) as usize;
    let mut i = 12;
    while &b[i..i + 4] != b"data" {
        i += 8 + u32::from_le_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize;
    }
    let s: Vec<f32> = b[i + 8..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.).collect();
    (s.chunks_exact(ch).map(|f| [f[0], f[ch - 1]]).collect(), sr)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (x, sr) = read(&a[1]);
    let srf = sr as f32;
    let seg: f32 = a[3].parse().unwrap();
    let mode = a[4].as_str();
    let mut rng = Rng::new(a.get(5).map(|s| s.parse().unwrap()).unwrap_or(7));
    let segs = (x.len() as f32 / srf / seg).floor() as usize;
    let x = &x[..(segs as f32 * seg * srf) as usize];
    // What each segment plays.
    let mut plan: Vec<Box<dyn Fn(f32) -> Preset>> = vec![Box::new(|_| Preset { mix: 0., ..preset("Warm Edge") })];
    let names = ["Broken Radio", "Germanium Fuzz", "Lopsided", "Hollow", "Metal Teeth", "Odd Ladder", "Warm Edge", "Drum Crush", "Dark Bass", "Bell Tops"];
    for s in 1..segs {
        let i = s - 1;
        let f: Box<dyn Fn(f32) -> Preset> = match mode {
            "knobs" => Box::new(move |k| knob(i % 8, k)),
            "presets" => Box::new(move |_| preset(names[i % 10])),
            "random" => {
                let q = random(&mut rng);
                Box::new(move |_| q.clone())
            }
            _ => match i % 4 {
                // mixed: preset, a knob move, Random, a knob move.
                0 => Box::new(move |_| preset(names[(i / 4 * 3) % 10])),
                1 => Box::new(move |k| knob((i / 4 * 2) % 8, k)),
                2 => {
                    let q = random(&mut rng);
                    Box::new(move |_| q.clone())
                }
                _ => Box::new(move |k| knob((i / 4 * 2 + 1) % 8, k)),
            },
        };
        plan.push(f);
    }
    let n_seg = (seg * srf) as usize;
    let mut e = Engine::new(srf);
    e.set_quality(Quality::Low);
    let mut y = vec![[0f32; 2]; x.len()];
    let mut c = controls(&plan[0](0.));
    for (i, s) in x.iter().enumerate() {
        if i % 32 == 0 {
            let (p, k) = (i / n_seg, (i % n_seg) as f32 / n_seg as f32);
            c = controls(&plan[p.min(segs - 1)](k));
            e.prepare(&c);
        }
        y[i] = e.process(*s, 2, &c);
    }
    let rms = |v: &[[f32; 2]]| (v.iter().map(|s| (s[0] * s[0] + s[1] * s[1]) as f64).sum::<f64>() / (2 * v.len()) as f64).sqrt() as f32;
    let dry = rms(&x[..n_seg]).max(1e-6);
    let gains: Vec<f32> = (0..segs).map(|p| (dry / rms(&y[p * n_seg..((p + 1) * n_seg).min(y.len())]).max(1e-6)).clamp(0.25, 4.)).collect();
    let mut g = gains[0];
    let a20 = 1. - (-1. / (0.02 * srf)).exp();
    for (i, s) in y.iter_mut().enumerate() {
        g += (gains[(i / n_seg).min(segs - 1)] - g) * a20;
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
    println!("{} segs of {seg:.2}s, peak gain {:.1} dB", segs, 20. * k.log10());
}
