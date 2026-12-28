//! B2: Titelleiste, Tasten, Hinweise, Dialoge, Fensterkanten.
use crate::{
    Cx, Dialog, DialogKind, Layout, icon,
    widgets::{self, Icon, ink, square},
};
use egui::{Align2, CursorIcon, Id, Key, Modifiers, Order, Pos2, Rect, Sense, Ui, ViewportCommand, pos2, vec2};
use lite_core::{Action, Route, Side, style, text};

pub fn titlebar(ui: &mut Ui, l: &Layout, cx: &mut Cx<'_>) {
    let bar = Rect::from_min_size(l.window.min, vec2(l.window.width(), style::TITLEBAR_H));
    let drag = ui.interact(bar, Id::unique("titlebar"), Sense::click_and_drag());
    if drag.drag_started_by(egui::PointerButton::Primary) {
        cx.act(Action::DragWindow);
    }
    if drag.double_clicked() {
        cx.act(Action::ToggleMaximize);
    }
    let y = bar.center().y;
    // Fensterknöpfe, rechts bündig wie in Windows
    let max = if cx.store.maximized { text::t().restore } else { text::t().maximize };
    let max_icon = if cx.store.maximized { icon::COPY } else { icon::SQUARE };
    let caption = [
        (icon::X, text::t().close, Action::CloseWindow),
        (max_icon, max, Action::ToggleMaximize),
        (icon::MINUS, text::t().minimize, Action::Minimize),
    ];
    for (i, (g, label, a)) in caption.into_iter().enumerate() {
        let c = pos2(bar.right() - 30.0 - i as f32 * 44.0, y);
        let r = Rect::from_center_size(c, vec2(44.0, 32.0));
        if widgets::icon_button(ui, Id::unique(("caption", i)), r, &Icon::new(g, label).size(16.0), cx.accent).clicked()
        {
            cx.act(a);
        }
    }
    let palette = Icon::new(icon::GEAR_SIX, text::t().settings).on(cx.store.color_panel);
    if widgets::icon_button(ui, Id::unique("palette"), square(pos2(bar.right() - 162.0, y), 32.0), &palette, cx.accent)
        .clicked()
    {
        cx.act(Action::ToggleColorPanel);
    }
    if cx.store.setup.is_some() {
        widgets::text(ui.painter(), pos2(bar.left() + 24.0, y - 12.0), text::APP, style::PANE_TITLE, 1.0, 200.0);
        return;
    }
    let nav = [
        (icon::CARET_LEFT, text::t().back, cx.store.can_back, Action::Back),
        (icon::CARET_RIGHT, text::t().forward, cx.store.can_forward, Action::Forward),
    ];
    for (i, (g, label, enabled, a)) in nav.into_iter().enumerate() {
        let r = square(pos2(bar.left() + 28.0 + i as f32 * 36.0, y), 32.0);
        if widgets::icon_button(ui, Id::unique(("nav", i)), r, &Icon::new(g, label).enabled(enabled), cx.accent)
            .clicked()
        {
            cx.act(a);
        }
    }
    let home = Icon::new(icon::HOUSE, text::t().home).on(cx.store.route == Route::Home && !cx.store.lyrics_big);
    if widgets::icon_button(ui, Id::unique("home"), square(pos2(bar.left() + 104.0, y), 32.0), &home, cx.accent)
        .clicked()
    {
        cx.act(Action::Go(Route::Home));
    }
    // Suchfeld in der Mitte, weicht den Knöpfen aus
    let w = 380.0_f32.min(bar.width() - 2.0 * 200.0);
    let field = Rect::from_center_size(pos2(bar.center().x, y), vec2(w, 32.0));
    let id = Id::unique("search-field");
    let mut q = cx.store.search_query.clone();
    let r = widgets::field(ui, id, field, &mut q, text::t().search_hint, Some(icon::MAGNIFYING_GLASS), false, cx);
    if r.changed() {
        cx.act(Action::SearchText(q));
    }
    if r.clicked() {
        cx.act(Action::FocusSearch);
    }
    if std::mem::take(&mut cx.view.focus_search) {
        r.request_focus();
    }
}

