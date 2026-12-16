//! Anti-aliasing ear test (2026-12-16): the same ODD DIODE sound through eight oversampling
//! schemes. Prints aliasing (dB below the signal, for sines at 1 kHz and 4.98 kHz) and CPU,
//! and renders a probe + drums clip per scheme.
//!   cargo run --release --example aa_test -- probe.wav drums.wav out_dir
use odd_diode::diode::{harmonics, Clipper, Kind, Side};
use std::f64::consts::PI;
use std::time::Instant;

const SR: f32 = 48_000.;

// ------------------------------------------------------------ FIR oversampling (polyphase)
struct Fir {
    os: usize,
    h: Vec<f32>,
    up: Vec<f32>,
    down: Vec<f32>,
    pu: usize,
    pd: usize,
}
impl Fir {
    fn new(os: usize, taps: usize) -> Self {
        let fc = 0.45 / os as f64;
        let mid = (taps - 1) as f64 / 2.;
        let mut h: Vec<f64> = (0..taps)
            .map(|i| {
                let t = i as f64 - mid;
                let s = if t == 0. { 2. * fc } else { (2. * PI * fc * t).sin() / (PI * t) };
                let w = 0.42 - 0.5 * (2. * PI * i as f64 / (taps - 1) as f64).cos() + 0.08 * (4. * PI * i as f64 / (taps - 1) as f64).cos();
                s * w
            })
            .collect();
        let sum: f64 = h.iter().sum();
        h.iter_mut().for_each(|v| *v /= sum);
        Self { os, h: h.iter().map(|&v| v as f32).collect(), up: vec![0.; taps], down: vec![0.; taps], pu: 0, pd: 0 }
    }
    fn up(&mut self, x: f32, out: &mut [f32]) {
        let n = self.h.len();
        for j in 0..self.os {
            self.pu = (self.pu + 1) % n;
            self.up[self.pu] = if j == self.os - 1 { x * self.os as f32 } else { 0. };
            // only every os-th tap is non-zero: polyphase
            let mut acc = 0.;
            let mut k = (self.os - 1 - j) % self.os;
            while k < n {
                acc += self.h[k] * self.up[(self.pu + n - k) % n];
                k += self.os;
            }
            out[j] = acc;
        }
    }
    fn down(&mut self, x: &[f32]) -> f32 {
        let n = self.h.len();
        for &v in x {
            self.pd = (self.pd + 1) % n;
            self.down[self.pd] = v;
        }
        let mut acc = 0.;
        for k in 0..n {
            acc += self.h[k] * self.down[(self.pd + n - k) % n];
        }
        acc
    }
}

// ------------------------------------------------------------ IIR polyphase halfbands (HIIR design)
fn iir_coefs(n: usize, transition: f64) -> Vec<f32> {
    let mut k = ((1. - transition * 2.) * PI / 4.).tan();
    k *= k;
    let kk = (1. - k * k).powf(0.25);
    let e = 0.5 * (1. - kk) / (1. + kk);
    let e2 = e * e;
    let e4 = e2 * e2;
    let q = e * (1. + e4 * (2. + e4 * (15. + 150. * e4)));
    let order = (n * 2 + 1) as f64;
    (0..n)
        .map(|index| {
            let c = (index + 1) as f64;
            let (mut num, mut i, mut j) = (0., 0f64, 1.);
            loop {
                let t = q.powf(i * (i + 1.)) * ((i * 2. + 1.) * c * PI / order).sin() * j;
                num += t;
                j = -j;
                i += 1.;
                if t.abs() <= 1e-100 { break; }
            }
            let (mut den, mut i, mut j) = (0., 1f64, -1.);
            loop {
                let t = q.powf(i * i) * (i * 2. * c * PI / order).cos() * j;
                den += t;
                j = -j;
                i += 1.;
                if t.abs() <= 1e-100 { break; }
            }
            let ww = num * q.powf(0.25) / (den + 0.5);
            let wwsq = ww * ww;
            let x = ((1. - wwsq * k) * (1. - wwsq / k)).sqrt() / (1. + wwsq);
            ((1. - x) / (1. + x)) as f32
        })
        .collect()
}

