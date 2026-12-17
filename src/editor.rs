//! ODD DIODE's window, from NAPKIN "ODD DIODE · mockups" (sketch-1797409700): the halves from
//! round 4, P3 Lavender sheet; the top bar and the middle band from round 8, W3 All ink + black
//! knobs.
//!
//! One lavender sheet in black ink: black rules under the top bar and around the middle band. The top half is the Up diode and shows only the positive half of the live
//! output; the bottom half is the Down diode and shows the negative half. Each wave is drawn as
//! nested contour lines inside a chamfered grid frame, the input dashed, and a dotted line marks
//! where each side is clipping now. The odd harmonics sit on the zero band with H Drive, Blend,
//! Tone, Mix and Output as black knobs. Header: title, LOW / HIGH (underlined), ‹ preset → on an
//! underline, Save, Random.
//!
//! Laid out at 1200 × 640 points and zoomed to the window.

use crate::dsp::Rng;
use crate::presets::{self, Library, Preset, FACTORY};
use crate::update_check::{BannerStyle, UpdateCheck};
use crate::{DiodeParam, OddDiodeParams, QualityParam, Shared, SCOPE};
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
/// The Up sheet, and the Down sheet a shade deeper.
const LAV: Color32 = Color32::from_rgb(0xb9, 0x9b, 0xe8);
const LAV_DN: Color32 = Color32::from_rgb(0xa8, 0x88, 0xdd);
/// Engraving ink on the sheets, and its quiet text.
const INK: Color32 = Color32::from_rgb(0x16, 0x17, 0x19);
const INK_DIM: Color32 = Color32::from_rgb(0x3d, 0x2f, 0x55);
/// Box lines on charcoal.
const LINE: Color32 = Color32::from_rgb(0x2c, 0x2d, 0x31);
/// Quiet ink on the top bar, and the knobs' unlit ring.
const INK_SOFT: Color32 = Color32::from_rgb(0x5e, 0x4a, 0x85);
const RING: Color32 = Color32::from_rgb(0x8f, 0x74, 0xc6);

// ---------------------------------------------------------------- layout (points)
const HEAD: f32 = 64.;
/// Left edge of the BYPASS button in the top bar.
const BYPASS_X: f32 = 470. + RIGHT;
/// The top bar's controls moved right by this when the logo went beside the title (logo pick A).
const RIGHT: f32 = 117.;
const ZERO_TOP: f32 = 302.;
const ZERO_BOT: f32 = 386.;
const BOTTOM: f32 = 640.;
const WAVE_X: f32 = 340.;
/// How tall a full-scale half-wave is drawn.
const HALF_H: f32 = 216.;

