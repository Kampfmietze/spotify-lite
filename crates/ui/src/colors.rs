//! B11: Farbfeld mit beiden Modi.
use crate::{
    Cx, DialogKind, Layout, frame, icon,
    widgets::{self, Icon, Slider, ink, rgb, square, white},
};
use egui::{
    Color32, Id, Mesh, Order, Painter, Rect, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use saite_core::{Action, ColorMode, Combo, HueSat, Oklab, PRESETS, Palette, color, style, text};

const PAD: f32 = 16.0;

pub fn show(ui: &mut Ui, l: &Layout, cx: &mut Cx<'_>) {
    let store = cx.store;
    let own = store.settings.colors.mode == ColorMode::Own;
    let combos = PRESETS.len() + store.settings.colors.saved.len();
    let cards_h = combos.div_ceil(3) as f32 * 84.0;
    let h = if own { 100.0 + cards_h.min(252.0) + 76.0 + 104.0 + 40.0 + 92.0 } else { 256.0 };
    let w = style::COLOR_PANEL_W;
    let top = l.window.top() + style::TITLEBAR_H;
    let h = h.min(l.window.bottom() - top - 8.0);
    let r = Rect::from_min_size(pos2(l.window.right() - w - 8.0, top), vec2(w, h));
    let area = egui::Area::new(Id::unique("colors")).order(Order::Middle).fixed_pos(r.min).constrain(false).show(
        ui.ctx(),
        |ui| {
            ui.allocate_rect(r, Sense::click());
            ui.painter().add(ui.visuals().popup_shadow.as_shape(r, style::POPUP_RADIUS));
            ui.painter().rect_filled(r, style::POPUP_RADIUS, widgets::popup_fill(&store.palette));
            widgets::text(ui.painter(), r.min + vec2(PAD, 14.0), text::COLORS, style::PANE_TITLE, 1.0, 200.0);
            let x = square(pos2(r.right() - 26.0, r.top() + 26.0), 32.0);
            if widgets::icon_button(
                ui,
                Id::unique("colors-close"),
                x,
                &Icon::new(icon::X, text::CLOSE).size(16.0),
                cx.accent,
            )
            .clicked()
            {
                cx.act(Action::ToggleColorPanel);
            }
            let mut s = store.settings.colors.clone();
            let y = r.top() + 48.0;
            let a = widgets::chip(ui, Id::unique("mode-cover"), pos2(r.left() + 8.0, y), text::COLORS_COVER, !own, cx);
            let b = widgets::chip(ui, Id::unique("mode-own"), pos2(a.rect.right() + 4.0, y), text::COLORS_OWN, own, cx);
            if a.clicked() {
                s.mode = ColorMode::Cover;
            }
            if b.clicked() {
                s.mode = ColorMode::Own;
            }
            let y = y + 28.0 + style::S16;
            if own {
                own_mode(ui, r, y, &mut s, cx)
            } else {
                cover_mode(ui, r, y, &mut s, cx)
            }
            // Durchsicht gilt in beiden Modi
            let y = r.bottom() - 44.0;
            let on = store.settings.see_through;
            if toggle(ui, Id::unique("see-through"), pos2(r.left() + PAD, y), w - 2.0 * PAD, text::SEE_THROUGH, on, cx)
            {
                cx.act(Action::SetSeeThrough(!on));
            }
            if s != store.settings.colors {
                cx.act(Action::SetColors(s));
            }
        },
    );
    // Klick daneben schließt, außer auf den Palette-Knopf (der schaltet selbst um) und in Dialogen.
    if area.response.clicked_elsewhere() && cx.view.dialog.is_none() && !egui::Popup::is_any_open(ui.ctx()) {
        let p = ui.ctx().pointer_interact_pos().unwrap_or_default();
        if p.y > top && !r.contains(p) {
            cx.act(Action::ToggleColorPanel);
        }
    }
}

/// Zeile mit Schalter: Zustand ist an Stellung und Füllung erkennbar, nicht nur an der Farbe.
fn toggle(ui: &Ui, id: Id, at: egui::Pos2, w: f32, label: &str, on: bool, cx: &Cx<'_>) -> bool {
    let r = Rect::from_min_size(at, vec2(w, 28.0));
    let resp = ui.interact(r.expand2(vec2(4.0, 0.0)), id, Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, label));
    widgets::state_fill(ui, &resp, resp.rect, 6.0, false);
    widgets::focus_ring(ui, &resp, resp.rect, 6.0, cx.accent);
    widgets::text(ui.painter(), pos2(r.left(), r.top() + 4.0), label, style::BODY, 1.0, w - 52.0);
    let track = Rect::from_center_size(pos2(r.right() - 18.0, r.center().y), vec2(32.0, 18.0));
    let t = ui.ctx().animate_bool_with_time(id.with("t"), on, style::T_HOVER_OUT);
    if on {
        ui.painter().rect_filled(track, 9.0, cx.accent);
    } else {
        ui.painter().rect_stroke(track, 9.0, Stroke::new(1.5, ink(style::TEXT_DIM)), StrokeKind::Inside);
    }
    let c = pos2(track.left() + 9.0 + 14.0 * t, track.center().y);
    ui.painter().circle_filled(c, 5.5, if on { rgb(Oklab { l: 0.17, a: 0.0, b: 0.0 }) } else { ink(1.0) });
    resp.clicked()
}

