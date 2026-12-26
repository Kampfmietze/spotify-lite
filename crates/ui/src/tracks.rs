//! B4: Titellisten für Playlist, Album, Lieblingssongs und überall sonst.
use crate::{
    Cx, DialogKind, frame, icon,
    widgets::{self, Area, Icon, ink, square},
};
use egui::{Id, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo, pos2, vec2};
use lite_core::{Action, Context, Fault, Kind, Load, Route, Track, Uri, style, text};
use std::{collections::BTreeSet, sync::Arc};

pub struct List<'a> {
    pub key: Id,
    pub tracks: &'a [Arc<Track>],
    /// Abspielen im Kontext, sonst als lose Titel.
    pub context: Option<Context>,
    /// Nur den gewählten Titel spielen, danach empfiehlt Spotify. Sonst folgt der Rest der Liste.
    pub alone: bool,
    pub covers: bool,
    pub album: bool,
    /// Eigene Playlist: Titel lassen sich entfernen.
    pub playlist: Option<lite_core::Id>,
}

/// Zeichnet die sichtbaren Zeilen ab `y0`.
pub fn rows(ui: &mut Ui, a: Area, y0: f32, l: &List<'_>, cx: &mut Cx<'_>) {
    block(ui, a, y0, style::ROW_H, l.tracks.len());
    for i in a.rows(y0, style::ROW_H, l.tracks.len()) {
        let r = Rect::from_min_size(pos2(a.left(), y0 + i as f32 * style::ROW_H), vec2(a.width(), style::ROW_H));
        let id = l.key.with(i);
        widgets::scoped(ui, id, r, |ui| row(ui, id, r, i, l, cx));
    }
}

/// Ruhige Tönung hinter allen sichtbaren Zeilen einer Liste
pub fn block(ui: &Ui, a: Area, y0: f32, h: f32, n: usize) {
    let r = Rect::from_min_size(pos2(a.left(), y0), vec2(a.width(), n as f32 * h)).intersect(a.view);
    widgets::veil_block(ui.painter(), r.shrink2(vec2(style::S16, 0.0)));
}

fn is_playing_here(l: &List<'_>, t: &Track, cx: &Cx<'_>) -> bool {
    cx.store.is_current(t.id) && (l.context.is_none() || l.context == cx.store.playback.context)
}
fn play(l: &List<'_>, i: usize, cx: &mut Cx<'_>) {
    let t = &l.tracks[i];
    if !t.playable {
        return;
    }
    if let Some(c) = l.context {
        cx.act(Action::PlayContext(c, Some(t.uri())));
    } else if l.alone {
        cx.act(Action::PlaySong(t.uri()));
    } else {
        cx.act(Action::PlayTracks(l.tracks[i..].iter().filter(|t| t.playable).take(100).map(|t| t.uri()).collect()));
    }
}

