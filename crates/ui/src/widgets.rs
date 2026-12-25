//! Bauteile (B1). Jedes sichtbare Teil wird hier selbst gezeichnet.
use crate::Cx;
use egui::{
    Align2, Color32, CursorIcon, FontFamily, FontId, Galley, Id, Painter, Popup, PopupCloseBehavior, Pos2, Rect,
    Response, Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo,
    epaint::text::VariationCoords,
    pos2,
    text::{LayoutJob, TextFormat},
    vec2,
};
use lite_core::{
    Covers, Oklab, Palette, color,
    style::{self, Type},
};
use std::sync::Arc;

pub const FONT_STRONG: &str = "strong";
pub const FONT_ICON: &str = "icon";
pub const FONT_ICON_FILL: &str = "icon-fill";

pub fn rgb(c: Oklab) -> Color32 {
    let [r, g, b] = c.to_srgb8();
    Color32::from_rgb(r, g, b)
}
/// Schriftfarbe mit einer der erlaubten Textstufen.
pub fn ink(alpha: f32) -> Color32 {
    let [r, g, b] = color::INK;
    Color32::from_rgb(r, g, b).gamma_multiply(alpha)
}
pub fn white(alpha: f32) -> Color32 {
    Color32::WHITE.gamma_multiply(alpha)
}
/// Deckende Fläche für Menüs, Tooltips und Farbfeld.
pub fn popup_fill(p: &Palette) -> Color32 {
    rgb(Oklab { l: style::L_POPUP, ..p.base }.fit())
}

/// Deckendes Feld mit weichem Schatten und feiner Kante, für alles, was über den Scheiben liegt.
pub fn popup(p: &Painter, r: Rect, radius: f32, pal: &Palette) {
    p.add(p.ctx().global_style().visuals.popup_shadow.as_shape(r, radius));
    p.rect_filled(r, radius, popup_fill(pal));
    p.rect_stroke(r, radius, Stroke::new(1.0, white(style::POPUP_EDGE)), StrokeKind::Inside);
}

/// egui-Grundeinstellungen: nur das, was wir nicht selbst zeichnen (Tooltips, Rollbalken, Textcursor).
pub fn apply_style(ctx: &egui::Context, p: &Palette) {
    let fill = popup_fill(p);
    let accent = rgb(p.accent);
    if ctx.global_style().visuals.window_fill == fill && ctx.global_style().visuals.selection.stroke.color == accent {
        return;
    }
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        v.dark_mode = true;
        v.window_fill = fill;
        v.panel_fill = Color32::TRANSPARENT;
        v.window_stroke = Stroke::new(1.0, white(style::POPUP_EDGE));
        v.window_corner_radius = egui::CornerRadius::same(style::POPUP_RADIUS as u8);
        v.menu_corner_radius = egui::CornerRadius::same(style::POPUP_RADIUS as u8);
        let shadow = egui::Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(110) };
        v.window_shadow = shadow;
        v.popup_shadow = shadow;
        v.override_text_color = Some(ink(1.0));
        v.selection.bg_fill = accent.gamma_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0, accent);
        v.text_cursor.stroke = Stroke::new(1.5, ink(1.0));
        for (w, a) in [(&mut v.widgets.inactive, 0.18), (&mut v.widgets.hovered, 0.30), (&mut v.widgets.active, 0.40)] {
            w.bg_fill = white(a);
            w.fg_stroke.color = white(a);
        }
        v.extreme_bg_color = Color32::TRANSPARENT;
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        s.spacing.menu_margin = egui::Margin::same(4);
        s.interaction.tooltip_delay = 0.45;
        for f in s.text_styles.values_mut() {
            *f = FontId::proportional(style::SMALL.size);
        }
    });
}