fn cover_mode(ui: &Ui, r: Rect, y: f32, s: &mut color::ColorSettings, cx: &Cx<'_>) {
    let p = &cx.store.palette;
    let names = [text::LIGHT_1, text::LIGHT_2, text::LIGHT_3, text::ACCENT];
    let w = (r.width() - 2.0 * PAD - 3.0 * 8.0) / 4.0;
    for (i, c) in p.lights.iter().chain([&p.accent]).enumerate() {
        let b = Rect::from_min_size(pos2(r.left() + PAD + i as f32 * (w + 8.0), y), vec2(w, 32.0));
        ui.painter().rect_filled(b, 6.0, rgb(*c));
        widgets::text(ui.painter(), pos2(b.left(), b.bottom() + 4.0), names[i], style::TINY, style::TEXT_DIM, w);
    }
    let y = y + 32.0 + 20.0 + style::S16;
    let g = cx.store.cover_palette.unwrap_or_else(Palette::neutral);
    if let Some(v) = strip(
        ui,
        Id::unique("intensity"),
        r,
        y,
        text::INTENSITY,
        s.intensity,
        0.05,
        f64::from(s.intensity * 100.0),
        cx,
        |t| g.accent.with_chroma_scaled(t),
    ) {
        s.intensity = v;
    }
}

/// Beschrifteter Farbstreifen, liefert den neuen Wert 0..1.
#[allow(clippy::too_many_arguments)]
fn strip(
    ui: &Ui,
    id: Id,
    r: Rect,
    y: f32,
    label: &str,
    v: f32,
    step: f32,
    spoken: f64,
    cx: &Cx<'_>,
    col: impl Fn(f32) -> Oklab,
) -> Option<f32> {
    widgets::text(ui.painter(), pos2(r.left() + PAD, y), label, style::TINY, style::TEXT_DIM, 200.0);
    let bar = Rect::from_min_size(pos2(r.left() + PAD, y + 18.0), vec2(r.width() - 2.0 * PAD, 22.0));
    let s = Slider { label, value: v, step, spoken };
    widgets::slider(ui, id, bar, &s, cx, |p, b, _| gradient(p, b.expand2(vec2(2.0, 3.0)), &col)).1
}
fn gradient(p: &Painter, r: Rect, col: &impl Fn(f32) -> Oklab) {
    let n = 48;
    let mut m = Mesh::default();
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let c = rgb(col(t).fit());
        let x = r.left() + r.width() * t;
        m.colored_vertex(pos2(x, r.top()), c);
        m.colored_vertex(pos2(x, r.bottom()), c);
        if i > 0 {
            let k = i as u32 * 2;
            m.add_triangle(k - 2, k - 1, k);
            m.add_triangle(k - 1, k, k + 1);
        }
    }
    p.add(m);
}

