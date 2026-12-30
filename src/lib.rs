//! ODD DIODE (VST3 / CLAP / AU): a diode clipper with its own diode on each side of the wave
//! (silicon, germanium, LED, hot, open or snap), plus odd harmonics (3rd to 11th), blended. Stereo.
//! The sound comes from the 2026-12-16 ear test; the window from NAPKIN "ODD DIODE · mockups"
//! round 3, E5 Soft: the top half of the window is the Up diode and the positive half of the
//! wave, the bottom half the Down diode and the negative half, the harmonics on the zero line.

use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use std::sync::{
    atomic::{AtomicU32, AtomicU64, Ordering::Relaxed},
    Arc, RwLock,
};

pub mod autogain;
mod autogain_odd;
mod autogain_sliders;
mod switch;
pub mod diode;
pub mod dsp;
mod editor;
pub mod engine;
mod folders;
pub mod presets;
mod settings;
mod update_check;

use diode::{Kind, Quality, Side, LATENCY};
use engine::Controls;
use switch::Switch;

fn percent(name: &str, default: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0., max: 100. })
        .with_smoother(SmoothingStyle::Linear(30.))
        .with_step_size(0.1)
        .with_unit(" %")
}

fn db(name: &str, default: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0., max })
        .with_smoother(SmoothingStyle::Linear(30.))
        .with_step_size(0.1)
        .with_unit(" dB")
}

/// What BOOST adds to Drive.
pub const BOOST_DB: f32 = 24.;

/// Drive as the engine and the auto-gain see it.
pub fn boosted(drive_db: f32, boost: bool) -> f32 {
    if boost { drive_db + BOOST_DB } else { drive_db }
}

fn cap(name: &str) -> FloatParam {
    FloatParam::new(name, 22., FloatRange::Skewed { min: 1., max: 150., factor: FloatRange::skew_factor(-1.5) })
        .with_smoother(SmoothingStyle::Logarithmic(30.))
        .with_step_size(0.1)
        .with_unit(" nF")
}

#[derive(Enum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiodeParam {
    #[default]
    #[name = "Silicon"]
    Silicon,
    #[name = "Germanium"]
    Germanium,
    #[name = "LED"]
    Led,
    // Added after 0.1.1, at the end: projects and presets keep a diode by its number.
    #[name = "Hot"]
    Hot,
    #[name = "Open"]
    Open,
    #[name = "Snap"]
    Snap,
}

#[derive(Enum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QualityParam {
    /// 4x oversampling.
    #[default]
    #[name = "Low"]
    Low,
    /// 8x oversampling: less aliasing on high notes, about twice the CPU.
    #[name = "High"]
    High,
}

impl QualityParam {
    pub fn quality(self) -> Quality {
        match self {
            QualityParam::Low => Quality::Low,
            QualityParam::High => Quality::High,
        }
    }
}

impl DiodeParam {
    pub const ALL: [DiodeParam; 6] = [DiodeParam::Silicon, DiodeParam::Germanium, DiodeParam::Led, DiodeParam::Hot, DiodeParam::Open, DiodeParam::Snap];
    pub fn kind(self) -> Kind {
        match self {
            DiodeParam::Silicon => Kind::Silicon,
            DiodeParam::Germanium => Kind::Germanium,
            DiodeParam::Led => Kind::Led,
            DiodeParam::Hot => Kind::Hot,
            DiodeParam::Open => Kind::Open,
            DiodeParam::Snap => Kind::Snap,
        }
    }
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn from_index(i: usize) -> Self {
        Self::ALL[i.min(Self::ALL.len() - 1)]
    }
}