/// Tasten. In Textfeldern gelten nur Strg+K und Esc.
pub fn keys(ui: &Ui, cx: &mut Cx<'_>) {
    let typing = ui.ctx().text_edit_focused();
    let focused = ui.memory(|m| m.focused().is_some());
    let hit = |m: Modifiers, k: Key| ui.input_mut(|i| i.consume_key(m, k));
    // Ein offenes Menü schließt egui selbst mit Esc, dann soll sonst nichts zugehen.
    if !cx.view.menu_was_open && hit(Modifiers::NONE, Key::Escape) {
        if cx.view.dialog.take().is_some() {
            return;
        }
        if cx.view.scrub.take().is_some() {
            cx.view.scrub_dropped = true;
            return;
        }
        if typing {
            ui.memory_mut(|m| m.stop_text_input());
        }
        cx.act(Action::Escape);
    }
    cx.view.menu_was_open = egui::Popup::is_any_open(ui.ctx());
    if cx.store.setup.is_some() || cx.view.dialog.is_some() {
        return;
    }
    if hit(Modifiers::CTRL, Key::K) {
        cx.view.focus_search = true;
        cx.act(Action::FocusSearch);
    }
    ui.input(|i| {
        for e in &i.events {
            if let egui::Event::PointerButton { button, pressed: true, .. } = e {
                match button {
                    egui::PointerButton::Extra1 => cx.out.push(Action::Back),
                    egui::PointerButton::Extra2 => cx.out.push(Action::Forward),
                    _ => {}
                }
            }
        }
    });
    if typing {
        return;
    }
    if hit(Modifiers::CTRL, Key::ArrowRight) {
        cx.act(Action::Next);
    }
    if hit(Modifiers::CTRL, Key::ArrowLeft) {
        cx.act(Action::Prev);
    }
    // Hat ein Knopf den Fokus, löst die Leertaste ihn aus und nicht die Wiedergabe.
    if !focused && hit(Modifiers::NONE, Key::Space) {
        cx.act(Action::TogglePlay);
    }
    if hit(Modifiers::NONE, Key::L) {
        cx.act(Action::ToggleLyrics);
    }
    if hit(Modifiers::NONE, Key::Q) {
        cx.act(Action::ShowSide(Side::Queue));
    }
    if hit(Modifiers::NONE, Key::M) {
        cx.act(Action::ToggleMute);
    }
}

/// Kurze Hinweise unten in der Mitte über dem Player.
pub fn notices(ui: &mut Ui, l: &Layout, cx: &mut Cx<'_>) {
    let bottom = if l.player.is_positive() { l.player.top() - style::S24 } else { l.window.bottom() - style::S32 };
    let mut y = bottom;
    type Line = (Option<usize>, String, Vec<(String, Action)>);
    let mut all: Vec<Line> = Vec::new();
    if let Some(f) = &cx.store.fault {
        all.push((None, text::fault(f), vec![(text::t().retry.into(), Action::Retry)]));
    }
    if let Some(d) = cx.store.soloist_days_left {
        let todo = vec![
            (text::t().download_soloist.into(), Action::SetupInstall),
            (text::t().later.into(), Action::HideExpiry),
        ];
        all.push((None, text::soloist_expires(d), todo));
    }
    if let Some(v) = &cx.store.update {
        let todo = vec![(text::t().restart.into(), Action::Restart), (text::t().later.into(), Action::HideUpdate)];
        all.push((None, text::fill(text::t().update_ready, v), todo));
    }
    all.extend(
        cx.store.notices.iter().enumerate().map(|(i, n)| (Some(i), n.text.clone(), n.action.iter().cloned().collect())),
    );
    for (n, (index, s, actions)) in all.into_iter().enumerate() {
        let id = Id::unique(("notice", n));
        let r = egui::Area::new(id)
            .order(Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(l.window.center().x, y))
            .show(ui.ctx(), |ui| {
                ui.multiply_opacity(cx.view.opacity);
                widgets::apply_style(ui.ctx(), &cx.store.palette);
                let frame = egui::Frame::popup(ui.style()).shadow(egui::Shadow::NONE);
                frame.inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
                    ui.set_max_width(560.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = style::S16;
                        ui.label(widgets::job(&s, style::BODY, ink(1.0), 400.0, 3));
                        for (label, a) in actions {
                            let g = widgets::galley(ui.painter(), &label, style::BODY_STRONG, ink(1.0), 200.0);
                            let (rect, _) = ui.allocate_exact_size(g.size(), Sense::hover());
                            if widgets::link(ui, id.with(&label), rect.min, &label, style::BODY_STRONG, 1.0, 200.0, cx)
                                .clicked()
                            {
                                cx.act(a);
                                if let Some(i) = index {
                                    cx.act(Action::DismissNotice(i));
                                }
                            }
                        }
                    });
                });
            });
        y = r.response.rect.top() - style::S8;
    }
}

