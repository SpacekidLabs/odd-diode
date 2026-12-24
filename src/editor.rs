//! ODD DIODE's window, from NAPKIN "ODD DIODE · mockups" (sketch-1797409700): the halves from
//! round 4, P3 Lavender sheet; the top bar and the middle band from round 8, W3 All ink + black
//! knobs.
//!
//! Black rules under the top bar and around the middle band. Two sets of colours, picked in
//! Settings: Up in black on lavender with Down its negative and the middle band halfway, or the
//! first look, lavender all over. The top half is the Up diode and shows only the positive half of
//! the live output; the bottom half is the Down diode and shows the negative half. Each wave is drawn as
//! nested contour lines inside a chamfered grid frame, the input dashed, and a dotted line marks
//! where each side is clipping now. The zero band (tall since NAPKIN "ODD DIODE · bigger controls",
//! layout B) holds Drive, the biggest knob, with BOOST beside it, then the odd harmonics with H
//! Drive, Blend, Tone, Mix and Output as black knobs. Header: title, BYPASS, HQ, ‹ preset › on an
//! underline, Save, Random, Settings.
//!
//! Laid out at 1200 × 640 points and zoomed to the window.

use crate::dsp::Rng;
use crate::presets::{self, Library, Preset, FACTORY};
use crate::settings::{self, Colours};
use crate::update_check::{BannerStyle, UpdateCheck};
use crate::{DiodeParam, OddDiodeParams, QualityParam, Shared, BOOST_DB, SCOPE};
use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, egui::*, EguiState};
use std::sync::Arc;
use std::time::Duration;

pub const WIDTH: f32 = 1020.;
pub const HEIGHT: f32 = 544.;
/// The layout's own size; the window zooms it.
const LAYOUT_W: f32 = 1200.;
const MIN_WIDTH: f32 = 760.;
const MAX_WIDTH: f32 = 1800.;

/// Charcoal.
const BG: Color32 = Color32::from_rgb(0x16, 0x17, 0x19);
/// Cream type on charcoal.
const CREAM: Color32 = Color32::from_rgb(0xee, 0xe9, 0xdc);
const DIM: Color32 = Color32::from_rgb(0x8d, 0x8b, 0x93);
const LIME: Color32 = Color32::from_rgb(0xc9, 0xe6, 0x5c);
/// The Up sheet and the top bar.
const LAV: Color32 = Color32::from_rgb(0xb9, 0x9b, 0xe8);
/// Engraving ink on the sheets, and its quiet text.
const INK: Color32 = Color32::from_rgb(0x16, 0x17, 0x19);
const INK_DIM: Color32 = Color32::from_rgb(0x3d, 0x2f, 0x55);
/// Box lines on charcoal.
const LINE: Color32 = Color32::from_rgb(0x2c, 0x2d, 0x31);
/// Quiet ink on the top bar.
const INK_SOFT: Color32 = Color32::from_rgb(0x5e, 0x4a, 0x85);

/// One part of the window: its paper, the ink on it, and the ink of its labels.
#[derive(Clone, Copy)]
struct Sheet {
    paper: Color32,
    ink: Color32,
    quiet: Color32,
}

/// The colours of the window under the top bar, picked in Settings.
#[derive(Clone, Copy)]
struct Look {
    up: Sheet,
    down: Sheet,
    band: Sheet,
    /// The unlit part of a knob's ring.
    ring: Color32,
}

const UP: Sheet = Sheet { paper: LAV, ink: INK, quiet: INK_DIM };
/// Down is Up's negative, and the middle band, which works on both, is halfway between their papers
/// (NAPKIN "ODD DIODE · bigger controls", rounds 2 and 3, both 3).
const SPLIT: Look = Look {
    up: UP,
    down: Sheet { paper: INK, ink: LAV, quiet: LAV },
    band: Sheet { paper: Color32::from_rgb(0x68, 0x59, 0x7f), ink: Color32::from_rgb(0xef, 0xe6, 0xfd), quiet: Color32::from_rgb(0xd6, 0xc4, 0xf3) },
    ring: Color32::from_rgb(0x4a, 0x3f, 0x5e),
};
/// The first look: black ink all over, the Down sheet a shade deeper.
const LAVENDER: Look = Look {
    up: UP,
    down: Sheet { paper: Color32::from_rgb(0xa8, 0x88, 0xdd), ..UP },
    band: UP,
    ring: Color32::from_rgb(0x8f, 0x74, 0xc6),
};

fn look_of(c: Colours) -> Look {
    match c {
        Colours::Split => SPLIT,
        Colours::Lavender => LAVENDER,
    }
}

fn look() -> Look {
    look_of(settings::colours())
}

// ---------------------------------------------------------------- layout (points)
const HEAD: f32 = 64.;
/// Left edge of the BYPASS button in the top bar.
const BYPASS_X: f32 = 511. + RIGHT;
/// Left edge of the HQ button, between BYPASS and the preset.
const HQ_X: f32 = 623. + RIGHT;
/// The top bar's controls moved right by this when the logo went beside the title (logo pick A),
/// less one button's room for Settings.
const RIGHT: f32 = 65.;
const ZERO_TOP: f32 = 264.;
const ZERO_BOT: f32 = 440.;
const BOTTOM: f32 = 640.;
/// How tall a full-scale half-wave is drawn.
const HALF_H: f32 = 176.;
/// The wave frames: 26 cells of 32 points wide, standing on the zero band, right edge under the
/// last button of the top bar.
const FRAME_X: f32 = 344.;
const FRAME_W: f32 = 832.;
const FRAME_H: f32 = 184.;
/// The top bar's centre line, and where its underline starts.
const HEAD_MID: f32 = 30.;
const HEAD_FOOT: f32 = 45.;

/// The nearest edge of a whole pixel.
fn on_pixel(ui: &Ui, v: f32) -> f32 {
    let k = ui.ctx().pixels_per_point();
    (v * k).round() / k
}

/// The window's black rules are 2 points; this is that in whole pixels.
fn line_width(ui: &Ui) -> f32 {
    let k = ui.ctx().pixels_per_point();
    (2. * k).round().max(1.) / k
}

/// `text`, cut with an ellipsis so it fits `width`.
fn fit(ui: &Ui, text: &str, font: FontId, width: f32) -> String {
    let w = |t: &str| ui.painter().layout_no_wrap(t.to_string(), font.clone(), INK).size().x;
    if w(text) <= width {
        return text.to_string();
    }
    let mut cut: Vec<char> = text.chars().collect();
    while !cut.is_empty() && w(&format!("{}…", cut.iter().collect::<String>().trim_end())) > width {
        cut.pop();
    }
    format!("{}…", cut.iter().collect::<String>().trim_end())
}

#[derive(Default)]
enum Popup {
    #[default]
    None,
    Menu,
    Save(String),
    Settings,
}

struct View {
    input: Box<[f32; SCOPE]>,
    output: Box<[f32; SCOPE]>,
    /// How far each side reaches now (slow fall), for the clip lines.
    reach: [f32; 2],
    library: Library,
    popup: Popup,
    loaded: Option<Preset>,
    rng: Rng,
}

