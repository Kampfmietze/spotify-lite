//! B11: Einstellungen. Sprache, Farben mit beiden Modi, Durchsicht, Ruheansicht.
use crate::{
    Cx, DialogKind, Layout, frame, icon,
    widgets::{self, Icon, Slider, ink, rgb, square, white},
};
use egui::{
    Color32, Id, Mesh, Order, Painter, Rect, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use lite_core::{
    Action, CalmLight, ColorMode, Combo, HueSat, Lang, Oklab, PRESETS, Palette, SeeThrough, color, style, text,
};

const PAD: f32 = 16.0;

pub fn show(ui: &mut Ui, l: &Layout, cx: &mut Cx<'_>) {
    let store = cx.store;
    let open = store.color_panel;
    let secs = if store.animate { style::T_PANE } else { 0.0 };
    let t = ui.ctx().animate_bool_with_time_and_easing(
        Id::unique("colors-open"),
        open,
        secs,
        egui::emath::easing::cubic_out,
    );
    if t <= 0.001 {
        return;
    }
    let own = store.settings.colors.mode == ColorMode::Own;
    let combos = PRESETS.len() + store.settings.colors.saved.len();
    // Kopf mit Titel, Sprache und Modus, darunter der Inhalt; ist das Fenster zu niedrig, rollt der Inhalt.
    let head = 48.0 + LANGUAGE_H + 28.0 + style::S8;
    let body = if own { style::S8 + combos.div_ceil(3) as f32 * 84.0 + 324.0 } else { 196.0 } + CALM_H;
    let h = head + body;
    let w = style::COLOR_PANEL_W;
    let top = l.window.top() + style::TITLEBAR_H;
    let h = h.min(l.window.bottom() - top - 8.0);
    // Es kommt von dem Knopf darüber herunter.
    let r = Rect::from_min_size(pos2(l.window.right() - w - 8.0, top - (1.0 - t) * style::S16), vec2(w, h));
    let area = egui::Area::new(Id::unique("colors"))
        .order(Order::Middle)
        .fixed_pos(r.min)
        .constrain(false)
        .fade_in(false)
        .interactable(open)
        .show(ui.ctx(), |ui| {
            ui.multiply_opacity(cx.view.opacity * t);
            ui.allocate_rect(r, Sense::click());
            widgets::popup(ui.painter(), r, style::POPUP_RADIUS, &store.palette);
            widgets::text(ui.painter(), r.min + vec2(PAD, 14.0), text::t().settings, style::PANE_TITLE, 1.0, 200.0);
            let g = widgets::galley(ui.painter(), env!("CARGO_PKG_VERSION"), style::SMALL, ink(style::TEXT_DIM), 60.0);
            let at = pos2(r.right() - 48.0 - g.size().x, r.top() + 26.0 - g.size().y / 2.0);
            widgets::put(ui.painter(), at, g, ink(style::TEXT_DIM));
            let x = square(pos2(r.right() - 26.0, r.top() + 26.0), 32.0);
            if widgets::icon_button(
                ui,
                Id::unique("colors-close"),
                x,
                &Icon::new(icon::X, text::t().close).size(16.0),
                cx.accent,
            )
            .clicked()
                && open
            {
                cx.act(Action::ToggleColorPanel);
            }
            let mut s = store.settings.colors.clone();
            language(ui, r, r.top() + 48.0, cx);
            let y = r.top() + 48.0 + LANGUAGE_H;
            let a =
                widgets::chip(ui, Id::unique("mode-cover"), pos2(r.left() + 8.0, y), text::t().colors_cover, !own, cx);
            let b =
                widgets::chip(ui, Id::unique("mode-own"), pos2(a.rect.right() + 4.0, y), text::t().colors_own, own, cx);
            if a.clicked() {
                s.mode = ColorMode::Cover;
            }
            if b.clicked() {
                s.mode = ColorMode::Own;
            }
            let view = Rect::from_min_max(pos2(r.left(), r.top() + head), r.max);
            widgets::scroll_plain(ui, Id::unique("colors-body"), view, body, |ui, a| {
                let y = a.top + style::S8;
                if own {
                    own_mode(ui, r, y, &mut s, cx)
                } else {
                    cover_mode(ui, r, y, &mut s, cx)
                }
                // Durchsicht gilt in beiden Modi
                let at = pos2(r.left() + PAD, a.top + body - CALM_H - 60.0);
                let levels = [
                    (text::t().level_off, SeeThrough::Off),
                    (text::t().level_soft, SeeThrough::Soft),
                    (text::t().level_medium, SeeThrough::Medium),
                    (text::t().level_strong, SeeThrough::Strong),
                    (text::t().level_max, SeeThrough::Max),
                ];
                widgets::text(ui.painter(), at, text::t().see_through, style::SMALL, style::TEXT_DIM, 200.0);
                let now = store.settings.see_through;
                if let Some(l) = chips(ui, "see-through", at + vec2(-8.0, 20.0), &levels, now, true, cx) {
                    cx.act(Action::SetSeeThrough(l));
                }
                calm(ui, r, a.top + body - CALM_H, cx);
            });
            if s != store.settings.colors {
                cx.act(Action::SetColors(s));
            }
        });
    // Klick daneben schließt, außer auf den Palette-Knopf (der schaltet selbst um) und in Dialogen.
    if open && area.response.clicked_elsewhere() && cx.view.dialog.is_none() && !egui::Popup::is_any_open(ui.ctx()) {
        let p = ui.ctx().pointer_interact_pos().unwrap_or_default();
        if p.y > top && !r.contains(p) {
            cx.act(Action::ToggleColorPanel);
        }
    }
}

/// Höhe der Zeile „Sprache“ samt Trennlinie
const LANGUAGE_H: f32 = 48.0;

/// Sprache wie in der Spotify-App: Beschriftung links, Auswahl rechts. Gilt sofort.
fn language(ui: &Ui, r: Rect, y: f32, cx: &mut Cx<'_>) {
    let now = cx.store.settings.language;
    let label = now.map_or(text::t().language_auto, Lang::name);
    widgets::text(ui.painter(), pos2(r.left() + PAD, y + 4.0), text::t().language, style::BODY, 1.0, 110.0);
    let g = widgets::galley(ui.painter(), label, style::SMALL, ink(1.0), 140.0);
    let w = g.size().x + 40.0;
    let b = Rect::from_min_size(pos2(r.right() - PAD - w, y), vec2(w, 28.0));
    let resp = ui.interact(b, Id::unique("language"), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, format!("{}: {label}", text::t().language)));
    ui.painter().rect_filled(b, 6.0, white(style::FILL_HOVER));
    widgets::state_fill(ui, &resp, b, 6.0, false);
    widgets::focus_ring(ui, &resp, b, 6.0, cx.accent);
    widgets::put(ui.painter(), pos2(b.left() + 12.0, b.center().y - g.size().y / 2.0), g, ink(1.0));
    widgets::glyph(ui.painter(), pos2(b.right() - 14.0, b.center().y), icon::CARET_DOWN, 12.0, false, ink(1.0));
    // Die Schriften sollen da sein, bevor die Liste aufgeht.
    cx.view.wide_fonts |= resp.hovered() || resp.has_focus() || resp.clicked();
    egui::Popup::menu(&resp).align(egui::RectAlign::BOTTOM_END).width(208.0).show(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.set_width(208.0);
        // Kürzer als das Feld darunter: Ein Klick auf einen Eintrag soll nicht als Klick daneben gelten.
        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
            for l in std::iter::once(None).chain(Lang::ALL.iter().copied().map(Some)) {
                let top = ui.cursor().min;
                if widgets::menu_item(ui, l.map_or(text::t().language_auto, Lang::name), true, cx) {
                    cx.act(Action::SetLanguage(l));
                    ui.close();
                }
                if l == now {
                    widgets::glyph(ui.painter(), top + vec2(208.0 - 24.0, 16.0), icon::CHECK, 14.0, false, ink(1.0));
                }
            }
        });
    });
    let line = y + LANGUAGE_H - style::S12;
    ui.painter().hline(r.left() + PAD..=r.right() - PAD, line, Stroke::new(1.0, white(0.08)));
}

