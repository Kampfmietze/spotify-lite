//! Ruheansicht: großes Cover mit Titel und Künstler. Licht und Schatten zeichnet der Glas-Shader.
use crate::{
    CoverSource,
    widgets::{self, ink},
};
use egui::{Color32, Id, Painter, Rect, Shape, TextureId, Ui, Vec2, epaint::RectShape, pos2, vec2};
use lite_core::{Track, style};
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

/// Platz des Covers: vom Player (`e` = 0) in die Mitte (`e` = 1), dort um `lift` versetzt.
pub fn rect(window: Rect, player: Rect, e: f32, lift: f32) -> Rect {
    let side = (window.width().min(window.height()) * style::CALM_COVER).round();
    // Titel und Künstler darunter gehören optisch dazu, deshalb sitzt das Cover etwas höher.
    let c = window.center() - vec2(0.0, 26.0);
    let big = Rect::from_center_size(pos2(c.x.round(), c.y.round()), Vec2::splat(side));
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
}
pub fn show(ui: &mut Ui, f: &Frame<'_>, songs: &mut Songs, covers: &mut dyn CoverSource) {
    let ready = f.track.is_some_and(|t| big(ui, f.window, t, covers).is_some());
    songs.step(f.track, ready, f.dt);
    let p = ui.painter().clone();
    let mix = songs.mix * songs.mix * (3.0 - 2.0 * songs.mix);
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
    let center = f.window.center().x;
    let y = f.rect.bottom() + style::S24;
    widgets::faded(ui, Id::unique(("calm", t.id)), f.window, alpha, |ui| {
        for (s, kind, a, dy) in
            [(&*t.name, style::PANE_TITLE, 1.0, 0.0), (&*t.artist_line(), style::SMALL, style::TEXT_DIM, 26.0)]
        {
            let g = widgets::galley(ui.painter(), s, kind, ink(a), width);
            widgets::put(ui.painter(), pos2(center - g.size().x / 2.0, y + dy), g, ink(a));
        }
    });
}