pub fn create(p: Arc<OddDiodeParams>, shared: Arc<Shared>) -> Option<Box<dyn Editor>> {
    settings::load();
    let window = p.editor_state.clone();
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(1);
    let view = View {
        input: Box::new([0.; SCOPE]),
        output: Box::new([0.; SCOPE]),
        reach: [0.; 2],
        library: Library::user(),
        popup: Popup::None,
        loaded: None,
        rng: Rng::new(seed),
    };
    create_egui_editor(
        p.editor_state.clone(),
        (view, UpdateCheck::new("odd-diode", "ODD DIODE", env!("CARGO_PKG_VERSION"))),
        |ctx, _| style(ctx),
        move |ctx, setter, (view, update)| {
            ctx.request_repaint_after(Duration::from_millis(40));
            let zoom = zoom_for(window.size().0);
            if (ctx.zoom_factor() - zoom).abs() > f32::EPSILON {
                ctx.set_zoom_factor(zoom);
            }
            if view.loaded.is_none() {
                let name = p.preset.read().map(|n| n.trim_end_matches('*').to_string()).unwrap_or_default();
                view.loaded = find(&view.library, &name).or_else(|| Some(presets::capture(&p)));
            }
            CentralPanel::default().frame(Frame::NONE.fill(BG)).show(ctx, |ui| show(ui, setter, &p, &shared, view));
            resize_corner(ctx, &window);
            update.show(ctx, BannerStyle { fill: LAV, ink: INK, accent: INK, line: INK_SOFT });
        },
    )
}

fn find(library: &Library, name: &str) -> Option<Preset> {
    FACTORY.iter().find(|q| q.name == name).cloned().or_else(|| library.entries.iter().find(|e| e.name == name).map(|e| e.preset.clone()))
}

fn style(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("inter".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/inter-latin-800-normal.ttf"))));
    fonts.font_data.insert("wide".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/archivo-expanded-bold.ttf"))));
    fonts.font_data.insert("mono".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/space-mono-latin-400-normal.ttf"))));
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "inter".into());
    fonts.families.insert(FontFamily::Name("wide".into()), vec!["wide".into(), "inter".into()]);
    fonts.families.insert(FontFamily::Name("mono".into()), vec!["mono".into()]);
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "mono".into());
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style()).clone();
    style.visuals = Visuals::dark();
    style.visuals.override_text_color = Some(CREAM);
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = BG;
    style.visuals.window_stroke = Stroke::new(1., LIME);
    style.visuals.window_corner_radius = CornerRadius::ZERO;
    style.visuals.extreme_bg_color = LINE;
    style.visuals.selection.bg_fill = LIME;
    style.visuals.selection.stroke = Stroke::new(1., INK);
    style.visuals.widgets.inactive.weak_bg_fill = LINE;
    style.visuals.widgets.inactive.corner_radius = CornerRadius::ZERO;
    style.visuals.widgets.hovered.weak_bg_fill = LIME;
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1., INK);
    style.visuals.widgets.hovered.corner_radius = CornerRadius::ZERO;
    style.visuals.widgets.active.corner_radius = CornerRadius::ZERO;
    ctx.set_style(style);
}

/// Inter ExtraBold: labels and small numbers.
fn bold(size: f32) -> FontId {
    FontId::proportional(size)
}
/// Archivo Expanded Bold: the poster type.
fn wide(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("wide".into()))
}

/// Text with extra space between letters (the poster's tracked capitals). Returns its rect.
fn spaced(ui: &Ui, pos: Pos2, align: Align2, text: &str, font: FontId, color: Color32, track: f32) -> Rect {
    let painter = ui.painter();
    let glyphs: Vec<_> = text.chars().map(|c| painter.layout_no_wrap(c.to_string(), font.clone(), color)).collect();
    let w: f32 = glyphs.iter().map(|g| g.size().x).sum::<f32>() + track * (glyphs.len().max(1) - 1) as f32;
    let h = glyphs.iter().map(|g| g.size().y).fold(0., f32::max);
    let rect = align.anchor_size(pos, vec2(w, h));
    let mut x = rect.left();
    for g in glyphs {
        let gw = g.size().x;
        painter.galley(pos2(x, rect.top()), g, color);
        x += gw + track;
    }
    rect
}

/// A rectangle with its top-left and bottom-right corners cut off (the poster's frames).
fn cham(r: Rect, c: f32) -> Vec<Pos2> {
    vec![pos2(r.left() + c, r.top()), r.right_top(), pos2(r.right(), r.bottom() - c), pos2(r.right() - c, r.bottom()), r.left_bottom(), pos2(r.left(), r.top() + c)]
}

fn cham_fill(ui: &Ui, r: Rect, c: f32, fill: Color32) {
    ui.painter().add(Shape::convex_polygon(cham(r, c), fill, Stroke::NONE));
}

fn cham_stroke(ui: &Ui, r: Rect, c: f32, stroke: Stroke) {
    ui.painter().add(Shape::closed_line(cham(r.shrink(stroke.width / 2.), c), stroke));
}

/// Points → this frame's screen.
#[derive(Clone, Copy)]
struct At(Vec2);
impl At {
    fn r(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(x, y) + self.0, vec2(w, h))
    }
    fn p(&self, x: f32, y: f32) -> Pos2 {
        pos2(x, y) + self.0
    }
}

/// The SpaceKidLabs logo: the Lissajous mark and the wordmark, as in the sister plugins.
fn spacekidlabs(ui: &Ui, at: Pos2, s: f32, ink: Color32) -> f32 {
    let p = |x: f32, y: f32| pos2(at.x + (x - 16.) * s, at.y + (y - 40.) * s);
    let mark: Vec<Pos2> = (0..=240)
        .map(|i| {
            let t = std::f32::consts::TAU * i as f32 / 240.;
            p(40. + 24. * (3. * t).cos(), 40. + 24. * (2. * t).sin())
        })
        .collect();
    ui.painter().add(Shape::line(mark, Stroke::new(1.25, ink)));
    let mut right = at.x;
    for (word, size, track, base) in [("SPACEKID", 32., 0.1, 41.92), ("LABS", 16., 1.15, 61.12)] {
        let pitch = size * (0.612 + track);
        for (i, c) in word.chars().enumerate() {
            let g = ui.painter().layout_no_wrap(c.to_string(), FontId::new(size * s, FontFamily::Name("mono".into())), ink);
            let baseline = g.rows.first().and_then(|r| r.glyphs.first()).map_or(0., |gl| gl.pos.y);
            let pos = p(91.2 + pitch * i as f32, base) - vec2(0., baseline);
            right = right.max(pos.x + g.size().x);
            ui.painter().galley(pos, g, ink);
        }
    }
    right
}

/// Drags a parameter: sideways for sliders, up/down for bars and numbers. Double-click resets,
/// scroll nudges, Shift is fine.
fn drag(ui: &mut Ui, rect: Rect, id: &str, p: &FloatParam, setter: &ParamSetter, vertical: bool, hint: &str) -> Response {
    let response = ui.interact(rect, Id::new(("drag", id)), Sense::click_and_drag());
    let drag_id = response.id.with("v");
    if response.drag_started() {
        setter.begin_set_parameter(p);
        ui.data_mut(|d| d.insert_temp(drag_id, p.unmodulated_normalized_value()));
    }
    if response.dragged() {
        let fine = if ui.input(|i| i.modifiers.shift) { 0.15 } else { 1. };
        let d = response.drag_delta();
        let span = if vertical { rect.height().max(120.) } else { rect.width() };
        let step = if vertical { -d.y } else { d.x } / span * fine;
        let v = (ui.data(|d| d.get_temp::<f32>(drag_id)).unwrap_or(0.) + step).clamp(0., 1.);
        ui.data_mut(|d| d.insert_temp(drag_id, v));
        setter.set_parameter_normalized(p, v);
    }
    if response.drag_stopped() {
        setter.end_set_parameter(p);
    }
    // A click on a slider's track jumps there.
    if !vertical && response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            setter.begin_set_parameter(p);
            setter.set_parameter_normalized(p, ((pos.x - rect.left()) / rect.width()).clamp(0., 1.));
            setter.end_set_parameter(p);
        }
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.raw_scroll_delta.y);
        if scroll != 0. {
            let s = if ui.input(|i| i.modifiers.shift) { 0.0002 } else { 0.002 };
            setter.begin_set_parameter(p);
            setter.set_parameter_normalized(p, (p.unmodulated_normalized_value() + scroll * s).clamp(0., 1.));
            setter.end_set_parameter(p);
        }
        ui.ctx().set_cursor_icon(if vertical { CursorIcon::ResizeVertical } else { CursorIcon::ResizeHorizontal });
    }
    if response.double_clicked() {
        setter.begin_set_parameter(p);
        setter.set_parameter(p, p.default_plain_value());
        setter.end_set_parameter(p);
    }
    response.on_hover_text(hint)
}