#[derive(Clone)]
struct Half {
    c: Vec<f32>,
    x: Vec<f32>,
    y: Vec<f32>,
}
impl Half {
    fn new(c: Vec<f32>) -> Self {
        let n = c.len();
        Self { c, x: vec![0.; n], y: vec![0.; n] }
    }
    fn stages(&mut self, mut s0: f32, mut s1: f32) -> (f32, f32) {
        let n = self.c.len();
        let mut i = 0;
        while i + 1 < n {
            let t0 = (s0 - self.y[i]) * self.c[i] + self.x[i];
            let t1 = (s1 - self.y[i + 1]) * self.c[i + 1] + self.x[i + 1];
            self.x[i] = s0;
            self.x[i + 1] = s1;
            self.y[i] = t0;
            self.y[i + 1] = t1;
            s0 = t0;
            s1 = t1;
            i += 2;
        }
        if i < n {
            let t0 = (s0 - self.y[i]) * self.c[i] + self.x[i];
            self.x[i] = s0;
            self.y[i] = t0;
            s0 = t0;
        }
        (s0, s1)
    }
    fn up(&mut self, x: f32) -> [f32; 2] {
        let (a, b) = self.stages(x, x);
        [a, b]
    }
    fn down(&mut self, a: f32, b: f32) -> f32 {
        let (s0, s1) = self.stages(b, a);
        0.5 * (s0 + s1)
    }
}

/// Cascade of 2x halfband stages: stage 0 is the steep one at the base rate.
struct Iir {
    up: Vec<Half>,
    down: Vec<Half>,
}
impl Iir {
    fn new(specs: &[(usize, f64)]) -> Self {
        let st: Vec<Half> = specs.iter().map(|&(n, t)| Half::new(iir_coefs(n, t))).collect();
        Self { up: st.clone(), down: st }
    }
    fn os(&self) -> usize {
        1 << self.up.len()
    }
    fn up(&mut self, x: f32, out: &mut [f32]) {
        let mut buf = vec![x];
        for st in self.up.iter_mut() {
            let mut next = Vec::with_capacity(buf.len() * 2);
            for &v in &buf {
                next.extend(st.up(v));
            }
            buf = next;
        }
        out.copy_from_slice(&buf);
    }
    fn down(&mut self, x: &[f32]) -> f32 {
        let mut buf = x.to_vec();
        for st in self.down.iter_mut().rev() {
            buf = buf.chunks(2).map(|p| st.down(p[0], p[1])).collect();
        }
        buf[0]
    }
}

enum Os {
    None,
    Fir(Fir),
    Iir(Iir),
}
impl Os {
    fn factor(&self) -> usize {
        match self {
            Os::None => 1,
            Os::Fir(f) => f.os,
            Os::Iir(i) => i.os(),
        }
    }
}

struct Scheme {
    name: &'static str,
    words: &'static str,
    make: fn() -> Os,
    /// Low-pass the harmonics' input so its 11th harmonic stays under the high-rate Nyquist.
    band_limit: bool,
}

