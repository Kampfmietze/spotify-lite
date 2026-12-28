//! Oberfläche. `app` ruft je Bild:
//! 1. [`layout`] – wo liegen die Scheiben (für den Glas-Shader),
//! 2. den Shader aus `lite-glass`,
//! 3. [`show`] – alle Bauteile; Ergebnisse stehen danach in `out`.
pub mod calm;
mod colors;
mod frame;
mod home;
mod library;
mod now;
mod player;
mod search;
mod setup;
mod side;
mod tracks;
mod turn;
pub mod widgets;

use egui::{Color32, Context, Id, Pos2, Rect, TextureId, Ui, Vec2, pos2, vec2};
use lite_core::{Action, Kind, Store, Uri, style};
use std::collections::BTreeSet;

/// Alle benutzten Symbole.
pub mod icon {
    pub use egui_phosphor::regular::{
        ARROW_SQUARE_OUT, CARET_DOWN, CARET_LEFT, CARET_RIGHT, CHECK, COPY, DESKTOP, DEVICE_MOBILE, DEVICES, GEAR_SIX,
        HEART, HOUSE, MAGNIFYING_GLASS, MICROPHONE_STAGE, MINUS, MUSIC_NOTES, PAUSE, PLAY, PLUS, PUSH_PIN, QUEUE,
        REPEAT, REPEAT_ONCE, SHUFFLE, SKIP_BACK, SKIP_FORWARD, SORT_ASCENDING, SPEAKER_HIGH, SPEAKER_LOW, SPEAKER_X,
        SQUARE, USER, WARNING_CIRCLE, X,
    };
}

/// Symbolschrift: Umriss oder gefüllt.
pub fn icon_font(fill: bool) -> &'static [u8] {
    if fill { egui_phosphor::Variant::Fill.font_bytes() } else { egui_phosphor::Variant::Regular.font_bytes() }
}

/// Liefert Texturen. Ist ein Bild noch nicht da, fordert die Quelle es an und gibt `None`.
pub trait CoverSource {
    fn get(&mut self, url: &str, px: u16) -> Option<(TextureId, Vec2)>;
    /// Weißes Spotify-Logo, falls die Datei vorhanden ist.
    fn spotify_logo(&mut self) -> Option<(TextureId, Vec2)>;
}

/// Zustand, der nur die Oberfläche angeht.
#[derive(Default)]
pub struct View {
    pub scrub: Option<f32>,
    /// Esc beim Ziehen: Rest der Bewegung ignorieren.
    scrub_dropped: bool,
    menu_was_open: bool,
    /// Seite eben gewechselt: Der zweite Klick eines Doppelklicks gehört noch zur alten.
    fresh_page: bool,
    page_since: Option<(lite_core::Route, f64)>,
    pub bar_hover: f32,
    page: turn::Turn<(lite_core::Route, bool)>,
    side: turn::Turn<lite_core::Side>,
    /// Deckkraft der ganzen Oberfläche beim Wechsel in die Ruheansicht, sonst 1
    pub opacity: f32,
    /// Das Cover ist unterwegs und steht nicht im Player.
    pub cover_away: bool,
    /// Die Sprachauswahl nennt jede Sprache in ihrer Schrift.
    pub wide_fonts: bool,
    menu_picks_playlist: bool,
    selection: Selection,
    lib_filter: String,
    lib_kind: Option<Kind>,
    dialog: Option<Dialog>,
    focus_search: bool,
    lyrics: now::LyricsView,
    color_role: usize,
    client_id: String,
    /// Gespeicherte Client ID schon einmal ins Feld gesetzt?
    client_id_shown: bool,
    soloist_key: String,
    /// Titel, die gerade gezogen werden.
    dragging: usize,
}
#[derive(Default)]
struct Selection {
    list: Option<Id>,
    rows: BTreeSet<usize>,
    anchor: usize,
}
struct Dialog {
    kind: DialogKind,
    text: String,
    fresh: bool,
}
#[derive(Clone, PartialEq)]
enum DialogKind {
    /// Diese Titel kommen gleich hinein.
    NewPlaylist(Vec<Uri>),
    RenamePlaylist(lite_core::Id),
    DeletePlaylist(lite_core::Id),
    SaveCombo,
    RenameCombo(usize),
}

pub struct Cx<'a> {
    pub store: &'a Store,
    pub view: &'a mut View,
    pub covers: &'a mut dyn CoverSource,
    pub out: &'a mut Vec<Action>,
    pub accent: Color32,
}
impl Cx<'_> {
    fn act(&mut self, a: Action) {
        self.out.push(a);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub window: Rect,
    /// Leer (`Rect::NOTHING`) in der Einrichtung
    pub library: Rect,
    pub content: Rect,
    pub side: Rect,
    pub player: Rect,
    pub cover: Rect,
    pub narrow_library: bool,
    /// 0..1: Wie weit ist die rechte Scheibe offen?
    side_t: f32,
    /// Sie ist offen oder geht gerade auf, nicht zu.
    side_open: bool,
}