/// A slider row on a sheet: name, a thin black track, a black block thumb, value.
#[allow(clippy::too_many_arguments)]
fn slider(ui: &mut Ui, at: At, sheet: Sheet, y: f32, label: &str, id: &str, p: &FloatParam, value: String, setter: &ParamSetter, hint: &str) {
    ui.painter().text(at.p(24., y), Align2::LEFT_CENTER, label, bold(16.), sheet.quiet);
    let track = at.r(92., y - 2., 138., 4.);
    let r = drag(ui, track.expand2(vec2(8., 14.)), id, p, setter, false, hint);
    let v = p.unmodulated_normalized_value();
    let hot = r.hovered() || r.dragged();
    let painter = ui.painter();
    painter.rect_filled(track, 0, sheet.ink);
    let x = track.left() + track.width() * v;
    // A two-way control (Bias) fills from its zero in the middle, marked with a tick.
    let two_way = p.preview_plain(0.) < 0.;
    let from = if two_way { track.center().x } else { track.left() };
    painter.rect_filled(Rect::from_min_max(pos2(from.min(x), track.top() - 1.), pos2(from.max(x), track.bottom() + 1.)), 0, sheet.ink);
    if two_way {
        painter.rect_filled(Rect::from_center_size(pos2(from, track.center().y), vec2(2., 16.)), 0, sheet.ink);
    }
    painter.rect_filled(Rect::from_center_size(pos2(x, track.center().y), vec2(if hot { 16. } else { 14. }, 28.)), 0, sheet.ink);
    painter.text(at.p(316., y), Align2::RIGHT_CENTER, value, bold(17.), sheet.ink);
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// The six diodes as chamfered tabs in two rows: SI | GE | LED over HOT | OPEN | SNAP
/// (NAPKIN "ODD DIODE · six diodes", 1).
fn picker(ui: &mut Ui, at: At, y: f32, p: &EnumParam<DiodeParam>, setter: &ParamSetter, sheet: Sheet, side: &str) {
    let w = (292. - 12.) / 3.;
    for (i, d) in DiodeParam::ALL.iter().enumerate() {
        let rect = at.r(24. + (i % 3) as f32 * (w + 6.), y + (i / 3) as f32 * 40., w, 34.);
        let r = ui.interact(rect, Id::new(("pick", side, i)), Sense::click());
        let on = p.value() == *d;
        if on {
            cham_fill(ui, rect, 6., sheet.ink);
        } else {
            if r.hovered() {
                cham_fill(ui, rect, 6., mix(sheet.paper, sheet.ink, 0.12));
            }
            cham_stroke(ui, rect, 6., Stroke::new(1.5, sheet.ink));
        }
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, short(*d), bold(16.), if on { sheet.paper } else { sheet.quiet });
        if r.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let hint = match d {
            DiodeParam::Silicon => "Silicon: clips at about 0.6 V, a firm knee",
            DiodeParam::Germanium => "Germanium: clips early (about 0.2 V), a soft knee",
            DiodeParam::Led => "LED: clips late (about 1.7 V): louder and more open",
            DiodeParam::Hot => "Hot: a Schottky that heats up: loud hits choke, then it recovers",
            DiodeParam::Open => "Open: a Schottky that is dull when quiet and opens up when loud",
            DiodeParam::Snap => "Snap: a Zener that jumps up, then falls: thin and biting",
        };
        if r.on_hover_text(hint).clicked() {
            setter.begin_set_parameter(p);
            setter.set_parameter(p, *d);
            setter.end_set_parameter(p);
        }
    }
}

/// A diode's name on its button and at its knee.
fn short(d: DiodeParam) -> &'static str {
    match d {
        DiodeParam::Silicon => "SI",
        DiodeParam::Germanium => "GE",
        DiodeParam::Led => "LED",
        DiodeParam::Hot => "HOT",
        DiodeParam::Open => "OPEN",
        DiodeParam::Snap => "SNAP",
    }
}

fn signed(v: f32, unit: &str) -> String {
    let s = if v.abs() < 9.95 && v.fract().abs() > 0.05 { format!("{:.1}", v.abs()) } else { format!("{:.0}", v.abs()) };
    format!("{}{s}{unit}", if v < -0.05 { "−" } else { "+" })
}

