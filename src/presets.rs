//! Presets. Factory ones are built in; Save writes the user's own as small JSON files
//! (same scheme as BAD MIC and FAX).

use crate::{DiodeParam, OddDiodeParams};
use nih_plug::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    #[serde(skip)]
    pub name: &'static str,
    /// 0 silicon, 1 germanium, 2 LED, 3 hot, 4 open, 5 snap.
    pub up: usize,
    pub down: usize,
    /// As the controls show them: dB, nF, %, Hz.
    pub drive: f32,
    /// Presets saved before BOOST have it off.
    #[serde(default)]
    pub boost: bool,
    pub up_cap: f32,
    pub down_cap: f32,
    pub bias: f32,
    pub levels: [f32; 5],
    pub h_drive: f32,
    pub blend: f32,
    pub tone: f32,
    pub mix: f32,
    pub output_db: f32,
}

const S: usize = 0;
const G: usize = 1;
const L: usize = 2;
const H: usize = 3;
const O: usize = 4;
const N: usize = 5;

#[allow(clippy::too_many_arguments)]
const fn q(name: &'static str, up: usize, down: usize, drive: f32, caps: (f32, f32), bias: f32, levels: [f32; 5], h_drive: f32, blend: f32, tone: f32) -> Preset {
    Preset { name, up, down, drive, boost: false, up_cap: caps.0, down_cap: caps.1, bias, levels, h_drive, blend, tone, mix: 100., output_db: -3. }
}

pub const FACTORY: &[Preset] = &[
    q("Broken Radio", G, L, 18., (22., 22.), 0., [80., 70., 60., 45., 35.], 12., 35., 8_200.),
    q("Germanium Fuzz", G, G, 30., (22., 22.), 0., [60., 40., 20., 0., 0.], 10., 0., 9_000.),
    q("Lopsided", S, L, 20., (22., 22.), 25., [50., 30., 0., 0., 0.], 8., 10., 10_000.),
    q("Hollow", S, S, 12., (22., 22.), 0., [90., 70., 50., 0., 0.], 14., 70., 7_000.),
    q("Metal Teeth", L, L, 24., (15., 15.), 0., [0., 30., 60., 70., 60.], 16., 60., 12_000.),
    q("Odd Ladder", G, L, 10., (22., 22.), 0., [80., 70., 60., 50., 40.], 18., 100., 9_500.),
    q("Warm Edge", S, G, 8., (47., 47.), 0., [40., 20., 0., 0., 0.], 6., 10., 6_000.),
    q("Drum Crush", G, L, 28., (10., 68.), -30., [70., 50., 30., 20., 10.], 14., 25., 12_000.),
    q("Dark Bass", G, L, 22., (100., 100.), 10., [60., 40., 20., 0., 0.], 10., 20., 3_000.),
    q("Bell Tops", L, S, 16., (22., 22.), 0., [20., 40., 60., 80., 70.], 12., 50., 11_000.),
    // With hot, open and snap, picked by ear on 2026-12-24 (NAPKIN "ODD DIODE · new presets").
    q("Hot Drums", H, H, 30., (22., 22.), 0., [60., 40., 20., 0., 0.], 10., 0., 12_000.),
    q("Wide Open", O, O, 30., (22., 22.), 0., [60., 40., 20., 0., 0.], 10., 0., 12_000.),
    Preset { boost: true, output_db: -5., ..q("Snapback", G, N, 18.5, (22., 22.), 0., [60., 40., 20., 0., 0.], 10., 0., 12_000.) },
    Preset { boost: true, ..q("Short Fuse", H, N, 18.5, (22., 22.), 0., [60., 40., 20., 0., 0.], 10., 0., 12_000.) },
    q("Wasp", N, N, 30., (6., 6.), 0., [20., 50., 70., 60., 40.], 14., 30., 14_000.),
    Preset { output_db: -4.5, ..q("Slow Burn", H, L, 26., (47., 22.), 20., [70., 40., 20., 0., 0.], 10., 20., 8_000.) },
    q("Muffled", O, S, 22., (68., 68.), 0., [50., 30., 0., 0., 0.], 8., 10., 7_000.),
    q("Worn Out", H, O, 34., (33., 47.), -20., [80., 60., 40., 20., 0.], 14., 25., 4_500.),
];

/// What the controls say now, as a preset.
pub fn capture(p: &OddDiodeParams) -> Preset {
    Preset {
        name: "",
        up: p.up.value().index(),
        down: p.down.value().index(),
        drive: p.drive.value(),
        boost: p.boost.value(),
        up_cap: p.up_cap.value(),
        down_cap: p.down_cap.value(),
        bias: p.bias.value(),
        levels: p.harmonics().map(|h| h.value()),
        h_drive: p.h_drive.value(),
        blend: p.blend.value(),
        tone: p.tone.value(),
        mix: p.mix.value(),
        output_db: util::gain_to_db(p.output.value()),
    }
}