fn row(ui: &mut Ui, id: Id, r: Rect, i: usize, l: &List<'_>, cx: &mut Cx<'_>) {
    let t = &l.tracks[i];
    let inner = r.shrink2(vec2(style::S8, 1.0));
    let resp = ui.interact(inner, id.with("row"), Sense::click_and_drag());
    let current = cx.store.is_current(t.id);
    let sel = cx.view.selection.list == Some(l.key) && cx.view.selection.rows.contains(&i);
    resp.widget_info(|| {
        WidgetInfo::selected(
            Role::Button,
            t.playable,
            sel,
            format!("{}, {}, {}", t.name, t.artist_line(), text::time(u64::from(t.duration_ms))),
        )
    });
    let over = resp.contains_pointer();
    widgets::state_fill(ui, &resp, inner, 6.0, sel);
    widgets::focus_ring(ui, &resp, inner, 6.0, cx.accent);
    let base = if t.playable { 1.0 } else { style::TEXT_DISABLED };
    let dim = if t.playable { style::TEXT_DIM } else { style::TEXT_DISABLED };
    let cy = r.center().y;

    // Nummer, bei Hover der Play-Knopf
    let num = square(pos2(r.left() + 32.0, cy), 32.0);
    if over && t.playable {
        let playing = current && cx.store.playback.playing();
        let (g, label) = if playing { (icon::PAUSE, text::t().pause) } else { (icon::PLAY, text::t().play) };
        let b = widgets::icon_button(ui, id.with("play"), num, &Icon::new(g, label).size(16.0), cx.accent);
        // Der zweite Klick eines Doppelklicks soll nicht gleich wieder anhalten.
        if b.clicked() && !b.double_clicked() {
            if is_playing_here(l, t, cx) {
                cx.act(Action::TogglePlay);
            } else {
                play(l, i, cx);
            }
        }
    } else {
        let c = if current { cx.accent } else { ink(dim) };
        let ty = if current { style::BODY_STRONG } else { style::BODY };
        let g = widgets::galley(ui.painter(), &(i + 1).to_string(), ty, c, 48.0);
        widgets::put(ui.painter(), num.center() - g.size() / 2.0, g, c);
    }
    let mut x = r.left() + 60.0;
    if l.covers {
        widgets::cover(ui, square(pos2(x + 20.0, cy), 40.0), &t.album.covers, cx);
        x += 52.0;
    }
    // Spalten von rechts: Dauer, Herz, Album
    let time_r = r.right() - style::S24;
    let g = widgets::galley(ui.painter(), &text::time(u64::from(t.duration_ms)), style::TINY, ink(dim), 60.0);
    widgets::put(ui.painter(), pos2(time_r - g.size().x, cy - 8.0), g, ink(dim));
    let heart = square(pos2(time_r - 64.0, cy), 32.0);
    let saved = cx.store.saved.contains(&t.uri());
    let label = if saved { text::t().unlike } else { text::t().like };
    let heart_id = id.with("heart");
    if saved || over || resp.has_focus() || ui.memory(|m| m.has_focus(heart_id)) {
        if widgets::icon_button(ui, heart_id, heart, &Icon::new(icon::HEART, label).size(18.0).on(saved), cx.accent)
            .clicked()
        {
            cx.act(Action::SetSaved(vec![t.uri()], !saved));
        }
    } else {
        // Unsichtbar, aber mit Tab erreichbar
        ui.interact(heart, heart_id, Sense::click()).widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    }
    let mut end = heart.left() - style::S12;
    if l.album && r.width() >= 560.0 {
        let w = (r.width() * 0.28).floor();
        let ax = end - w;
        if widgets::link(ui, id.with("album"), pos2(ax, cy - 9.0), &t.album.name, style::SMALL, dim, w, cx).clicked() {
            cx.act(Action::Go(Route::Tracks(Context::Uri(Uri::new(Kind::Album, t.album.id)))));
        }
        end = ax - style::S16;
    }
    let w = end - x;
    let (ty, col) = if current { (style::BODY_STRONG, cx.accent) } else { (style::BODY, ink(base)) };
    let (nr, cut) = widgets::text_col(ui.painter(), pos2(x, r.top() + 7.0), &t.name, ty, col, w);
    if cut {
        ui.interact(nr, id.with("tip"), Sense::hover()).on_hover_text(&*t.name);
    }
    artists(ui, id, pos2(x, r.top() + 27.0), t, style::SMALL, dim, w, cx);

    let resp = if t.playable { resp } else { resp.on_hover_text(text::t().not_playable) };
    select(ui, &resp, i, l, cx);
    if resp.gained_focus() {
        // Der Fokus nimmt die Liste mit, so ist jede Zeile mit Tab erreichbar.
        ui.scroll_to_rect(r.expand2(vec2(0.0, style::ROW_H)), None);
    }
    if (resp.double_clicked() && !cx.view.fresh_page)
        || (resp.has_focus() && ui.input(|k| k.key_pressed(egui::Key::Enter)))
    {
        play(l, i, cx);
    }
    if resp.drag_started_by(egui::PointerButton::Primary) {
        let uris = selected(l, i, cx);
        cx.view.dragging = uris.len();
        resp.dnd_set_drag_payload(uris);
    }
    track_menu(&resp, i, l, cx);
}

/// Künstlernamen, jeder für sich anklickbar.
#[allow(clippy::too_many_arguments)]
pub fn artists(ui: &Ui, id: Id, at: egui::Pos2, t: &Track, ty: style::Type, alpha: f32, width: f32, cx: &mut Cx<'_>) {
    let mut x = at.x;
    let end = at.x + width;
    for (n, a) in t.artists.iter().enumerate() {
        if n > 0 {
            let (r, _) = widgets::text(ui.painter(), pos2(x, at.y), ", ", ty, alpha, end - x);
            x = r.right();
        }
        if end - x < 16.0 {
            break;
        }
        let r = widgets::link(ui, id.with(("artist", n)), pos2(x, at.y), &a.name, ty, alpha, end - x, cx);
        if r.clicked() {
            cx.act(Action::Go(Route::Artist(a.id)));
        }
        x = r.rect.right();
    }
}

