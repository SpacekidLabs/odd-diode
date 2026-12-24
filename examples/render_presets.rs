//! Renders sounds through presets given as preset JSON (as Save writes it), the way the plugin plays them:
//!   cargo run --release --example render_presets -- job.txt [high]
//! Each line of job.txt: preset.odddiodepreset <tab> in.f32 <tab> out.f32 (raw 48 kHz stereo f32).
use odd_diode::diode::Quality;
use odd_diode::engine::Engine;
use odd_diode::presets::{controls, from_json, to_json, trim, FACTORY};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args[1] == "factory" {
        for q in FACTORY {
            std::fs::write(format!("{}/{}.odddiodepreset", args[2], q.name), to_json(q.name, q)).unwrap();
        }
        return;
    }
    let quality = if args.get(2).is_some_and(|a| a == "high") { Quality::High } else { Quality::Low };
    let jobs = std::fs::read_to_string(&args[1]).unwrap();
    let jobs: Vec<Vec<&str>> = jobs.lines().map(|l| l.split('\t').collect()).collect();
    std::thread::scope(|s| {
        for part in jobs.chunks(jobs.len().div_ceil(6)) {
            s.spawn(move || {
                for j in part {
                    let (_, q) = from_json(&std::fs::read_to_string(j[0]).unwrap()).expect("preset");
                    let x: Vec<f32> = std::fs::read(j[1]).unwrap().chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
                    let mut e = Engine::new(48_000.);
                    e.set_quality(quality);
                    let c = controls(&q);
                    e.set_trim(trim(&q), 0);
                    let mut y = Vec::with_capacity(x.len() * 4);
                    for (i, f) in x.chunks_exact(2).enumerate() {
                        if i % 32 == 0 {
                            e.prepare(&c);
                        }
                        for v in e.process([f[0], f[1]], 2, &c) {
                            y.extend(v.to_le_bytes());
                        }
                    }
                    std::fs::write(j[2], y).unwrap();
                }
            });
        }
    });
}