/// Lage der Scheiben. Die rechte gleitet beim Öffnen herein.
pub fn layout(ctx: &Context, window: Rect, store: &Store) -> Layout {
    let g = style::GAP;
    let top = window.top() + style::TITLEBAR_H;
    let none = Rect::NOTHING;
    if store.setup.is_some() {
        let content = Rect::from_min_max(pos2(window.left() + g, top), window.max - Vec2::splat(g));
        return Layout {
            window,
            library: none,
            content,
            side: none,
            player: none,
            cover: none,
            narrow_library: false,
            side_t: 0.0,
            side_open: false,
        };
    }
    let player =
        Rect::from_min_max(pos2(window.left() + g, window.bottom() - g - style::PLAYER_H), window.max - Vec2::splat(g));
    let bottom = player.top() - style::GAP_PLAYER;
    let narrow = window.width() < style::BP_LIBRARY;
    let lw = if narrow { style::LIBRARY_W_SMALL } else { style::LIBRARY_W };
    let library = Rect::from_min_max(pos2(window.left() + g, top), pos2(window.left() + g + lw, bottom));
    let left = library.right() + g;
    let right = window.right() - g;
    let open = !store.lyrics_big && (window.width() >= style::BP_NOW || store.side_open);
    let secs = if store.animate { style::T_PANE } else { 0.0 };
    let t = ctx.animate_bool_with_time_and_easing(Id::unique("side-open"), open, secs, egui::emath::easing::cubic_out);
    let (content, side) = if t > 0.001 {
        // Erst wird Platz gemacht, dabei gleitet die Scheibe die letzten 24 Punkte ein.
        let x = right - style::NOW_W + (1.0 - t) * style::PANE_SLIDE;
        let split = right - (style::NOW_W + g) * t;
        (
            Rect::from_min_max(pos2(left, top), pos2(split, bottom)),
            Rect::from_min_max(pos2(x.max(split + g), top), pos2(right, bottom)),
        )
    } else {
        (Rect::from_min_max(pos2(left, top), pos2(right, bottom)), none)
    };
    let cover = Rect::from_min_size(player.min + vec2(style::S16, style::S16), Vec2::splat(52.0));
    Layout { window, library, content, side, player, cover, narrow_library: narrow, side_t: t, side_open: open }
}

/// Position im Titel 0..1, beim Ziehen die Vorschau.
pub fn bar_position(store: &Store, view: &View) -> f32 {
    view.scrub.unwrap_or_else(|| {
        let d = store.playback.track.as_ref().map_or(0, |t| t.duration_ms);
        if d == 0 { 0.0 } else { (store.playback.position_ms(store.now_ms) as f64 / f64::from(d)) as f32 }
    })
}

pub fn show(ui: &mut Ui, l: &Layout, cx: &mut Cx<'_>) {
    ui.multiply_opacity(cx.view.opacity);
    widgets::apply_style(ui.ctx(), &cx.store.palette);
    let now = cx.store.palette;
    ui.data_mut(|d| d.insert_temp(Id::unique("palette-now"), now));
    let t = ui.input(|i| i.time);
    if cx.view.page_since.as_ref().is_none_or(|p| p.0 != cx.store.route) {
        cx.view.page_since = Some((cx.store.route.clone(), t));
    }
    cx.view.fresh_page = cx.view.page_since.as_ref().is_some_and(|p| t - p.1 < 0.5);
    frame::titlebar(ui, l, cx);
    if cx.store.setup.is_some() {
        setup::show(ui, l.content, cx);
    } else {
        library::show(ui, l.library, l.narrow_library, cx);
        pages(ui, l, cx);
        player::show(ui, l, cx);
    }
    colors::show(ui, l, cx);
    frame::notices(ui, l, cx);
    frame::dialog(ui, l, cx);
    frame::drag_label(ui, cx);
    frame::keys(ui, cx);
    frame::resize_edges(ui, l, cx);
}