/// Eine Fläche, hinter der das Glas dichter wird, mit ihrer Deckkraft
pub type Veil = (Rect, f32);
fn veils_id() -> Id {
    Id::unique("veils")
}
/// Alle Flächen dieses Bildes. `app` gibt sie dem Glas-Shader.
pub fn take_veils(ctx: &egui::Context) -> Vec<Veil> {
    ctx.data_mut(|d| d.remove_temp(veils_id())).unwrap_or_default()
}
/// Hier steht etwas zu lesen: Bei Durchsicht wird das Glas dahinter dichter. Menüs und Hinweise sind ohnehin deckend.
fn veil(p: &Painter, r: Rect) {
    veil_weighted(p, r, 1.0);
}
/// Block aus Zeilen: leicht getönt, damit die Zeilen darin auf einer ruhigen Fläche stehen statt auf einzelnen Flecken.
pub fn veil_block(p: &Painter, r: Rect) {
    veil_weighted(p, r, style::VEIL_BLOCK);
}
fn veil_weighted(p: &Painter, r: Rect, weight: f32) {
    let r = r.intersect(p.clip_rect());
    if p.layer_id().order == egui::Order::Background && r.is_positive() && p.opacity() > 0.0 {
        let v = (r.expand(2.0), weight * p.opacity());
        p.ctx().data_mut(|d| d.get_temp_mut_or_default::<Vec<Veil>>(veils_id()).push(v));
    }
}
/// Dunkle Zeichen stehen immer auf einer hellen Fläche und brauchen nichts dahinter.
fn is_dark(c: Color32) -> bool {
    c.a() == 255 && u16::from(c.r()) + u16::from(c.g()) + u16::from(c.b()) < 200
}
/// Zeichnet gesetzten Text. Alles Lesbare geht hier durch.
pub fn put(p: &Painter, at: Pos2, g: Arc<Galley>, c: Color32) {
    if !is_dark(c) {
        veil(p, Rect::from_min_size(at + g.rect.min.to_vec2(), g.size()));
    }
    p.galley(at, g, c);
}

/// Wie `put` in Schriftfarbe, aber mit wechselnder Deckkraft, ohne den Text neu zu setzen.
pub fn put_faded(p: &Painter, at: Pos2, g: Arc<Galley>, alpha: f32) {
    veil(p, Rect::from_min_size(at + g.rect.min.to_vec2(), g.size()));
    let mut p = p.clone();
    p.multiply_opacity(alpha);
    p.galley(at, g, ink(1.0));
}

/// Für Text, der senkrecht zwischen den Pixeln gleitet: Jedes Zeichen bekommt oben und unten einen halben Pixel Rand.
/// Ohne ihn erscheint seine erste und letzte Pixelreihe schlagartig statt weich. Im Atlas ist dort zwischen den Zeichen
/// Platz, nur über der obersten Reihe nicht; dort blendet ein eigener Streifen aus.
pub fn gliding(mut g: Arc<Galley>, ppp: f32) -> Arc<Galley> {
    for row in &mut Arc::make_mut(&mut g).rows {
        let v = &mut Arc::make_mut(&mut row.row).visuals;
        let glyphs = v.glyph_vertex_range.clone();
        let mut strips = Vec::new();
        for q in v.mesh.vertices[glyphs].chunks_exact_mut(4) {
            // Reihenfolge in egui: oben links, oben rechts, unten links, unten rechts
            let (top, low) = q.split_at_mut(2);
            let inside = top[0].uv.y < 0.5;
            let up = if inside { 0.5 } else { -0.5 };
            for p in top.iter_mut() {
                p.pos.y += up / ppp;
                p.uv.y += up;
            }
            for p in low {
                p.pos.y += 0.5 / ppp;
                p.uv.y += 0.5;
            }
            if inside {
                strips.push([top[0], top[1]]);
            }
        }
        for [a, b] in strips {
            let n = v.mesh.vertices.len() as u32;
            let out = |p: egui::epaint::Vertex| egui::epaint::Vertex {
                pos: p.pos - vec2(0.0, 1.0 / ppp),
                color: Color32::TRANSPARENT,
                ..p
            };
            v.mesh.vertices.extend([out(a), out(b), a, b]);
            v.mesh.indices.extend([n, n + 1, n + 2, n + 2, n + 1, n + 3]);
        }
    }
    g
}

