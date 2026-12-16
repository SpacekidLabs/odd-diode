//! The two engines from the 2026-12-16 ear test (~/Documents/distortion-ear-tests):
//!
//! * `Clipper`: an RC low-pass into a pair of diodes to ground, solved per sample (backward
//!   Euler + Newton). Each side of the wave has its own diode: silicon, germanium or LED, so
//!   the top and the bottom clip at different places and with different knees.
//! * `harmonics`: odd Chebyshev harmonics (3rd to 11th) added to a gently squashed copy.
//!
//! Both run 4x oversampled (see `Oversampler`).

/// Thermal voltage at room temperature.
const VT: f32 = 0.025_85;
/// The series resistor.
const R: f32 = 2_200.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Silicon,
    Germanium,
    Led,
}

impl Kind {
    /// Saturation current and emission coefficient (1N4148, a germanium point-contact, a red LED).
    pub fn model(self) -> (f32, f32) {
        match self {
            Kind::Silicon => (2.52e-9, 1.752),
            Kind::Germanium => (2.0e-6, 1.3),
            Kind::Led => (1.0e-18, 1.9),
        }
    }

    /// Roughly where it starts to conduct (volts at 1 mA).
    pub fn knee(self) -> f32 {
        let (is, n) = self.model();
        n * VT * (1e-3 / is).ln()
    }
}

/// One side's diode and its own capacitor.
#[derive(Clone, Copy, Debug)]
pub struct Side {
    pub kind: Kind,
    /// Farads.
    pub cap: f32,
}

pub struct Clipper {
    v: f32,
}

impl Default for Clipper {
    fn default() -> Self {
        Self { v: 0. }
    }
}

impl Clipper {
    pub fn reset(&mut self) {
        self.v = 0.;
    }

    /// `vin` in volts, `dt` the (oversampled) sample time. Returns the voltage across the diodes.
    pub fn process(&mut self, vin: f32, up: &Side, down: &Side, dt: f32) -> f32 {
        let (is_p, n_p) = up.kind.model();
        let (is_n, n_n) = down.kind.model();
        let vp = self.v;
        // The capacitor of the side the wave is on.
        let c = if vp >= 0. { up.cap } else { down.cap };
        let rc = R * c;
        let mut v = vp;
        for _ in 0..8 {
            let ep = (v / (n_p * VT)).min(80.).exp();
            let en = (-v / (n_n * VT)).min(80.).exp();
            let i = is_p * (ep - 1.) - is_n * (en - 1.);
            let di = is_p * ep / (n_p * VT) + is_n * en / (n_n * VT);
            let f = (v - vp) - dt * ((vin - v) / rc - i / c);
            let df = 1. + dt * (1. / rc + di / c);
            let step = f / df;
            v -= step;
            if step.abs() < 1e-7 {
                break;
            }
        }
        if !v.is_finite() {
            v = 0.;
        }
        self.v = v;
        v
    }
}

/// Chebyshev polynomial T_k(u), u in -1..1.
pub fn cheby(k: usize, u: f32) -> f32 {
    let (mut a, mut b) = (1., u);
    if k == 0 {
        return a;
    }
    for _ in 1..k {
        let c = 2. * u * b - a;
        a = b;
        b = c;
    }
    b
}

/// The odd harmonics for one sample. `x` about -1..1 (driven), `levels` for 3, 5, 7, 9, 11.
pub fn harmonics(x: f32, levels: &[f32; 5]) -> f32 {
    const SQ: f32 = 1.3;
    let u = ((SQ * x).tanh() / SQ.tanh()).clamp(-1., 1.);
    let mut y = 0.5 * u;
    for (i, l) in levels.iter().enumerate() {
        y += l * cheby(3 + 2 * i, u);
    }
    // Peak about 1 however many harmonics are up (every T_k is 1 at u = 1).
    y / (0.5 + levels.iter().sum::<f32>())
}

/// 4x oversampling with linear-phase windowed-sinc filters (65 taps at the high rate).
/// Up then down adds exactly `LATENCY` samples at the base rate.
pub const OS: usize = 4;
const TAPS: usize = 65;
pub const LATENCY: usize = (TAPS - 1) / OS; // 16 at the base rate: 32 + 32 high-rate samples

pub struct Oversampler {
    h: [f32; TAPS],
    up: [f32; TAPS],
    up_pos: usize,
    down: [f32; TAPS],
    down_pos: usize,
}

