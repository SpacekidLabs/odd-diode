//! Renders a 24-bit mono WAV through every factory preset, for listening:
//!   cargo run --release --example render -- in.wav out_dir [high]
use odd_diode::diode::Quality;
use odd_diode::engine::Engine;
use odd_diode::presets::{controls, trim, FACTORY};
use std::time::Instant;

fn read(path: &str) -> (Vec<f32>, u32) {
    let b = std::fs::read(path).expect("read");
    let sr = u32::from_le_bytes(b[24..28].try_into().unwrap());
    let bits = u16::from_le_bytes(b[34..36].try_into().unwrap());
    let mut i = 12;
    while &b[i..i + 4] != b"data" {
        i += 8 + u32::from_le_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize;
    }
    let data = &b[i + 8..];
    assert_eq!(bits, 24);
    (data.chunks_exact(3).map(|c| (((c[2] as i8 as i32) << 16) | ((c[1] as i32) << 8) | c[0] as i32) as f32 / 8_388_608.).collect(), sr)
}

fn write(path: &str, x: &[f32], sr: u32) {
    let mut out = Vec::new();
    let n = (x.len() * 3) as u32;
    out.extend(b"RIFF");
    out.extend((36 + n).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(sr.to_le_bytes());
    out.extend((sr * 3).to_le_bytes());
    out.extend(3u16.to_le_bytes());
    out.extend(24u16.to_le_bytes());
    out.extend(b"data");
    out.extend(n.to_le_bytes());
    for v in x {
        let s = (v.clamp(-1., 1.) * 8_388_607.) as i32;
        out.extend(&s.to_le_bytes()[..3]);
    }
    std::fs::write(path, out).expect("write");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (x, sr) = read(&args[1]);
    std::fs::create_dir_all(&args[2]).unwrap();
    let quality = if args.get(3).is_some_and(|a| a == "high") { Quality::High } else { Quality::Low };
    for (k, q) in FACTORY.iter().enumerate() {
        let mut e = Engine::new(sr as f32);
        e.set_quality(quality);
        let c = controls(q);
        e.set_trim(trim(q), 0);
        let t = Instant::now();
        let mut y = Vec::with_capacity(x.len());
        for (i, &s) in x.iter().enumerate() {
            if i % 32 == 0 {
                e.prepare(&c);
            }
            y.push(e.process([s, s], 2, &c)[0]);
        }
        let secs = t.elapsed().as_secs_f32();
        let peak = y.iter().fold(0f32, |a, v| a.max(v.abs()));
        println!("{:02} {:16} peak {:5.2}  {:.1}% of real time (stereo)", k + 1, q.name, peak, 100. * secs / (x.len() as f32 / sr as f32));
        write(&format!("{}/{:02} {}.wav", args[2], k + 1, q.name), &y, sr);
    }
}