/// Eine Zeile Text; was nicht passt, endet auf „…“.
pub fn galley(p: &Painter, s: &str, t: Type, c: Color32, width: f32) -> Arc<Galley> {
    p.layout_job(job(s, t, c, width, 1))
}
pub fn job(s: &str, t: Type, c: Color32, width: f32, rows: usize) -> LayoutJob {
    let family = if t.weight >= 600.0 { FontFamily::Name(FONT_STRONG.into()) } else { FontFamily::Proportional };
    let f = TextFormat {
        font_id: FontId::new(t.size, family),
        line_height: Some(t.line),
        color: c,
        coords: VariationCoords::new([(b"wght", t.weight), (b"opsz", t.size)]),
        ..Default::default()
    };
    let mut j = LayoutJob::single_section(s.to_owned(), f);
    j.wrap.max_width = width.max(0.0);
    j.wrap.max_rows = rows;
    j.wrap.break_anywhere = rows == 1;
    j
}
/// Zeichnet Text und liefert seine Fläche und ob er gekürzt wurde.
pub fn text(p: &Painter, at: Pos2, s: &str, t: Type, alpha: f32, width: f32) -> (Rect, bool) {
    text_col(p, at, s, t, ink(alpha), width)
}
pub fn text_col(p: &Painter, at: Pos2, s: &str, t: Type, c: Color32, width: f32) -> (Rect, bool) {
    let g = galley(p, s, t, c, width);
    let r = Rect::from_min_size(at, g.size());
    let cut = g.elided;
    put(p, at, g, c);
    (r, cut)
}
/// Umbrochener Absatz, liefert die Höhe.
pub fn paragraph(p: &Painter, at: Pos2, s: &str, t: Type, alpha: f32, width: f32) -> f32 {
    let c = ink(alpha);
    let g = p.layout_job(job(s, t, c, width, usize::MAX));
    let h = g.size().y;
    put(p, at, g, c);
    h
}
/// Text, der beim Darüberfahren vollständig erscheint, wenn er gekürzt ist.
pub fn text_tip(ui: &Ui, id: Id, at: Pos2, s: &str, t: Type, alpha: f32, width: f32) -> Rect {
    let (r, cut) = text(ui.painter(), at, s, t, alpha, width);
    if cut {
        ui.interact(r, id, Sense::hover()).on_hover_text(s);
    }
    r
}

pub fn glyph(p: &Painter, center: Pos2, icon: &str, size: f32, filled: bool, c: Color32) {
    let family = FontFamily::Name(if filled { FONT_ICON_FILL } else { FONT_ICON }.into());
    if !is_dark(c) {
        veil(p, square(center, size));
    }
    p.text(center, Align2::CENTER_CENTER, icon, FontId::new(size, family), c);
}

/// 0..1 mit 90 ms hinein und 160 ms hinaus.
pub fn hover_t(ui: &Ui, id: Id, on: bool) -> f32 {
    let t = if on { style::T_HOVER_IN } else { style::T_HOVER_OUT };
    ui.ctx().animate_bool_with_time(id.with("hover"), on, t)
}
/// Grundfläche für alles Anklickbare: Hover 7 %, ausgewählt 9 %, gedrückt 12 %.
pub fn state_fill(ui: &Ui, r: &Response, rect: Rect, radius: f32, selected: bool) {
    let h = hover_t(ui, r.id, r.hovered());
    let base = if selected { style::FILL_SELECTED } else { 0.0 };
    let mut a = base.max(style::FILL_HOVER * h);
    if r.is_pointer_button_down_on() {
        a = style::FILL_PRESSED;
    }
    if a > 0.0 {
        ui.painter().rect_filled(rect, radius, white(a));
    }
}
pub fn focus_ring(ui: &Ui, r: &Response, rect: Rect, radius: f32, accent: Color32) {
    if r.has_focus() {
        ui.painter().rect_stroke(rect, radius, Stroke::new(2.0, accent), StrokeKind::Inside);
    }
}
fn info(r: &Response, role: Role, enabled: bool, label: &str) {
    r.widget_info(|| WidgetInfo::labeled(role, enabled, label));
}