impl Default for Oversampler {
    fn default() -> Self {
        let mut h = [0f32; TAPS];
        let fc = 0.45 / OS as f32; // cutoff as a fraction of the high rate
        let mid = (TAPS - 1) as f32 / 2.;
        let mut sum = 0.;
        for (i, v) in h.iter_mut().enumerate() {
            let t = i as f32 - mid;
            let sinc = if t == 0. { 2. * fc } else { (std::f32::consts::TAU * fc * t).sin() / (std::f32::consts::PI * t) };
            // Blackman window.
            let w = 0.42 - 0.5 * (std::f32::consts::TAU * i as f32 / (TAPS - 1) as f32).cos() + 0.08 * (2. * std::f32::consts::TAU * i as f32 / (TAPS - 1) as f32).cos();
            *v = sinc * w;
            sum += *v;
        }
        for v in h.iter_mut() {
            *v /= sum;
        }
        Self { h, up: [0.; TAPS], up_pos: 0, down: [0.; TAPS], down_pos: 0 }
    }
}

impl Oversampler {
    pub fn reset(&mut self) {
        self.up = [0.; TAPS];
        self.down = [0.; TAPS];
    }

    fn fir(h: &[f32; TAPS], buf: &[f32; TAPS], pos: usize) -> f32 {
        // buf is a ring; pos is where the newest sample went.
        let mut acc = 0.;
        for (k, c) in h.iter().enumerate() {
            acc += c * buf[(pos + TAPS - k) % TAPS];
        }
        acc
    }

    /// One base-rate sample in, OS high-rate samples out.
    pub fn up(&mut self, x: f32) -> [f32; OS] {
        let mut out = [0.; OS];
        for (j, o) in out.iter_mut().enumerate() {
            self.up_pos = (self.up_pos + 1) % TAPS;
            // The new sample goes in last, so down() (which keeps the last of each 4) lines up whole.
            self.up[self.up_pos] = if j == OS - 1 { x * OS as f32 } else { 0. };
            *o = Self::fir(&self.h, &self.up, self.up_pos);
        }
        out
    }

    /// OS high-rate samples in, one base-rate sample out.
    pub fn down(&mut self, x: [f32; OS]) -> f32 {
        for v in x {
            self.down_pos = (self.down_pos + 1) % TAPS;
            self.down[self.down_pos] = v;
        }
        Self::fir(&self.h, &self.down, self.down_pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knees_are_in_order() {
        assert!(Kind::Germanium.knee() < Kind::Silicon.knee());
        assert!(Kind::Silicon.knee() < Kind::Led.knee());
        assert!((Kind::Silicon.knee() - 0.58).abs() < 0.05);
    }

    #[test]
    fn chebyshev_makes_the_harmonic() {
        // T_k(cos a) = cos(k a)
        for k in [3, 5, 11] {
            let a = 0.37f32;
            assert!((cheby(k, a.cos()) - (k as f32 * a).cos()).abs() < 1e-4);
        }
    }

    #[test]
    fn lopsided_diodes_clip_the_sides_differently() {
        let up = Side { kind: Kind::Germanium, cap: 22e-9 };
        let down = Side { kind: Kind::Led, cap: 22e-9 };
        let mut c = Clipper::default();
        let dt = 1. / 192_000.;
        let (mut hi, mut lo) = (0f32, 0f32);
        for t in 0..19_200 {
            let v = c.process(8. * (std::f32::consts::TAU * 100. * t as f32 * dt).sin(), &up, &down, dt);
            hi = hi.max(v);
            lo = lo.min(v);
        }
        assert!(hi > 0.15 && hi < 0.5, "germanium top {hi}");
        assert!(lo < -1.4 && lo > -2.2, "LED bottom {lo}");
    }

    #[test]
    fn oversampler_passes_a_low_tone_with_its_latency() {
        let mut o = Oversampler::default();
        let mut out = Vec::new();
        let input: Vec<f32> = (0..2000).map(|t| (std::f32::consts::TAU * 1000. * t as f32 / 48_000.).sin()).collect();
        for &x in &input {
            let hi = o.up(x);
            out.push(o.down(hi));
        }
        for t in 500..1500 {
            assert!((out[t] - input[t - LATENCY]).abs() < 0.01, "at {t}: {} vs {}", out[t], input[t - LATENCY]);
        }
    }
}