#[derive(Params)]
pub struct OddDiodeParams {
    #[id = "up"]
    pub up: EnumParam<DiodeParam>,
    #[id = "down"]
    pub down: EnumParam<DiodeParam>,
    #[id = "drive"]
    pub drive: FloatParam,
    /// BOOST: `BOOST_DB` more into the diodes.
    #[id = "boost"]
    pub boost: BoolParam,
    #[id = "upcap"]
    pub up_cap: FloatParam,
    #[id = "downcap"]
    pub down_cap: FloatParam,
    /// -100..100 %: pushes the wave into one diode.
    #[id = "bias"]
    pub bias: FloatParam,
    #[id = "h3"]
    pub h3: FloatParam,
    #[id = "h5"]
    pub h5: FloatParam,
    #[id = "h7"]
    pub h7: FloatParam,
    #[id = "h9"]
    pub h9: FloatParam,
    #[id = "h11"]
    pub h11: FloatParam,
    #[id = "hdrive"]
    pub h_drive: FloatParam,
    #[id = "blend"]
    pub blend: FloatParam,
    #[id = "tone"]
    pub tone: FloatParam,
    #[id = "mix"]
    pub mix: FloatParam,
    #[id = "output"]
    pub output: FloatParam,
    /// Oversampling. Not part of presets: it is about the computer, not the sound.
    #[id = "quality"]
    pub quality: EnumParam<QualityParam>,
    /// The host's bypass too: the dry sound, in time (the effect keeps running behind it).
    #[id = "bypass"]
    pub bypass: BoolParam,
    /// The last preset picked, shown in the editor.
    #[persist = "preset"]
    pub preset: Arc<RwLock<String>>,
    #[persist = "editor-state"]
    pub editor_state: Arc<EguiState>,
}

impl OddDiodeParams {
    pub fn harmonics(&self) -> [&FloatParam; 5] {
        [&self.h3, &self.h5, &self.h7, &self.h9, &self.h11]
    }
}

impl Default for OddDiodeParams {
    fn default() -> Self {
        Self {
            up: EnumParam::new("Up diode", DiodeParam::Germanium),
            down: EnumParam::new("Down diode", DiodeParam::Led),
            drive: db("Drive", 18., 36.),
            boost: BoolParam::new("Boost", false),
            up_cap: cap("Up cap"),
            down_cap: cap("Down cap"),
            bias: FloatParam::new("Bias", 0., FloatRange::Linear { min: -100., max: 100. })
                .with_smoother(SmoothingStyle::Linear(30.))
                .with_step_size(0.1)
                .with_unit(" %"),
            h3: percent("3rd", 80.),
            h5: percent("5th", 70.),
            h7: percent("7th", 60.),
            h9: percent("9th", 45.),
            h11: percent("11th", 35.),
            h_drive: db("Harmonics drive", 12., 24.),
            blend: percent("Blend", 35.),
            tone: FloatParam::new("Tone", 8_200., FloatRange::Skewed { min: 800., max: 20_000., factor: FloatRange::skew_factor(-1.8) })
                .with_smoother(SmoothingStyle::Logarithmic(30.))
                .with_value_to_string(formatters::v2s_f32_hz_then_khz(1))
                .with_string_to_value(formatters::s2v_f32_hz_then_khz()),
            mix: FloatParam::new("Mix", 100., FloatRange::Linear { min: 0., max: 100. })
                .with_smoother(SmoothingStyle::Linear(20.))
                .with_step_size(1.)
                .with_unit(" %"),
            output: FloatParam::new(
                "Output",
                util::db_to_gain(-3.),
                FloatRange::Skewed { min: util::db_to_gain(-24.), max: util::db_to_gain(12.), factor: FloatRange::gain_skew_factor(-24., 12.) },
            )
            .with_smoother(SmoothingStyle::Logarithmic(20.))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_gain_to_db(1))
            .with_string_to_value(formatters::s2v_f32_gain_to_db()),
            quality: EnumParam::new("Quality", QualityParam::Low),
            bypass: BoolParam::new("Bypass", false).make_bypass(),
            preset: Arc::new(RwLock::new("Broken Radio".into())),
            editor_state: EguiState::from_size(editor::WIDTH as u32, editor::HEIGHT as u32),
        }
    }
}