pub struct Icon<'a> {
    pub glyph: &'a str,
    pub label: &'a str,
    pub size: f32,
    pub on: bool,
    /// Symbol ohne eigene gefüllte Form: eingeschaltet steht es dunkel auf einer Akzentfläche.
    pub plate: bool,
    pub enabled: bool,
}
impl<'a> Icon<'a> {
    pub fn new(glyph: &'a str, label: &'a str) -> Self {
        Self { glyph, label, size: 20.0, on: false, plate: false, enabled: true }
    }
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    pub fn plate(mut self) -> Self {
        self.plate = true;
        self
    }
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }
}
/// Symbolknopf: eingeschaltet gefüllt und im Akzent, sonst Umriss in Schriftfarbe.
pub fn icon_button(ui: &Ui, id: Id, rect: Rect, i: &Icon<'_>, accent: Color32) -> Response {
    let sense = if i.enabled { Sense::click() } else { Sense::hover() };
    let r = ui.interact(rect, id, sense);
    r.widget_info(|| {
        let mut w = WidgetInfo::labeled(Role::Button, i.enabled, i.label);
        if i.on {
            w.selected = Some(true);
        }
        w
    });
    if i.enabled {
        state_fill(ui, &r, rect, 6.0, false);
    }
    let plate = i.plate && i.on && i.enabled;
    if plate {
        ui.painter().rect_filled(square(rect.center(), 28.0), 6.0, accent);
    }
    let c = if !i.enabled {
        ink(style::TEXT_DISABLED)
    } else if plate {
        rgb(Oklab { l: 0.17, a: 0.0, b: 0.0 })
    } else if i.on {
        accent
    } else {
        ink(1.0)
    };
    glyph(ui.painter(), rect.center(), i.glyph, i.size, i.on && !plate, c);
    focus_ring(ui, &r, rect, 6.0, accent);
    r.on_hover_text(i.label)
}
pub fn square(center: Pos2, side: f32) -> Rect {
    Rect::from_center_size(center, Vec2::splat(side))
}

/// Heller runder Play-Knopf mit dunklem Symbol.
pub fn play_button(ui: &Ui, id: Id, center: Pos2, side: f32, playing: bool, label: &str, cx: &Cx<'_>) -> Response {
    let rect = square(center, side);
    let r = ui.interact(rect, id, Sense::click());
    info(&r, Role::Button, true, label);
    let mut fill = ink(if r.hovered() { 1.0 } else { 0.94 });
    if r.is_pointer_button_down_on() {
        fill = ink(0.84);
    }
    ui.painter().circle_filled(center, side / 2.0, fill);
    let icon = if playing { crate::icon::PAUSE } else { crate::icon::PLAY };
    glyph(ui.painter(), center, icon, side * 0.46, true, rgb(Oklab { l: 0.17, a: 0.0, b: 0.0 }));
    if r.has_focus() {
        ui.painter().circle_stroke(center, side / 2.0 + 3.0, Stroke::new(2.0, cx.accent));
    }
    r.on_hover_text(label)
}

