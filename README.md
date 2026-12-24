# ODD DIODE

A SpaceKidLabs diode distortion: a diode clipper with its own diode on each side of the wave, plus odd harmonics.

![ODD DIODE](docs/odd-diode-editor.png)

- **Up** and **Down**: pick the diode for the top and the bottom of the wave: **Silicon** (firm, about 0.6 V), **Germanium** (early and soft, about 0.2 V) or **LED** (late and open, about 1.7 V). Three more go wrong on purpose: **Hot** (a Schottky that heats up, so loud hits choke and then recover), **Open** (a Schottky whose own capacitor follows the sound: dull when quiet, bright when loud) and **Snap** (a Zener that jumps up at each wave, then falls: thin and biting). Different diodes on each side make it lopsided, and that's the point. Each side has its own **Cap**: bigger is darker.
- **Drive** pushes into the diodes, and **BOOST** pushes 24 dB more on top. **Bias** leans the wave toward one diode.
- **Odd harmonics**: levels for the 3rd, 5th, 7th, 9th and 11th (Chebyshev), with their own **H Drive**.
- **Blend** goes from all diode to all harmonics. Then **Tone**, **Mix** and **Out**.

The window is the wave cut in two. The top half is the Up diode and shows the positive half of the live sound. The bottom half is the Down diode and shows the negative half. The dashed line is the input, and the dotted line shows where each side is clipping.

The diode circuit (an RC low-pass into a diode pair, solved per sample) and the harmonics run 4× oversampled. Latency: 16 samples. Stereo.

The sound was picked by ear in four rounds (NAPKIN "Distortion · ear test"), and the window in four rounds of mockups (NAPKIN "ODD DIODE · mockups", P3 Lavender sheet halves, W3 All ink top bar and knob band).

## Build

```
cargo xtask bundle odd_diode --release
```

Tests: `cargo test --release`. To listen to every factory preset on a 24-bit mono WAV:
`cargo run --release --example render -- in.wav out_dir`.

Quality (the HQ button in the header): 4x oversampling, or 8x while HQ is on, with linear-phase FIR filters, both 16 samples of latency. Not saved in presets. `render` takes a third argument `high`.

Auto-gain (always on, as in MULTI's DIODE): a fixed gain from the knobs, never from the signal, so Drive, the diodes, Bias, the caps, Blend and the harmonics drive keep about the default sound's loudness. Only the fuzzed sound is scaled (before Mix); the fuzz itself is untouched. It models each side's level from measured tables and adds them as signals; over 756 in-between settings it is 0.13 dB off on average (worst 1.6 dB). The tables run to +60 dB: Drive at the top with BOOST on. The pairs with Hot, Open or Snap have tables of their own in `src/autogain_odd.rs` (re-measure and write them with `cargo test --release --lib odd_table -- --ignored`): Hot's level depends on how loud the input is (it chokes on loud sounds only), so its tables are set for the middle of three input levels, against germanium. Over 2268 settings 0.7 dB off on average; the worst are Hot on both sides with a lot of Blend, up to 8.6 dB. The tables know the harmonic sliders only as they start; where other settings of them would come out far too loud (a low H Drive with a high Blend), it is turned down (`src/autogain_sliders.rs`, written by `cargo test --release --lib slider_table -- --ignored`): over 1200 presses of Random the loudest is 4.3 dB over the default sound. Re-measure with `cargo test --release --lib autogain_table -- --ignored --nocapture`.

The wave is drawn before the auto-gain, so it shows how hard the diodes clip, not how loud the sound is.

BOOST solves the diodes another way (`Clipper::process_hot`): the everyday solver stops after 8 steps, which this far past the knee left loud spikes on bright sounds. With BOOST off, the sound is bit-identical to before it existed.

Hot, Open and Snap were picked by ear on 2026-12-24 (NAPKIN "ODD DIODE · new diodes", round 3): things real Schottky and Zener diodes do, made far too strong. They have their own solver (`Clipper::process_odd`, solved all the way); SI, GE and LED pairs never use it and are bit-identical to before (`cargo run --release --example fingerprint`). They come last in the list because projects and presets keep a diode by its number.

Changing the preset, a diode, BOOST or HQ never clicks (`src/switch.rs`): the old sound plays on while the new one settles unheard for 10 ms, then it fades over in 20 ms.

BYPASS (header, also the host's bypass): fades to the dry sound in 20 ms, in time with the effect, and dims the window.

Settings (the cog in the header) picks the window's colours: Lavender + black (Down in negative, the middle band halfway) or All lavender, the look up to 0.1.1. One choice for every ODD DIODE on the computer, in `settings.json` beside `updates.json`; not in presets or projects.

Standalone window for screenshots: `cargo run --release --features demo --bin odd-diode-demo -- --backend dummy`.

macOS installer: `scripts/make-pkg.sh`.

## License

GPL-3.0-or-later. Third-party material: [THIRD_PARTY.md](THIRD_PARTY.md).