fn schemes() -> Vec<Scheme> {
    vec![
        Scheme { name: "NONE", words: "no oversampling (worst, cheapest)", make: || Os::None, band_limit: false },
        Scheme { name: "FIR 2X", words: "2x, 33-tap linear-phase FIR", make: || Os::Fir(Fir::new(2, 33)), band_limit: false },
        Scheme { name: "FIR 4X", words: "4x, 65-tap FIR: what 0.0.1 uses", make: || Os::Fir(Fir::new(4, 65)), band_limit: false },
        Scheme { name: "FIR 8X", words: "8x, 129-tap FIR (best FIR, heavy)", make: || Os::Fir(Fir::new(8, 129)), band_limit: false },
        Scheme { name: "IIR 2X", words: "2x, steep 8-coef polyphase IIR halfband", make: || Os::Iir(Iir::new(&[(8, 0.04)])), band_limit: false },
        Scheme { name: "IIR 4X", words: "4x, IIR halfbands 8 + 4 coefs", make: || Os::Iir(Iir::new(&[(8, 0.04), (4, 0.25)])), band_limit: false },
        Scheme { name: "IIR 8X", words: "8x, IIR halfbands 8 + 4 + 3 coefs", make: || Os::Iir(Iir::new(&[(8, 0.04), (4, 0.25), (3, 0.35)])), band_limit: false },
        Scheme { name: "IIR 2X SMART", words: "2x IIR, harmonics only from what can't fold", make: || Os::Iir(Iir::new(&[(8, 0.04)])), band_limit: true },
        Scheme { name: "IIR 4X SMART", words: "4x IIR, harmonics only from what can't fold", make: || Os::Iir(Iir::new(&[(8, 0.04), (4, 0.25)])), band_limit: true },
        Scheme { name: "IIR 8X SMART", words: "8x IIR, harmonics only from what can't fold", make: || Os::Iir(Iir::new(&[(8, 0.04), (4, 0.25), (3, 0.35)])), band_limit: true },
    ]
}

/// The test sound: Broken Radio pushed (drive +24 dB, odd ladder, blend 50%).
struct Voice {
    os: Os,
    clip: Clipper,
    up: Side,
    down: Side,
    lp: [f32; 4],
    lp_g: f32,
    band_limit: bool,
    hi: Vec<f32>,
}
impl Voice {
    fn new(s: &Scheme) -> Self {
        let os = (s.make)();
        let f = os.factor();
        // 4-pole one-pole cascade at about (high-rate Nyquist / 11)
        let fc = (SR * f as f32 / 2.) / 11. * 0.9;
        let lp_g = 1. - (-2. * std::f32::consts::PI * fc / (SR * f as f32)).exp();
        Self { os, clip: Clipper::default(), up: Side { kind: Kind::Germanium, cap: 22e-9 }, down: Side { kind: Kind::Led, cap: 22e-9 }, lp: [0.; 4], lp_g, band_limit: s.band_limit, hi: vec![0.; f] }
    }
    fn run(&mut self, x: f32) -> f32 {
        let f = self.os.factor();
        match &mut self.os {
            Os::None => self.hi[0] = x,
            Os::Fir(o) => o.up(x, &mut self.hi),
            Os::Iir(o) => o.up(x, &mut self.hi),
        }
        let dt = 1. / (SR * f as f32);
        let norm = 1. / (Kind::Germanium.knee() + Kind::Led.knee());
        let levels = [0.8, 0.7, 0.6, 0.5, 0.4];
        for s in self.hi.iter_mut() {
            let d = self.clip.process(*s * 15.85 * 0.5, &self.up, &self.down, dt, 0.) * norm;
            let mut hx = *s;
            if self.band_limit {
                for p in self.lp.iter_mut() {
                    *p += self.lp_g * (hx - *p);
                    hx = *p;
                }
            }
            let h = 0.5 * harmonics(hx * 3.98, &levels);
            *s = 0.5 * d + 0.5 * h;
        }
        match &mut self.os {
            Os::None => self.hi[0],
            Os::Fir(o) => o.down(&self.hi),
            Os::Iir(o) => o.down(&self.hi),
        }
    }
}

// ------------------------------------------------------------ measuring
fn fft_mag(x: &[f32]) -> Vec<f64> {
    // plain radix-2
    let n = x.len();
    // 4-term Blackman-Harris: sidelobes under -92 dB, so the window doesn't hide the aliasing.
    let bh = |i: usize| {
        let a = 2. * PI * i as f64 / n as f64;
        0.35875 - 0.48829 * a.cos() + 0.14128 * (2. * a).cos() - 0.01168 * (3. * a).cos()
    };
    let mut re: Vec<f64> = x.iter().enumerate().map(|(i, &v)| v as f64 * bh(i)).collect();
    let mut im = vec![0f64; n];
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let a = -2. * PI / len as f64;
        for i in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (a * k as f64).sin_cos();
                let (ur, ui) = (re[i + k], im[i + k]);
                let (vr, vi) = (re[i + k + len / 2] * c - im[i + k + len / 2] * s, re[i + k + len / 2] * s + im[i + k + len / 2] * c);
                re[i + k] = ur + vr;
                im[i + k] = ui + vi;
                re[i + k + len / 2] = ur - vr;
                im[i + k + len / 2] = ui - vi;
            }
        }
        len <<= 1;
    }
    (0..n / 2).map(|i| re[i] * re[i] + im[i] * im[i]).collect()
}