/// The controls the engine runs, from plain values (also used by presets and tests).
#[allow(clippy::too_many_arguments)]
pub fn controls(up: DiodeParam, down: DiodeParam, drive_db: f32, up_cap_nf: f32, down_cap_nf: f32, bias: f32, levels: [f32; 5], h_drive_db: f32, blend: f32, tone: f32, mix: f32, output: f32) -> Controls {
    Controls {
        up: Side { kind: up.kind(), cap: up_cap_nf * 1e-9 },
        down: Side { kind: down.kind(), cap: down_cap_nf * 1e-9 },
        drive: util::db_to_gain(drive_db),
        hot: false,
        bias: bias / 100. * 0.6,
        levels: levels.map(|l| l / 100.),
        h_drive: util::db_to_gain(h_drive_db),
        blend: blend / 100.,
        tone,
        mix: mix / 100.,
        output,
    }
}

/// Samples kept for the window's wave.
pub const SCOPE: usize = 4096;

/// What the window shows, written by the audio thread: the input and the output before the
/// auto-gain (left channel).
pub struct Shared {
    pub input: Vec<AtomicU32>,
    pub output: Vec<AtomicU32>,
    pub written: AtomicU64,
}

impl Default for Shared {
    fn default() -> Self {
        Self { input: (0..SCOPE).map(|_| AtomicU32::new(0)).collect(), output: (0..SCOPE).map(|_| AtomicU32::new(0)).collect(), written: AtomicU64::new(0) }
    }
}

impl Shared {
    /// Both, oldest first.
    pub fn read(&self, input: &mut [f32; SCOPE], output: &mut [f32; SCOPE]) {
        let w = self.written.load(Relaxed) as usize;
        for i in 0..SCOPE {
            input[i] = f32::from_bits(self.input[(w + i) % SCOPE].load(Relaxed));
            output[i] = f32::from_bits(self.output[(w + i) % SCOPE].load(Relaxed));
        }
    }
}

pub struct OddDiode {
    params: Arc<OddDiodeParams>,
    shared: Arc<Shared>,
    switch: Switch,
    /// The sound that plays: these change only through `switch`, never in the middle of a wave.
    playing: Playing,
    /// Where the knobs were at the last block, and whether they have jumped to another sound since.
    knobs: [f32; 13],
    jumped: bool,
    channels: usize,
    /// The input delayed by the latency: the window's in line, and the dry sound for bypass.
    late: [[f32; 2]; LATENCY],
    late_pos: usize,
    /// How far bypass has faded in (0..1), and the step per sample (20 ms).
    bypassed: f32,
    fade: f32,
    #[cfg(feature = "demo")]
    demo_t: u64,
}

impl Default for OddDiode {
    fn default() -> Self {
        Self {
            params: Arc::new(OddDiodeParams::default()),
            shared: Arc::new(Shared::default()),
            switch: Switch::new(48_000.),
            playing: Playing::default(),
            knobs: [0.; 13],
            jumped: false,
            channels: 2,
            late: [[0.; 2]; LATENCY],
            late_pos: 0,
            bypassed: 0.,
            fade: 1. / (0.02 * 48_000.),
            #[cfg(feature = "demo")]
            demo_t: 0,
        }
    }
}

/// What can't glide.
#[derive(Clone, Copy, Default, PartialEq)]
struct Playing {
    up: DiodeParam,
    down: DiodeParam,
    boost: bool,
    quality: QualityParam,
}

impl OddDiode {
    fn wanted(&self) -> Playing {
        let p = &self.params;
        Playing { up: p.up.value(), down: p.down.value(), boost: p.boost.value(), quality: p.quality.value() }
    }

    fn floats(&self) -> [&FloatParam; 13] {
        let p = &self.params;
        [&p.drive, &p.up_cap, &p.down_cap, &p.bias, &p.h3, &p.h5, &p.h7, &p.h9, &p.h11, &p.h_drive, &p.blend, &p.tone, &p.mix]
    }

