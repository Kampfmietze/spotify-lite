//! Ruheansicht: großes Cover mit Titel und Künstler, daneben die Lyrics. Licht und Schatten zeichnet der Glas-Shader.
use crate::{
    CoverSource, now,
    widgets::{self, ink},
};
use egui::{Color32, Id, Painter, Rect, Shape, TextureId, Ui, Vec2, epaint::RectShape, pos2, vec2};
use lite_core::{Load, LyricLine, Lyrics, Store, Track, style};
use std::sync::Arc;

/// Länger wartet das neue Lied nicht auf sein Cover.
const PATIENCE: f32 = 3.0;

/// Laufender Titel und der davor, solange beide zu sehen sind.
#[derive(Default)]
pub struct Songs {
    now: Option<Arc<Track>>,
    before: Option<Arc<Track>>,
    /// 0..1, Überblenden
    mix: f32,
    waited: f32,
}
impl Songs {
    /// Außerhalb der Ruheansicht: ohne Überblenden mitgehen.
    pub fn follow(&mut self, t: Option<&Arc<Track>>) {
        *self = Self { now: t.cloned(), mix: 1.0, ..Self::default() };
    }
    fn step(&mut self, t: Option<&Arc<Track>>, ready: bool, dt: f32) {
        if let Some(t) = t
            && self.now.as_ref().is_none_or(|n| n.id != t.id)
        {
            // Mitten im Überblenden bleibt das Lied stehen, das gerade überwiegt.
            let old = if self.mix > 0.5 { self.now.take() } else { self.before.take().or(self.now.take()) };
            *self = Self { now: Some(t.clone()), before: old, ..Self::default() };
        }
        self.waited += dt;
        if ready || self.waited > PATIENCE {
            self.mix = (self.mix + dt / style::T_SONG_COLORS).min(1.0);
        }
        if self.mix >= 1.0 {
            self.before = None;
        }
    }
    pub fn changing(&self) -> bool {
        self.before.is_some()
    }
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Mitlaufende Lyrics neben dem Cover. Ohne Zeitstempel gibt es hier keine, denn scrollen kann man nicht.
#[derive(Default)]
pub struct Words {
    /// Eigene Kopie: Der alte Text blendet noch aus, wenn der Titel schon gewechselt hat.
    track: Option<lite_core::Id>,
    lines: Vec<LyricLine>,
    /// 0 = Cover in der Mitte, 1 = Cover links, Lyrics rechts
    side: f32,
    fade: f32,
    active: Option<usize>,
    y: f32,
    v: f32,
    placed: bool,
    moving: bool,
}
impl Words {
    /// `visible`: Die Ruheansicht ist zu sehen. Vorher steht alles sofort am richtigen Platz.
    pub fn step(&mut self, s: &Store, visible: bool, dt: f32) {
        let now = s.playback.track.as_ref().map(|t| t.id);
        let want = match &s.lyrics {
            Load::Ready(Lyrics::Synced(l)) if !l.is_empty() => Some(l),
            _ => None,
        };
        let fits = want.is_some() && self.track == now;
        let jump = !visible || !s.animate;
        let dt = if jump { f32::INFINITY } else { dt.clamp(0.0, 0.05) };
        let near = |v: f32, to: f32, span: f32| if v < to { (v + dt / span).min(to) } else { (v - dt / span).max(to) };
        self.placed &= !jump;
        let was = (self.side, self.fade);
        self.fade = near(self.fade, f32::from(u8::from(fits)), style::T_LYRIC_FADE);
        if !fits && self.fade <= 0.0 {
            (self.track, self.placed) = (want.and(now), false);
            self.lines = want.cloned().unwrap_or_default();
            if jump && want.is_some() {
                self.fade = 1.0;
            }
        }
        // Solange noch geladen wird, bleibt das Cover, wo es ist, sonst liefe es bei jedem Titel hin und her.
        if !matches!(s.lyrics, Load::Loading) || jump {
            self.side = near(self.side, f32::from(u8::from(want.is_some())), style::T_CALM_LYRICS);
        }
        if self.track.is_some() && self.track == now {
            self.active = now::active(&self.lines, s.playback.position_ms(s.now_ms));
        }
        self.moving = was != (self.side, self.fade);
    }
    fn aside(&self) -> f32 {
        smooth(self.side)
    }
    /// Bewegt sich gerade etwas? Dann lohnen sich mehr Bilder.
    pub fn moving(&self) -> bool {
        self.moving || self.v.abs() > 2.0
    }
    /// Helligkeit des Lichts rechts vom Cover: Unter Text ist es schwächer.
    pub fn dim(&self) -> f32 {
        1.0 - (1.0 - style::CALM_GLOW_TEXT) * self.aside()
    }
}

/// Endlage des Covers und Platz der Lyrics daneben.
fn places(window: Rect, aside: f32) -> (Rect, Rect) {
    // Titel und Künstler darunter gehören optisch dazu, deshalb sitzt das Cover etwas höher.
    let c = window.center() - vec2(0.0, 26.0);
    let alone = (window.width().min(window.height()) * style::CALM_COVER).round();
    let beside = alone.min((window.width() * 0.42).round());
    let gap = style::CALM_MARGIN;
    let column = (window.width() - 3.0 * gap - beside).min(style::CALM_COLUMN_MAX).floor();
    let left = (window.center().x - (beside + gap + column) / 2.0).round();
    let side = alone + (beside - alone) * aside;
    let x = c.x.round() + (left + beside / 2.0 - c.x.round()) * aside;
    let cover = Rect::from_center_size(pos2(x, c.y.round()), Vec2::splat(side));
    // So hoch wie Cover, Titel und Künstler zusammen
    let top = c.y.round() - beside / 2.0;
    let text = Rect::from_min_size(pos2(left + beside + gap, top), vec2(column, beside + 72.0));
    (cover, text)
}
/// Platz des Covers: vom Player (`e` = 0) in seine Endlage (`e` = 1), dort um `lift` versetzt.
pub fn rect(window: Rect, player: Rect, e: f32, lift: f32, words: &Words) -> Rect {
    let big = places(window, words.aside()).0;
    let r = Rect::from_min_max(player.min.lerp(big.min, e), player.max.lerp(big.max, e));
    r.translate(vec2(0.0, lift * e))
}

/// Fordert das große Bild an, bevor es gebraucht wird.
pub fn preload(ui: &Ui, window: Rect, t: &Track, covers: &mut dyn CoverSource) {
    let _ = big(ui, window, t, covers);
}
fn big(ui: &Ui, window: Rect, t: &Track, covers: &mut dyn CoverSource) -> Option<(TextureId, Vec2)> {
    let side = window.width().min(window.height()) * style::CALM_COVER;
    let px = (side * ui.pixels_per_point()).round() as u16;
    t.album.covers.best(u32::from(px)).and_then(|u| covers.get(u, px))
}

pub struct Frame<'a> {
    pub window: Rect,
    /// Wo das Cover im Player liegt
    pub player: Rect,
    pub rect: Rect,
    pub e: f32,
    pub track: Option<&'a Arc<Track>>,
    pub dt: f32,
    pub animate: bool,
}
pub fn show(ui: &mut Ui, f: &Frame<'_>, songs: &mut Songs, words: &mut Words, covers: &mut dyn CoverSource) {
    let ready = f.track.is_some_and(|t| big(ui, f.window, t, covers).is_some());
    songs.step(f.track, ready, f.dt);
    let p = ui.painter().clone();
    let mix = smooth(songs.mix);
    // Das alte Cover bleibt deckend darunter, sonst schiene beim Überblenden das Licht durch.
    for (t, alpha) in [(&songs.before, 1.0), (&songs.now, if songs.before.is_some() { mix } else { 1.0 })] {
        let Some(t) = t else { continue };
        let large = big(ui, f.window, t, covers);
        // Unterwegs trägt erst das kleine Bild aus dem Player, sonst flimmert das große beim Verkleinern.
        let near = ((f.e - 0.15) / 0.3).clamp(0.0, 1.0);
        if near < 1.0 || large.is_none() {
            let px = (f.player.width() * ui.pixels_per_point()).round() as u16;
            match t.album.covers.best(u32::from(px)).and_then(|u| covers.get(u, px)) {
                Some(img) => image(&p, f.rect, img, alpha),
                None if large.is_none() => placeholder(&p, f.rect, alpha),
                None => {}
            }
        }
        if let Some(img) = large
            && near > 0.0
        {
            image(&p, f.rect, img, alpha * near);
        }
    }
    let shown = ((f.e - 0.6) / 0.4).clamp(0.0, 1.0);
    if shown > 0.0 {
        for (t, a) in [(&songs.before, 1.0 - mix), (&songs.now, if songs.before.is_some() { mix } else { 1.0 })] {
            if let Some(t) = t {
                caption(ui, f, t, a * shown);
            }
        }
        lyrics(ui, f, words, shown);
    }
}
fn image(p: &Painter, r: Rect, (tex, size): (TextureId, Vec2), alpha: f32) {
    let k = (r.width() / size.x).min(r.height() / size.y);
    let r = Rect::from_center_size(r.center(), size * k);
    let radius = if r.width() >= 100.0 { style::COVER_RADIUS_BIG } else { style::COVER_RADIUS };
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    // Ohne Runden auf Pixel, sonst ruckt das Schweben.
    p.add(Shape::Rect(
        RectShape::filled(r, radius, Color32::WHITE.gamma_multiply(alpha))
            .with_texture(tex, uv)
            .with_round_to_pixels(false),
    ));
}
fn placeholder(p: &Painter, r: Rect, alpha: f32) {
    p.rect_filled(r, style::COVER_RADIUS_BIG, Color32::from_gray(38).gamma_multiply(alpha));
    let c = ink(style::TEXT_DISABLED * alpha);
    widgets::glyph(p, r.center(), crate::icon::MUSIC_NOTES, (r.width() * 0.36).min(48.0), false, c);
}
fn caption(ui: &mut Ui, f: &Frame<'_>, t: &Track, alpha: f32) {
    let width = f.rect.width();
    let center = f.rect.center().x;
    let y = f.rect.bottom() + style::S24;
    let ppp = ui.pixels_per_point();
    widgets::faded(ui, Id::unique(("calm", t.id)), f.window, alpha, |ui| {
        for (s, kind, a, dy) in
            [(&*t.name, style::PANE_TITLE, 1.0, 0.0), (&*t.artist_line(), style::SMALL, style::TEXT_DIM, 26.0)]
        {
            let g = widgets::galley(ui.painter(), s, kind, ink(a), width);
            // Senkrecht schwebt der Text stufenlos mit dem Cover, waagerecht steht er scharf auf ganzen Pixeln.
            let x = ((center - g.size().x / 2.0) * ppp).round() / ppp;
            widgets::put(ui.painter(), pos2(x, y + dy), widgets::gliding(g, ppp), ink(a));
        }
    });
}
/// Die Spalte schwebt nicht mit: Was man liest, steht still.
fn lyrics(ui: &mut Ui, f: &Frame<'_>, w: &mut Words, shown: f32) {
    let alpha = shown * w.fade * ((w.side - 0.5) / 0.5).clamp(0.0, 1.0);
    if w.lines.is_empty() || alpha <= 0.0 {
        return;
    }
    let area = places(f.window, 1.0).1;
    let (ty, gap) = if area.width() >= 480.0 { (style::LYRICS_BIG, 16.0) } else { (style::LYRICS_SMALL, 12.0) };
    let mut total = 0.0;
    let rows: Vec<_> = w
        .lines
        .iter()
        .map(|l| {
            let s = if l.text.is_empty() { "…" } else { &*l.text };
            let g = ui.painter().layout_job(widgets::job(s, ty, ink(1.0), area.width(), usize::MAX));
            let top = total;
            total += g.size().y + gap;
            (top, g)
        })
        .collect();
    let anchor = area.height() * 0.42;
    let goal = w.active.map_or(-anchor, |i| rows[i].0 + rows[i].1.size().y / 2.0 - anchor).round();
    if !w.placed || !f.animate || (goal - w.y).abs() < 0.3 && w.v.abs() < 2.0 {
        (w.y, w.v, w.placed) = (goal, 0.0, true);
    } else {
        now::spring(&mut w.y, &mut w.v, goal, f.dt.clamp(0.0, 0.05));
    }
    let ppp = ui.pixels_per_point();
    let secs = if f.animate { style::T_LYRIC_FADE } else { 0.0 };
    widgets::faded(ui, Id::unique("calm-lyrics"), area, alpha, |ui| {
        for (i, (top, g)) in rows.into_iter().enumerate() {
            let mut at = pos2(area.left(), area.top() + top - w.y);
            at.x = (at.x * ppp).round() / ppp;
            if w.v == 0.0 {
                at.y = (at.y * ppp).round() / ppp;
            }
            let r = Rect::from_min_size(at, g.size());
            // Zeile für Zeile leiser zum Rand hin, ohne harte Kante
            let edge = (r.top() - area.top()).min(area.bottom() - r.bottom()) / (style::FADE * 1.5) + 0.5;
            let on = ui.ctx().animate_bool_with_time(Id::unique(("calm-line", w.track, i)), w.active == Some(i), secs);
            if edge > 0.0 {
                let a = style::TEXT_LYRIC_IDLE + (1.0 - style::TEXT_LYRIC_IDLE) * on;
                widgets::put_faded(ui.painter(), r.min, widgets::gliding(g, ppp), a * edge.min(1.0));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use lite_core::Settings;

    #[test]
    fn cover_und_lyrics_passen_in_jedes_fenster_nebeneinander() {
        for (w, h) in [(940.0, 600.0), (1280.0, 800.0), (1920.0, 1080.0), (960.0, 1080.0), (3440.0, 1400.0)] {
            let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h));
            let (cover, text) = places(window, 1.0);
            assert!(window.shrink(24.0).contains_rect(cover) && window.contains_rect(text), "{w} × {h}");
            assert!(text.left() >= cover.right() + 32.0 && text.width() >= 280.0, "{w} × {h}");
            let (alone, _) = places(window, 0.0);
            assert!((alone.center().x - window.center().x).abs() < 1.0);
        }
    }
    fn store(track: &Arc<Track>, lyrics: Load<Lyrics>) -> Store {
        let mut s = Store::new(Settings::default());
        s.playback.track = Some(track.clone());
        s.lyrics = lyrics;
        s
    }
    fn track(n: u8) -> Arc<Track> {
        let id = lite_core::Id::parse(&format!("{n:022}")).unwrap_or_else(|| panic!("Id"));
        let album = lite_core::AlbumRef { id, name: "".into(), covers: lite_core::Covers(Box::new([])) };
        Arc::new(Track {
            id,
            name: "".into(),
            artists: Box::new([]),
            album: Arc::new(album),
            duration_ms: 200_000,
            explicit: false,
            playable: true,
        })
    }
    #[test]
    fn platz_der_lyrics_wechselt_nur_wenn_er_muss() {
        let line = |s: &str| Lyrics::Synced(vec![LyricLine { at_ms: 0, text: s.into() }]);
        let (a, b) = (track(1), track(2));
        let mut w = Words::default();
        w.step(&store(&a, Load::Ready(line("a"))), false, 0.016);
        w.step(&store(&a, Load::Ready(line("a"))), false, 0.016);
        assert_eq!((w.side, w.fade), (1.0, 1.0), "steht schon richtig, bevor die Ansicht kommt");
        let run =
            |w: &mut Words, s: &Store, secs: f32| (0..(secs * 60.0) as u32).for_each(|_| w.step(s, true, 1.0 / 60.0));
        run(&mut w, &store(&b, Load::Loading), 2.0);
        assert_eq!((w.side, w.fade), (1.0, 0.0), "beim Laden bleibt das Cover, wo es ist");
        run(&mut w, &store(&b, Load::Ready(line("b"))), 1.0);
        assert_eq!((w.side, w.fade, &*w.lines[0].text), (1.0, 1.0, "b"));
        run(&mut w, &store(&a, Load::Ready(Lyrics::Missing)), 1.0);
        assert_eq!((w.side, w.fade, w.lines.len()), (0.0, 0.0, 0), "ohne Text zurück in die Mitte");
        assert!(!w.moving());
    }
}
