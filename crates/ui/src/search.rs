//! B6: Suche.
use crate::{
    Cx, Grid,
    home::section,
    icon,
    tracks::{self, List},
    widgets,
};
use egui::{Id, Rect, Ui, Vec2, pos2};
use saite_core::{Action, Load, style, text};

const SECTION: f32 = 26.0 + style::S12;

pub fn show(ui: &mut Ui, pane: Rect, cx: &mut Cx<'_>) {
    let store = cx.store;
    let at = pane.min + Vec2::splat(style::S24);
    let r = match &store.search {
        Load::Ready(r) => r,
        Load::Failed(f) => return tracks::placeholder(ui, pane, Some(f), None, cx),
        Load::Loading => return tracks::placeholder(ui, pane, None, None, cx),
        Load::Idle => {
            widgets::empty(ui, at, pane.width() - 48.0, Some(icon::MAGNIFYING_GLASS), text::EMPTY_SEARCH);
            return;
        }
    };
    if r.tracks.is_empty() && r.artists.is_empty() && r.albums.is_empty() && r.playlists.is_empty() {
        widgets::empty(
            ui,
            at,
            pane.width() - 48.0,
            Some(icon::MAGNIFYING_GLASS),
            &text::no_results(&store.search_query),
        );
        return;
    }
    let g = Grid::new(pane.left() + style::S24, pane.width() - 48.0, 128.0);
    let groups = [(text::ARTISTS, &r.artists), (text::ALBUMS, &r.albums), (text::PLAYLISTS, &r.playlists)];
    let tracks_h = if r.tracks.is_empty() { 0.0 } else { SECTION + r.tracks.len() as f32 * style::ROW_H + style::S32 };
    let group_h = |n: usize| if n == 0 { 0.0 } else { SECTION + g.height(n) + style::S16 };
    let height = style::S24 + tracks_h + groups.iter().map(|x| group_h(x.1.len())).sum::<f32>() + 64.0;
    widgets::scroll(ui, Id::unique("search-page").with(&store.search_query), pane, height, |ui, a| {
        let x = a.left() + style::S24;
        let mut y = a.top + style::S24;
        if !r.tracks.is_empty() {
            section(ui, a, pos2(x, y), text::TRACKS);
            let l = List {
                // Mit Suchtext, damit eine alte Auswahl nicht auf neue Treffer zeigt
                key: Id::unique("search-tracks").with(&store.search_query),
                tracks: &r.tracks,
                context: None,
                covers: true,
                album: true,
                playlist: None,
            };
            tracks::rows(ui, a, y + SECTION, &l, cx);
            y += tracks_h;
        }
        for (label, items) in groups {
            if !items.is_empty() {
                section(ui, a, pos2(x, y), label);
                crate::tiles(ui, Id::unique(("search", label)), a, y + SECTION, &g, items, cx);
                y += group_h(items.len());
            }
        }
        if r.more
            && widgets::button(ui, Id::unique("search-more"), pos2(x, y), text::LOAD_MORE, false, true, cx).clicked()
        {
            cx.act(Action::SearchMore);
        }
    });
}