    /// Whether the sound is suddenly another one: a diode, BOOST or HQ changed, or the knobs moved
    /// further since the last block than a hand turns one (a preset). Otherwise the knobs glide.
    fn jump(&mut self) -> bool {
        let now = self.floats().map(|p| p.unmodulated_normalized_value());
        let (mut far, mut moved) = (0., 0);
        for (a, b) in now.iter().zip(&self.knobs) {
            far += (a - b).abs();
            moved += (a != b) as usize;
        }
        self.knobs = now;
        self.wanted() != self.playing || far > 0.15 || (moved >= 3 && far > 0.06)
    }

    /// The knobs as they are, at once.
    fn arrive(&mut self) {
        for p in self.floats().into_iter().chain([&self.params.output]) {
            p.smoothed.reset(p.value());
        }
        self.playing = self.wanted();
        self.knobs = self.floats().map(|p| p.unmodulated_normalized_value());
        self.jumped = false;
    }

    /// The auto-gain for the knobs as they are now.
    fn auto_gain(&self) -> f32 {
        let p = &self.params;
        autogain::auto_gain(p.up.value().index(), p.down.value().index(), boosted(p.drive.value(), p.boost.value()), p.blend.value(), p.up_cap.value(), p.down_cap.value(), p.bias.value(), p.h_drive.value(), &p.harmonics().map(|h| h.value() / 100.))
    }
}

impl Plugin for OddDiode {
    const NAME: &'static str = "ODD DIODE";
    const VENDOR: &'static str = "SpaceKidLabs";
    const URL: &'static str = "https://spacekidlabs.com";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout { main_input_channels: NonZeroU32::new(2), main_output_channels: NonZeroU32::new(2), ..AudioIOLayout::const_default() },
        AudioIOLayout { main_input_channels: NonZeroU32::new(1), main_output_channels: NonZeroU32::new(1), ..AudioIOLayout::const_default() },
    ];

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(self.params.clone(), self.shared.clone())
    }

    /// Projects and DAW presets from before BOOST (up to 0.1.1) don't mention it, and what isn't mentioned
    /// stays as it is: loaded over a BOOST that is on, they would play 24 dB hotter than they were saved.
    fn filter_state(state: &mut PluginState) {
        state.params.entry("boost".into()).or_insert(nih_plug::wrapper::state::ParamValue::Bool(false));
    }

    fn initialize(&mut self, layout: &AudioIOLayout, buffer_config: &BufferConfig, context: &mut impl InitContext<Self>) -> bool {
        self.channels = layout.main_output_channels.map(|c| c.get() as usize).unwrap_or(2).min(2);
        self.switch = Switch::new(buffer_config.sample_rate);
        self.arrive();
        self.switch.engine.set_quality(self.playing.quality.quality());
        self.switch.engine.set_trim(self.auto_gain(), 0);
        self.fade = 1. / (0.02 * buffer_config.sample_rate);
        self.bypassed = if self.params.bypass.value() { 1. } else { 0. };
        context.set_latency_samples(LATENCY as u32);
        true
    }

    fn reset(&mut self) {
        self.switch.reset();
        self.arrive();
        self.switch.engine.set_quality(self.playing.quality.quality());
        self.late = [[0.; 2]; LATENCY];
        self.switch.engine.set_trim(self.auto_gain(), 0);
    }

    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, _context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        self.jumped |= self.jump();
        let params = self.params.clone();
        let p = &params;
        let n = self.channels;
        let bypass = if p.bypass.value() { 1. } else { 0. };
        for (k, mut frame) in buffer.iter_samples().enumerate() {
            // A jump while the last one still fades waits for it, and the sound stays as it is.
            let new = self.jumped && !self.switch.busy();
            if new {
                self.arrive();
                self.switch.begin(self.playing.quality.quality());
            }
            let levels = p.harmonics().map(|h| h.smoothed.next());
            let (drive, up_cap, down_cap, bias, h_drive, blend) =
                (p.drive.smoothed.next(), p.up_cap.smoothed.next(), p.down_cap.smoothed.next(), p.bias.smoothed.next(), p.h_drive.smoothed.next(), p.blend.smoothed.next());
            let Playing { up, down, boost, .. } = self.playing;
            let drive = boosted(drive, boost);
            let mut c = controls(up, down, drive, up_cap, down_cap, bias, levels, h_drive, blend, p.tone.smoothed.next(), p.mix.smoothed.next(), p.output.smoothed.next());
            c.hot = boost;
            if self.jumped {
                c = self.switch.last;
            } else if new || k % 32 == 0 {
                // Auto-gain (as MULTI's DIODE): from the knobs, glided over the next 32 samples.
                self.switch.engine.set_trim(autogain::auto_gain(up.index(), down.index(), drive, blend, up_cap, down_cap, bias, h_drive, &c.levels), if new { 0 } else { 32 });
                self.switch.engine.prepare(&c);
                if new {
                    self.switch.engine.rest(&c);
                }
            }
            let mut x = [0f32; 2];
            for (i, s) in frame.iter_mut().enumerate().take(2) {
                x[i] = engine::sane(*s);
            }
            // `demo` only: a bass line in place of the input, for screenshots.
            #[cfg(feature = "demo")]
            {
                self.demo_t += 1;
                let tt = self.demo_t as f32 / 48_000.;
                let f = 55. * if (tt * 2.) as u32 % 4 == 3 { 1.5 } else { 1. };
                let v = 0.6 * (std::f32::consts::TAU * f * tt).sin() + 0.15 * (std::f32::consts::TAU * 2. * f * tt).sin();
                x = [v, v];
            }
            let fx = self.switch.process(x, n, &c);
            let late = self.late[self.late_pos];
            self.late[self.late_pos] = x;
            self.late_pos = (self.late_pos + 1) % LATENCY;
            // Bypass fades over 20 ms to the dry sound, in time with the effect.
            self.bypassed += (bypass - self.bypassed).clamp(-self.fade, self.fade);
            let b = self.bypassed;
            let y = [fx[0] * (1. - b) + late[0] * b, fx[1] * (1. - b) + late[1] * b];
            // The wave is drawn before the auto-gain: how hard the diodes clip, not how loud it is.
            let shown = self.switch.shown * (1. - b) + late[0] * b;
            for (i, s) in frame.iter_mut().enumerate().take(2) {
                *s = y[i];
            }
            let w = self.shared.written.load(Relaxed);
            self.shared.input[w as usize % SCOPE].store(late[0].to_bits(), Relaxed);
            self.shared.output[w as usize % SCOPE].store(shown.to_bits(), Relaxed);
            self.shared.written.store(w + 1, Relaxed);
        }
        ProcessStatus::Normal
    }
}

