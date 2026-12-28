//! B3: Bibliothek mit Filter und Ablageziel für gezogene Titel.
use crate::{
    Cx, DialogKind, frame, icon,
    widgets::{self, Icon, ink, square, white},
};
use egui::{Id, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};
use lite_core::{Action, Context, Item, Kind, Load, Route, Sort, Uri, style, text};

/// Dieser Eintrag wird gerade in der Bibliothek verschoben.
pub struct Moving {
    uri: Uri,
    pub name: Box<str>,
}

pub fn route_of(uri: Uri) -> Route {
    match uri.kind {
        Kind::Artist => Route::Artist(uri.id),
        _ => Route::Tracks(Context::Uri(uri)),
    }
}

pub fn show(ui: &mut Ui, pane: Rect, narrow: bool, cx: &mut Cx<'_>) {
    let mut top = pane.top() + style::S12;
    if narrow {
        let plus = square(pos2(pane.center().x, top + 16.0), 32.0);
        if widgets::icon_button(
            ui,
            Id::unique("lib-new"),
            plus,
            &Icon::new(icon::PLUS, text::t().new_playlist),
            cx.accent,
        )
        .clicked()
        {
            frame::open_dialog(cx, DialogKind::NewPlaylist(Vec::new()), String::new());
        }
        top += 40.0;
    } else {
        widgets::text(
            ui.painter(),
            pos2(pane.left() + 16.0, top + 4.0),
            text::t().library,
            style::PANE_TITLE,
            1.0,
            pane.width() - 100.0,
        );
        sort_menu(ui, square(pos2(pane.right() - 60.0, top + 16.0), 32.0), cx);
        let plus = square(pos2(pane.right() - 28.0, top + 16.0), 32.0);
        if widgets::icon_button(
            ui,
            Id::unique("lib-new"),
            plus,
            &Icon::new(icon::PLUS, text::t().new_playlist),
            cx.accent,
        )
        .clicked()
        {
            frame::open_dialog(cx, DialogKind::NewPlaylist(Vec::new()), String::new());
        }
        top += 40.0;
        let f = Rect::from_min_size(pos2(pane.left() + 16.0, top), vec2(pane.width() - 32.0, 32.0));
        let mut s = std::mem::take(&mut cx.view.lib_filter);
        widgets::field(
            ui,
            Id::unique("lib-filter"),
            f,
            &mut s,
            text::t().filter_hint,
            Some(icon::MAGNIFYING_GLASS),
            false,
            cx,
        );
        cx.view.lib_filter = s;
        top += 40.0;
        let mut x = pane.left() + 8.0;
        for (k, label) in
            [(Kind::Playlist, text::t().playlists), (Kind::Album, text::t().albums), (Kind::Artist, text::t().artists)]
        {
            let on = cx.view.lib_kind == Some(k);
            let r = widgets::chip(ui, Id::unique(("lib-kind", label)), pos2(x, top), label, on, cx);
            if r.clicked() {
                cx.view.lib_kind = if on { None } else { Some(k) };
            }
            x = r.rect.right() + 4.0;
        }
        top += 36.0;
    }
    let list = Rect::from_min_max(pos2(pane.left(), top), pane.max - vec2(0.0, 4.0));
    let store = cx.store;
    let lib = match &store.library {
        Load::Ready(l) => l,
        Load::Failed(f) => {
            let retry = Id::unique("lib-retry");
            let again = if narrow {
                let r = square(pos2(pane.center().x, list.top() + 24.0), 40.0);
                let s = format!("{} {}", text::fault(f), text::t().retry);
                widgets::icon_button(ui, retry, r, &Icon::new(icon::WARNING_CIRCLE, &s), cx.accent)
            } else {
                let at = list.min + vec2(16.0, 12.0);
                let h = widgets::empty(ui, at, pane.width() - 32.0, Some(icon::WARNING_CIRCLE), &text::fault(f));
                widgets::button(ui, retry, at + vec2(0.0, h + style::S16), text::t().retry, false, true, cx)
            };
            if again.clicked() {
                cx.act(Action::Retry);
            }
            return;
        }
        _ => {
            let mut p = ui.painter().with_clip_rect(list.shrink(1.0));
            let n = (list.height() / style::LIBRARY_ROW_H).ceil().max(0.0) as usize;
            for i in 0..n {
                p.set_opacity(ui.painter().opacity() * (1.0 - i as f32 / n as f32));
                let y = list.top() + (i as f32 + 0.5) * style::LIBRARY_ROW_H;
                let x = if narrow { list.center().x } else { list.left() + 36.0 };
                widgets::loading_row(&p, square(pos2(x, y), 40.0), if narrow { 0.0 } else { 170.0 }, i);
            }
            return;
        }
    };
    let needle = if narrow { String::new() } else { cx.view.lib_filter.trim().to_lowercase() };
    let kind = if narrow { None } else { cx.view.lib_kind };
    let fits = |i: &&Item| {
        needle.is_empty() || i.name.to_lowercase().contains(&needle) || i.sub.to_lowercase().contains(&needle)
    };
    let wants = |k| kind.is_none_or(|w| w == k);
    let mut items: Vec<Option<&Item>> = Vec::new();
    if wants(Kind::Playlist) && (needle.is_empty() || text::t().liked.to_lowercase().contains(&needle)) {
        items.push(None);
    }
    let (all, _) = store.settings.shelf.arrange(lib);
    items.extend(all.into_iter().filter(|i| wants(i.uri.kind)).filter(fits).map(Some));
    if items.is_empty() {
        let s = if needle.is_empty() { text::t().empty_library } else { text::t().empty_filter };
        widgets::empty(ui, list.min + vec2(16.0, 12.0), pane.width() - 32.0, None, s);
        return;
    }
    let h = style::LIBRARY_ROW_H;
    widgets::scroll(ui, Id::unique("lib"), list, items.len() as f32 * h + 8.0, |ui, a| {
        crate::tracks::block(ui, a, a.top, h, items.len());
        for i in a.rows(a.top, h, items.len()) {
            let r = Rect::from_min_size(pos2(a.left(), a.top + i as f32 * h), vec2(a.width(), h));
            let id = Id::unique("lib-row").with(items[i].map(|x| x.uri));
            // Gefiltert wäre nicht zu sehen, wo ein Eintrag wirklich landet.
            widgets::scoped(ui, id, r, |ui| row(ui, id, r, items[i], narrow, needle.is_empty(), cx));
        }
        moving(ui, a, &items, cx);
    });
}

