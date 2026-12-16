//! ODD DIODE's window, from NAPKIN "ODD DIODE · mockups" round 3, E5 Soft (sketch-1797409700).
//!
//! The window is the wave cut in two. The top half (peach) is the Up diode and shows only the
//! positive half of the live output; the bottom half (sky) is the Down diode and shows the
//! negative half. The input is the dashed line, and a dotted line marks where each side
//! is clipping now. The odd harmonics sit on the zero line between them, with Blend,
//! Tone, Mix and Output. Header: ‹ preset ›, Save (floppy) and Random (die).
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

const BG: Color32 = Color32::from_rgb(251, 247, 243);
const INK: Color32 = Color32::from_rgb(58, 51, 64);
const MUTED: Color32 = Color32::from_rgb(132, 124, 138);
const UP: Color32 = Color32::from_rgb(240, 120, 74);
const UP_BG: Color32 = Color32::from_rgb(255, 228, 214);
const DN: Color32 = Color32::from_rgb(63, 134, 214);
const DN_BG: Color32 = Color32::from_rgb(220, 235, 250);
const TRACK: Color32 = Color32::from_rgb(232, 226, 226);

// ---------------------------------------------------------------- layout (points)
const HEAD: f32 = 54.;
const UP_TOP: f32 = 54.;
const ZERO_TOP: f32 = 305.;
const ZERO_BOT: f32 = 390.;
const BOTTOM: f32 = 640.;
const WAVE_X: f32 = 340.;
/// Nunito sits a little low in its line box: centred text is drawn this much higher.
const NUDGE: f32 = 2.5;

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
            ctx.request_repaint_after(Duration::from_millis(30));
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
            update.show(ctx, BannerStyle { fill: BG, ink: INK, accent: UP, line: MUTED });
        },
    )
}

fn find(library: &Library, name: &str) -> Option<Preset> {
    FACTORY.iter().find(|q| q.name == name).cloned().or_else(|| library.entries.iter().find(|e| e.name == name).map(|e| e.preset.clone()))
}

fn style(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("nunito-bold".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/nunito-bold.ttf"))));
    fonts.font_data.insert("mono".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/space-mono-latin-400-normal.ttf"))));
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "nunito-bold".into());
    fonts.families.insert(FontFamily::Name("regular".into()), vec!["nunito-bold".into()]);
    fonts.families.insert(FontFamily::Name("mono".into()), vec!["mono".into()]);
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "mono".into());
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style()).clone();
    style.visuals = Visuals::light();
    style.visuals.override_text_color = Some(INK);
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = BG;
    style.visuals.window_stroke = Stroke::new(1., INK);
    style.visuals.extreme_bg_color = Color32::WHITE;
    style.visuals.selection.bg_fill = UP_BG;
    style.visuals.selection.stroke = Stroke::new(1., INK);
    ctx.set_style(style);
}

fn bold(size: f32) -> FontId {
    FontId::proportional(size)
}
fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("regular".into()))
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