fn show(ui: &mut Ui, setter: &ParamSetter, p: &OddDiodeParams, shared: &Shared, view: &mut View) {
    let at = At(ui.max_rect().min.to_vec2());
    let painter = ui.painter().clone();
    let Look { up, down, band, .. } = look();

    // ---- the two sheets
    painter.rect_filled(at.r(0., HEAD, LAYOUT_W, ZERO_TOP - HEAD), 0, up.paper);
    painter.rect_filled(at.r(0., ZERO_BOT, LAYOUT_W, BOTTOM - ZERO_BOT), 0, down.paper);

    wave(ui, at, shared, view, p);

    // ---- Up
    spaced(ui, at.p(24., 84.), Align2::LEFT_CENTER, "/ UP · POSITIVE HALF", wide(12.), up.ink, 1.2);
    picker(ui, at, 100., &p.up, setter, up, "up");
    slider(ui, at, up, 204., "Cap", "upcap", &p.up_cap, format!("{:.0} nF", p.up_cap.value()), setter, "The capacitor on the top half: bigger is darker");

    // ---- Down
    spaced(ui, at.p(24., 460.), Align2::LEFT_CENTER, "// DOWN · NEGATIVE HALF", wide(12.), down.ink, 1.2);
    picker(ui, at, 476., &p.down, setter, down, "down");
    slider(ui, at, down, 577., "Bias", "bias", &p.bias, if p.bias.value().abs() < 0.5 { "0%".into() } else { signed(p.bias.value(), "%") }, setter, "Pushes the wave toward one diode: + into the Up diode, − into the Down diode");
    slider(ui, at, down, 614., "Cap", "downcap", &p.down_cap, format!("{:.0} nF", p.down_cap.value()), setter, "The capacitor on the bottom half: bigger is darker");

    // ---- zero band, between two black rules
    painter.rect_filled(at.r(0., ZERO_TOP, LAYOUT_W, ZERO_BOT - ZERO_TOP), 0, band.paper);
    painter.rect_filled(at.r(0., ZERO_TOP, LAYOUT_W, 2.), 0, INK);
    painter.rect_filled(at.r(0., ZERO_BOT - 2., LAYOUT_W, 2.), 0, INK);
    // One line with the left edge of the wave frames above and below.
    let (left, w) = (on_pixel(ui, at.p(FRAME_X, 0.).x), line_width(ui));
    painter.rect_filled(Rect::from_min_max(pos2(left, at.p(0., ZERO_TOP).y), pos2(left + w, at.p(0., ZERO_BOT).y)), 0, INK);
    let mid = (ZERO_TOP + ZERO_BOT) / 2.;

    // Drive, for both halves: drag anywhere in its box but on BOOST.
    let r = drag(ui, at.r(8., ZERO_TOP + 6., 328., ZERO_BOT - ZERO_TOP - 12.), "drive", &p.drive, setter, true, "Drive into the diodes, for both halves (drag up or down)");
    ring(ui, at.p(88., mid + 8.), 60., 7., p.drive.unmodulated_normalized_value(), r.hovered() || r.dragged());
    spaced(ui, at.p(172., mid - 50.), Align2::LEFT_CENTER, "DRIVE", wide(14.), band.ink, 1.4);
    painter.text(at.p(172., mid - 20.), Align2::LEFT_CENTER, signed(p.drive.value(), " dB"), wide(24.), band.ink);
    boost(ui, at.r(172., mid + 10., 144., 54.), setter, p);

    spaced(ui, at.p(364., mid - 66.), Align2::LEFT_CENTER, "ODD HARMONICS", wide(12.), band.ink, 1.);
    for (i, (h, name)) in p.harmonics().iter().zip(["3", "5", "7", "9", "11"]).enumerate() {
        let x = 364. + i as f32 * 42.;
        let bar = at.r(x, mid - 48., 30., 94.);
        let r = drag(ui, bar.expand2(vec2(6., 4.)), &format!("h{name}"), h, setter, true, &format!("The {name}{} harmonic: drag up or down", if name == "3" { "rd" } else { "th" }));
        let v = h.unmodulated_normalized_value();
        let hot = r.hovered() || r.dragged();
        let painter = ui.painter();
        painter.rect_stroke(bar, 0, Stroke::new(if hot { 2. } else { 1.5 }, band.ink), StrokeKind::Inside);
        // Fourteen stripes inside the outline; any level above zero shows at least one.
        for n in 0..(v * 14. - 0.05).ceil().max(0.) as usize {
            let y = bar.bottom() - 8.2 - 6. * n as f32;
            painter.rect_filled(Rect::from_min_max(pos2(bar.left() + 5., y), pos2(bar.right() - 5., y + 3.2)), 0, band.ink);
        }
        let label = if hot { format!("{:.0}", h.value()) } else { name.to_string() };
        painter.text(at.p(x + 15., mid + 62.), Align2::CENTER_CENTER, label, bold(15.), band.ink);
    }
    let tone = p.tone.value();
    let tone_s = if tone >= 1000. { format!("{:.1} kHz", tone / 1000.) } else { format!("{tone:.0} Hz") };
    let out_db = nih_plug::util::gain_to_db(p.output.value());
    let knobs: [(f32, &str, &str, &FloatParam, String, &str); 5] = [
        (628., "H DRIVE", "hdrive", &p.h_drive, signed(p.h_drive.value(), " dB"), "Drive into the harmonics"),
        (762., "BLEND", "blend", &p.blend, format!("{:.0}%", p.blend.value()), "0% all diode, 100% all odd harmonics"),
        (880., "TONE", "tone", &p.tone, tone_s, "Low-pass after the distortion"),
        (998., "MIX", "mix", &p.mix, format!("{:.0}%", p.mix.value()), "Clean against distorted"),
        (1118., "OUT", "out", &p.output, format!("{}{:.1} dB", if out_db < -0.05 { "−" } else if out_db > 0.05 { "+" } else { "" }, out_db.abs()), "Output level"),
    ];
    for (x, label, id, param, value, hint) in knobs {
        knob(ui, at, x, mid + 2., label, id, param, value, setter, hint);
    }

    if p.bypass.value() {
        // Bypassed: everything below the header steps back.
        painter.rect_filled(at.r(0., HEAD, LAYOUT_W, ZERO_TOP - HEAD), 0, up.paper.gamma_multiply(0.5));
        painter.rect_filled(at.r(0., ZERO_TOP, LAYOUT_W, ZERO_BOT - ZERO_TOP), 0, band.paper.gamma_multiply(0.5));
        painter.rect_filled(at.r(0., ZERO_BOT, LAYOUT_W, BOTTOM - ZERO_BOT), 0, down.paper.gamma_multiply(0.5));
    }

    // ---- header (last, so its menu sits on top)
    painter.rect_filled(at.r(0., 0., LAYOUT_W, HEAD), 0, LAV);
    painter.rect_filled(at.r(0., HEAD - 2., LAYOUT_W, 2.), 0, INK);
    header(ui, at, setter, p, view);
}

/// A knob on the middle band: its name, the ring, its value. Drag up or down anywhere on it.
#[allow(clippy::too_many_arguments)]
fn knob(ui: &mut Ui, at: At, x: f32, y: f32, label: &str, id: &str, p: &FloatParam, value: String, setter: &ParamSetter, hint: &str) {
    let Look { band, .. } = look();
    let r = drag(ui, at.r(x - 57., y - 70., 114., 136.), id, p, setter, true, &format!("{hint} (drag up or down)"));
    spaced(ui, at.p(x, y - 58.), Align2::CENTER_CENTER, label, bold(12.), band.quiet, 1.8);
    ring(ui, at.p(x, y), 36., 5., p.unmodulated_normalized_value(), r.hovered() || r.dragged());
    ui.painter().text(at.p(x, y + 51.), Align2::CENTER_CENTER, value, bold(18.), band.ink);
}

/// A black 270° ring, lit in ink up to `v`, with a pointer.
fn ring(ui: &Ui, c: Pos2, rad: f32, width: f32, v: f32, hot: bool) {
    let Look { band, ring, .. } = look();
    let a0 = -225f32.to_radians();
    let arc = |from: f32, to: f32| -> Vec<Pos2> {
        let n = ((to - from).abs() / 0.04).ceil().max(2.) as usize;
        (0..=n).map(|i| {
            let a = from + (to - from) * i as f32 / n as f32;
            c + vec2(a.cos(), a.sin()) * rad
        }).collect()
    };
    let painter = ui.painter();
    painter.add(Shape::line(arc(a0, a0 + 1.5 * std::f32::consts::PI), Stroke::new(width, ring)));
    let a1 = a0 + v * 1.5 * std::f32::consts::PI;
    if v > 0.002 {
        painter.add(Shape::line(arc(a0, a1), Stroke::new(width, band.ink)));
    }
    // Through the ring to its outer edge: ending at the ring's middle left a notch beside the lit end.
    painter.line_segment([c, c + vec2(a1.cos(), a1.sin()) * (rad + width / 2. - 0.5)], Stroke::new(width * if hot { 1.05 } else { 0.85 }, band.ink));
}

/// BOOST: `BOOST_DB` more into the diodes, on top of Drive. Filled in ink while on.
fn boost(ui: &Ui, b: Rect, setter: &ParamSetter, p: &OddDiodeParams) {
    let Look { band, .. } = look();
    let on = p.boost.value();
    let r = ui.interact(b, Id::new("boost"), Sense::click());
    if on {
        cham_fill(ui, b, 10., band.ink);
    } else {
        if r.hovered() {
            cham_fill(ui, b, 10., mix(band.paper, band.ink, 0.15));
        }
        cham_stroke(ui, b, 10., Stroke::new(1.5, band.ink));
    }
    let ink = if on { band.paper } else { band.ink };
    spaced(ui, b.center() - vec2(0., 8.), Align2::CENTER_CENTER, "BOOST", bold(17.), ink, 1.4);
    ui.painter().text(b.center() + vec2(0., 12.), Align2::CENTER_CENTER, format!("+{BOOST_DB:.0} dB"), bold(12.), ink);
    if r.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let hint = if on { "BOOST is on: 24 dB more into the diodes. Click to take it out" } else { "BOOST: 24 dB more into the diodes, on top of Drive" };
    if r.on_hover_text(hint).clicked() {
        setter.begin_set_parameter(&p.boost);
        setter.set_parameter(&p.boost, !on);
        setter.end_set_parameter(&p.boost);
    }
}