/// Knopf mit Text. `strong` = hell gefüllt, die eine Hauptaktion einer Ansicht.
pub fn button(ui: &Ui, id: Id, at: Pos2, label: &str, strong: bool, enabled: bool, cx: &Cx<'_>) -> Response {
    let dark = rgb(Oklab { l: 0.17, a: 0.0, b: 0.0 });
    let c = match (enabled, strong) {
        (false, _) => ink(style::TEXT_DISABLED),
        (true, true) => dark,
        (true, false) => ink(1.0),
    };
    let g = galley(ui.painter(), label, style::BODY, c, 400.0);
    let rect = Rect::from_min_size(at, vec2(g.size().x + 2.0 * style::S16, style::S32));
    let r = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    info(&r, Role::Button, enabled, label);
    if strong && enabled {
        let a = if r.is_pointer_button_down_on() {
            0.84
        } else if r.hovered() {
            1.0
        } else {
            0.94
        };
        ui.painter().rect_filled(rect, 6.0, ink(a));
    } else {
        ui.painter().rect_filled(rect, 6.0, white(style::FILL_HOVER));
        if enabled {
            state_fill(ui, &r, rect, 6.0, false);
        }
    }
    put(ui.painter(), rect.center() - g.size() / 2.0, g, c);
    focus_ring(ui, &r, rect.expand(2.0), 8.0, cx.accent);
    r
}
/// Umschalter als reiner Text mit Fläche, etwa „Playlists“, „Vom Cover“.
pub fn chip(ui: &Ui, id: Id, at: Pos2, label: &str, on: bool, cx: &Cx<'_>) -> Response {
    let t = if on { style::Type { weight: 600.0, ..style::SMALL } } else { style::SMALL };
    let g = galley(ui.painter(), label, t, ink(if on { 1.0 } else { style::TEXT_DIM }), 300.0);
    let rect = Rect::from_min_size(at, vec2(g.size().x + style::S16, 28.0));
    let r = ui.interact(rect, id, Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, label));
    state_fill(ui, &r, rect, 6.0, on);
    put(ui.painter(), rect.center() - g.size() / 2.0, g, ink(1.0));
    focus_ring(ui, &r, rect, 6.0, cx.accent);
    r
}
/// Textlink, bei Hover mit Fläche.
#[allow(clippy::too_many_arguments)]
pub fn link(ui: &Ui, id: Id, at: Pos2, s: &str, t: Type, alpha: f32, width: f32, cx: &Cx<'_>) -> Response {
    let g = galley(ui.painter(), s, t, ink(alpha), width);
    let rect = Rect::from_min_size(at, g.size());
    let cut = g.elided;
    let r = ui.interact(rect, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    info(&r, Role::Link, true, s);
    put(ui.painter(), at, g, ink(alpha));
    state_fill(ui, &r, rect.expand2(vec2(4.0, 1.0)), 4.0, false);
    focus_ring(ui, &r, rect.expand(2.0), 4.0, cx.accent);
    if cut { r.on_hover_text(s) } else { r }
}

/// Regler mit Griff wie der Abspielkopf. Liefert den neuen Wert 0..1.
pub struct Slider<'a> {
    pub label: &'a str,
    pub value: f32,
    /// Schritt für Pfeiltasten und Mausrad
    pub step: f32,
    /// Wert für den Screenreader
    pub spoken: f64,
}
pub fn slider(
    ui: &Ui,
    id: Id,
    rect: Rect,
    s: &Slider<'_>,
    cx: &Cx<'_>,
    track: impl FnOnce(&Painter, Rect, f32),
) -> (Response, Option<f32>) {
    let r = ui.interact(rect, id, Sense::click_and_drag());
    r.widget_info(|| WidgetInfo::slider(true, s.spoken, s.label));
    let bar = Rect::from_center_size(rect.center(), vec2(rect.width() - 4.0, 4.0));
    let mut new = None;
    if let Some(p) = r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on() || r.dragged() || r.clicked()) {
        new = Some(((p.x - bar.left()) / bar.width()).clamp(0.0, 1.0));
    }
    if r.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, ..Default::default() });
        });
        let d = ui.input(|i| {
            f32::from(i.num_presses(egui::Key::ArrowRight) as i16)
                - f32::from(i.num_presses(egui::Key::ArrowLeft) as i16)
        });
        if d != 0.0 {
            new = Some((s.value + d * s.step).clamp(0.0, 1.0));
        }
    }
    if r.hovered() {
        let w = wheel_steps(ui);
        if w != 0 {
            new = Some((s.value + w as f32 * s.step).clamp(0.0, 1.0));
        }
    }
    let v = new.unwrap_or(s.value);
    veil(ui.painter(), bar);
    track(ui.painter(), bar, v);
    let x = bar.left() + bar.width() * v;
    let head = Rect::from_center_size(pos2(x, bar.center().y), vec2(3.0, 14.0));
    ui.painter().rect_filled(head.expand(1.0), 2.5, Color32::from_black_alpha(90));
    ui.painter().rect_filled(head, 1.5, ink(1.0));
    focus_ring(ui, &r, rect.expand(2.0), 6.0, cx.accent);
    (r, new.filter(|n| (n - s.value).abs() > 1e-4))
}
/// Rastschritte des Mausrads in diesem Bild, nach oben positiv. Feine Räder und Touchpads sammeln bis zur vollen Raste.
pub fn wheel_steps(ui: &Ui) -> i32 {
    let moved: f32 = ui.input(|i| {
        i.events
            .iter()
            .map(|e| match e {
                egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta, .. } => delta.y,
                egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, .. } => delta.y / 50.0,
                egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Page, delta, .. } => delta.y * 3.0,
                _ => 0.0,
            })
            .sum()
    });
    if moved == 0.0 {
        return 0;
    }
    ui.data_mut(|d| {
        let rest = d.get_temp_mut_or_default::<f32>(Id::unique("wheel-rest"));
        // Richtungswechsel beginnt neu
        *rest = if *rest * moved < 0.0 { moved } else { *rest + moved };
        let n = rest.trunc();
        *rest -= n;
        n as i32
    })
}