/// A labelled slider row: name, track with a round thumb, value.
#[allow(clippy::too_many_arguments)]
fn slider(ui: &mut Ui, at: At, y: f32, label: &str, p: &FloatParam, setter: &ParamSetter, color: Color32, hint: &str) {
    ui.painter().text(at.p(24., y - NUDGE), Align2::LEFT_CENTER, label, bold(14.), INK);
    let track = at.r(104., y - 3., 138., 6.);
    let hit = track.expand2(vec2(10., 10.));
    let r = drag(ui, hit, &label_id(label, color), p, setter, false, hint);
    let v = p.unmodulated_normalized_value();
    let painter = ui.painter();
    painter.rect_filled(track, 3, TRACK);
    painter.rect_filled(Rect::from_min_max(track.min, pos2(track.left() + track.width() * v, track.bottom())), 3, color);
    let thumb = pos2(track.left() + track.width() * v, track.center().y);
    painter.circle(thumb, if r.hovered() || r.dragged() { 10. } else { 9. }, color, Stroke::new(2., Color32::WHITE));
    painter.text(at.p(316., y), Align2::RIGHT_CENTER, p.to_string(), regular(14.), if r.dragged() { color } else { INK });
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

fn label_id(label: &str, color: Color32) -> String {
    format!("{label}-{:?}", color)
}

/// The three diodes as round radio buttons, one per line.
fn radio(ui: &mut Ui, at: At, y: f32, p: &EnumParam<DiodeParam>, setter: &ParamSetter, color: Color32, side: &str) {
    for (i, d) in DiodeParam::ALL.iter().enumerate() {
        let row = at.r(20., y + i as f32 * 21. - 9., 200., 19.);
        let r = ui.interact(row, Id::new(("radio", side, i)), Sense::click());
        let on = p.value() == *d;
        let c = at.p(30., y + i as f32 * 21.);
        let painter = ui.painter();
        if on {
            painter.circle_filled(c, 7., color);
        } else {
            painter.circle_stroke(c, 6., Stroke::new(1.6, if r.hovered() { color } else { INK }));
        }
        let name = match d {
            DiodeParam::Silicon => "Silicon",
            DiodeParam::Germanium => "Germanium",
            DiodeParam::Led => "LED",
        };
        painter.text(at.p(46., y + i as f32 * 21. - NUDGE), Align2::LEFT_CENTER, name, bold(15.), if on { INK } else { MUTED });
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

fn show(ui: &mut Ui, setter: &ParamSetter, p: &OddDiodeParams, shared: &Shared, view: &mut View) {
    let at = At(ui.max_rect().min.to_vec2());
    let painter = ui.painter().clone();

    // ---- the two halves
    painter.rect_filled(at.r(0., UP_TOP, LAYOUT_W, ZERO_TOP - UP_TOP), 0, UP_BG);
    painter.rect_filled(at.r(0., ZERO_BOT, LAYOUT_W, BOTTOM - ZERO_BOT), 0, DN_BG);

    wave(ui, at, shared, view, p);

    // ---- Up
    painter.text(at.p(24., 80.), Align2::LEFT_CENTER, "UP  ·  POSITIVE HALF", bold(13.), UP);
    radio(ui, at, 108., &p.up, setter, UP, "up");
    slider(ui, at, 186., "Drive", &p.drive, setter, UP, "Drive into the diodes, for both halves");
    slider(ui, at, 216., "Cap", &p.up_cap, setter, UP, "The capacitor on the top half: bigger is darker");

    // ---- Down
    painter.text(at.p(24., 416.), Align2::LEFT_CENTER, "DOWN  ·  NEGATIVE HALF", bold(13.), DN);
    radio(ui, at, 444., &p.down, setter, DN, "down");
    slider(ui, at, 522., "Bias", &p.bias, setter, DN, "Pushes the wave toward one diode: + into the Up diode, − into the Down diode");
    slider(ui, at, 552., "Cap", &p.down_cap, setter, DN, "The capacitor on the bottom half: bigger is darker");

    // ---- zero band: harmonics and output
    let mid = (ZERO_TOP + ZERO_BOT) / 2.;
    painter.text(at.p(24., mid), Align2::LEFT_CENTER, "ODD HARMONICS", bold(13.), INK);
    for (i, (h, name)) in p.harmonics().iter().zip(["3", "5", "7", "9", "11"]).enumerate() {
        let x = 176. + i as f32 * 38.;
        let bar = at.r(x, mid - 30., 22., 44.);
        let r = drag(ui, bar.expand2(vec2(6., 4.)), &format!("h{name}"), h, setter, true, &format!("The {name}th harmonic: drag up or down"));
        let v = h.unmodulated_normalized_value();
        let painter = ui.painter();
        painter.rect_filled(bar, 4, TRACK);
        painter.rect_filled(Rect::from_min_max(pos2(bar.left(), bar.bottom() - bar.height() * v), bar.max), 4, if r.hovered() || r.dragged() { UP } else { INK });
        painter.text(at.p(x + 11., mid + 24.), Align2::CENTER_CENTER, if r.hovered() || r.dragged() { format!("{:.0}", h.value()) } else { name.to_string() }, bold(12.), INK);
    }
    number(ui, at, 418., mid, "H DRIVE", &p.h_drive, setter, "Drive into the harmonics");
    let outs: [(&str, &FloatParam, &str); 4] = [
        ("BLEND", &p.blend, "0 % all diode, 100 % all odd harmonics"),
        ("TONE", &p.tone, "Low-pass after the distortion"),
        ("MIX", &p.mix, "Clean against distorted"),
        ("OUT", &p.output, "Output level"),
    ];
    for (i, (label, param, hint)) in outs.iter().enumerate() {
        number(ui, at, 832. + i as f32 * 96., mid, label, param, setter, hint);
    }

    // ---- header (last, so its menu sits on top)
    header(ui, at, setter, p, view);
}

#[allow(clippy::too_many_arguments)]
fn number(ui: &mut Ui, at: At, x: f32, mid: f32, label: &str, p: &FloatParam, setter: &ParamSetter, hint: &str) {
    let rect = at.r(x - 44., mid - 24., 88., 48.);
    let r = drag(ui, rect, label, p, setter, true, &format!("{hint} (drag up or down)"));
    let hot = r.hovered() || r.dragged();
    let painter = ui.painter();
    if hot {
        painter.rect_filled(rect, 10, mix(BG, UP, 0.12));
    }
    painter.text(at.p(x, mid - 10.), Align2::CENTER_CENTER, label, bold(11.), INK);
    let value = p.to_string().replace(" %", "%").replace("-", "−");
    painter.text(at.p(x, mid + 10.), Align2::CENTER_CENTER, value, bold(17.), if r.dragged() { UP } else { INK });
}

/// The live wave: its positive half in the Up half, its negative half in the Down half.
fn wave(ui: &Ui, at: At, shared: &Shared, view: &mut View, p: &OddDiodeParams) {
    shared.read(&mut view.input, &mut view.output);
    let (inp, out) = (&view.input[..], &view.output[..]);
    // Steady picture: about two cycles, starting on a rising zero crossing of the input.
    let rising: Vec<usize> = (1..SCOPE).filter(|&i| inp[i - 1] <= 0. && inp[i] > 0.).collect();
    let period = if rising.len() >= 3 { ((rising[rising.len() - 1] - rising[0]) / (rising.len() - 1)).clamp(40, 1800) } else { 1000 };
    let len = (period * 2).clamp(240, SCOPE - 1);
    let start = rising.iter().rev().find(|&&i| i + len < SCOPE).copied().unwrap_or(SCOPE - 1 - len);
    let w = LAYOUT_W - WAVE_X;
    let half_h = 220.;
    let x = |i: usize| WAVE_X + (i - start) as f32 / len as f32 * w;
    let peak_in = inp[start..start + len].iter().fold(0f32, |a, v| a.max(v.abs()));
    let quiet = peak_in < 1e-4;

    for (side, color, base, sign) in [(0, UP, ZERO_TOP, 1f32), (1, DN, ZERO_BOT, -1f32)] {
        let y = |v: f32| base - sign * (v * sign).max(0.).min(1.05) * half_h;
        let mut line: Vec<Pos2> = Vec::with_capacity(len + 2);
        let mut fill: Vec<Pos2> = Vec::with_capacity(len + 2);
        let step = (len / 900).max(1);
        let mut reach = 0f32;
        for i in (start..start + len).step_by(step) {
            let v = out[i];
            reach = reach.max(v * sign);
            let pt = at.p(x(i), y(v));
            line.push(pt);
            fill.push(pt);
        }
        // Fill: the wave's half closed along the zero line, drawn as thin columns (egui fills
        // only convex shapes).
        // Opaque mixes: see-through colours come out wrong in the plugin window.
        let color_fill = mix(if side == 0 { UP_BG } else { DN_BG }, color, 0.28);
        let dash = mix(if side == 0 { UP_BG } else { DN_BG }, color, 0.6);
        for pt in &fill {
            let zero = at.p(pt.x, base).y;
            if (pt.y - zero).abs() > 0.5 {
                ui.painter().line_segment([*pt, pos2(pt.x, zero)], Stroke::new(w / fill.len() as f32 + 0.6, color_fill));
            }
        }
        ui.painter().add(Shape::line(line, Stroke::new(3., color)));
        // The input, dashed.
        let dashed: Vec<Pos2> = (start..start + len).step_by(step).map(|i| at.p(x(i), y(inp[i]))).collect();
        for seg in dashed.chunks(6).step_by(2) {
            if seg.len() > 1 {
                ui.painter().add(Shape::line(seg.to_vec(), Stroke::new(1.5, dash)));
            }
        }
        // Where this side reaches now (falls slowly): the clip line.
        view.reach[side] = if quiet { view.reach[side] * 0.97 } else { reach.max(view.reach[side] * 0.985) };
        let ly = y(sign * view.reach[side].min(1.05));
        if view.reach[side] > 0.02 {
            for k in 0..((LAYOUT_W - WAVE_X) / 8.) as usize {
                let x0 = WAVE_X + k as f32 * 8.;
                ui.painter().circle_filled(at.p(x0, ly), 1., color);
            }
            let kind = if side == 0 { p.up.value() } else { p.down.value() };
            let name = match kind {
                DiodeParam::Silicon => "silicon knee",
                DiodeParam::Germanium => "germanium knee",
                DiodeParam::Led => "LED knee",
            };
            let ty = if side == 0 { ly - 10. } else { ly + 12. };
            ui.painter().text(at.p(LAYOUT_W - 12., ty), Align2::RIGHT_CENTER, name, bold(12.), color);
        }
    }
    if quiet {
        ui.painter().text(at.p(WAVE_X + w / 2., ZERO_TOP - 30.), Align2::CENTER_CENTER, "play something", regular(14.), MUTED);
    }
}

// ---------------------------------------------------------------- header

fn icon_button(ui: &Ui, rect: Rect, id: &str) -> Response {
    let r = ui.interact(rect, Id::new(id), Sense::click());
    let fill = if r.is_pointer_button_down_on() { UP_BG } else if r.hovered() { Color32::WHITE } else { BG };
    ui.painter().rect(rect, 14, fill, Stroke::new(1.5, INK), StrokeKind::Inside);
    if r.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    r
}

fn floppy(ui: &Ui, c: Pos2) {
    let s = Stroke::new(1.6, INK);
    let p = |x: f32, y: f32| c + vec2(x, y);
    ui.painter().add(Shape::line(vec![p(-7., -7.), p(4., -7.), p(7., -4.), p(7., 7.), p(-7., 7.), p(-7., -7.)], s));
    ui.painter().add(Shape::line(vec![p(-4., -7.), p(-4., -2.), p(3., -2.), p(3., -7.)], s));
}

fn die(ui: &Ui, c: Pos2) {
    for (x, y) in [(-4., -4.), (4., -4.), (0., 0.), (-4., 4.), (4., 4.)] {
        ui.painter().circle_filled(c + vec2(x, y), 1.8, INK);
    }
}

/// Oversampling: LOW (4x) | HIGH (8x), a two-part pill left of the presets.
fn quality(ui: &mut Ui, at: At, setter: &ParamSetter, p: &OddDiodeParams) {
    let whole = at.r(726., 11., 108., 32.);
    ui.painter().rect(whole, 16, BG, Stroke::new(1.5, INK), StrokeKind::Inside);
    let now = p.quality.value();
    for (i, (q, name, hint)) in [
        (QualityParam::Low, "LOW", "Low quality: 4x oversampling, light on CPU"),
        (QualityParam::High, "HIGH", "High quality: 8x oversampling, less aliasing on high notes, about twice the CPU"),
    ]
    .into_iter()
    .enumerate()
    {
        let r = Rect::from_min_size(whole.min + vec2(i as f32 * whole.width() / 2., 0.), vec2(whole.width() / 2., whole.height()));
        let resp = ui.interact(r, Id::new(("quality", i)), Sense::click());
        let on = now == q;
        if on {
            ui.painter().rect_filled(r.shrink(4.), 12, INK);
        }
        let ink = if on { BG } else if resp.hovered() { UP } else { MUTED };
        ui.painter().text(r.center() - vec2(0., NUDGE * 0.4), Align2::CENTER_CENTER, name, bold(13.), ink);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.on_hover_text(hint).clicked() && !on {
            setter.begin_set_parameter(&p.quality);
            setter.set_parameter(&p.quality, q);
            setter.end_set_parameter(&p.quality);
        }
    }
}

fn header(ui: &mut Ui, at: At, setter: &ParamSetter, p: &OddDiodeParams, view: &mut View) {
    let title = ui.painter().text(at.p(24., HEAD / 2.), Align2::LEFT_CENTER, "ODD DIODE", bold(24.), INK);
    spacekidlabs(ui, pos2(title.right() + 18., at.p(0., HEAD / 2.).y), 0.36, INK);

    let name = p.preset.read().map(|n| n.clone()).unwrap_or_default();
    let clean = name.trim_end_matches('*').to_string();
    let dirty = view.loaded.as_ref().is_some_and(|q| differs(q, &presets::capture(p)));
    let shown = if clean.is_empty() { "(no preset)".to_string() } else if dirty { format!("{clean} *") } else { clean.clone() };

    quality(ui, at, setter, p);

    let box_r = at.r(850., 11., 230., 32.);
    ui.painter().rect(box_r, 16, BG, Stroke::new(1.5, INK), StrokeKind::Inside);
    let prev = ui.interact(Rect::from_min_size(box_r.min, vec2(32., box_r.height())), Id::new("prev"), Sense::click());
    let next = ui.interact(Rect::from_min_size(box_r.right_top() - vec2(32., 0.), vec2(32., box_r.height())), Id::new("next"), Sense::click());
    let mid = ui.interact(box_r.shrink2(vec2(32., 0.)), Id::new("preset"), Sense::click());
    for (r, s, off) in [(&prev, "‹", 6.), (&next, "›", -6.)] {
        ui.painter().text(r.rect.center() + vec2(off, -1.), Align2::CENTER_CENTER, s, bold(18.), if r.hovered() { UP } else { INK });
    }
    ui.painter().text(box_r.center(), Align2::CENTER_CENTER, &shown, bold(15.), if mid.hovered() { UP } else { INK });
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
    let save = at.r(1092., 10., 34., 34.);
    if icon_button(ui, save, "save").on_hover_text("Save preset").clicked() {
        view.popup = Popup::Save(if FACTORY.iter().any(|q| q.name == clean) { String::new() } else { clean.clone() });
    }
    floppy(ui, save.center());
    let dice = at.r(1138., 10., 34., 34.);
    if icon_button(ui, dice, "random").on_hover_text("Random: new diodes, drive and harmonics (Mix and Out stay)").clicked() {
        random(setter, p, view);
    }
    die(ui, dice.center());

    let ctx = ui.ctx().clone();
    match &mut view.popup {
        Popup::None => {}
        Popup::Menu => {
            let mut pick = None;
            let area = Area::new(Id::new("preset_menu")).order(Order::Foreground).fixed_pos(box_r.left_bottom() + vec2(0., 4.)).show(&ctx, |ui| {
                Frame::NONE.fill(Color32::WHITE).stroke(Stroke::new(1.5, INK)).corner_radius(12).inner_margin(10.).show(ui, |ui| {
                    ui.set_width(box_r.width() - 20.);
                    ui.label(RichText::new("FACTORY").size(10.).color(MUTED));
                    for (i, n) in names.iter().enumerate() {
                        if i == FACTORY.len() {
                            ui.separator();
                            ui.label(RichText::new("YOURS").size(10.).color(MUTED));
                        }
                        let r = ui.add(Label::new(RichText::new(n).size(14.).color(if Some(i) == idx { UP } else { INK })).sense(Sense::click()));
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
            Area::new(Id::new("preset-save")).order(Order::Foreground).fixed_pos(at.p(850., 50.)).show(&ctx, |ui| {
                Frame::NONE.fill(Color32::WHITE).stroke(Stroke::new(1.5, INK)).corner_radius(12).inner_margin(12.).show(ui, |ui| {
                    ui.set_width(300.);
                    ui.label(RichText::new("Save preset").size(15.));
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
            painter.rect_stroke(outline.shrink(1.), 4, Stroke::new(1.5, UP), StrokeKind::Inside);
            let label = format!("{w} × {h}  ·  {:.0}%", zoom_for(w) * 100.);
            let at = outline.max.min(screen.max) - vec2(28., 28.);
            let text = painter.layout_no_wrap(label, FontId::monospace(12.), INK);
            let back = Rect::from_min_size(at - text.size(), text.size()).expand(6.);
            painter.rect_filled(back, 4, Color32::WHITE);
            painter.rect_stroke(back, 4, Stroke::new(1., UP), StrokeKind::Inside);
            painter.galley(back.min + vec2(6., 6.), text, INK);
        }
        if response.drag_stopped() {
            if let Some(wanted) = wanted.filter(|&w| w != state.size()) {
                state.set_requested_size(wanted);
            }
        }
        if response.hovered() || response.dragged() {
            ctx.set_cursor_icon(CursorIcon::ResizeNwSe);
        }
        let color = if response.hovered() || response.dragged() { INK } else { MUTED };
        for i in 1..=3 {
            let d = i as f32 * 4.;
            painter.line_segment([corner.max - vec2(d + 3., 3.), corner.max - vec2(3., d + 3.)], Stroke::new(1.2, color));
        }
    });
}
