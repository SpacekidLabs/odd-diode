# ODD DIODE

A SpaceKidLabs diode distortion: a diode clipper with its own diode on each side of the wave, plus odd harmonics.

![ODD DIODE](docs/odd-diode-editor.png)

- **Up** and **Down**: pick the diode for the top and the bottom of the wave: **Silicon** (firm, about 0.6 V), **Germanium** (early and soft, about 0.2 V) or **LED** (late and open, about 1.7 V). Different diodes on each side make it lopsided, and that's the point. Each side has its own **Cap**: bigger is darker.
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

Auto-gain (always on, as in MULTI's DIODE): a fixed gain from the knobs, never from the signal, so Drive, the diodes, Bias, the caps, Blend and the harmonics drive keep about the default sound's loudness. Only the fuzzed sound is scaled (before Mix); the fuzz itself is untouched. It models each side's level from measured tables and adds them as signals; over 756 in-between settings it is 0.13 dB off on average (worst 1.6 dB). The tables run to +60 dB: Drive at the top with BOOST on. The harmonic sliders are not in it. Re-measure with `cargo test --release --lib autogain_table -- --ignored --nocapture`.

The wave is drawn before the auto-gain, so it shows how hard the diodes clip, not how loud the sound is.

BOOST solves the diodes another way (`Clipper::process_hot`): the everyday solver stops after 8 steps, which this far past the knee left loud spikes on bright sounds. With BOOST off, the sound is bit-identical to before it existed.

BYPASS (header, also the host's bypass): fades to the dry sound in 20 ms, in time with the effect, and dims the window.

Settings (the cog in the header) picks the window's colours: Lavender + black (Down in negative, the middle band halfway) or All lavender, the look up to 0.1.1. One choice for every ODD DIODE on the computer, in `settings.json` beside `updates.json`; not in presets or projects.

Standalone window for screenshots: `cargo run --release --features demo --bin odd-diode-demo -- --backend dummy`.

macOS installer: `scripts/make-pkg.sh`.

## License

GPL-3.0-or-later. Third-party material: [THIRD_PARTY.md](THIRD_PARTY.md).