fn select(ui: &Ui, resp: &Response, i: usize, l: &List<'_>, cx: &mut Cx<'_>) {
    let s = &mut cx.view.selection;
    if s.list != Some(l.key) && (resp.clicked() || resp.secondary_clicked()) {
        s.list = Some(l.key);
        s.rows.clear();
        s.anchor = i;
    }
    if resp.clicked() {
        let m = ui.input(|k| k.modifiers);
        if m.shift {
            let (a, b) = (s.anchor.min(i), s.anchor.max(i));
            s.rows = (a..=b).collect::<BTreeSet<_>>();
        } else if m.command {
            if !s.rows.remove(&i) {
                s.rows.insert(i);
            }
            s.anchor = i;
        } else {
            s.rows = BTreeSet::from([i]);
            s.anchor = i;
        }
    } else if resp.secondary_clicked() && !s.rows.contains(&i) {
        s.rows = BTreeSet::from([i]);
        s.anchor = i;
    }
}
/// Die Auswahl, falls Zeile `i` dazugehört, sonst nur sie.
fn selected(l: &List<'_>, i: usize, cx: &Cx<'_>) -> Vec<Uri> {
    let s = &cx.view.selection;
    if s.list == Some(l.key) && s.rows.contains(&i) {
        s.rows.iter().filter_map(|n| l.tracks.get(*n)).map(|t| t.uri()).collect()
    } else {
        vec![l.tracks[i].uri()]
    }
}

fn track_menu(resp: &Response, i: usize, l: &List<'_>, cx: &mut Cx<'_>) {
    let t = &l.tracks[i];
    widgets::context_menu(resp, cx, |ui, cx| {
        let uris = selected(l, i, cx);
        if cx.view.menu_picks_playlist {
            pick_playlist(ui, &uris, cx);
            return;
        }
        if uris.len() > 1 {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
            widgets::text(
                ui.painter(),
                r.min + vec2(12.0, 5.0),
                &text::selected(uris.len()),
                style::SMALL,
                style::TEXT_DIM,
                200.0,
            );
        }
        if widgets::menu_item(ui, text::t().play, t.playable, cx) {
            if uris.len() > 1 {
                cx.act(Action::PlayTracks(uris.clone()))
            } else {
                play(l, i, cx)
            }
            ui.close();
        }
        if widgets::menu_item(ui, text::t().enqueue, t.playable, cx) {
            cx.act(Action::Enqueue(uris.clone()));
            ui.close();
        }
        if widgets::menu_item(ui, text::t().add_to_playlist, true, cx) {
            cx.view.menu_picks_playlist = true;
        }
        let saved = cx.store.saved.contains(&t.uri());
        if widgets::menu_item(ui, if saved { text::t().unlike } else { text::t().like }, true, cx) {
            cx.act(Action::SetSaved(uris.clone(), !saved));
            ui.close();
        }
        if let Some(p) = l.playlist
            && widgets::menu_item(ui, text::t().remove_from_playlist, true, cx)
        {
            cx.act(Action::RemoveFromPlaylist(p, uris.clone()));
            cx.view.selection.rows.clear();
            ui.close();
        }
        widgets::menu_gap(ui);
        if widgets::menu_item(ui, text::t().to_album, true, cx) {
            cx.act(Action::Go(Route::Tracks(Context::Uri(Uri::new(Kind::Album, t.album.id)))));
            ui.close();
        }
        if let Some(a) = t.artists.first()
            && widgets::menu_item(ui, text::t().to_artist, true, cx)
        {
            cx.act(Action::Go(Route::Artist(a.id)));
            ui.close();
        }
        widgets::menu_gap(ui);
        crate::menu_links(ui, t.uri(), cx);
    });
}
fn pick_playlist(ui: &mut Ui, uris: &[Uri], cx: &mut Cx<'_>) {
    let store = cx.store;
    if widgets::menu_item(ui, text::t().new_playlist, true, cx) {
        frame::open_dialog(cx, DialogKind::NewPlaylist(uris.to_vec()), String::new());
        ui.close();
    }
    widgets::menu_gap(ui);
    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        for p in store.library.ready().into_iter().flat_map(|l| &l.playlists).filter(|p| p.editable) {
            ui.push_id(p.uri, |ui| {
                if widgets::menu_item(ui, &p.name, true, cx) {
                    cx.act(Action::AddToPlaylist(p.uri.id, uris.to_vec()));
                    ui.close();
                }
            });
        }
    });
}