/// The parts of a curve that rise off the zero line on this side, each starting and ending on it.
fn humps(pts: &[(f32, f32)], sign: f32) -> Vec<Vec<(f32, f32)>> {
    // Less than half a point tall counts as lying on the line.
    const FLAT: f32 = 0.4 / HALF_H;
    let mut all: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut up = false;
    for (i, &(x, v)) in pts.iter().enumerate() {
        let on = v * sign > FLAT;
        if on != up && i > 0 {
            // Where the curve crosses zero between the two points, or the flat point itself.
            let (x0, v0) = pts[i - 1];
            let (out, flat) = if on { ((x, v), (x0, v0)) } else { ((x0, v0), (x, v)) };
            let cross = if flat.1 * sign >= 0. { flat.0 } else { out.0 + (flat.0 - out.0) * out.1 / (out.1 - flat.1) };
            if on {
                all.push(vec![(cross, 0.)]);
            } else if let Some(h) = all.last_mut() {
                h.push((cross, 0.));
            }
        } else if on && i == 0 {
            all.push(Vec::new());
        }
        if on {
            if let Some(h) = all.last_mut() {
                h.push((x, v));
            }
        }
        up = on;
    }
    all
}

/// The live wave as engraving: its positive half on the Up sheet, its negative half on the Down
/// sheet, each in a chamfered grid frame.
fn wave(ui: &Ui, at: At, shared: &Shared, view: &mut View, p: &OddDiodeParams) {
    shared.read(&mut view.input, &mut view.output);
    let (inp, out) = (&view.input[..], &view.output[..]);
    // Steady picture: about two cycles, starting on a rising zero crossing of the input.
    let rising: Vec<usize> = (1..SCOPE).filter(|&i| inp[i - 1] <= 0. && inp[i] > 0.).collect();
    let period = if rising.len() >= 3 { ((rising[rising.len() - 1] - rising[0]) / (rising.len() - 1)).clamp(40, 1800) } else { 1000 };
    let len = (period * 2).clamp(240, SCOPE - 1);
    let start = rising.iter().rev().find(|&&i| i + len < SCOPE).copied().unwrap_or(SCOPE - 1 - len);
    let x = |i: usize| FRAME_X + (i - start) as f32 / len as f32 * FRAME_W;
    let peak_in = inp[start..start + len].iter().fold(0f32, |a, v| a.max(v.abs()));
    let quiet = peak_in < 1e-4;
    let step = (len / 430).max(1);

    for (side, Sheet { paper, ink, .. }, base, sign) in [(0, look().up, ZERO_TOP, 1f32), (1, look().down, ZERO_BOT, -1f32)] {
        let frame = at.r(FRAME_X, if side == 0 { base - FRAME_H } else { base }, FRAME_W, FRAME_H);
        let inside = ui.painter().with_clip_rect(frame);
        // On whole pixels, so its left edge and the middle band's are one line at every window size.
        let w = line_width(ui);
        let snap = |p: Pos2| pos2(on_pixel(ui, p.x), on_pixel(ui, p.y));
        let f = Rect::from_min_max(snap(frame.min), snap(frame.max)).shrink(w / 2.);
        // Grid every 32 points from the zero line. Only the outer corner is cut (top left on Up,
        // bottom right on Down), so the wave always has a whole zero line to stand on.
        let c = 22.;
        let (cut_top, cut_bottom) = if side == 0 { (c, 0.) } else { (0., c) };
        let grid = Stroke::new(1., mix(paper, ink, 0.2));
        // None on the frame's own left and right edges.
        let mut gx = frame.left() + 32.;
        while gx < frame.right() - 1. {
            let top = frame.top() + (cut_top - (gx - frame.left())).max(0.);
            let bot = frame.bottom() - (gx - (frame.right() - cut_bottom)).max(0.);
            ui.painter().line_segment([pos2(gx, top), pos2(gx, bot)], grid);
            gx += 32.;
        }
        let zero = at.p(0., base).y;
        let mut gy = zero;
        loop {
            // None on the zero line itself: that is the middle band's edge.
            if gy != zero && gy >= frame.top() && gy <= frame.bottom() {
                let l = frame.left() + (cut_top - (gy - frame.top())).max(0.);
                let r = frame.right() - (gy - (frame.bottom() - cut_bottom)).max(0.);
                ui.painter().line_segment([pos2(l.max(f.left()), gy), pos2(r.min(f.right()), gy)], grid);
            }
            gy -= sign * 32.;
            if gy < frame.top() - 1. || gy > frame.bottom() + 1. {
                break;
            }
        }
        let outline = if side == 0 {
            vec![f.left_bottom(), pos2(f.left(), f.top() + c), pos2(f.left() + c, f.top()), f.right_top(), f.right_bottom()]
        } else {
            vec![f.left_top(), f.left_bottom(), pos2(f.right() - c, f.bottom()), pos2(f.right(), f.bottom() - c), f.right_top()]
        };
        ui.painter().add(Shape::line(outline, Stroke::new(w, mix(paper, ink, 0.7))));

        // The output half, engraved: the same curve scaled 1/18 .. 18/18, darker toward the top.
        let y = |v: f32, k: f32| base - sign * (v * sign).max(0.).min(1.05) * HALF_H * k;
        let mut reach = 0f32;
        let pts: Vec<(f32, f32)> = (start..start + len)
            .step_by(step)
            .map(|i| {
                reach = reach.max(out[i] * sign);
                (x(i), out[i])
            })
            .collect();
        // Only where it leaves the zero line, so nothing is drawn along the middle band's edge.
        let humps = humps(&pts, sign);
        const N: usize = 18;
        for j in 1..=N {
            let k = j as f32 / N as f32;
            let stroke = if j == N { Stroke::new(2.6, ink) } else { Stroke::new(1.1, mix(paper, ink, 0.35 + 0.5 * k)) };
            for hump in &humps {
                inside.add(Shape::line(hump.iter().map(|&(px, v)| at.p(px, y(v, k))).collect(), stroke));
            }
        }
        // The input, dashed.
        let input: Vec<(f32, f32)> = (start..start + len).step_by(step).map(|i| (x(i), inp[i])).collect();
        for hump in self::humps(&input, sign) {
            for seg in hump.chunks(4).step_by(2).filter(|seg| seg.len() > 1) {
                inside.add(Shape::line(seg.iter().map(|&(px, v)| at.p(px, y(v, 1.))).collect(), Stroke::new(1.3, mix(paper, ink, 0.45))));
            }
        }
        // Where this side reaches now (falls slowly): the knee line. Nothing clips while
        // bypassed, so there is none then.
        view.reach[side] = if quiet { view.reach[side] * 0.97 } else { reach.max(view.reach[side] * 0.985) };
        let ly = y(sign * view.reach[side].min(1.05), 1.);
        if view.reach[side] > 0.02 && !p.bypass.value() {
            let mut x0 = FRAME_X + 4.;
            while x0 < FRAME_X + FRAME_W - 4. {
                ui.painter().line_segment([at.p(x0, ly), at.p(x0 + 2., ly)], Stroke::new(1.3, ink));
                x0 += 7.;
            }
            let kind = if side == 0 { p.up.value() } else { p.down.value() };
            let name = &format!("{} KNEE", short(kind));
            let ty = if side == 0 { ly - 12. } else { ly + 13. };
            let right = FRAME_X + FRAME_W - 12.;
            // A patch of the sheet behind the name, so the input's dashes don't run through it.
            let wide = 58. + 10. * short(kind).len().saturating_sub(1) as f32;
            ui.painter().rect_filled(at.r(right - wide, ty - 8., wide + 5., 16.), 0, paper);
            spaced(ui, at.p(right, ty), Align2::RIGHT_CENTER, name, bold(11.), ink, 2.);
        }
    }
}