/// Inhalt und rechte Scheibe. Beim Blättern geht erst die alte Seite, dann kommt die neue.
fn pages(ui: &mut Ui, l: &Layout, cx: &mut Cx<'_>) {
    let store = cx.store;
    let dt = if store.animate { ui.input(|i| i.stable_dt).min(0.05) } else { f32::INFINITY };
    let slide = style::PAGE_SLIDE;
    let want = (store.route.clone(), store.lyrics_big);
    let back = if store.went_back { -1.0 } else { 1.0 };
    // Die großen Lyrics kommen von unten und gehen dorthin zurück, Seiten kommen von der Seite.
    let from = |old: &(lite_core::Route, bool)| match (old.1, want.1) {
        (false, true) => vec2(0.0, slide),
        (true, false) => vec2(0.0, -slide),
        _ => vec2(slide * back, 0.0),
    };
    let mut page = std::mem::take(&mut cx.view.page);
    page.step(&want, from, dt);
    page.show(ui, Id::unique("page-turn"), l.content, 1.0, |ui, r, (route, lyrics)| {
        if *lyrics { now::lyrics_big(ui, r, cx) } else { content(ui, r, route.clone(), cx) }
    });
    cx.view.page = page;

    let mut side = std::mem::take(&mut cx.view.side);
    if !l.side.is_positive() {
        side = turn::Turn::default();
    } else {
        // Geht die Scheibe zu, bleibt ihr Inhalt bis zum Schluss stehen.
        if l.side_open || side.is_new() {
            side.step(&store.side, |old| vec2(if store.side as u8 >= *old as u8 { slide } else { -slide }, 0.0), dt);
        }
        side.show(ui, Id::unique("side"), l.side, l.side_t, |ui, r, s| side::show(ui, r, *s, cx));
    }
    cx.view.side = side;
}

fn content(ui: &mut Ui, r: Rect, route: lite_core::Route, cx: &mut Cx<'_>) {
    use lite_core::Route;
    match route {
        Route::Home => home::home(ui, r, cx),
        Route::Search => search::show(ui, r, cx),
        Route::Tracks(c) => tracks::page(ui, r, c, cx),
        Route::Artist(id) => home::artist(ui, r, id, cx),
    }
}

/// Fläche mit fertigen Kacheln: Spaltenzahl und Position der n-ten Kachel.
struct Grid {
    left: f32,
    cols: usize,
    tile: f32,
    step: Vec2,
}
impl Grid {
    fn new(left: f32, width: f32, min_tile: f32) -> Self {
        let gap = style::S16;
        let cols = (((width + gap) / (min_tile + gap)).floor() as usize).max(1);
        let tile = ((width + gap) / cols as f32 - gap).floor();
        Self { left, cols, tile, step: vec2(tile + gap, tile + 56.0) }
    }
    fn height(&self, n: usize) -> f32 {
        n.div_ceil(self.cols) as f32 * self.step.y
    }
    fn rect(&self, top: f32, i: usize) -> Rect {
        let at = pos2(self.left + (i % self.cols) as f32 * self.step.x, top + (i / self.cols) as f32 * self.step.y);
        Rect::from_min_size(at, vec2(self.tile, self.tile + 48.0))
    }
}

/// Kacheln für Alben, Künstler und Playlists.
fn tiles(ui: &mut Ui, id: Id, a: widgets::Area, top: f32, g: &Grid, items: &[lite_core::Item], cx: &mut Cx<'_>) {
    for (i, it) in items.iter().enumerate() {
        let r = g.rect(top, i);
        if r.bottom() < a.view.top() || r.top() > a.view.bottom() {
            continue;
        }
        let id = id.with(i);
        widgets::scoped(ui, id, r, |ui| {
            let resp = ui.interact(r, id.with("tile"), egui::Sense::click());
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}, {}", it.name, it.sub))
            });
            widgets::state_fill(ui, &resp, r.expand(6.0), 8.0, false);
            widgets::focus_ring(ui, &resp, r.expand(6.0), 8.0, cx.accent);
            let c = Rect::from_min_size(r.min, Vec2::splat(g.tile));
            widgets::cover(ui, c, &it.covers, cx);
            let y = c.bottom() + 8.0;
            widgets::text_tip(ui, id.with("n"), pos2(r.left(), y), &it.name, style::BODY, 1.0, g.tile);
            widgets::text(ui.painter(), pos2(r.left(), y + 20.0), &it.sub, style::SMALL, style::TEXT_DIM, g.tile);
            if resp.clicked() {
                cx.act(Action::Go(library::route_of(it.uri)));
            }
            library::item_menu(&resp, it, cx);
        });
    }
}

fn header_text(ui: &Ui, at: Pos2, s: &str) {
    widgets::text(ui.painter(), at, s, style::SECTION, 1.0, 600.0);
}

/// Links und Öffnen in Spotify am Ende fast jedes Menüs.
fn menu_links(ui: &mut Ui, uri: Uri, cx: &mut Cx<'_>) {
    use lite_core::text;
    if widgets::menu_item(ui, text::t().copy_link, true, cx) {
        cx.act(Action::CopyLink(uri));
        ui.close();
    }
    if widgets::menu_item(ui, text::t().open_in_spotify, true, cx) {
        cx.act(Action::OpenInSpotify(uri));
        ui.close();
    }
}