pub fn apply(setter: &ParamSetter, p: &OddDiodeParams, q: &Preset) {
    fn set(setter: &ParamSetter, param: &FloatParam, v: f32) {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, v);
        setter.end_set_parameter(param);
    }
    for (param, v) in [(&p.up, q.up), (&p.down, q.down)] {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, DiodeParam::from_index(v));
        setter.end_set_parameter(param);
    }
    set(setter, &p.drive, q.drive);
    setter.begin_set_parameter(&p.boost);
    setter.set_parameter(&p.boost, q.boost);
    setter.end_set_parameter(&p.boost);
    set(setter, &p.up_cap, q.up_cap);
    set(setter, &p.down_cap, q.down_cap);
    set(setter, &p.bias, q.bias);
    for (h, v) in p.harmonics().iter().zip(q.levels) {
        set(setter, h, v);
    }
    set(setter, &p.h_drive, q.h_drive);
    set(setter, &p.blend, q.blend);
    set(setter, &p.tone, q.tone);
    set(setter, &p.mix, q.mix);
    set(setter, &p.output, util::db_to_gain(q.output_db));
}

/// The settings the engine runs for a preset.
pub fn controls(q: &Preset) -> crate::engine::Controls {
    let c = crate::controls(
        DiodeParam::from_index(q.up),
        DiodeParam::from_index(q.down),
        crate::boosted(q.drive, q.boost),
        q.up_cap,
        q.down_cap,
        q.bias,
        q.levels,
        q.h_drive,
        q.blend,
        q.tone,
        q.mix,
        util::db_to_gain(q.output_db),
    );
    crate::engine::Controls { hot: q.boost, ..c }
}

/// The auto-gain for a preset (see `autogain`).
pub fn trim(q: &Preset) -> f32 {
    crate::autogain::auto_gain(q.up, q.down, crate::boosted(q.drive, q.boost), q.blend, q.up_cap, q.down_cap, q.bias, q.h_drive, &q.levels.map(|l| l / 100.))
}

const EXTENSION: &str = "odddiodepreset";
const MAX_FILE: u64 = 64 * 1024;

#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    name: String,
    preset: Preset,
}

pub fn to_json(name: &str, p: &Preset) -> String {
    serde_json::to_string_pretty(&File { format: "odd-diode-preset".into(), version: 1, name: name.into(), preset: p.clone() }).unwrap_or_default()
}

pub fn from_json(text: &str) -> Option<(String, Preset)> {
    let f: File = serde_json::from_str(text).ok()?;
    let p = f.preset;
    let ok = f.format == "odd-diode-preset"
        && p.up < DiodeParam::ALL.len()
        && p.down < DiodeParam::ALL.len()
        && [p.drive, p.up_cap, p.down_cap, p.bias, p.h_drive, p.blend, p.tone, p.mix, p.output_db].iter().chain(p.levels.iter()).all(|v| v.is_finite());
    ok.then_some((f.name, p))
}

pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub preset: Preset,
}

/// `~/Library/Audio/Presets/SpaceKidLabs/ODD DIODE` on macOS,
/// `%APPDATA%\Audio\Presets\SpaceKidLabs\ODD DIODE` on Windows,
/// `~/.local/share/SpaceKidLabs/ODD DIODE/Presets` elsewhere.
fn user_folder() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Audio/Presets/SpaceKidLabs/ODD DIODE"))
    } else if cfg!(target_os = "windows") {
        var("APPDATA")
            .or_else(|| var("USERPROFILE").map(|u| u.join("AppData").join("Roaming")))
            .map(|a| a.join("Audio").join("Presets").join("SpaceKidLabs").join("ODD DIODE"))
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share"))).map(|d| d.join("SpaceKidLabs/ODD DIODE/Presets"))
    }
}

/// The user's own presets.
pub struct Library {
    dir: Option<PathBuf>,
    pub entries: Vec<Entry>,
}