// ---------------------------------------------------------------- header

/// A chamfered square icon button, ink outline; filled ink when hovered.
fn icon_button(ui: &Ui, rect: Rect, id: &str) -> (Response, Color32) {
    let r = ui.interact(rect, Id::new(id), Sense::click());
    let hot = r.hovered() || r.is_pointer_button_down_on();
    if hot {
        cham_fill(ui, rect, 8., INK);
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    } else {
        cham_stroke(ui, rect, 8., Stroke::new(1.5, INK));
    }
    (r, if hot { LAV } else { INK })
}

fn floppy(ui: &Ui, c: Pos2, ink: Color32) {
    let s = Stroke::new(1.6, ink);
    let p = |x: f32, y: f32| c + vec2(x, y);
    ui.painter().add(Shape::line(vec![p(-7., -7.), p(4., -7.), p(7., -4.), p(7., 7.), p(-7., 7.), p(-7., -7.)], s));
    ui.painter().add(Shape::line(vec![p(-4., -7.), p(-4., -2.), p(3., -2.), p(3., -7.)], s));
}

fn die(ui: &Ui, c: Pos2, ink: Color32) {
    for (x, y) in [(-4., -4.), (4., -4.), (0., 0.), (-4., 4.), (4., 4.)] {
        ui.painter().circle_filled(c + vec2(x, y), 1.8, ink);
    }
}

/// A cog: eight teeth on a ring.
fn cog(ui: &Ui, c: Pos2, ink: Color32) {
    ui.painter().circle_stroke(c, 4.6, Stroke::new(2., ink));
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        let d = vec2(a.cos(), a.sin());
        ui.painter().line_segment([c + d * 5.2, c + d * 8.4], Stroke::new(2.4, ink));
    }
}

/// An on/off button in the top bar: filled in ink while on.
fn toggle(ui: &Ui, b: Rect, id: &str, text: &str, on: bool, hint: &str) -> bool {
    let r = ui.interact(b, Id::new(id), Sense::click());
    let hot = r.hovered();
    if hot {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if on {
        cham_fill(ui, b, 8., INK);
    } else {
        if hot {
            cham_fill(ui, b, 8., mix(LAV, INK, 0.15));
        }
        cham_stroke(ui, b, 8., Stroke::new(1.5, INK));
    }
    spaced(ui, b.center(), Align2::CENTER_CENTER, text, bold(12.), if on { LAV } else { INK }, 1.4);
    r.on_hover_text(hint).clicked()
}

/// HQ: 8x oversampling while on, 4x while off.
fn quality(ui: &Ui, at: At, setter: &ParamSetter, p: &OddDiodeParams) {
    let on = p.quality.value() == QualityParam::High;
    let hint = if on {
        "High quality is on: 8x oversampling, about twice the CPU. Click for 4x"
    } else {
        "High quality: 8x oversampling, less aliasing on high notes, about twice the CPU"
    };
    if toggle(ui, at.r(HQ_X, 12., 56., 36.), "quality", "HQ", on, hint) {
        setter.begin_set_parameter(&p.quality);
        setter.set_parameter(&p.quality, if on { QualityParam::Low } else { QualityParam::High });
        setter.end_set_parameter(&p.quality);
    }
}

/// BYPASS: the dry sound, in time (the effect keeps running behind it).
fn bypass(ui: &Ui, at: At, setter: &ParamSetter, p: &OddDiodeParams) {
    let on = p.bypass.value();
    let hint = if on { "Bypassed: click to hear ODD DIODE again" } else { "Bypass: hear the dry sound" };
    if toggle(ui, at.r(BYPASS_X, 12., 96., 36.), "bypass", "BYPASS", on, hint) {
        setter.begin_set_parameter(&p.bypass);
        setter.set_parameter(&p.bypass, !on);
        setter.end_set_parameter(&p.bypass);
    }
}

fn header(ui: &mut Ui, at: At, setter: &ParamSetter, p: &OddDiodeParams, view: &mut View) {
    let title = ui.painter().text(at.p(24., HEAD_MID), Align2::LEFT_CENTER, "ODD DIODE.", wide(30.), INK);
    // A hairline, then the SpaceKidLabs logo in ink, as in GENDY, FAX, ALIAS and BIRD (logo pick A).
    let (cy, rule) = (HEAD_MID, title.max.x + 12.);
    ui.painter().line_segment([pos2(rule, at.p(0., cy - 14.).y), pos2(rule, at.p(0., cy + 14.).y)], Stroke::new(1., INK.gamma_multiply(0.45)));
    spacekidlabs(ui, pos2(rule + 11., at.p(0., cy).y), 0.38, INK);

    let name = p.preset.read().map(|n| n.clone()).unwrap_or_default();
    let clean = name.trim_end_matches('*').to_string();
    let dirty = view.loaded.as_ref().is_some_and(|q| differs(q, &presets::capture(p)));
    let title = if clean.is_empty() { "(NO PRESET)".to_string() } else { clean.to_uppercase() };
    let star = if dirty && !clean.is_empty() { " *" } else { "" };

    quality(ui, at, setter, p);
    bypass(ui, at, setter, p);

    // ‹ PRESET › on a thick underline.
    let box_r = at.r(695. + RIGHT, 12., 260., HEAD_FOOT - 12.);
    ui.painter().rect_filled(Rect::from_min_size(box_r.left_bottom(), vec2(box_r.width(), 3.)), 0, INK);
    let prev = ui.interact(Rect::from_min_size(box_r.min, vec2(34., box_r.height())), Id::new("prev"), Sense::click());
    let next = ui.interact(Rect::from_min_size(box_r.right_top() - vec2(34., 0.), vec2(34., box_r.height())), Id::new("next"), Sense::click());
    let mid = ui.interact(box_r.shrink2(vec2(34., 0.)), Id::new("preset"), Sense::click());
    for (i, r) in [&prev, &next].into_iter().enumerate() {
        if r.hovered() {
            ui.painter().rect_filled(r.rect.shrink2(vec2(4., 6.)), 0, mix(LAV, INK, 0.15));
        }
        let c = pos2(r.rect.center().x, at.p(0., HEAD_MID).y);
        let d = if i == 0 { -1. } else { 1. };
        ui.painter().add(Shape::line(vec![c + vec2(-2.5 * d, -5.), c + vec2(2.5 * d, 0.), c + vec2(-2.5 * d, 5.)], Stroke::new(2., INK)));
    }
    // A long name is set smaller, then cut; the * always stays.
    let room = box_r.width() - 72.;
    let long = |t: &str, size: f32| ui.painter().layout_no_wrap(t.to_string(), wide(size), INK).size().x;
    let size = (16. * room / long(&format!("{title}{star}"), 16.)).clamp(12., 16.);
    let shown = format!("{}{star}", fit(ui, &title, wide(size), room - long(star, size)));
    ui.painter().text(pos2(box_r.center().x, at.p(0., HEAD_MID).y), Align2::CENTER_CENTER, &shown, wide(size), if mid.hovered() { INK_SOFT } else { INK });
    if mid.hovered() || prev.hovered() || next.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let names: Vec<String> = FACTORY.iter().map(|q| q.name.to_string()).chain(view.library.entries.iter().map(|e| e.name.clone())).collect();
    let idx = names.iter().position(|n| *n == clean);
    let step = |d: isize| (idx.map_or(if d > 0 { -1 } else { 0 }, |i| i as isize) + d).rem_euclid(names.len() as isize) as usize;
    if prev.clicked() {
        load(setter, p, view, step(-1));
    }
    if next.clicked() {
        load(setter, p, view, step(1));
    }
    if mid.clicked() {
        view.library.refresh();
        view.popup = if matches!(view.popup, Popup::Menu) { Popup::None } else { Popup::Menu };
    }
    let save = at.r(971. + RIGHT, 12., 36., 36.);
    let (r, ink) = icon_button(ui, save, "save");
    if r.on_hover_text("Save preset").clicked() {
        view.popup = Popup::Save(if FACTORY.iter().any(|q| q.name == clean) { String::new() } else { clean.clone() });
    }
    floppy(ui, save.center(), ink);
    let dice = at.r(1023. + RIGHT, 12., 36., 36.);
    let (r, ink) = icon_button(ui, dice, "random");
    if r.on_hover_text("Random: new diodes, drive and harmonics (BOOST, Mix and Out stay)").clicked() {
        random(setter, p, view);
    }
    die(ui, dice.center(), ink);
    let cog_r = at.r(1075. + RIGHT, 12., 36., 36.);
    let (settings_r, ink) = icon_button(ui, cog_r, "settings");
    let settings_r = settings_r.on_hover_text("Settings: the window's colours");
    if settings_r.clicked() {
        view.popup = if matches!(view.popup, Popup::Settings) { Popup::None } else { Popup::Settings };
    }
    cog(ui, cog_r.center(), ink);

    let ctx = ui.ctx().clone();
    match &mut view.popup {
        Popup::None => {}
        Popup::Menu => {
            let mut pick = None;
            let area = Area::new(Id::new("preset_menu")).order(Order::Foreground).fixed_pos(box_r.left_bottom() + vec2(0., 7.)).show(&ctx, |ui| {
                pick = menu(ui, box_r.width(), &names, idx);
            });
            if let Some(i) = pick {
                load(setter, p, view, i);
                view.popup = Popup::None;
            } else if area.response.clicked_elsewhere() && !mid.clicked() {
                view.popup = Popup::None;
            }
        }
        Popup::Settings => {
            // Its right edge under the button's. A pick leaves it open, to compare the two.
            let area = Area::new(Id::new("settings_menu")).order(Order::Foreground).fixed_pos(cog_r.right_bottom() + vec2(-SETTINGS_W, 4.)).show(&ctx, settings_menu);
            if (area.response.clicked_elsewhere() && !settings_r.clicked()) || ctx.input(|i| i.key_pressed(Key::Escape)) {
                view.popup = Popup::None;
            }
        }
        Popup::Save(text) => {
            let mut done = None;
            // Its right edge under the Save button's.
            Area::new(Id::new("preset-save")).order(Order::Foreground).fixed_pos(save.right_bottom() + vec2(-248., 4.)).show(&ctx, |ui| {
                done = save_box(ui, text);
            });
            if let Some(save) = done {
                let name = text.trim().to_string();
                if save && !name.is_empty() {
                    let q = presets::capture(p);
                    if let Some(i) = view.library.save(&name, &q) {
                        let saved = view.library.entries[i].name.clone();
                        if let Ok(mut n) = p.preset.write() {
                            *n = saved;
                        }
                        view.loaded = Some(q);
                    }
                }
                view.popup = Popup::None;
            }
        }
    }
}

/// The preset list: every row is as wide as the list and lights up under the pointer.
fn menu(ui: &mut Ui, width: f32, names: &[String], now: Option<usize>) -> Option<usize> {
    let mut pick = None;
    Frame::NONE.fill(BG).stroke(Stroke::new(1.5, LIME)).inner_margin(Margin::symmetric(0, 8)).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(0., 0.);
        ui.set_width(width - 3.);
        let head = |ui: &mut Ui, text: &str| {
            let (r, _) = ui.allocate_exact_size(vec2(width - 3., 22.), Sense::hover());
            spaced(ui, r.left_center() + vec2(14., 0.), Align2::LEFT_CENTER, text, bold(9.5), DIM, 1.8);
        };
        // A long list of the user's own presets scrolls instead of running off the window. (Both
        // heights: egui would otherwise keep the list as short as it was before presets were saved.)
        ScrollArea::vertical().max_height(480.).min_scrolled_height(480.).show(ui, |ui| {
            head(ui, "FACTORY");
            for (i, n) in names.iter().enumerate() {
                if i == FACTORY.len() {
                    head(ui, "YOURS");
                }
                let (r, resp) = ui.allocate_exact_size(vec2(width - 3., 23.), Sense::click());
                let hot = resp.hovered();
                if hot {
                    ui.painter().rect_filled(r, 0, LIME);
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let ink = if hot { INK } else if Some(i) == now { LIME } else { CREAM };
                let text = fit(ui, &n.to_uppercase(), bold(13.), width - 32.);
                ui.painter().text(r.left_center() + vec2(14., 0.), Align2::LEFT_CENTER, text, bold(13.), ink);
                if resp.clicked() {
                    pick = Some(i);
                }
            }
        });
    });
    pick
}

