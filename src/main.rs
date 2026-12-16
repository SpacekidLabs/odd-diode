//! Dev only (`--features demo`): ODD DIODE as a standalone app, for screenshots.
fn main() {
    nih_plug::nih_export_standalone::<odd_diode::OddDiode>();
}
