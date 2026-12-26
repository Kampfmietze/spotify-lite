//! B5: Startseite und Künstlerseite.
use crate::{
    Cx, Grid, header_text, icon,
    tracks::{self, List},
    widgets::{self, Icon, square},
};
use egui::{Id, Rect, Ui, Vec2, pos2, vec2};
use lite_core::{Action, Context, Kind, Load, Uri, style, text};

const SECTION: f32 = 26.0 + style::S12;

pub fn home(ui: &mut Ui, pane: Rect, cx: &mut Cx<'_>) {
    let store = cx.store;
    let h = match &store.home {
        Load::Ready(h) => h,
        Load::Failed(f) => return tracks::placeholder(ui, pane, Some(f), None, cx),
        _ => return tracks::loading(ui, pane, false),
    };
    let recent = &h.recent[..h.recent.len().min(6)];
    if recent.is_empty() && h.top_artists.is_empty() && h.top_tracks.is_empty() {
        let at = pane.min + Vec2::splat(style::S24);
        widgets::blank_page(ui, at, pane.width() - 48.0, icon::MUSIC_NOTES, text::t().home_title, text::t().empty_home);
        return;
    }
    let g = Grid::new(pane.left() + style::S24, pane.width() - 48.0, 128.0);
    let artists = &h.top_artists[..h.top_artists.len().min(g.cols)];
    let list_h = |n: usize| if n == 0 { 0.0 } else { SECTION + n as f32 * style::ROW_H + style::S32 };
    let grid_h = if artists.is_empty() { 0.0 } else { SECTION + g.height(artists.len()) + style::S16 };
    let height = style::S24 + list_h(recent.len()) + grid_h + list_h(h.top_tracks.len());
    widgets::scroll(ui, Id::unique("home-page"), pane, height, |ui, a| {
        let x = a.left() + style::S24;
        let mut y = a.top + style::S24;
        let list = |key: &str, tracks| List {
            key: Id::unique(key),
            tracks,
            context: None,
            alone: false,
            covers: true,
            album: true,
            playlist: None,
        };
        if !recent.is_empty() {
            section(ui, a, pos2(x, y), text::t().recent);
            tracks::rows(ui, a, y + SECTION, &list("recent", recent), cx);
            y += list_h(recent.len());
        }
        if !artists.is_empty() {
            section(ui, a, pos2(x, y), text::t().top_artists);
            crate::tiles(ui, Id::unique("top-artists"), a, y + SECTION, &g, artists, cx);
            y += grid_h;
        }
        if !h.top_tracks.is_empty() {
            section(ui, a, pos2(x, y), text::t().top_tracks);
            tracks::rows(ui, a, y + SECTION, &list("top-tracks", &h.top_tracks), cx);
        }
    });
}
/// Abschnittstitel, läuft wie die Zeilen am Rand aus.
pub fn section(ui: &mut Ui, a: widgets::Area, at: egui::Pos2, s: &str) {
    let r = Rect::from_min_size(at, vec2(a.width() - 48.0, 26.0));
    if r.intersects(a.view) {
        widgets::scoped(ui, Id::unique(("section", s)), r, |ui| header_text(ui, at, s));
    }
}

pub fn artist(ui: &mut Ui, pane: Rect, id: lite_core::Id, cx: &mut Cx<'_>) {
    let store = cx.store;
    let uri = Uri::new(Kind::Artist, id);
    let p = match store.artists.get(&id) {
        Some(Load::Ready(p)) => p,
        Some(Load::Failed(f)) => return tracks::placeholder(ui, pane, Some(f), Some(uri), cx),
        _ => return tracks::placeholder(ui, pane, None, Some(uri), cx),
    };
    let g = Grid::new(pane.left() + style::S24, pane.width() - 48.0, 144.0);
    let head = 24.0 + 160.0 + style::S32;
    widgets::scroll(
        ui,
        Id::unique(("artist-page", id)),
        pane,
        head + SECTION + g.height(p.albums.len()) + style::S24,
        |ui, a| {
            let o = pos2(a.left() + style::S24, a.top + style::S24);
            if o.y + 160.0 > a.view.top() {
                widgets::cover(ui, Rect::from_min_size(o, Vec2::splat(160.0)), &p.covers, cx);
                let x = o.x + 184.0;
                widgets::text_tip(
                    ui,
                    Id::unique("artist-title"),
                    pos2(x, o.y + 40.0),
                    &p.name,
                    style::PAGE_TITLE,
                    1.0,
                    a.width() - 48.0 - 184.0,
                );
                let ctx = Context::Uri(uri);
                let here = store.playback.context == Some(ctx);
                let playing = here && store.playback.playing();
                let label = if playing { text::t().pause } else { text::t().play };
                if widgets::play_button(
                    ui,
                    Id::unique("artist-play"),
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
                let saved = store.saved.contains(&uri) || crate::library::in_library(cx, uri);
                let i = Icon::new(icon::HEART, if saved { text::t().unsave } else { text::t().save_item })
                    .size(22.0)
                    .on(saved);
                if widgets::icon_button(
                    ui,
                    Id::unique("artist-heart"),
                    square(pos2(x + 76.0, o.y + 136.0), 36.0),
                    &i,
                    cx.accent,
                )
                .clicked()
                {
                    cx.act(Action::SetSaved(vec![uri], !saved));
                }
            }
            let y = a.top + head;
            section(ui, a, pos2(o.x, y), text::t().albums);
            crate::tiles(ui, Id::unique("artist-albums"), a, y + SECTION, &g, &p.albums, cx);
        },
    );
}