const SETTINGS_W: f32 = 236.;

/// Settings: the two sets of colours, each with its Up, middle and Down paper beside its name.
fn settings_menu(ui: &mut Ui) {
    let w = SETTINGS_W - 3.;
    Frame::NONE.fill(BG).stroke(Stroke::new(1.5, LIME)).inner_margin(Margin::symmetric(0, 8)).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(0., 0.);
        ui.set_width(w);
        let (r, _) = ui.allocate_exact_size(vec2(w, 22.), Sense::hover());
        spaced(ui, r.left_center() + vec2(14., 0.), Align2::LEFT_CENTER, "COLOURS", bold(9.5), DIM, 1.8);
        for c in Colours::ALL {
            let (r, resp) = ui.allocate_exact_size(vec2(w, 38.), Sense::click());
            let hot = resp.hovered();
            if hot {
                ui.painter().rect_filled(r, 0, LIME);
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let ink = if hot { INK } else if c == settings::colours() { LIME } else { CREAM };
            let chip = Rect::from_min_size(r.left_center() + vec2(14., -12.), vec2(30., 24.));
            let l = look_of(c);
            for (i, sheet) in [l.up, l.band, l.down].iter().enumerate() {
                ui.painter().rect_filled(Rect::from_min_size(chip.min + vec2(0., i as f32 * 8.), vec2(30., 8.)), 0, sheet.paper);
            }
            ui.painter().rect_stroke(chip, 0, Stroke::new(1., ink), StrokeKind::Outside);
            let name = match c {
                Colours::Split => "LAVENDER + BLACK",
                Colours::Lavender => "ALL LAVENDER",
            };
            ui.painter().text(r.left_center() + vec2(56., 0.), Align2::LEFT_CENTER, name, bold(13.), ink);
            if resp.clicked() {
                settings::set_colours(c);
            }
        }
    });
}