fn own_mode(ui: &mut Ui, r: Rect, mut y: f32, s: &mut color::ColorSettings, cx: &mut Cx<'_>) {
    // Kombinationen als kleine Fenster mit Lichtfeld und Soundbar
    let all: Vec<(String, Combo, Option<usize>)> = PRESETS
        .iter()
        .map(|(n, c)| ((*n).to_owned(), *c, None))
        .chain(s.saved.iter().enumerate().map(|(i, x)| (x.name.clone(), x.combo, Some(i))))
        .collect();
    let rows_h = (all.len().div_ceil(3) as f32 * 84.0).min(252.0);
    let area = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), rows_h));
    let w = ((r.width() - 2.0 * PAD - 16.0) / 3.0).floor();
    let mut delete = None;
    widgets::scroll(ui, Id::unique("combos"), area, all.len().div_ceil(3) as f32 * 84.0, |ui, a| {
        for (i, (name, combo, saved)) in all.iter().enumerate() {
            let at = pos2(a.left() + PAD + (i % 3) as f32 * (w + 8.0), a.top + (i / 3) as f32 * 84.0);
            let card = Rect::from_min_size(at, vec2(w, 56.0));
            let id = Id::unique(("combo", i));
            let resp = ui.interact(card.expand2(vec2(0.0, 0.0)).with_max_y(card.bottom() + 20.0), id, Sense::click());
            let on = s.own == *combo;
            resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, name));
            mini(ui, card, &combo.palette());
            if on {
                ui.painter().rect_stroke(card.expand(2.0), 8.0, Stroke::new(2.0, ink(1.0)), StrokeKind::Inside);
            } else if resp.hovered() {
                ui.painter().rect_filled(card, 6.0, white(style::FILL_HOVER));
            }
            widgets::focus_ring(ui, &resp, card.expand(4.0), 9.0, cx.accent);
            let t = if on { style::Type { weight: 600.0, ..style::TINY } } else { style::TINY };
            widgets::text(
                ui.painter(),
                pos2(card.left(), card.bottom() + 4.0),
                name,
                t,
                if on { 1.0 } else { style::TEXT_DIM },
                w,
            );
            if resp.clicked() {
                s.own = *combo;
            }
            if let Some(n) = saved {
                widgets::context_menu(&resp, cx, |ui, cx| {
                    if widgets::menu_item(ui, text::RENAME, true, cx) {
                        frame::open_dialog(cx, DialogKind::RenameCombo(*n), name.clone());
                        ui.close();
                    }
                    if widgets::menu_item(ui, text::DELETE, true, cx) {
                        delete = Some(*n);
                        ui.close();
                    }
                });
            }
        }
    });
    if let Some(n) = delete {
        s.saved.remove(n);
    }
    y += rows_h + style::S8;
    // Die vier Farben, eine davon ausgewählt
    let role = cx.view.color_role.min(3);
    let names = [text::LIGHT_1, text::LIGHT_2, text::LIGHT_3, text::ACCENT];
    let pal = s.own.palette();
    let w4 = ((r.width() - 2.0 * PAD - 24.0) / 4.0).floor();
    for (i, name) in names.into_iter().enumerate() {
        let b = Rect::from_min_size(pos2(r.left() + PAD + i as f32 * (w4 + 8.0), y), vec2(w4, 32.0));
        let resp = ui.interact(b.with_max_y(b.bottom() + 20.0), Id::unique(("role", i)), Sense::click());
        resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, role == i, name));
        let c =
            if i == 3 { if s.accent_from_cover { cx.store.palette.accent } else { pal.accent } } else { pal.lights[i] };
        ui.painter().rect_filled(b, 6.0, rgb(c));
        if role == i {
            ui.painter().rect_stroke(b.expand(3.0), 8.0, Stroke::new(2.0, ink(1.0)), StrokeKind::Inside);
        }
        widgets::focus_ring(ui, &resp, b.expand(5.0), 9.0, cx.accent);
        let t = if role == i { style::Type { weight: 600.0, ..style::TINY } } else { style::TINY };
        widgets::text(
            ui.painter(),
            pos2(b.left(), b.bottom() + 5.0),
            name,
            t,
            if role == i { 1.0 } else { style::TEXT_DIM },
            w4,
        );
        if resp.clicked() {
            cx.view.color_role = i;
        }
    }
    y += 32.0 + 20.0 + style::S16;
    let l = if role == 3 { color::L_ACCENT } else { color::L_LIGHTS[role] };
    let cur = if role == 3 { &mut s.own.accent } else { &mut s.own.lights[role] };
    let before = *cur;
    let HueSat { hue, sat } = before;
    if let Some(v) = strip(ui, Id::unique("hue"), r, y, text::HUE, hue / 360.0, 1.0 / 90.0, f64::from(hue), cx, |t| {
        HueSat::new(t * 360.0, sat.max(35.0)).at(l)
    }) {
        cur.hue = (v * 360.0).min(359.9);
    }
    y += 44.0;
    if let Some(v) = strip(ui, Id::unique("sat"), r, y, text::SATURATION, sat / 100.0, 0.05, f64::from(sat), cx, |t| {
        HueSat::new(hue, t * 100.0).at(l)
    }) {
        cur.sat = v * 100.0;
    }
    if role == 3 && *cur != before {
        s.accent_from_cover = false;
    }
    y += 52.0;
    if toggle(
        ui,
        Id::unique("accent-cover"),
        pos2(r.left() + PAD, y),
        r.width() - 2.0 * PAD,
        text::ACCENT_FROM_COVER,
        s.accent_from_cover,
        cx,
    ) {
        s.accent_from_cover = !s.accent_from_cover;
    }
    y += 36.0;
    let has = cx.store.cover_palette.is_some();
    let b =
        widgets::button(ui, Id::unique("take-cover"), pos2(r.left() + PAD, y), text::TAKE_FROM_COVER, false, has, cx);
    if b.clicked()
        && let Some(p) = &cx.store.cover_palette
    {
        s.own = Combo::from_palette(p);
    }
    if widgets::button(ui, Id::unique("save-combo"), pos2(b.rect.right() + 8.0, y), text::SAVE, false, true, cx)
        .clicked()
    {
        frame::open_dialog(cx, DialogKind::SaveCombo, String::new());
    }
}