/// Ruhige Flächen in der Form der späteren Seite: Kopf oder Abschnittstitel, darunter Zeilen, die nach unten auslaufen.
pub fn loading(ui: &Ui, pane: Rect, head: bool) {
    let at = pane.min + vec2(style::S24, style::S24);
    let c = widgets::white(style::FILL_LOADING);
    let y0 = if head {
        ui.painter().rect_filled(Rect::from_min_size(at, Vec2::splat(160.0)), style::COVER_RADIUS_BIG, c);
        ui.painter().rect_filled(Rect::from_min_size(at + vec2(184.0, 20.0), vec2(240.0, 30.0)), 4.0, c);
        ui.painter().rect_filled(Rect::from_min_size(at + vec2(184.0, 66.0), vec2(140.0, 12.0)), 3.0, c);
        ui.painter().circle_filled(at + vec2(208.0, 136.0), 24.0, c);
        pane.top() + HEAD + COLUMNS
    } else {
        ui.painter().rect_filled(Rect::from_min_size(at + vec2(0.0, 4.0), vec2(120.0, 18.0)), 4.0, c);
        at.y + style::SECTION.line + style::S12
    };
    let mut p = ui.painter().with_clip_rect(pane.shrink(1.0));
    let n = ((pane.bottom() - y0) / style::ROW_H).ceil().max(0.0) as usize;
    for i in 0..n {
        p.set_opacity(ui.painter().opacity() * (1.0 - i as f32 / n as f32));
        let row = pos2(pane.left() + 80.0, y0 + (i as f32 + 0.5) * style::ROW_H);
        widgets::loading_row(&p, square(row, 40.0), 220.0, i);
    }
    ui.interact(pane, Id::unique("loading"), Sense::hover())
        .widget_info(|| WidgetInfo::labeled(Role::Label, true, text::t().loading));
}
/// Fehler oder Laden, wenn eine Seite (noch) keinen Inhalt hat.
pub fn placeholder(ui: &Ui, pane: Rect, fault: Option<&Fault>, open: Option<Uri>, cx: &mut Cx<'_>) {
    let at = pane.min + vec2(style::S24, style::S24);
    let Some(f) = fault else {
        loading(ui, pane, true);
        return;
    };
    let title = if *f == Fault::NotAvailable { text::t().not_available_title } else { text::t().fault_title };
    let h = widgets::blank_page(ui, at, pane.width() - 48.0, icon::WARNING_CIRCLE, title, &text::fault(f));
    let y = at.y + h + style::S16;
    let mut x = at.x;
    if *f != Fault::NotAvailable {
        let b = widgets::button(ui, Id::unique("retry"), pos2(x, y), text::t().retry, true, true, cx);
        if b.clicked() {
            cx.act(Action::Retry);
        }
        x = b.rect.right() + 8.0;
    }
    if let Some(u) = open
        && widgets::button(
            ui,
            Id::unique("open-spotify"),
            pos2(x, y),
            text::t().open_in_spotify,
            *f == Fault::NotAvailable,
            true,
            cx,
        )
        .clicked()
    {
        cx.act(Action::OpenInSpotify(u));
    }
}

const HEAD: f32 = 24.0 + 160.0 + 24.0;
const COLUMNS: f32 = 32.0;