/// Save preset, under the Save button: a name, Save, Cancel. Some(true) saves.
fn save_box(ui: &mut Ui, text: &mut String) -> Option<bool> {
    let mut done = None;
    Frame::NONE.fill(BG).stroke(Stroke::new(1.5, LIME)).inner_margin(14.).show(ui, |ui| {
        ui.set_width(217.);
        ui.spacing_mut().item_spacing = vec2(8., 10.);
        let (r, _) = ui.allocate_exact_size(vec2(217., 12.), Sense::hover());
        spaced(ui, r.left_center(), Align2::LEFT_CENTER, "SAVE PRESET", bold(9.5), DIM, 1.8);
        let edit = ui.add(TextEdit::singleline(text).hint_text("Name").font(bold(14.)).margin(Margin::symmetric(9, 7)).desired_width(199.));
        edit.request_focus();
        ui.horizontal(|ui| {
            for (name, yes) in [("SAVE", true), ("CANCEL", false)] {
                let (r, resp) = ui.allocate_exact_size(vec2(104.5, 30.), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if yes {
                    cham_fill(ui, r, 6., if resp.hovered() { CREAM } else { LIME });
                } else {
                    cham_stroke(ui, r, 6., Stroke::new(1.5, if resp.hovered() { CREAM } else { DIM }));
                }
                spaced(ui, r.center(), Align2::CENTER_CENTER, name, bold(11.), if yes { INK } else { CREAM }, 1.4);
                if resp.clicked() {
                    done = Some(yes);
                }
            }
        });
        if ui.input(|i| i.key_pressed(Key::Enter)) {
            done = Some(true);
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            done = Some(false);
        }
    });
    done
}

fn differs(a: &Preset, b: &Preset) -> bool {
    a.up != b.up
        || a.down != b.down
        || a.boost != b.boost
        || [(a.drive, b.drive), (a.up_cap, b.up_cap), (a.down_cap, b.down_cap), (a.bias, b.bias), (a.h_drive, b.h_drive), (a.blend, b.blend), (a.mix, b.mix), (a.output_db, b.output_db)]
            .iter()
            .chain(a.levels.iter().zip(b.levels.iter()).map(|(x, y)| (*x, *y)).collect::<Vec<_>>().iter())
            .any(|(x, y)| (x - y).abs() > 0.05)
        || (a.tone - b.tone).abs() > 5.
}

/// Loads entry `i` of the menu (factory first, then the user's).
fn load(setter: &ParamSetter, p: &OddDiodeParams, view: &mut View, i: usize) {
    let (name, q) = if i < FACTORY.len() {
        (FACTORY[i].name.to_string(), FACTORY[i].clone())
    } else if let Some(e) = view.library.entries.get(i - FACTORY.len()) {
        (e.name.clone(), e.preset.clone())
    } else {
        return;
    };
    presets::apply(setter, p, &q);
    if let Ok(mut n) = p.preset.write() {
        *n = name;
    }
    view.loaded = Some(q);
}

/// New diodes, drive, caps, bias, harmonics, blend and tone; BOOST, Mix and Output stay.
fn random(setter: &ParamSetter, p: &OddDiodeParams, view: &mut View) {
    let r = &mut view.rng;
    let kinds = DiodeParam::ALL.len();
    let up = (r.uniform() * kinds as f32) as usize % kinds;
    let down = (r.uniform() * kinds as f32) as usize % kinds;
    let caps = [r.range(6., 80.), r.range(6., 80.)];
    let bias = if r.chance(0.4) { r.range(-50., 50.) } else { 0. };
    let levels = [0; 5].map(|_| if r.chance(0.7) { r.range(10., 90.) } else { 0. });
    let q = Preset {
        name: "",
        up,
        down,
        drive: r.range(6., 32.),
        boost: p.boost.value(),
        up_cap: caps[0],
        down_cap: caps[1],
        bias,
        levels,
        h_drive: r.range(4., 20.),
        blend: if r.chance(0.3) { 0. } else { r.range(10., 90.) },
        tone: r.range(3_000., 14_000.),
        mix: p.mix.value(),
        output_db: nih_plug::util::gain_to_db(p.output.value()),
    };
    presets::apply(setter, p, &q);
    if let Ok(mut n) = p.preset.write() {
        *n = "Random".into();
    }
    view.loaded = Some(q);
}

// ---------------------------------------------------------------- window size

pub fn zoom_for(window_width: u32) -> f32 {
    (window_width as f32).clamp(MIN_WIDTH, MAX_WIDTH) / LAYOUT_W
}

pub fn window_size_for(width: f32) -> (u32, u32) {
    let width = width.clamp(MIN_WIDTH, MAX_WIDTH);
    (width.round() as u32, (width * 640. / LAYOUT_W).round() as u32)
}
/// A grip in the bottom-right corner. Dragging shows the new size; letting go asks the host.
fn resize_corner(ctx: &Context, state: &EguiState) {
    let size = 18.;
    let screen = ctx.screen_rect();
    let corner = Rect::from_min_size(screen.max - vec2(size, size), vec2(size, size));
    let zoom = ctx.pixels_per_point() / ctx.native_pixels_per_point().unwrap_or(1.);
    Area::new(Id::new("resize_corner")).order(Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        let response = ui.interact(corner, Id::new("resize_grip"), Sense::drag());
        let grab = Id::new("resize_grab");
        let mut wanted = None;
        if let Some(pointer) = response.interact_pointer_pos() {
            let pixels = pointer.x * zoom;
            if response.drag_started() {
                let offset = state.size().0 as f32 - pixels;
                ctx.data_mut(|d| d.insert_temp(grab, offset));
            }
            let offset = ctx.data(|d| d.get_temp::<f32>(grab)).unwrap_or_default();
            wanted = Some(window_size_for(pixels + offset));
        }
        let painter = ui.painter();
        if let Some((w, h)) = wanted.filter(|_| response.dragged()) {
            let outline = Rect::from_min_size(screen.min, vec2(w as f32, h as f32) / zoom);
            painter.rect_stroke(outline.shrink(1.), 4, Stroke::new(1.5, LIME), StrokeKind::Inside);
            let label = format!("{w} × {h}  ·  {:.0}%", zoom_for(w) * 100.);
            let at = outline.max.min(screen.max) - vec2(28., 28.);
            let text = painter.layout_no_wrap(label, FontId::monospace(12.), CREAM);
            let back = Rect::from_min_size(at - text.size(), text.size()).expand(6.);
            painter.rect_filled(back, 0, BG);
            painter.rect_stroke(back, 0, Stroke::new(1., LIME), StrokeKind::Inside);
            painter.galley(back.min + vec2(6., 6.), text, CREAM);
        }
        if response.drag_stopped() {
            if let Some(wanted) = wanted.filter(|&w| w != state.size()) {
                state.set_requested_size(wanted);
            }
        }
        if response.hovered() || response.dragged() {
            ctx.set_cursor_icon(CursorIcon::ResizeNwSe);
        }
        let color = if response.hovered() || response.dragged() { LIME } else { look().down.quiet };
        for i in 1..=3 {
            let d = i as f32 * 4.;
            painter.line_segment([corner.max - vec2(d + 3., 3.), corner.max - vec2(3., d + 3.)], Stroke::new(1.2, color));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn humps_leave_the_zero_line_empty() {
        let line = |v: &[f32]| v.iter().enumerate().map(|(i, &v)| (i as f32, v)).collect::<Vec<_>>();
        assert!(humps(&line(&[0.; 20]), 1.).is_empty());
        assert!(humps(&line(&[1e-4, -1e-4, 1e-4]), 1.).is_empty());
        let wave = line(&[0.5, 0.5, -0.5, -0.5, 0., 0., 0.5, 0.]);
        assert_eq!(humps(&wave, 1.), [vec![(0., 0.5), (1., 0.5), (1.5, 0.)], vec![(5., 0.), (6., 0.5), (7., 0.)]]);
        assert_eq!(humps(&wave, -1.), [vec![(1.5, 0.), (2., -0.5), (3., -0.5), (4., 0.)]]);
    }
}