fn sort_menu(ui: &Ui, r: Rect, cx: &mut Cx<'_>) {
    let t = text::t();
    let now = cx.store.settings.shelf.sort;
    let b = widgets::icon_button(ui, Id::unique("lib-sort"), r, &Icon::new(icon::SORT_ASCENDING, t.sort), cx.accent);
    egui::Popup::menu(&b).align(egui::RectAlign::BOTTOM_END).width(208.0).show(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.set_width(208.0);
        for s in Sort::ALL {
            let label = match s {
                Sort::Spotify => t.sort_spotify,
                Sort::Name => t.sort_name,
                Sort::Creator => t.sort_creator,
                Sort::Own => t.sort_own,
            };
            let top = ui.cursor().min;
            if widgets::menu_item(ui, label, true, cx) {
                cx.act(Action::SortLibrary(s));
                ui.close();
            }
            if s == now {
                widgets::glyph(ui.painter(), top + vec2(208.0 - 24.0, 16.0), icon::CHECK, 14.0, false, ink(1.0));
            }
        }
    });
}

/// Beim Verschieben zeigt eine Linie, wo der Eintrag landet: immer in seinem Abschnitt, auch wenn die Maus daneben ist.
fn moving(ui: &Ui, a: widgets::Area, items: &[Option<&Item>], cx: &mut Cx<'_>) {
    let Some(m) = egui::DragAndDrop::payload::<Moving>(ui.ctx()) else { return };
    let Some(p) = ui.ctx().pointer_latest_pos().filter(|p| a.view.x_range().contains(p.x)) else { return };
    let shelf = &cx.store.settings.shelf;
    let mine = |i: &Option<&Item>| i.is_some_and(|i| shelf.together(i.uri, m.uri));
    let (Some(first), Some(last)) = (items.iter().position(mine), items.iter().rposition(mine)) else { return };
    let h = style::LIBRARY_ROW_H;
    let at = (((p.y - a.top) / h).round().max(0.0) as usize).clamp(first, last + 1);
    if ui.input(|i| i.pointer.any_released()) {
        let from = items.iter().position(|i| i.is_some_and(|i| i.uri == m.uri));
        // An der eigenen Stelle losgelassen ändert sich nichts.
        if from.is_some_and(|f| at != f && at != f + 1) {
            let before = items.get(at).copied().flatten().filter(|_| at <= last).map(|i| i.uri);
            cx.act(Action::MoveInLibrary(m.uri, before));
        }
        return;
    }
    let y = a.top + at as f32 * h;
    ui.painter().hline(a.left() + style::S12..=a.view.right() - style::S12, y, Stroke::new(2.0, cx.accent));
    // Am Rand rollt die Liste mit.
    let edge = h * 0.75;
    let over = (a.view.top() + edge - p.y).max(0.0) - (p.y - a.view.bottom() + edge).max(0.0);
    if over != 0.0 {
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        ui.scroll_with_delta(vec2(0.0, over.clamp(-edge, edge) * 12.0 * dt));
        ui.ctx().request_repaint();
    }
}