/// Miniaturfenster: Lichtfeld als Farbnetz, darüber die Soundbar.
fn mini(ui: &Ui, r: Rect, p: &Palette) {
    let (nx, ny) = (12, 8);
    let mut m = Mesh::default();
    for j in 0..=ny {
        for i in 0..=nx {
            let (u, v) = (i as f32 / nx as f32, j as f32 / ny as f32);
            let a = r.width() / r.height();
            let g = |x: f32, y: f32, s: f32| (-(((u - x) * a).powi(2) + (v - y).powi(2)) / s).exp();
            let k = [0.22, g(0.16, 0.16, 0.30), g(0.86, 0.26, 0.24), g(0.42, 1.02, 0.26)];
            let sum: f32 = k.iter().sum();
            let mix = |f: fn(&Oklab) -> f32| {
                (f(&p.base) * k[0] + f(&p.lights[0]) * k[1] + f(&p.lights[1]) * k[2] + f(&p.lights[2]) * k[3]) / sum
            };
            m.colored_vertex(
                r.min + vec2(u * r.width(), v * r.height()),
                rgb(Oklab { l: mix(|c| c.l), a: mix(|c| c.a), b: mix(|c| c.b) }),
            );
        }
    }
    for j in 0..ny as u32 {
        for i in 0..nx as u32 {
            let k = j * (nx as u32 + 1) + i;
            m.add_triangle(k, k + 1, k + nx as u32 + 1);
            m.add_triangle(k + 1, k + nx as u32 + 1, k + nx as u32 + 2);
        }
    }
    ui.painter().add(m);
    // Runde Ecken: in der Farbe des Feldes nachgezogen
    ui.painter().rect_stroke(
        r.expand(3.0),
        8.0,
        Stroke::new(3.5, widgets::popup_fill(&ui_palette(ui, p))),
        StrokeKind::Inside,
    );
    let y = r.bottom() - 14.0;
    let x0 = r.left() + r.width() * 0.45;
    let line = |a: f32, b: f32, c: Color32| {
        ui.painter().line_segment([pos2(a, y), pos2(b, y)], Stroke::new(2.0, c));
    };
    line(r.left() + 8.0, x0, rgb(p.accent));
    line(x0, r.right() - 8.0, ink(0.35));
    ui.painter().rect_filled(Rect::from_center_size(pos2(x0, y), Vec2::new(2.0, 8.0)), 1.0, ink(1.0));
}
/// Hintergrund des Farbfelds, nicht der Vorschau.
fn ui_palette(ui: &Ui, fallback: &Palette) -> Palette {
    ui.data(|d| d.get_temp::<Palette>(Id::unique("palette-now"))).unwrap_or(*fallback)
}