pub fn open_dialog(cx: &mut Cx<'_>, kind: DialogKind, text: String) {
    cx.view.dialog = Some(Dialog { kind, text, fresh: true });
}
pub fn dialog(ui: &mut Ui, l: &Layout, cx: &mut Cx<'_>) {
    let Some(mut d) = cx.view.dialog.take() else { return };
    let (title, ok) = match d.kind {
        DialogKind::NewPlaylist(_) => (text::t().new_playlist, text::t().create),
        DialogKind::RenamePlaylist(_) | DialogKind::RenameCombo(_) => (text::t().rename, text::t().save),
        DialogKind::DeletePlaylist(_) => (text::t().delete_playlist_ask, text::t().delete),
        DialogKind::SaveCombo => (text::t().combo_name, text::t().save),
    };
    let needs_text = !matches!(d.kind, DialogKind::DeletePlaylist(_));
    let mut keep = true;
    let size = vec2(360.0, if needs_text { 152.0 } else { 104.0 });
    let r = egui::Area::new(Id::unique("dialog"))
        .order(Order::Foreground)
        .fixed_pos(l.window.center() - size / 2.0)
        .show(ui.ctx(), |ui| {
            let r = Rect::from_min_size(l.window.center() - size / 2.0, size);
            ui.multiply_opacity(cx.view.opacity);
            ui.allocate_rect(r, Sense::click());
            widgets::popup(ui.painter(), r, style::POPUP_RADIUS, &cx.store.palette);
            widgets::text(ui.painter(), r.min + vec2(16.0, 14.0), title, style::PANE_TITLE, 1.0, size.x - 32.0);
            let mut submit = false;
            if needs_text {
                let f = Rect::from_min_size(r.min + vec2(16.0, 50.0), vec2(size.x - 32.0, 36.0));
                let hint = if matches!(d.kind, DialogKind::SaveCombo | DialogKind::RenameCombo(_)) {
                    text::t().combo_name
                } else {
                    text::t().playlist_name
                };
                let e = widgets::field(ui, Id::unique("dialog-text"), f, &mut d.text, hint, None, false, cx);
                if d.fresh {
                    e.request_focus();
                }
                submit = e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            }
            let by = r.bottom() - 48.0;
            let name = d.text.trim().to_owned();
            let ready = !needs_text || !name.is_empty();
            let b = widgets::button(ui, Id::unique("dialog-ok"), pos2(r.left() + 16.0, by), ok, true, ready, cx);
            let c = widgets::button(
                ui,
                Id::unique("dialog-no"),
                pos2(b.rect.right() + 8.0, by),
                text::t().cancel,
                false,
                true,
                cx,
            );
            if ready && (b.clicked() || submit) {
                keep = false;
                finish(&d.kind, name, cx);
            } else if c.clicked() {
                keep = false;
            }
        });
    if !d.fresh && r.response.clicked_elsewhere() {
        keep = false;
    }
    d.fresh = false;
    if keep {
        cx.view.dialog = Some(d);
    }
}
fn finish(kind: &DialogKind, name: String, cx: &mut Cx<'_>) {
    let mut colors = cx.store.settings.colors.clone();
    match kind {
        DialogKind::NewPlaylist(t) => cx.act(Action::CreatePlaylist(name, t.clone())),
        DialogKind::RenamePlaylist(id) => cx.act(Action::RenamePlaylist(*id, name)),
        DialogKind::DeletePlaylist(id) => cx.act(Action::DeletePlaylist(*id)),
        DialogKind::SaveCombo => {
            colors.saved.push(lite_core::SavedCombo { name, combo: colors.own });
            cx.act(Action::SetColors(colors));
        }
        DialogKind::RenameCombo(i) => {
            if let Some(s) = colors.saved.get_mut(*i) {
                s.name = name;
                cx.act(Action::SetColors(colors));
            }
        }
    }
}

/// Beim Ziehen steht neben der Maus, was gezogen wird.
pub fn drag_label(ui: &Ui, cx: &Cx<'_>) {
    let label = if egui::DragAndDrop::has_payload_of_type::<Vec<lite_core::Uri>>(ui.ctx()) {
        text::track_count(cx.view.dragging.max(1) as u32)
    } else if let Some(m) = egui::DragAndDrop::payload::<crate::library::Moving>(ui.ctx()) {
        m.name.to_string()
    } else {
        return;
    };
    let Some(p) = ui.ctx().pointer_hover_pos() else { return };
    let painter = ui.ctx().layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("drag-label")));
    let g = widgets::galley(&painter, &label, style::SMALL, ink(1.0), 200.0);
    let at: Pos2 = p + vec2(14.0, 10.0);
    let r = Rect::from_min_size(at, g.size() + vec2(16.0, 8.0));
    widgets::popup(&painter, r, 6.0, &cx.store.palette);
    painter.galley(at + vec2(8.0, 4.0), g, ink(1.0));
}

/// Ohne Windows-Rahmen fehlen die Griffe zum Vergrößern; hier sind sie, 5 Punkte breit.
pub fn resize_edges(ui: &Ui, l: &Layout, cx: &Cx<'_>) {
    use egui::ResizeDirection as D;
    if cx.store.maximized {
        return;
    }
    let Some(p) = ui.ctx().pointer_hover_pos() else { return };
    let (e, w) = (5.0, l.window);
    let (left, right) = (p.x < w.left() + e, p.x > w.right() - e);
    let (top, bottom) = (p.y < w.top() + e, p.y > w.bottom() - e);
    let (dir, cursor) = match (left, right, top, bottom) {
        (true, _, true, _) => (D::NorthWest, CursorIcon::ResizeNwSe),
        (_, true, true, _) => (D::NorthEast, CursorIcon::ResizeNeSw),
        (true, _, _, true) => (D::SouthWest, CursorIcon::ResizeNeSw),
        (_, true, _, true) => (D::SouthEast, CursorIcon::ResizeNwSe),
        (true, ..) => (D::West, CursorIcon::ResizeHorizontal),
        (_, true, ..) => (D::East, CursorIcon::ResizeHorizontal),
        (_, _, true, _) => (D::North, CursorIcon::ResizeVertical),
        (_, _, _, true) => (D::South, CursorIcon::ResizeVertical),
        _ => return,
    };
    ui.ctx().set_cursor_icon(cursor);
    if ui.input(|i| i.pointer.primary_pressed()) {
        ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}