/// Höhe des Abschnitts „Ruheansicht“
const CALM_H: f32 = 148.0;

/// Ruheansicht: an oder aus, Wartezeit, Stärke des Lichts
fn calm(ui: &Ui, r: Rect, y: f32, cx: &mut Cx<'_>) {
    let old = cx.store.settings.calm;
    let mut c = old;
    let x = r.left() + PAD;
    ui.painter().hline(x..=r.right() - PAD, y, Stroke::new(1.0, white(0.08)));
    let mut y = y + style::S12;
    if toggle(ui, Id::unique("calm-on"), pos2(x, y), r.width() - 2.0 * PAD, text::t().calm, c.on, cx) {
        c.on = !c.on;
    }
    y += 40.0;
    let waits = [(text::CALM_3, 3), (text::CALM_10, 10), (text::CALM_30, 30)];
    if let Some(s) = choice(ui, "calm-wait", pos2(x, y), text::t().calm_wait, &waits, c.wait_s, c.on, cx) {
        c.wait_s = s;
    }
    y += 40.0;
    let lights = [
        (text::t().level_off, CalmLight::Off),
        (text::t().level_soft, CalmLight::Soft),
        (text::t().level_normal, CalmLight::Normal),
        (text::t().level_strong, CalmLight::Strong),
    ];
    if let Some(l) = choice(ui, "calm-light", pos2(x, y), text::t().calm_light, &lights, c.light, c.on, cx) {
        c.light = l;
    }
    if c != old {
        cx.act(Action::SetCalm(c));
    }
}
/// Beschriftung links, daneben eine Auswahl aus wenigen Werten.
#[allow(clippy::too_many_arguments)]
fn choice<T: Copy + PartialEq>(
    ui: &Ui,
    id: &str,
    at: egui::Pos2,
    label: &str,
    all: &[(&str, T)],
    now: T,
    enabled: bool,
    cx: &Cx<'_>,
) -> Option<T> {
    let alpha = if enabled { style::TEXT_DIM } else { style::TEXT_DISABLED };
    widgets::text(ui.painter(), pos2(at.x, at.y + 5.0), label, style::SMALL, alpha, 96.0);
    chips(ui, id, at + vec2(92.0, 0.0), all, now, enabled, cx)
}
/// Ein Wert aus wenigen, nebeneinander
fn chips<T: Copy + PartialEq>(
    ui: &Ui,
    id: &str,
    at: egui::Pos2,
    all: &[(&str, T)],
    now: T,
    enabled: bool,
    cx: &Cx<'_>,
) -> Option<T> {
    let mut x = at.x;
    let mut new = None;
    for (name, v) in all {
        let r = widgets::chip(ui, Id::unique((id, *name)), pos2(x, at.y), name, *v == now && enabled, cx);
        if r.clicked() && enabled {
            new = Some(*v);
        }
        x = r.rect.right() + 2.0;
    }
    new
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
        ui.painter().rect_filled(track, 9.0, ink(1.0));
    } else {
        ui.painter().rect_stroke(track, 9.0, Stroke::new(1.5, ink(style::TEXT_DIM)), StrokeKind::Inside);
    }
    let c = pos2(track.left() + 9.0 + 14.0 * t, track.center().y);
    ui.painter().circle_filled(c, 5.5, if on { rgb(Oklab { l: 0.17, a: 0.0, b: 0.0 }) } else { ink(1.0) });
    resp.clicked()
}