impl Library {
    pub fn user() -> Self {
        Self::at_dir(user_folder())
    }

    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self::at_dir(Some(dir.into()))
    }

    fn at_dir(dir: Option<PathBuf>) -> Self {
        let mut l = Self { dir, entries: Vec::new() };
        l.refresh();
        l
    }

    pub fn refresh(&mut self) {
        self.entries.clear();
        let Some(files) = self.dir.as_ref().and_then(|d| fs::read_dir(d).ok()) else {
            return;
        };
        for path in files.flatten().map(|f| f.path()) {
            let ok = path.extension().is_some_and(|e| e == EXTENSION) && fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= MAX_FILE);
            if let Some((name, preset)) = ok.then(|| fs::read_to_string(&path).ok().and_then(|t| from_json(&t))).flatten() {
                self.entries.push(Entry { name, path, preset });
            }
        }
        self.entries.sort_by_key(|e| e.name.to_lowercase());
    }

    /// Saves (replacing one of the same name); returns its index.
    pub fn save(&mut self, name: &str, p: &Preset) -> Option<usize> {
        let name: String = name.trim().trim_end_matches('*').trim().chars().filter(|c| !c.is_control()).take(40).collect();
        if name.is_empty() {
            return None;
        }
        let file: String = name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect();
        let dir = self.dir.clone()?;
        fs::create_dir_all(&dir).ok()?;
        let path = dir.join(format!("{}.{EXTENSION}", file.trim()));
        fs::write(&path, to_json(&name, p)).ok()?;
        self.refresh();
        self.entries.iter().position(|e| e.path == path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;

    /// A preset's sound on a bass tone, sampled; with the auto-gain, as the plugin plays it.
    fn sound(p: &Preset) -> Vec<f32> {
        let mut e = Engine::new(48_000.);
        let c = controls(p);
        e.set_trim(trim(p), 0);
        e.prepare(&c);
        let mut out = Vec::new();
        for t in 0..48_000 {
            let tt = t as f32 / 48_000.;
            let x = 0.5 * (std::f32::consts::TAU * 82.4 * tt).sin() * (0.6 + 0.4 * (tt * 3.).sin());
            let y = e.process([x, x], 2, &c)[0];
            assert!(y.is_finite());
            if t > 12_000 && t % 32 == 0 {
                out.push(y);
            }
        }
        out
    }

    #[test]
    fn factory_presets_all_sound_and_differ() {
        let sounds: Vec<Vec<f32>> = FACTORY.iter().map(sound).collect();
        for (i, a) in sounds.iter().enumerate() {
            let rms = (a.iter().map(|v| v * v).sum::<f32>() / a.len() as f32).sqrt();
            println!("{:16} {:5.1} dB", FACTORY[i].name, 20. * rms.log10());
            // A loud held note keeps hot diodes hot, so both sides choke: about -34 dB. Played notes and
            // drums come out as loud as the other presets.
            let least = if FACTORY[i].up == H && FACTORY[i].down == H { 0.01 } else { 0.05 };
            assert!(rms > least && rms < 0.7, "{} level {rms}", FACTORY[i].name);
            for (j, b) in sounds.iter().enumerate().skip(i + 1) {
                let diff: f32 = a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum();
                assert!(diff > 1., "{} and {} sound the same", FACTORY[i].name, FACTORY[j].name);
            }
        }
        let mut names: Vec<_> = FACTORY.iter().map(|q| q.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), FACTORY.len());
    }

    #[test]
    fn a_preset_survives_json_and_saving() {
        let dir = std::env::temp_dir().join(format!("odd-diode-presets-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut lib = Library::at(&dir);
        let p = Preset { name: "", ..FACTORY[7].clone() };
        let i = lib.save("My crush*", &p).unwrap();
        assert_eq!(lib.entries[i].name, "My crush");
        assert_eq!(lib.entries[i].preset, p);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_preset_from_before_boost_loads_with_it_off() {
        let p = FACTORY[7].clone();
        let old = to_json("Old", &p).replace("\"boost\": false,", "");
        assert!(!old.contains("boost"));
        let (_, q) = from_json(&old).unwrap();
        assert_eq!(q, Preset { name: "", ..p.clone() });
        let on = Preset { boost: true, ..q };
        assert_eq!(from_json(&to_json("On", &on)).unwrap().1, on);
    }

    #[test]
    fn every_diode_keeps_its_number() {
        // Presets and projects hold these numbers: never reorder them.
        let names = ["Silicon", "Germanium", "Led", "Hot", "Open", "Snap"];
        for (i, d) in DiodeParam::ALL.iter().enumerate() {
            assert_eq!((format!("{d:?}").as_str(), d.index(), DiodeParam::from_index(i)), (names[i], i, *d));
            let p = Preset { up: i, down: 5 - i, ..FACTORY[0].clone() };
            let (_, back) = from_json(&to_json("x", &p)).unwrap();
            assert_eq!((back.up, back.down), (i, 5 - i));
        }
        assert!(from_json(&to_json("x", &Preset { up: 6, ..FACTORY[0].clone() })).is_none());
    }

    #[test]
    fn junk_files_are_ignored() {
        assert!(from_json("{}").is_none());
        assert!(from_json(r#"{"format":"bad-mic-preset","version":1,"name":"x"}"#).is_none());
    }
}