/// Energy away from the true harmonics of `f`, in dB below the total.
fn aliasing(s: &Scheme, f: f32) -> f64 {
    let mut v = Voice::new(s);
    let n = 1 << 16;
    let mut out = Vec::new();
    for t in 0..(n + 8000) {
        let y = v.run(0.5 * (2. * std::f32::consts::PI * f * t as f32 / SR).sin());
        if t >= 8000 {
            out.push(y);
        }
    }
    let m = fft_mag(&out);
    let bin = SR as f64 / n as f64;
    let (mut harm, mut other) = (0., 0.);
    for (i, &e) in m.iter().enumerate().skip((30. / bin) as usize) {
        let fr = i as f64 * bin;
        let k = (fr / f as f64).round();
        if k >= 1. && (fr - k * f as f64).abs() < 8. * bin {
            harm += e;
        } else {
            other += e;
        }
    }
    10. * (other / harm).log10()
}

fn read(path: &str) -> Vec<f32> {
    let b = std::fs::read(path).expect("read");
    let mut i = 12;
    while &b[i..i + 4] != b"data" {
        i += 8 + u32::from_le_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize;
    }
    b[i + 8..].chunks_exact(3).map(|c| (((c[2] as i8 as i32) << 16) | ((c[1] as i32) << 8) | c[0] as i32) as f32 / 8_388_608.).collect()
}

fn write(path: &str, x: &[f32]) {
    let mut out = Vec::new();
    let n = (x.len() * 3) as u32;
    out.extend(b"RIFF");
    out.extend((36 + n).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(48_000u32.to_le_bytes());
    out.extend((48_000u32 * 3).to_le_bytes());
    out.extend(3u16.to_le_bytes());
    out.extend(24u16.to_le_bytes());
    out.extend(b"data");
    out.extend(n.to_le_bytes());
    for v in x {
        out.extend(&((v.clamp(-1., 1.) * 8_388_607.) as i32).to_le_bytes()[..3]);
    }
    std::fs::write(path, out).expect("write");
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (probe, drums) = (read(&a[1]), read(&a[2]));
    std::fs::create_dir_all(&a[3]).unwrap();
    let gap = vec![0f32; 14_400];
    println!("{:3} {:14} {:>9} {:>9} {:>8}", "#", "scheme", "alias@1k", "alias@5k", "cpu");
    for (k, s) in schemes().iter().enumerate() {
        let a1 = aliasing(s, 1_000.);
        let a5 = aliasing(s, 4_980.);
        // CPU: stereo = two voices
        let mut v = [Voice::new(s), Voice::new(s)];
        let t = Instant::now();
        let mut y = Vec::new();
        for src in [&probe, &drums] {
            for &x in src.iter() {
                let l = v[0].run(x);
                let _r = v[1].run(x);
                y.push(l);
            }
            y.extend(&gap);
        }
        let secs = t.elapsed().as_secs_f64();
        let dur = (probe.len() + drums.len()) as f64 / 48_000.;
        println!("{:02}  {:14} {:>7.1}dB {:>7.1}dB {:>7.1}%", k + 1, s.name, a1, a5, 100. * secs / dur);
        let peak = y.iter().fold(0f32, |m, v| m.max(v.abs())).max(1e-6);
        let y: Vec<f32> = y.iter().map(|v| v * 0.7 / peak).collect();
        write(&format!("{}/{:02} {}.wav", a[3], k + 1, s.name), &y);
    }
    let _ = schemes().iter().map(|s| s.words).count();
}