fn cover_mode(ui: &Ui, r: Rect, y: f32, s: &mut color::ColorSettings, cx: &Cx<'_>) {
    let p = &cx.store.palette;
    let names = [text::t().light_1, text::t().light_2, text::t().light_3, text::t().accent];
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
        text::t().intensity,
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
    let t = text::t();
    let all: Vec<(String, Combo, Option<usize>)> = PRESETS
        .iter()
        .zip([t.preset_night, t.preset_ember, t.preset_moss, t.preset_sea, t.preset_berry, t.preset_smoke])
        .map(|((_, c), n)| (n.to_owned(), *c, None))
        .chain(s.saved.iter().enumerate().map(|(i, x)| (x.name.clone(), x.combo, Some(i))))
        .collect();
    let rows_h = all.len().div_ceil(3) as f32 * 84.0;
    let w = ((r.width() - 2.0 * PAD - 16.0) / 3.0).floor();
    let mut delete = None;
    for (i, (name, combo, saved)) in all.iter().enumerate() {
        let at = pos2(r.left() + PAD + (i % 3) as f32 * (w + 8.0), y + (i / 3) as f32 * 84.0);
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
                if widgets::menu_item(ui, text::t().rename, true, cx) {
                    frame::open_dialog(cx, DialogKind::RenameCombo(*n), name.clone());
                    ui.close();
                }
                if widgets::menu_item(ui, text::t().delete, true, cx) {
                    delete = Some(*n);
                    ui.close();
                }
            });
        }
    }
    if let Some(n) = delete {
        s.saved.remove(n);
    }
    y += rows_h + style::S8;
    // Die vier Farben, eine davon ausgewählt
    let role = cx.view.color_role.min(3);
    let names = [text::t().light_1, text::t().light_2, text::t().light_3, text::t().accent];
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
    if let Some(v) =
        strip(ui, Id::unique("hue"), r, y, text::t().hue, hue / 360.0, 1.0 / 90.0, f64::from(hue), cx, |t| {
            HueSat::new(t * 360.0, sat.max(35.0)).at(l)
        })
    {
        cur.hue = (v * 360.0).min(359.9);
    }
    y += 44.0;
    if let Some(v) =
        strip(ui, Id::unique("sat"), r, y, text::t().saturation, sat / 100.0, 0.05, f64::from(sat), cx, |t| {
            HueSat::new(hue, t * 100.0).at(l)
        })
    {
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
        text::t().accent_from_cover,
        s.accent_from_cover,
        cx,
    ) {
        s.accent_from_cover = !s.accent_from_cover;
    }
    y += 36.0;
    let has = cx.store.cover_palette.is_some();
    let b = widgets::button(
        ui,
        Id::unique("take-cover"),
        pos2(r.left() + PAD, y),
        text::t().take_from_cover,
        false,
        has,
        cx,
    );
    if b.clicked()
        && let Some(p) = &cx.store.cover_palette
    {
        s.own = Combo::from_palette(p);
    }
    if widgets::button(ui, Id::unique("save-combo"), pos2(b.rect.right() + 8.0, y), text::t().save, false, true, cx)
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
