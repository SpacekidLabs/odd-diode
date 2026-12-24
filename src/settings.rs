//! The window's own settings: one choice for every ODD DIODE on this computer, kept in
//! `settings.json` next to the update check's file. Not part of presets or projects.

use crate::update_check::settings_file;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Colours {
    /// Up lavender, Down black, the middle band halfway.
    #[default]
    Split,
    /// The look up to 0.1.1: lavender all over.
    Lavender,
}

impl Colours {
    pub const ALL: [Self; 2] = [Self::Split, Self::Lavender];

    fn key(self) -> &'static str {
        match self {
            Self::Split => "split",
            Self::Lavender => "lavender",
        }
    }
}

/// Shared by every open window in the host, so they all change together.
static COLOURS: AtomicU8 = AtomicU8::new(0);

pub fn colours() -> Colours {
    Colours::ALL[COLOURS.load(Ordering::Relaxed) as usize % 2]
}

/// Reads the saved choice, when a window opens.
pub fn load() {
    if let Some(f) = file() {
        COLOURS.store(read(&f) as u8, Ordering::Relaxed);
    }
}

pub fn set_colours(c: Colours) {
    COLOURS.store(c as u8, Ordering::Relaxed);
    if let Some(f) = file() {
        write(&f, c);
    }
}

fn file() -> Option<PathBuf> {
    settings_file("ODD DIODE").map(|f| f.with_file_name("settings.json"))
}

fn read(file: &Path) -> Colours {
    let v = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    let key = v.as_ref().and_then(|v| v.get("colours")).and_then(|k| k.as_str());
    Colours::ALL.into_iter().find(|c| Some(c.key()) == key).unwrap_or_default()
}

fn write(file: &Path, c: Colours) {
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, serde_json::json!({ "colours": c.key() }).to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_survive_saving_and_junk_gives_the_default() {
        let dir = std::env::temp_dir().join(format!("odd-diode-settings-{}", std::process::id()));
        let file = dir.join("settings.json");
        assert_eq!(read(&file), Colours::Split);
        for c in Colours::ALL {
            write(&file, c);
            assert_eq!(read(&file), c);
        }
        for junk in ["", "{}", "not json", r#"{"colours":"green"}"#, r#"{"colours":3}"#] {
            std::fs::write(&file, junk).unwrap();
            assert_eq!(read(&file), Colours::Split);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
