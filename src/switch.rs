//! Changing to another sound (a preset, a diode, BOOST, HQ) without a click: the old one plays on as
//! it was while the new one settles unheard, then the one fades into the other.

use crate::diode::Quality;
use crate::engine::{Controls, Engine};
use crate::presets::{self, FACTORY};

/// Seconds the new sound settles (its DC most of all), and seconds of the fade after it.
const SETTLE: f32 = 0.010;
const FADE: f32 = 0.020;

pub struct Switch {
    pub engine: Engine,
    old: Engine,
    /// What `engine` played last, and what `old` keeps playing.
    pub last: Controls,
    old_c: Controls,
    /// Samples since the change; at `settle + fade` it is over.
    t: usize,
    settle: usize,
    fade: usize,
    /// For the window: the wave before the auto-gain (left).
    pub shown: f32,
}

impl Switch {
    pub fn new(sample_rate: f32) -> Self {
        let c = presets::controls(&FACTORY[0]);
        let (settle, fade) = ((SETTLE * sample_rate) as usize, (FADE * sample_rate) as usize);
        Self { engine: Engine::new(sample_rate), old: Engine::new(sample_rate), last: c, old_c: c, t: settle + fade, settle, fade, shown: 0. }
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.engine.settle(false);
        self.t = self.settle + self.fade;
    }

    pub fn busy(&self) -> bool {
        self.t < self.settle + self.fade
    }

    /// From the next frame on `engine` is the new sound: give it its auto-gain, `prepare` it and put it at `rest`.
    pub fn begin(&mut self, quality: Quality) {
        self.old = self.engine.clone();
        self.old_c = self.last;
        self.engine.set_quality(quality);
        self.engine.settle(true);
        self.t = 0;
    }

    pub fn process(&mut self, x: [f32; 2], n: usize, c: &Controls) -> [f32; 2] {
        self.last = *c;
        if !self.busy() {
            let y = self.engine.process(x, n, c);
            self.shown = self.engine.shown[0];
            return y;
        }
        if self.t == self.settle {
            self.engine.settle(false);
        }
        let new = self.engine.process(x, n, c);
        let old = self.old.process(x, n, &self.old_c);
        let at = self.t.saturating_sub(self.settle) as f32 / self.fade as f32;
        let w = at * at * (3. - 2. * at);
        self.t += 1;
        self.shown = self.old.shown[0] * (1. - w) + self.engine.shown[0] * w;
        [old[0] * (1. - w) + new[0] * w, old[1] * (1. - w) + new[1] * w]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::{controls, trim};

    /// Every factory preset to every other, played (0.5 and 0.05) and with no sound: the wave never bends
    /// much more sharply than the two sounds do by themselves (the new one starting from rest, as at a
    /// note: HOT and SNAP have edges of their own while they warm up), and silence stays silent.
    #[test]
    fn no_click_between_any_two_presets() {
        const CHANGE: usize = 6_000;
        let bend = |y: &[f32]| y.windows(4).map(|w| (w[3] - 3. * w[2] + 3. * w[1] - w[0]).abs()).fold(0f32, f32::max);
        std::thread::scope(|s| {
            for part in FACTORY.chunks(3) {
                s.spawn(move || {
                    for a in part {
                        for b in FACTORY {
                            for amp in [0.5f32, 0.05, 0.] {
                                let mut sw = Switch::new(48_000.);
                                sw.engine.trim = trim(a);
                                sw.engine.prepare(&controls(a));
                                let mut c = controls(a);
                                let y: Vec<f32> = (0..CHANGE + 6_000)
                                    .map(|t| {
                                        if t == CHANGE {
                                            sw.begin(Quality::Low);
                                            c = controls(b);
                                            sw.engine.trim = trim(b);
                                            sw.engine.prepare(&c);
                                            sw.engine.rest(&c);
                                        }
                                        let x = amp * (std::f32::consts::TAU * 110. * t as f32 / 48_000.).sin();
                                        sw.process([x, x], 2, &c)[0]
                                    })
                                    .collect();
                                assert!(!sw.busy());
                                let during = &y[CHANGE - 4..CHANGE + 1_500];
                                if amp == 0. {
                                    let peak = during.iter().fold(0f32, |p, v| p.max(v.abs()));
                                    assert!(peak < 0.001, "{} to {}: a thump of {peak}", a.name, b.name);
                                } else {
                                    let mut alone = Engine::new(48_000.);
                                    alone.trim = trim(b);
                                    alone.prepare(&c);
                                    alone.rest(&c);
                                    let start: Vec<f32> = (CHANGE..CHANGE + 6_000)
                                        .map(|t| {
                                            let x = amp * (std::f32::consts::TAU * 110. * t as f32 / 48_000.).sin();
                                            alone.process([x, x], 2, &c)[0]
                                        })
                                        .collect();
                                    let own = bend(&y[CHANGE - 2_000..CHANGE]).max(bend(&start[100..]));
                                    assert!(bend(during) < own * 2. + 0.0005, "{} to {} at {amp}: {} against {own}", a.name, b.name, bend(during));
                                }
                            }
                        }
                    }
                });
            }
        });
    }
}
