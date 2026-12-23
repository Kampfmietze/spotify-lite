//! Cover als GPU-Texturen, auf 24 MB begrenzt. Verdrängte Texturen gibt egui beim Drop frei.
use crate::demo;
use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions, Vec2};
use saite_artwork::{Artwork, Lru};
use saite_core::Palette;
use saite_ui::CoverSource;
use std::{collections::HashMap, sync::Arc};

const BUDGET: usize = 24 * 1024 * 1024;

pub struct Textures {
    ctx: Context,
    lru: Lru<TextureHandle>,
    art: Option<Artwork>,
    logo: Option<TextureHandle>,
    /// Palette je Cover, wird nur für laufende Titel gefüllt.
    palettes: HashMap<Arc<str>, Palette>,
}
/// Wenige feste Größen, sonst lädt jede Fensterbreite neue Bilder.
fn bucket(px: u16) -> u16 {
    let step = if px <= 128 { 16 } else { 64 };
    px.div_ceil(step).saturating_mul(step).min(640)
}
impl Textures {
    pub fn new(ctx: Context, art: Option<Artwork>) -> Self {
        let logo = load_logo(&ctx);
        Self { ctx, lru: Lru::new(BUDGET), art, logo, palettes: HashMap::new() }
    }
    fn upload(&mut self, url: Arc<str>, px: u16, size: [usize; 2], rgba: &[u8]) {
        let img = ColorImage::from_rgba_unmultiplied(size, rgba);
        let tex = self.ctx.load_texture("cover", img, TextureOptions::LINEAR);
        drop(self.lru.insert((url, px), tex, size[0] * size[1] * 4));
    }
    /// Fertige Bilder hochladen. `true`, wenn etwas Neues da ist.
    pub fn poll(&mut self) -> bool {
        let done = self.art.as_ref().map(Artwork::poll).unwrap_or_default();
        let any = !done.is_empty();
        for d in done {
            if let Some(p) = d.palette {
                if self.palettes.len() > 32 {
                    self.palettes.clear();
                }
                self.palettes.insert(d.url.clone(), p);
            }
            self.upload(d.url, d.px, d.size, &d.rgba);
        }
        any
    }
    /// Farben eines Covers; fordert es bei Bedarf an.
    pub fn palette(&mut self, url: &str) -> Option<Palette> {
        if let Some(p) = self.palettes.get(url) {
            return Some(*p);
        }
        if let Some(n) = demo_number(url) {
            let p = saite_artwork::palette(&demo::cover_rgb(n, 64), 64, 64);
            self.palettes.insert(url.into(), p);
            return Some(p);
        }
        if let Some(a) = &self.art {
            a.request(url, 64, true);
        }
        None
    }
    pub fn bytes(&self) -> usize {
        self.lru.bytes()
    }
}
fn demo_number(url: &str) -> Option<usize> {
    url.strip_prefix("demo:")?.parse().ok()
}
impl CoverSource for Textures {
    fn get(&mut self, url: &str, px: u16) -> Option<(TextureId, Vec2)> {
        let px = bucket(px);
        let key: Arc<str> = url.into();
        if let Some(t) = self.lru.get(&(key.clone(), px)) {
            return Some((t.id(), t.size_vec2()));
        }
        if let Some(n) = demo_number(url) {
            let side = usize::from(px);
            let rgba: Vec<u8> = demo::cover_rgb(n, side).chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect();
            self.upload(key.clone(), px, [side, side], &rgba);
            return self.lru.get(&(key, px)).map(|t| (t.id(), t.size_vec2()));
        }
        if let Some(a) = &self.art {
            a.request(url, px, false);
        }
        None
    }
    fn spotify_logo(&mut self) -> Option<(TextureId, Vec2)> {
        self.logo.as_ref().map(|t| (t.id(), t.size_vec2()))
    }
}
/// Spotifys weißes Logo liegt nicht bei. Wer es von Spotifys Gestaltungsseite lädt, legt es hier ab:
/// `%APPDATA%\Saite\spotify-logo.png`
fn load_logo(ctx: &Context) -> Option<TextureHandle> {
    let b = std::fs::read(saite_core::settings::roaming_dir().join("spotify-logo.png")).ok()?;
    let img = image::load_from_memory(&b).ok()?.thumbnail(320, 160).into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let img = ColorImage::from_rgba_unmultiplied(size, &img);
    Some(ctx.load_texture("spotify-logo", img, TextureOptions::LINEAR))
}
