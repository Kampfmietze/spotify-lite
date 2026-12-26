//! B3: Bibliothek mit Filter und Ablageziel für gezogene Titel.
use crate::{
    Cx, DialogKind, frame, icon,
    widgets::{self, Icon, ink, square, white},
};
use egui::{Id, Rect, Response, Sense, Ui, pos2, vec2};
use lite_core::{Action, Context, Item, Kind, Load, Route, Uri, style, text};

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
            180.0,
        );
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
    for (k, l) in [(Kind::Playlist, &lib.playlists), (Kind::Album, &lib.albums), (Kind::Artist, &lib.artists)] {
        if wants(k) {
            items.extend(l.iter().filter(fits).map(Some));
        }
    }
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
            widgets::scoped(ui, id, r, |ui| row(ui, id, r, items[i], narrow, cx));
        }
    });
}

fn row(ui: &mut Ui, id: Id, r: Rect, item: Option<&Item>, narrow: bool, cx: &mut Cx<'_>) {
    let (name, sub) = item.map_or((text::t().liked, ""), |i| (&*i.name, &*i.sub));
    let route = item.map_or(Route::Tracks(Context::Liked), |i| route_of(i.uri));
    let inner = r.shrink2(vec2(8.0, 2.0));
    let resp = ui.interact(inner, id.with("r"), Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            if sub.is_empty() { name.to_owned() } else { format!("{name}, {sub}") },
        )
    });
    // Eigene Playlists nehmen gezogene Titel an.
    let target = item.filter(|i| i.editable && i.uri.kind == Kind::Playlist);
    if let Some(t) = target {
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
        let (t, w) = if current { (style::BODY_STRONG, w - 24.0) } else { (style::BODY, w) };
        if current {
            let at = pos2(inner.right() - 20.0, r.center().y);
            widgets::glyph(ui.painter(), at, icon::SPEAKER_HIGH, 16.0, true, cx.accent);
        }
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