pub fn page(ui: &mut Ui, pane: Rect, ctx: Context, cx: &mut Cx<'_>) {
    let store = cx.store;
    let uri = if let Context::Uri(u) = ctx { Some(u) } else { None };
    let p = match store.pages.get(&ctx) {
        Some(Load::Ready(p)) => p,
        Some(Load::Failed(f)) => return placeholder(ui, pane, Some(f), uri, cx),
        _ => return placeholder(ui, pane, None, uri, cx),
    };
    let is_album = uri.is_some_and(|u| u.kind == Kind::Album);
    let list = List {
        key: Id::unique(("tracks", ctx)),
        tracks: &p.tracks,
        context: Some(ctx),
        alone: false,
        covers: !is_album,
        album: !is_album,
        playlist: uri.filter(|u| u.kind == Kind::Playlist && p.editable).map(|u| u.id),
    };
    let n = p.tracks.len();
    let empty = n == 0 && p.total == 0;
    let height = HEAD + COLUMNS + n as f32 * style::ROW_H + if empty { 120.0 } else { style::S24 };
    widgets::scroll(ui, Id::unique(("page", ctx)), pane, height, |ui, a| {
        let o = pos2(a.left() + style::S24, a.top + style::S24);
        let head = Rect::from_min_size(o, vec2(a.width() - 48.0, 160.0));
        if head.bottom() > a.view.top() {
            let c = Rect::from_min_size(o, Vec2::splat(160.0));
            if ctx == Context::Liked {
                ui.painter().rect_filled(c, 8.0, widgets::white(0.09));
                widgets::glyph(ui.painter(), c.center(), icon::HEART, 64.0, true, ink(1.0));
            } else {
                widgets::cover(ui, c, &p.covers, cx);
            }
            let x = c.right() + style::S24;
            let w = head.right() - x;
            let name = if ctx == Context::Liked { text::t().liked } else { &*p.name };
            widgets::text_tip(ui, Id::unique("page-title"), pos2(x, o.y + 12.0), name, style::PAGE_TITLE, 1.0, w);
            byline(ui, pos2(x, o.y + 62.0), p, w, cx);
            let here = store.playback.context == Some(ctx);
            let playing = here && store.playback.playing();
            let label = if playing { text::t().pause } else { text::t().play };
            if n > 0
                && widgets::play_button(
                    ui,
                    Id::unique("page-play"),
                    pos2(x + 24.0, o.y + 136.0),
                    48.0,
                    playing,
                    label,
                    cx,
                )
                .clicked()
            {
                cx.act(if here { Action::TogglePlay } else { Action::PlayContext(ctx, None) });
            }
            if let Some(u) = uri.filter(|_| is_album) {
                let saved = store.saved.contains(&u) || crate::library::in_library(cx, u);
                let i = Icon::new(icon::HEART, if saved { text::t().unsave } else { text::t().save_item })
                    .size(22.0)
                    .on(saved);
                if widgets::icon_button(
                    ui,
                    Id::unique("page-heart"),
                    square(pos2(x + 76.0, o.y + 136.0), 36.0),
                    &i,
                    cx.accent,
                )
                .clicked()
                {
                    cx.act(Action::SetSaved(vec![u], !saved));
                }
            }
        }
        let y = a.top + HEAD;
        if empty {
            let s = if ctx == Context::Liked { text::t().empty_liked } else { text::t().empty_list };
            widgets::text(
                ui.painter(),
                pos2(o.x, y),
                text::t().empty_list_title,
                style::SECTION,
                1.0,
                a.width() - 48.0,
            );
            let at = pos2(o.x, y + style::SECTION.line + style::S4);
            widgets::paragraph(ui.painter(), at, s, style::BODY, style::TEXT_DIM, (a.width() - 48.0).min(420.0));
            return;
        }
        let cr = Rect::from_min_size(pos2(a.left(), y), vec2(a.width(), COLUMNS));
        widgets::scoped(ui, Id::unique("columns"), cr, |ui| columns(ui, cr, &list));
        rows(ui, a, y + COLUMNS, &list, cx);
        // Nachladen, bevor das Ende in Sicht kommt
        if (n as u32) < p.total && a.rows(y + COLUMNS, style::ROW_H, n).end + 20 >= n {
            cx.act(Action::LoadMore(ctx));
        }
    });
}
fn byline(ui: &Ui, at: egui::Pos2, p: &lite_core::TrackPage, w: f32, cx: &mut Cx<'_>) {
    let mut x = at.x;
    if !p.by.is_empty() {
        let r = if let Some(a) = p.by_artist {
            let r = widgets::link(ui, Id::unique("byline"), at, &p.by, style::BODY, 1.0, w * 0.7, cx);
            if r.clicked() {
                cx.act(Action::Go(Route::Artist(a)));
            }
            r.rect
        } else {
            widgets::text(ui.painter(), at, &p.by, style::BODY, 1.0, w * 0.7).0
        };
        x = widgets::text(ui.painter(), pos2(r.right(), at.y), ", ", style::BODY, style::TEXT_DIM, 20.0).0.right();
    }
    let second = p.year.map_or_else(|| text::track_count(p.total), |y| y.to_string());
    widgets::text(ui.painter(), pos2(x, at.y), &second, style::BODY, style::TEXT_DIM, at.x + w - x);
}
fn columns(ui: &Ui, r: Rect, l: &List<'_>) {
    let y = r.top() + 4.0;
    let t = |x: f32, s: &str| widgets::text(ui.painter(), pos2(x, y), s, style::TINY, style::TEXT_DIM, 200.0);
    let g = widgets::galley(ui.painter(), text::t().col_number, style::TINY, ink(style::TEXT_DIM), 40.0);
    widgets::put(ui.painter(), pos2(r.left() + 32.0 - g.size().x / 2.0, y), g, ink(style::TEXT_DIM));
    t(r.left() + 60.0, text::t().col_title);
    let end = r.right() - style::S24;
    if l.album && r.width() >= 560.0 {
        t(end - 64.0 - 16.0 - style::S12 - (r.width() * 0.28).floor(), text::t().col_album);
    }
    let g = widgets::galley(ui.painter(), text::t().col_time, style::TINY, ink(style::TEXT_DIM), 80.0);
    widgets::put(ui.painter(), pos2(end - g.size().x, y), g, ink(style::TEXT_DIM));
}