impl ClapPlugin for OddDiode {
    const CLAP_ID: &'static str = "com.spacekidlabs.odd-diode";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Diode distortion: its own diode on each side of the wave, plus odd harmonics");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::AudioEffect, ClapFeature::Distortion, ClapFeature::Stereo, ClapFeature::Mono];
}

impl Vst3Plugin for OddDiode {
    const VST3_CLASS_ID: [u8; 16] = *b"SpKLOddDiodeClip";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Fx, Vst3SubCategory::Distortion];
}

nih_export_clap!(OddDiode);
nih_export_vst3!(OddDiode);

// AU through clap-wrapper; scripts/bundle-au.py makes the .component.
#[cfg(target_os = "macos")]
clap_wrapper::export_auv2!();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_from_before_boost_loads_with_it_off() {
        let load = |json: &str| {
            let mut s: PluginState = serde_json::from_str(json).unwrap();
            OddDiode::filter_state(&mut s);
            serde_json::to_value(&s).unwrap()["params"]["boost"]["bool"].clone()
        };
        assert_eq!(load(r#"{"version":"0.1.1","params":{"up":{"i32":2}},"fields":{}}"#), false);
        assert_eq!(load(r#"{"version":"0.1.1","params":{"boost":{"bool":true}},"fields":{}}"#), true);
    }
}