/// Eingabefeld auf dunkler Fläche.
#[allow(clippy::too_many_arguments)]
pub fn field(
    ui: &mut Ui,
    id: Id,
    rect: Rect,
    value: &mut String,
    hint: &str,
    icon: Option<&str>,
    secret: bool,
    cx: &Cx<'_>,
) -> Response {
    veil(ui.painter(), rect);
    ui.painter().rect_filled(rect, 6.0, Color32::BLACK.gamma_multiply(style::FILL_INPUT));
    let mut inner = rect.shrink2(vec2(style::S12, 0.0));
    if let Some(g) = icon {
        glyph(ui.painter(), pos2(rect.left() + 18.0, rect.center().y), g, 16.0, false, ink(style::TEXT_DIM));
        inner.min.x += 22.0;
    }
    // Den Hinweis zeichnen wir selbst: egui würde ihn sonst in seiner eigenen Grauabstufung setzen.
    if value.is_empty() {
        let h = style::BODY.line;
        text(
            ui.painter(),
            pos2(inner.left(), rect.center().y - h / 2.0),
            hint,
            style::BODY,
            style::TEXT_DIM,
            inner.width(),
        );
    }
    let edit = egui::TextEdit::singleline(value)
        .id(id)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .password(secret)
        .font(FontId::proportional(style::BODY.size))
        .text_color(ink(1.0))
        .align(egui::Align2::LEFT_CENTER)
        .desired_width(inner.width());
    let r = ui.put(inner, edit);
    r.widget_info(|| {
        let mut w = WidgetInfo::labeled(Role::TextInput, true, hint);
        if !secret {
            w.current_text_value = Some(value.clone());
        }
        w
    });
    focus_ring(ui, &r, rect, 6.0, cx.accent);
    r
}

/// Cover: nie beschnitten, nie überdeckt. Ohne Bild eine ruhige Fläche.
pub fn cover(ui: &Ui, rect: Rect, covers: &Covers, cx: &mut Cx<'_>) {
    let radius = if rect.width() >= 100.0 { style::COVER_RADIUS_BIG } else { style::COVER_RADIUS };
    let ppp = ui.pixels_per_point();
    let px = (rect.width() * ppp).round() as u16;
    let img = covers.best(u32::from(px)).and_then(|u| cx.covers.get(u, px));
    if let Some((tex, size)) = img {
        let k = (rect.width() / size.x).min(rect.height() / size.y);
        let r = Rect::from_center_size(rect.center(), size * k);
        egui::Image::new((tex, r.size())).corner_radius(radius).paint_at(ui, r);
    } else {
        ui.painter().rect_filled(rect, radius, white(0.05));
        glyph(
            ui.painter(),
            rect.center(),
            crate::icon::MUSIC_NOTES,
            (rect.width() * 0.36).min(48.0),
            false,
            ink(style::TEXT_DISABLED),
        );
    }
}

/// Streifen am Rand einer Rollfläche, über den sich nach dem Zeichnen wieder Glas legt.
#[derive(Clone)]
pub struct Fade {
    painter: Painter,
    at: egui::layers::ShapeIdx,
    pub rect: Rect,
    pub bottom: bool,
}
impl Fade {
    pub fn set(&self, s: egui::Shape) {
        self.painter.set(self.at, s);
    }
}
fn fades_id() -> Id {
    Id::unique("fades")
}
/// Alle Streifen dieses Bildes. `app` füllt sie mit dem Glas-Shader.
pub fn take_fades(ctx: &egui::Context) -> Vec<Fade> {
    ctx.data_mut(|d| d.remove_temp(fades_id())).unwrap_or_default()
}
/// Inhalt läuft an Ober- und Unterkante von `rect` auf `top` bzw. `bottom` Punkten aus. Nach dem Inhalt aufrufen.
pub fn fade_edges(ui: &Ui, rect: Rect, top: f32, bottom: f32) {
    let strips = [
        (Rect::from_min_size(rect.min, vec2(rect.width(), top)), false, top),
        (Rect::from_min_max(pos2(rect.left(), rect.bottom() - bottom), rect.max), true, bottom),
    ];
    for (r, low, h) in strips {
        if h >= 1.0 {
            let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
            let at = painter.add(egui::Shape::Noop);
            let f = Fade { painter, at, rect: r, bottom: low };
            ui.data_mut(|d| d.get_temp_mut_or_default::<Vec<Fade>>(fades_id()).push(f));
        }
    }
}