#[derive(Default)]
enum Popup {
    #[default]
    None,
    Menu,
    Save(String),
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
fn slider(ui: &mut Ui, at: At, y: f32, label: &str, id: &str, p: &FloatParam, value: String, setter: &ParamSetter, hint: &str) {
    ui.painter().text(at.p(24., y), Align2::LEFT_CENTER, label, bold(13.), INK_DIM);
    let track = at.r(96., y - 1., 136., 2.);
    let r = drag(ui, track.expand2(vec2(8., 10.)), id, p, setter, false, hint);
    let v = p.unmodulated_normalized_value();
    let hot = r.hovered() || r.dragged();
    let painter = ui.painter();
    painter.rect_filled(track, 0, INK);
    let x = track.left() + track.width() * v;
    painter.rect_filled(Rect::from_min_max(pos2(track.left(), track.top() - 1.), pos2(x, track.bottom() + 1.)), 0, INK);
    painter.rect_filled(Rect::from_center_size(pos2(x, track.center().y), vec2(if hot { 12. } else { 10. }, 18.)), 0, INK);
    painter.text(at.p(316., y), Align2::RIGHT_CENTER, value, bold(13.), INK);
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// The three diodes as chamfered tabs: SI | GE | LED.
fn picker(ui: &mut Ui, at: At, y: f32, p: &EnumParam<DiodeParam>, setter: &ParamSetter, sheet: Color32, side: &str) {
    let w = (292. - 12.) / 3.;
    for (i, d) in DiodeParam::ALL.iter().enumerate() {
        let rect = at.r(24. + i as f32 * (w + 6.), y, w, 34.);
        let r = ui.interact(rect, Id::new(("pick", side, i)), Sense::click());
        let on = p.value() == *d;
        if on {
            cham_fill(ui, rect, 7., INK);
        } else {
            if r.hovered() {
                cham_fill(ui, rect, 7., mix(sheet, INK, 0.12));
            }
            cham_stroke(ui, rect, 7., Stroke::new(1.5, INK));
        }
        let name = match d {
            DiodeParam::Silicon => "SI",
            DiodeParam::Germanium => "GE",
            DiodeParam::Led => "LED",
        };
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, name, bold(14.), if on { sheet } else { INK_DIM });
        if r.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let hint = match d {
            DiodeParam::Silicon => "Silicon: clips at about 0.6 V, a firm knee",
            DiodeParam::Germanium => "Germanium: clips early (about 0.2 V), a soft knee",
            DiodeParam::Led => "LED: clips late (about 1.7 V): louder and more open",
        };
        if r.on_hover_text(hint).clicked() {
            setter.begin_set_parameter(p);
            setter.set_parameter(p, *d);
            setter.end_set_parameter(p);
        }
    }
}

fn signed(v: f32, unit: &str) -> String {
    let s = if v.abs() < 9.95 && v.fract().abs() > 0.05 { format!("{:.1}", v.abs()) } else { format!("{:.0}", v.abs()) };
    format!("{}{s}{unit}", if v < -0.05 { "−" } else { "+" })
}

fn show(ui: &mut Ui, setter: &ParamSetter, p: &OddDiodeParams, shared: &Shared, view: &mut View) {
    let at = At(ui.max_rect().min.to_vec2());
    let painter = ui.painter().clone();

    // ---- the two sheets
    painter.rect_filled(at.r(0., HEAD, LAYOUT_W, ZERO_TOP - HEAD), 0, LAV);
    painter.rect_filled(at.r(0., ZERO_BOT, LAYOUT_W, BOTTOM - ZERO_BOT), 0, LAV_DN);

    wave(ui, at, shared, view, p);

    // ---- Up
    spaced(ui, at.p(24., 90.), Align2::LEFT_CENTER, "/ UP · POSITIVE HALF", wide(11.), INK, 1.6);
    picker(ui, at, 112., &p.up, setter, LAV, "up");
    slider(ui, at, 169., "Drive", "drive", &p.drive, signed(p.drive.value(), " dB"), setter, "Drive into the diodes, for both halves");
    slider(ui, at, 199., "Cap", "upcap", &p.up_cap, format!("{:.0} nF", p.up_cap.value()), setter, "The capacitor on the top half: bigger is darker");

    // ---- Down
    spaced(ui, at.p(24., 412.), Align2::LEFT_CENTER, "// DOWN · NEGATIVE HALF", wide(11.), INK, 1.6);
    picker(ui, at, 434., &p.down, setter, LAV_DN, "down");
    slider(ui, at, 491., "Bias", "bias", &p.bias, signed(p.bias.value(), "%"), setter, "Pushes the wave toward one diode: + into the Up diode, − into the Down diode");
    slider(ui, at, 521., "Cap", "downcap", &p.down_cap, format!("{:.0} nF", p.down_cap.value()), setter, "The capacitor on the bottom half: bigger is darker");

    // ---- zero band: the same lavender between two black rules
    painter.rect_filled(at.r(0., ZERO_TOP, LAYOUT_W, ZERO_BOT - ZERO_TOP), 0, LAV);
    painter.rect_filled(at.r(0., ZERO_TOP, LAYOUT_W, 2.), 0, INK);
    painter.rect_filled(at.r(0., ZERO_BOT - 2., LAYOUT_W, 2.), 0, INK);
    let mid = (ZERO_TOP + ZERO_BOT) / 2.;
    painter.text(at.p(24., mid - 9.), Align2::LEFT_CENTER, "ODD", wide(15.), INK);
    painter.text(at.p(24., mid + 8.), Align2::LEFT_CENTER, "HARMONICS", wide(15.), INK);
    for (i, (h, name)) in p.harmonics().iter().zip(["3", "5", "7", "9", "11"]).enumerate() {
        let x = 184. + i as f32 * 34.;
        let bar = at.r(x, mid - 32., 20., 46.);
        let r = drag(ui, bar.expand2(vec2(6., 4.)), &format!("h{name}"), h, setter, true, &format!("The {name}th harmonic: drag up or down"));
        let v = h.unmodulated_normalized_value();
        let hot = r.hovered() || r.dragged();
        let painter = ui.painter();
        painter.rect_stroke(bar, 0, Stroke::new(if hot { 2. } else { 1.5 }, INK), StrokeKind::Inside);
        let top = bar.bottom() - bar.height() * v;
        let mut y = bar.bottom() - 2.;
        while y > top + 1. {
            painter.line_segment([pos2(bar.left(), y), pos2(bar.right(), y)], Stroke::new(2., INK));
            y -= 4.;
        }
        let label = if hot { format!("{:.0}", h.value()) } else { name.to_string() };
        painter.text(at.p(x + 10., mid + 26.), Align2::CENTER_CENTER, label, bold(11.), INK);
    }
    knob(ui, at, 362., mid, "H DRIVE", "hdrive", &p.h_drive, signed(p.h_drive.value(), " dB"), setter, "Drive into the harmonics");
    let tone = p.tone.value();
    let tone_s = if tone >= 1000. { format!("{:.1} kHz", tone / 1000.) } else { format!("{tone:.0} Hz") };
    let out_db = nih_plug::util::gain_to_db(p.output.value());
    let outs: [(f32, &str, &str, &FloatParam, String, &str); 4] = [
        (672., "BLEND", "blend", &p.blend, format!("{:.0}%", p.blend.value()), "0% all diode, 100% all odd harmonics"),
        (794., "TONE", "tone", &p.tone, tone_s, "Low-pass after the distortion"),
        (934., "MIX", "mix", &p.mix, format!("{:.0}%", p.mix.value()), "Clean against distorted"),
        (1058., "OUT", "out", &p.output, format!("{}{:.1} dB", if out_db < -0.05 { "−" } else if out_db > 0.05 { "+" } else { "" }, out_db.abs()), "Output level"),
    ];
    for (x, label, id, param, value, hint) in outs {
        knob(ui, at, x, mid, label, id, param, value, setter, hint);
    }

    if p.bypass.value() {
        // Bypassed: everything below the header steps back.
        painter.rect_filled(at.r(0., HEAD, LAYOUT_W, BOTTOM - HEAD), 0, BG.gamma_multiply(0.55));
    }

    // ---- header (last, so its menu sits on top)
    painter.rect_filled(at.r(0., 0., LAYOUT_W, HEAD), 0, LAV);
    painter.rect_filled(at.r(0., HEAD - 2., LAYOUT_W, 2.), 0, INK);
    header(ui, at, setter, p, view);
}

/// A black knob on the middle band: a 270° ring (lit part in ink) with a pointer, then the label
/// and value beside it. Drag up or down anywhere on it.
#[allow(clippy::too_many_arguments)]
fn knob(ui: &mut Ui, at: At, x: f32, mid: f32, label: &str, id: &str, p: &FloatParam, value: String, setter: &ParamSetter, hint: &str) {
    let rect = at.r(x - 4., mid - 28., 120., 56.);
    let r = drag(ui, rect, id, p, setter, true, &format!("{hint} (drag up or down)"));
    let hot = r.hovered() || r.dragged();
    let v = p.unmodulated_normalized_value();
    let c = at.p(x + 23., mid);
    let rad = 19.;
    let a0 = -225f32.to_radians();
    let arc = |from: f32, to: f32| -> Vec<Pos2> {
        let n = ((to - from).abs() / 0.06).ceil().max(2.) as usize;
        (0..=n).map(|i| {
            let a = from + (to - from) * i as f32 / n as f32;
            c + vec2(a.cos(), a.sin()) * rad
        }).collect()
    };
    let painter = ui.painter();
    painter.add(Shape::line(arc(a0, a0 + 1.5 * std::f32::consts::PI), Stroke::new(3., RING)));
    let a1 = a0 + v * 1.5 * std::f32::consts::PI;
    if v > 0.002 {
        painter.add(Shape::line(arc(a0, a1), Stroke::new(3., INK)));
    }
    painter.line_segment([c, c + vec2(a1.cos(), a1.sin()) * rad], Stroke::new(if hot { 3. } else { 2.5 }, INK));
    spaced(ui, at.p(x + 56., mid - 9.), Align2::LEFT_CENTER, label, bold(9.5), INK_DIM, 1.8);
    ui.painter().text(at.p(x + 56., mid + 9.), Align2::LEFT_CENTER, value, bold(15.), INK);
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
    let w = LAYOUT_W - WAVE_X;
    let x = |i: usize| WAVE_X + (i - start) as f32 / len as f32 * w;
    let peak_in = inp[start..start + len].iter().fold(0f32, |a, v| a.max(v.abs()));
    let quiet = peak_in < 1e-4;
    let step = (len / 430).max(1);

    for (side, sheet, base, sign, frame) in [(0, LAV, ZERO_TOP, 1f32, at.r(WAVE_X + 4., HEAD + 8., w - 14., ZERO_TOP - HEAD - 12.)), (1, LAV_DN, ZERO_BOT, -1f32, at.r(WAVE_X + 4., ZERO_BOT + 4., w - 14., BOTTOM - ZERO_BOT - 12.))] {
        // Grid every 32 points from the zero line, clipped to the chamfered frame.
        let c = 22.;
        let grid = Stroke::new(1., mix(sheet, INK, 0.2));
        let mut gx = frame.left();
        while gx <= frame.right() {
            let top = frame.top() + (c - (gx - frame.left())).max(0.);
            let bot = frame.bottom() - (gx - (frame.right() - c)).max(0.);
            ui.painter().line_segment([pos2(gx, top), pos2(gx, bot)], grid);
            gx += 32.;
        }
        let zero = at.p(0., base).y;
        let mut gy = zero;
        loop {
            if gy >= frame.top() && gy <= frame.bottom() {
                let l = frame.left() + (c - (gy - frame.top())).max(0.);
                let r = frame.right() - (gy - (frame.bottom() - c)).max(0.);
                ui.painter().line_segment([pos2(l, gy), pos2(r, gy)], grid);
            }
            gy -= sign * 32.;
            if gy < frame.top() - 1. || gy > frame.bottom() + 1. {
                break;
            }
        }
        cham_stroke(ui, frame, c, Stroke::new(1.5, mix(sheet, INK, 0.7)));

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
        const N: usize = 18;
        for j in 1..N {
            let k = j as f32 / N as f32;
            let line: Vec<Pos2> = pts.iter().map(|&(px, v)| at.p(px, y(v, k))).collect();
            ui.painter().add(Shape::line(line, Stroke::new(1.1, mix(sheet, INK, 0.35 + 0.5 * k))));
        }
        let line: Vec<Pos2> = pts.iter().map(|&(px, v)| at.p(px, y(v, 1.))).collect();
        ui.painter().add(Shape::line(line, Stroke::new(2.6, INK)));
        // The input, dashed.
        let dashed: Vec<Pos2> = (start..start + len).step_by(step).map(|i| at.p(x(i), y(inp[i], 1.))).collect();
        for seg in dashed.chunks(4).step_by(2) {
            if seg.len() > 1 {
                ui.painter().add(Shape::line(seg.to_vec(), Stroke::new(1.3, mix(sheet, INK, 0.45))));
            }
        }
        // Where this side reaches now (falls slowly): the knee line.
        view.reach[side] = if quiet { view.reach[side] * 0.97 } else { reach.max(view.reach[side] * 0.985) };
        let ly = y(sign * view.reach[side].min(1.05), 1.);
        if view.reach[side] > 0.02 {
            let mut x0 = WAVE_X;
            while x0 < LAYOUT_W - 14. {
                ui.painter().line_segment([at.p(x0, ly), at.p(x0 + 2., ly)], Stroke::new(1.3, INK));
                x0 += 7.;
            }
            let kind = if side == 0 { p.up.value() } else { p.down.value() };
            let name = match kind {
                DiodeParam::Silicon => "SI KNEE",
                DiodeParam::Germanium => "GE KNEE",
                DiodeParam::Led => "LED KNEE",
            };
            let ty = if side == 0 { ly - 12. } else { ly + 13. };
            spaced(ui, at.p(LAYOUT_W - 24., ty), Align2::RIGHT_CENTER, name, bold(11.), INK, 2.);
        }
    }
    if quiet {
        spaced(ui, at.p(WAVE_X + w / 2., ZERO_TOP - 40.), Align2::CENTER_CENTER, "PLAY SOMETHING", bold(12.), INK_DIM, 2.);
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

/// Oversampling: LOW (4x) / HIGH (8x) as two words; the one in use is underlined.
fn quality(ui: &mut Ui, at: At, setter: &ParamSetter, p: &OddDiodeParams) {
    let now = p.quality.value();
    let mut x = 591. + RIGHT;
    for (q, name, hint) in [
        (QualityParam::Low, "LOW", "Low quality: 4x oversampling, light on CPU"),
        (QualityParam::High, "HIGH", "High quality: 8x oversampling, less aliasing on high notes, about twice the CPU"),
    ] {
        let on = now == q;
        let rect = spaced(ui, at.p(x, HEAD / 2. - 3.), Align2::LEFT_CENTER, name, bold(12.), if on { INK } else { INK_SOFT }, 1.4);
        let resp = ui.interact(rect.expand2(vec2(6., 10.)), Id::new(("quality", name)), Sense::click());
        if on {
            ui.painter().rect_filled(Rect::from_min_size(pos2(rect.left(), rect.bottom() + 3.), vec2(rect.width(), 3.)), 0, INK);
        } else if resp.hovered() {
            ui.painter().rect_filled(Rect::from_min_size(pos2(rect.left(), rect.bottom() + 4.), vec2(rect.width(), 1.5)), 0, INK_SOFT);
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.on_hover_text(hint).clicked() && !on {
            setter.begin_set_parameter(&p.quality);
            setter.set_parameter(&p.quality, q);
            setter.end_set_parameter(&p.quality);
        }
        x = rect.right() + 12.;
    }
}

/// BYPASS: the dry sound, in time (the effect keeps running behind it). Filled in ink while on.
fn bypass(ui: &Ui, at: At, setter: &ParamSetter, p: &OddDiodeParams) {
    let on = p.bypass.value();
    let b = at.r(BYPASS_X, 12., 96., 36.);
    let r = ui.interact(b, Id::new("bypass"), Sense::click());
    let hot = r.hovered();
    if hot {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if on {
        cham_fill(ui, b, 8., INK);
    } else if hot {
        cham_fill(ui, b, 8., mix(LAV, INK, 0.15));
        cham_stroke(ui, b, 8., Stroke::new(1.5, INK));
    } else {
        cham_stroke(ui, b, 8., Stroke::new(1.5, INK));
    }
    spaced(ui, b.center(), Align2::CENTER_CENTER, "BYPASS", bold(12.), if on { LAV } else { INK }, 1.4);
    if r.on_hover_text(if on { "Bypassed: click to hear ODD DIODE again" } else { "Bypass: hear the dry sound" }).clicked() {
        setter.begin_set_parameter(&p.bypass);
        setter.set_parameter(&p.bypass, !on);
        setter.end_set_parameter(&p.bypass);
    }
}

fn header(ui: &mut Ui, at: At, setter: &ParamSetter, p: &OddDiodeParams, view: &mut View) {
    let title = ui.painter().text(at.p(24., HEAD / 2.), Align2::LEFT_CENTER, "ODD DIODE.", wide(30.), INK);
    // A hairline, then the SpaceKidLabs logo in ink, as in GENDY, FAX, ALIAS and BIRD (logo pick A).
    let (cy, rule) = (HEAD / 2., title.max.x + 12.);
    ui.painter().line_segment([pos2(rule, at.p(0., cy - 14.).y), pos2(rule, at.p(0., cy + 14.).y)], Stroke::new(1., INK.gamma_multiply(0.45)));
    spacekidlabs(ui, pos2(rule + 11., at.p(0., cy).y), 0.38, INK);

    let name = p.preset.read().map(|n| n.clone()).unwrap_or_default();
    let clean = name.trim_end_matches('*').to_string();
    let dirty = view.loaded.as_ref().is_some_and(|q| differs(q, &presets::capture(p)));
    let shown = if clean.is_empty() { "(NO PRESET)".to_string() } else if dirty { format!("{} *", clean.to_uppercase()) } else { clean.to_uppercase() };

    quality(ui, at, setter, p);
    bypass(ui, at, setter, p);

    // ‹ PRESET → on a thick underline.
    let box_r = at.r(695. + RIGHT, 12., 260., 34.);
    ui.painter().rect_filled(Rect::from_min_size(box_r.left_bottom(), vec2(box_r.width(), 3.)), 0, INK);
    let prev = ui.interact(Rect::from_min_size(box_r.min, vec2(34., box_r.height())), Id::new("prev"), Sense::click());
    let next = ui.interact(Rect::from_min_size(box_r.right_top() - vec2(34., 0.), vec2(34., box_r.height())), Id::new("next"), Sense::click());
    let mid = ui.interact(box_r.shrink2(vec2(34., 0.)), Id::new("preset"), Sense::click());
    for (i, r) in [&prev, &next].into_iter().enumerate() {
        if r.hovered() {
            ui.painter().rect_filled(r.rect.shrink2(vec2(4., 6.)), 0, mix(LAV, INK, 0.15));
        }
        // ‹ back, → next (drawn: the arrow is not in the font's latin subset).
        let c = r.rect.center();
        let s = Stroke::new(2., INK);
        if i == 0 {
            ui.painter().add(Shape::line(vec![c + vec2(2., -5.), c + vec2(-3., 0.), c + vec2(2., 5.)], s));
        } else {
            ui.painter().line_segment([c + vec2(-6., 0.), c + vec2(6., 0.)], s);
            ui.painter().add(Shape::line(vec![c + vec2(1., -5.), c + vec2(6., 0.), c + vec2(1., 5.)], s));
        }
    }
    ui.painter().text(box_r.center(), Align2::CENTER_CENTER, &shown, wide(16.), if mid.hovered() { INK_SOFT } else { INK });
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
    if r.on_hover_text("Random: new diodes, drive and harmonics (Mix and Out stay)").clicked() {
        random(setter, p, view);
    }
    die(ui, dice.center(), ink);

    let ctx = ui.ctx().clone();
    match &mut view.popup {
        Popup::None => {}
        Popup::Menu => {
            let mut pick = None;
            let area = Area::new(Id::new("preset_menu")).order(Order::Foreground).fixed_pos(box_r.left_bottom() + vec2(0., 4.)).show(&ctx, |ui| {
                Frame::NONE.fill(BG).stroke(Stroke::new(1.5, LIME)).inner_margin(12.).show(ui, |ui| {
                    ui.set_width(box_r.width() - 24.);
                    ui.label(RichText::new("FACTORY").size(10.).color(DIM));
                    for (i, n) in names.iter().enumerate() {
                        if i == FACTORY.len() {
                            ui.separator();
                            ui.label(RichText::new("YOURS").size(10.).color(DIM));
                        }
                        let r = ui.add(Label::new(RichText::new(n.to_uppercase()).size(13.).color(if Some(i) == idx { LIME } else { CREAM })).sense(Sense::click()));
                        if r.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if r.clicked() {
                            pick = Some(i);
                        }
                    }
                });
            });
            if let Some(i) = pick {
                load(setter, p, view, i);
                view.popup = Popup::None;
            } else if area.response.clicked_elsewhere() && !mid.clicked() {
                view.popup = Popup::None;
            }
        }
        Popup::Save(text) => {
            let mut done = None;
            Area::new(Id::new("preset-save")).order(Order::Foreground).fixed_pos(at.p(700., 56.)).show(&ctx, |ui| {
                Frame::NONE.fill(BG).stroke(Stroke::new(1.5, LIME)).inner_margin(12.).show(ui, |ui| {
                    ui.set_width(300.);
                    ui.label(RichText::new("SAVE PRESET").size(13.).color(LIME));
                    let edit = ui.add(TextEdit::singleline(text).hint_text("Name").desired_width(276.));
                    edit.request_focus();
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                            done = Some(true);
                        }
                        if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                            done = Some(false);
                        }
                    });
                });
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

fn differs(a: &Preset, b: &Preset) -> bool {
    a.up != b.up
        || a.down != b.down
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

/// New diodes, drive, caps, bias, harmonics, blend and tone; Mix and Output stay.
fn random(setter: &ParamSetter, p: &OddDiodeParams, view: &mut View) {
    let r = &mut view.rng;
    let up = (r.uniform() * 3.) as usize % 3;
    let down = (r.uniform() * 3.) as usize % 3;
    let caps = [r.range(6., 80.), r.range(6., 80.)];
    let bias = if r.chance(0.4) { r.range(-50., 50.) } else { 0. };
    let levels = [0; 5].map(|_| if r.chance(0.7) { r.range(10., 90.) } else { 0. });
    let q = Preset {
        name: "",
        up,
        down,
        drive: r.range(6., 32.),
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
        let color = if response.hovered() || response.dragged() { LIME } else { INK_DIM };
        for i in 1..=3 {
            let d = i as f32 * 4.;
            painter.line_segment([corner.max - vec2(d + 3., 3.), corner.max - vec2(3., d + 3.)], Stroke::new(1.2, color));
        }
    });
}