fn row(ui: &mut Ui, id: Id, r: Rect, item: Option<&Item>, narrow: bool, movable: bool, cx: &mut Cx<'_>) {
    let (name, sub) = item.map_or((text::t().liked, ""), |i| (&*i.name, &*i.sub));
    let route = item.map_or(Route::Tracks(Context::Liked), |i| route_of(i.uri));
    let inner = r.shrink2(vec2(8.0, 2.0));
    let sense = if movable && item.is_some() { Sense::click_and_drag() } else { Sense::click() };
    let resp = ui.interact(inner, id.with("r"), sense);
    if let Some(i) = item.filter(|_| resp.drag_started_by(egui::PointerButton::Primary)) {
        resp.dnd_set_drag_payload(Moving { uri: i.uri, name: i.name.clone() });
    }
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            if sub.is_empty() { name.to_owned() } else { format!("{name}, {sub}") },
        )
    });
    // Eigene Playlists nehmen gezogene Titel an.
    let target = item.filter(|i| i.editable && i.uri.kind == Kind::Playlist);
    // Ohne die Prüfung nähme egui auch einen verschobenen Bibliothekseintrag an sich und verlöre ihn.
    if let Some(t) = target.filter(|_| egui::DragAndDrop::has_payload_of_type::<Vec<Uri>>(ui.ctx())) {
        if resp.dnd_hover_payload::<Vec<Uri>>().is_some() {
            ui.painter().rect_filled(inner, 6.0, white(style::FILL_PRESSED));
        }
        if let Some(p) = resp.dnd_release_payload::<Vec<Uri>>() {
            cx.act(Action::AddToPlaylist(t.uri.id, p.to_vec()));
        }
    }
    widgets::state_fill(ui, &resp, inner, 6.0, cx.store.route == route);
    widgets::focus_ring(ui, &resp, inner, 6.0, cx.accent);
    let c = if narrow { square(r.center(), 40.0) } else { square(pos2(r.left() + 36.0, r.center().y), 40.0) };
    if let Some(i) = item {
        widgets::cover(ui, c, &i.covers, cx);
    } else {
        ui.painter().rect_filled(c, style::COVER_RADIUS, white(0.09));
        widgets::glyph(ui.painter(), c.center(), icon::HEART, 20.0, true, ink(1.0));
    }
    let current = match route {
        Route::Tracks(c) => cx.store.playback.context == Some(c),
        Route::Artist(id) => cx.store.playback.context == Some(Context::Uri(Uri::new(Kind::Artist, id))),
        _ => false,
    };
    if !narrow {
        let x = c.right() + 12.0;
        let w = inner.right() - x - 8.0;
        let y = if sub.is_empty() { r.center().y - 10.0 } else { r.top() + 9.0 };
        // Läuft diese Liste gerade, steht ein Lautsprecher daneben.
        let mut w = w;
        let mut mark = |glyph, size, color| {
            let at = pos2(x + w - 12.0, r.center().y);
            widgets::glyph(ui.painter(), at, glyph, size, true, color);
            w -= 24.0;
        };
        if item.is_some_and(|i| cx.store.settings.shelf.is_pinned(i.uri)) {
            mark(icon::PUSH_PIN, 14.0, ink(style::TEXT_DIM));
        }
        if current {
            mark(icon::SPEAKER_HIGH, 16.0, cx.accent);
        }
        let t = if current { style::BODY_STRONG } else { style::BODY };
        let (nr, cut) = widgets::text_col(ui.painter(), pos2(x, y), name, t, ink(1.0), w);
        if cut {
            ui.interact(nr, id.with("tip"), Sense::hover()).on_hover_text(name);
        }
        widgets::text(ui.painter(), pos2(x, y + 20.0), sub, style::SMALL, style::TEXT_DIM, w);
    }
    let resp = if narrow { resp.on_hover_text(name) } else { resp };
    if resp.gained_focus() {
        ui.scroll_to_rect(r.expand2(vec2(0.0, style::LIBRARY_ROW_H)), None);
    }
    if resp.double_clicked() {
        cx.act(Action::PlayContext(item.map_or(Context::Liked, |i| Context::Uri(i.uri)), None));
    } else if resp.clicked() {
        cx.act(Action::Go(route));
    }
    match item {
        Some(i) => item_menu(&resp, i, cx),
        None => widgets::context_menu(&resp, cx, |ui, cx| {
            if widgets::menu_item(ui, text::t().play, true, cx) {
                cx.act(Action::PlayContext(Context::Liked, None));
                ui.close();
            }
        }),
    }
}