/// Was eine Liste über ihren sichtbaren Ausschnitt wissen muss.
#[derive(Clone, Copy)]
pub struct Area {
    /// Oberkante des Inhalts in Fensterkoordinaten, also schon verschoben.
    pub top: f32,
    pub view: Rect,
}
impl Area {
    pub fn left(&self) -> f32 {
        self.view.left()
    }
    pub fn width(&self) -> f32 {
        self.view.width()
    }
    /// Sichtbare Zeilen einer Liste, die bei `y0` beginnt.
    pub fn rows(&self, y0: f32, h: f32, n: usize) -> std::ops::Range<usize> {
        let a = ((self.view.top() - y0) / h).floor().max(0.0) as usize;
        let b = ((self.view.bottom() - y0) / h).ceil().max(0.0) as usize;
        a.min(n)..b.min(n)
    }
}
/// Rollfläche auf Glas mit bekannter Gesamthöhe, läuft an den Rändern aus. `content` zeichnet nur, was sichtbar ist.
pub fn scroll<R>(ui: &mut Ui, id: Id, rect: Rect, height: f32, content: impl FnOnce(&mut Ui, Area) -> R) -> R {
    scroll_plain(ui, id, rect, height, |ui, a| {
        let r = content(ui, a);
        let above = rect.top() - a.top;
        let below = (height - rect.height()).max(0.0) - above;
        fade_edges(ui, rect, above.clamp(0.0, style::FADE), below.clamp(0.0, style::FADE));
        r
    })
}
/// Wie `scroll`, aber ohne Auslaufen: für deckende Felder.
pub fn scroll_plain<R>(ui: &mut Ui, id: Id, rect: Rect, height: f32, content: impl FnOnce(&mut Ui, Area) -> R) -> R {
    ui.scope_builder(UiBuilder::new().max_rect(rect).id_salt(id), |ui| {
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, vp| {
                ui.set_height(height);
                ui.set_width(rect.width());
                content(ui, Area { top: rect.top() - vp.top(), view: rect })
            })
            .inner
    })
    .inner
}
/// Untergeordnete Fläche mit eigenem Namensraum.
pub fn scoped<R>(ui: &mut Ui, id: Id, rect: Rect, f: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(UiBuilder::new().max_rect(rect).id_salt(id), f).inner
}
/// Untergeordnete Fläche mit eigener Deckkraft.
pub fn faded<R>(ui: &mut Ui, id: Id, rect: Rect, alpha: f32, f: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(UiBuilder::new().max_rect(rect).id_salt(id), |ui| {
        ui.multiply_opacity(alpha);
        f(ui)
    })
    .inner
}

/// Menü an der Maus (Rechtsklick), per Tastatur mit Umschalt+F10 an der Zeile.
pub fn context_menu(r: &Response, cx: &mut Cx<'_>, f: impl FnOnce(&mut Ui, &mut Cx<'_>)) {
    let by_key = r.has_focus() && r.ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::F10));
    let keyed = Id::unique("menu-by-key");
    if r.secondary_clicked() || by_key {
        cx.view.menu_picks_playlist = false;
        r.ctx.data_mut(|d| d.insert_temp(keyed, by_key));
    }
    let mut p = Popup::context_menu(r);
    if by_key {
        p = p.open_memory(egui::SetOpenCommand::Bool(true));
    }
    if r.ctx.data(|d| d.get_temp::<bool>(keyed)).unwrap_or(false) {
        p = p.at_position(r.rect.left_center() + vec2(48.0, 0.0));
    }
    p.close_behavior(PopupCloseBehavior::CloseOnClickOutside).width(232.0).show(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.set_width(232.0);
        f(ui, cx);
    });
}
pub fn menu_item(ui: &mut Ui, label: &str, enabled: bool, cx: &Cx<'_>) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), style::S32), Sense::hover());
    let r =
        ui.interact(rect, ui.scope_id().with(("menu", label)), if enabled { Sense::click() } else { Sense::hover() });
    info(&r, Role::Button, enabled, label);
    if enabled {
        state_fill(ui, &r, rect, 4.0, false);
    }
    let a = if enabled { 1.0 } else { style::TEXT_DISABLED };
    text(
        ui.painter(),
        pos2(rect.left() + style::S12, rect.top() + 6.0),
        label,
        style::BODY,
        a,
        rect.width() - style::S24,
    );
    focus_ring(ui, &r, rect, 4.0, cx.accent);
    r.clicked()
}
pub fn menu_gap(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), style::S8), Sense::hover());
    ui.painter().hline(r.shrink2(vec2(style::S12, 0.0)).x_range(), r.center().y, Stroke::new(1.0, white(0.08)));
}

