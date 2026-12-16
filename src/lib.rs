//! ODD DIODE (VST3 / CLAP / AU): a diode clipper with its own diode on each side of the wave
//! (silicon, germanium or LED), plus odd harmonics (3rd to 11th), blended. Stereo.
//! The sound comes from the 2026-12-16 ear test; the window from NAPKIN "ODD DIODE · mockups"
//! round 3, E5 Soft: the top half of the window is the Up diode and the positive half of the
//! wave, the bottom half the Down diode and the negative half, the harmonics on the zero line.

use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use std::sync::{
    atomic::{AtomicU32, AtomicU64, Ordering::Relaxed},
    Arc, RwLock,
};

pub mod diode;
pub mod dsp;
mod editor;
pub mod engine;
pub mod presets;
mod update_check;

use diode::{Kind, Quality, Side, LATENCY};
use engine::{Controls, Engine};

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

fn cap(name: &str) -> FloatParam {
    FloatParam::new(name, 22., FloatRange::Skewed { min: 1., max: 150., factor: FloatRange::skew_factor(-1.5) })
        .with_smoother(SmoothingStyle::Logarithmic(30.))
        .with_step_size(0.1)
        .with_unit(" nF")
}

#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiodeParam {
    #[name = "Silicon"]
    Silicon,
    #[name = "Germanium"]
    Germanium,
    #[name = "LED"]
    Led,
}

#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum QualityParam {
    /// 4x oversampling.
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
    pub const ALL: [DiodeParam; 3] = [DiodeParam::Silicon, DiodeParam::Germanium, DiodeParam::Led];
    pub fn kind(self) -> Kind {
        match self {
            DiodeParam::Silicon => Kind::Silicon,
            DiodeParam::Germanium => Kind::Germanium,
            DiodeParam::Led => Kind::Led,
        }
    }
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn from_index(i: usize) -> Self {
        Self::ALL[i.min(2)]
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
    /// Broken mode: a cracked diode that latches (NAPKIN "ODD DIODE · broken mode", 09 STUCK).
    #[id = "stuck"]
    pub stuck: FloatParam,
    /// Oversampling. Not part of presets: it is about the computer, not the sound.
    #[id = "quality"]
    pub quality: EnumParam<QualityParam>,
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
            stuck: FloatParam::new("Stuck", 0., FloatRange::Linear { min: 0., max: 100. })
                .with_smoother(SmoothingStyle::Linear(20.))
                .with_step_size(1.)
                .with_unit(" %"),
            quality: EnumParam::new("Quality", QualityParam::Low),
            preset: Arc::new(RwLock::new("Broken Radio".into())),
            editor_state: EguiState::from_size(editor::WIDTH as u32, editor::HEIGHT as u32),
        }
    }
}

/// The controls the engine runs, from plain values (also used by presets and tests).
#[allow(clippy::too_many_arguments)]
/// `stuck` is in % (100 % = the diode latches for 6 ms).
pub fn controls(up: DiodeParam, down: DiodeParam, drive_db: f32, up_cap_nf: f32, down_cap_nf: f32, bias: f32, levels: [f32; 5], h_drive_db: f32, blend: f32, tone: f32, mix: f32, output: f32, stuck: f32) -> Controls {
    Controls {
        up: Side { kind: up.kind(), cap: up_cap_nf * 1e-9 },
        down: Side { kind: down.kind(), cap: down_cap_nf * 1e-9 },
        drive: util::db_to_gain(drive_db),
        bias: bias / 100. * 0.6,
        levels: levels.map(|l| l / 100.),
        h_drive: util::db_to_gain(h_drive_db),
        blend: blend / 100.,
        tone,
        mix: mix / 100.,
        output,
        stuck: stuck / 100. * STUCK_MAX,
    }
}

/// The longest Stuck latch, seconds.
pub const STUCK_MAX: f32 = 0.006;

/// Samples kept for the window's wave.
pub const SCOPE: usize = 4096;

/// What the window shows, written by the audio thread: the input and the output (left channel).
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
    engine: Engine,
    channels: usize,
    /// The input delayed by the latency, so the window's in and out line up.
    late: [f32; LATENCY],
    late_pos: usize,
    #[cfg(feature = "demo")]
    demo_t: u64,
}

impl Default for OddDiode {
    fn default() -> Self {
        Self {
            params: Arc::new(OddDiodeParams::default()),
            shared: Arc::new(Shared::default()),
            engine: Engine::new(48_000.),
            channels: 2,
            late: [0.; LATENCY],
            late_pos: 0,
            #[cfg(feature = "demo")]
            demo_t: 0,
        }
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

    fn initialize(&mut self, layout: &AudioIOLayout, buffer_config: &BufferConfig, context: &mut impl InitContext<Self>) -> bool {
        self.channels = layout.main_output_channels.map(|c| c.get() as usize).unwrap_or(2).min(2);
        self.engine = Engine::new(buffer_config.sample_rate);
        context.set_latency_samples(LATENCY as u32);
        true
    }

    fn reset(&mut self) {
        self.engine.reset();
        self.late = [0.; LATENCY];
    }

    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, _context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let p = &self.params;
        let n = self.channels;
        let (up, down) = (p.up.value(), p.down.value());
        self.engine.set_quality(p.quality.value().quality());
        for (k, mut frame) in buffer.iter_samples().enumerate() {
            let levels = p.harmonics().map(|h| h.smoothed.next());
            let c = controls(
                up,
                down,
                p.drive.smoothed.next(),
                p.up_cap.smoothed.next(),
                p.down_cap.smoothed.next(),
                p.bias.smoothed.next(),
                levels,
                p.h_drive.smoothed.next(),
                p.blend.smoothed.next(),
                p.tone.smoothed.next(),
                p.mix.smoothed.next(),
                p.output.smoothed.next(),
                p.stuck.smoothed.next(),
            );
            if k % 32 == 0 {
                self.engine.prepare(&c);
            }
            let mut x = [0f32; 2];
            for (i, s) in frame.iter_mut().enumerate().take(2) {
                x[i] = *s;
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
            let y = self.engine.process(x, n, &c);
            for (i, s) in frame.iter_mut().enumerate().take(2) {
                *s = y[i];
            }
            let late = self.late[self.late_pos];
            self.late[self.late_pos] = x[0];
            self.late_pos = (self.late_pos + 1) % LATENCY;
            let w = self.shared.written.load(Relaxed);
            self.shared.input[w as usize % SCOPE].store(late.to_bits(), Relaxed);
            self.shared.output[w as usize % SCOPE].store(y[0].to_bits(), Relaxed);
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