pub fn item_menu(resp: &Response, i: &Item, cx: &mut Cx<'_>) {
    widgets::context_menu(resp, cx, |ui, cx| {
        if widgets::menu_item(ui, text::t().play, true, cx) {
            cx.act(Action::PlayContext(Context::Uri(i.uri), None));
            ui.close();
        }
        if in_library(cx, i.uri) {
            let pinned = cx.store.settings.shelf.is_pinned(i.uri);
            if widgets::menu_item(ui, if pinned { text::t().unpin } else { text::t().pin }, true, cx) {
                cx.act(Action::Pin(i.uri, !pinned));
                ui.close();
            }
        }
        if i.uri.kind == Kind::Playlist {
            widgets::menu_gap(ui);
            if !in_library(cx, i.uri) {
                if widgets::menu_item(ui, text::t().save_item, true, cx) {
                    cx.act(Action::SetSaved(vec![i.uri], true));
                    ui.close();
                }
                widgets::menu_gap(ui);
                crate::menu_links(ui, i.uri, cx);
                return;
            }
            if i.editable && widgets::menu_item(ui, text::t().rename, true, cx) {
                frame::open_dialog(cx, DialogKind::RenamePlaylist(i.uri.id), i.name.to_string());
                ui.close();
            }
            if widgets::menu_item(ui, text::t().delete, true, cx) {
                frame::open_dialog(cx, DialogKind::DeletePlaylist(i.uri.id), String::new());
                ui.close();
            }
        } else {
            let saved = cx.store.saved.contains(&i.uri) || in_library(cx, i.uri);
            if widgets::menu_item(ui, if saved { text::t().unsave } else { text::t().save_item }, true, cx) {
                cx.act(Action::SetSaved(vec![i.uri], !saved));
                ui.close();
            }
        }
        widgets::menu_gap(ui);
        crate::menu_links(ui, i.uri, cx);
    });
}
pub fn in_library(cx: &Cx<'_>, uri: Uri) -> bool {
    cx.store.library.ready().is_some_and(|l| match uri.kind {
        Kind::Album => l.albums.iter().any(|x| x.uri == uri),
        Kind::Artist => l.artists.iter().any(|x| x.uri == uri),
        Kind::Playlist => l.playlists.iter().any(|x| x.uri == uri),
        Kind::Track => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CoverSource, View};
    use egui::{Color32, Event, FontData, FontDefinitions, FontFamily, Modifiers, PointerButton, Pos2, RawInput};
    use lite_core::{Covers, Library, Settings, Store};

    struct NoCovers;
    impl CoverSource for NoCovers {
        fn get(&mut self, _: &str, _: u16) -> Option<(egui::TextureId, Vec2)> {
            None
        }
        fn spotify_logo(&mut self) -> Option<(egui::TextureId, Vec2)> {
            None
        }
    }
    fn uri(kind: Kind, n: u128) -> Uri {
        Uri::new(kind, lite_core::Id::from_num(n))
    }
    fn store() -> Store {
        let item = |kind, n| Item {
            uri: uri(kind, n),
            name: format!("{n}").into(),
            sub: "x".into(),
            covers: Covers::default(),
            editable: true,
            snapshot: None,
        };
        let mut s = Store::new(Settings::default());
        s.library = Load::Ready(Library {
            playlists: (1..4).map(|n| item(Kind::Playlist, n)).collect(),
            albums: vec![item(Kind::Album, 9)],
            artists: vec![],
        });
        s
    }
    /// Zieht von einer Höhe zur anderen und liefert, was die Bibliothek daraufhin auslöst.
    fn drag(s: &Store, view: &mut View, from: f32, to: f32) -> Vec<Action> {
        let ctx = egui::Context::default();
        let mut fonts = FontDefinitions::empty();
        fonts.font_data.insert("f".into(), std::sync::Arc::new(FontData::from_static(crate::icon_font(false))));
        for f in [widgets::FONT_STRONG, widgets::FONT_ICON, widgets::FONT_ICON_FILL] {
            fonts.families.insert(FontFamily::Name(f.into()), vec!["f".into()]);
        }
        fonts.families.insert(FontFamily::Proportional, vec!["f".into()]);
        fonts.families.insert(FontFamily::Monospace, vec!["f".into()]);
        ctx.set_fonts(fonts);
        let at = |y: f32| pos2(120.0, y);
        let button = |pos: Pos2, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let half = at((from + to) / 2.0);
        let steps = [
            vec![Event::PointerMoved(at(from))],
            vec![button(at(from), true)],
            vec![Event::PointerMoved(half)],
            vec![Event::PointerMoved(at(to))],
            vec![button(at(to), false)],
            vec![],
        ];
        let mut out = Vec::new();
        for (i, events) in steps.into_iter().enumerate() {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                time: Some(i as f64 * 0.1),
                events,
                ..Default::default()
            };
            let mut shown = ctx.run_ui(raw, |ui| {
                let pane = Rect::from_min_size(Pos2::ZERO, vec2(style::LIBRARY_W, 600.0));
                let mut cx =
                    Cx { store: s, view: &mut *view, covers: &mut NoCovers, out: &mut out, accent: Color32::WHITE };
                show(ui, pane, false, &mut cx);
            });
            shown.textures_delta.clear();
        }
        out
    }
    /// Mitte der n-ten Zeile; Zeile 0 sind die Lieblingssongs.
    fn row_y(n: f32) -> f32 {
        128.0 + (n + 0.5) * style::LIBRARY_ROW_H
    }
    #[test]
    fn ziehen_verschiebt_nur_im_eigenen_abschnitt() {
        let (s, mut v) = (store(), View::default());
        let p = |n| uri(Kind::Playlist, n);
        let moved = |u, before| vec![Action::MoveInLibrary(u, before)];
        assert_eq!(drag(&s, &mut v, row_y(3.0), row_y(1.0) - 10.0), moved(p(3), Some(p(1))));
        assert_eq!(drag(&s, &mut v, row_y(3.0), row_y(0.0)), moved(p(3), Some(p(1))), "nicht über die Lieblingssongs");
        assert_eq!(drag(&s, &mut v, row_y(1.0), row_y(4.0) + 20.0), moved(p(1), None), "nicht unter die Alben");
        assert_eq!(drag(&s, &mut v, row_y(1.0), row_y(1.0) + 12.0), [], "an der eigenen Stelle");
        assert_eq!(drag(&s, &mut v, row_y(0.0), row_y(3.0)), [], "Lieblingssongs bleiben oben");
        v.lib_filter = "1".into();
        assert_eq!(drag(&s, &mut v, row_y(0.0), row_y(3.0)), [], "gefiltert wird nichts verschoben");
    }
}