/// Eine ganze Seite ohne Inhalt: Symbol, was los ist, was hilft. Liefert die Höhe.
pub fn blank_page(ui: &Ui, at: Pos2, width: f32, icon: &str, title: &str, s: &str) -> f32 {
    glyph(ui.painter(), at + Vec2::splat(20.0), icon, 40.0, false, ink(style::TEXT_DIM));
    let y = at.y + 40.0 + style::S16;
    text(ui.painter(), pos2(at.x, y), title, style::SECTION, 1.0, width);
    let y = y + style::SECTION.line + style::S4;
    y + paragraph(ui.painter(), pos2(at.x, y), s, style::BODY, style::TEXT_DIM, width.min(420.0)) - at.y
}
/// Platzhalter in Form einer Zeile: Bild und zwei Textzeilen, `n` bestimmt nur ihre Länge.
pub fn loading_row(p: &Painter, cover: Rect, width: f32, n: usize) {
    let c = white(style::FILL_LOADING);
    p.rect_filled(cover, style::COVER_RADIUS, c);
    let at = cover.right_top() + vec2(style::S12, 6.0);
    let long = width * [0.72, 0.5, 0.62, 0.84, 0.56][n % 5];
    p.rect_filled(Rect::from_min_size(at, vec2(long, 10.0)), 3.0, c);
    p.rect_filled(Rect::from_min_size(at + vec2(0.0, 18.0), vec2(long * 0.6, 8.0)), 3.0, c);
}

/// Leerer oder fehlerhafter Zustand: Symbol, klarer Text, wenn möglich nächster Schritt.
pub fn empty(ui: &Ui, at: Pos2, width: f32, icon: Option<&str>, s: &str) -> f32 {
    let mut y = at.y;
    if let Some(i) = icon {
        glyph(ui.painter(), pos2(at.x + 12.0, y + 12.0), i, 24.0, false, ink(style::TEXT_DIM));
        y += style::S32;
    }
    y + paragraph(ui.painter(), pos2(at.x, y), s, style::BODY, style::TEXT_DIM, width.min(420.0)) - at.y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gleitende_zeichen_haben_oben_und_unten_einen_weichen_rand() {
        let ctx = egui::Context::default();
        let mut seen = 0;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let job = LayoutJob::simple_singleline("Küste".into(), FontId::proportional(16.0), Color32::WHITE);
            let g = ui.painter().layout_job(job);
            let big = gliding(g.clone(), 1.0);
            for (a, b) in g.rows.iter().zip(&big.rows) {
                let (a, b) = (&a.row.visuals, &b.row.visuals);
                let old = &a.mesh.vertices[a.glyph_vertex_range.clone()];
                for q in old.chunks_exact(4) {
                    // Alles, was jetzt zu diesem Zeichen gehört: dieselben Spalten auf der Seite und im Atlas
                    let mine: Vec<_> =
                        b.mesh.vertices.iter().filter(|p| p.pos.x == q[0].pos.x && p.uv.x == q[0].uv.x).collect();
                    let (y0, y1) = mine.iter().fold((f32::MAX, f32::MIN), |r, p| (r.0.min(p.pos.y), r.1.max(p.pos.y)));
                    assert_eq!((y0, y1), (q[0].pos.y - 0.5, q[2].pos.y + 0.5));
                    let first = mine.iter().find(|p| p.pos.y == y0).expect("oberste Ecke");
                    assert!(first.color == Color32::TRANSPARENT || first.uv.y == q[0].uv.y - 0.5);
                    assert!(mine.iter().all(|p| p.uv.y >= 0.0), "über dem Atlas ist nichts");
                    seen += 1;
                }
            }
        });
        out.textures_delta.clear();
        assert_eq!(seen, 5);
    }
}
