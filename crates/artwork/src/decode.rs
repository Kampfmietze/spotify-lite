//! Dekodieren und Verkleinern. `image` 0.25 kann JPEG nicht schon verkleinert dekodieren,
//! deshalb begrenzt der Lader, wie viele volle Bilder gleichzeitig im RAM liegen.
use image::{ImageReader, Limits, RgbImage, imageops};
use std::io::Cursor;

/// Ein Cover hat höchstens 640 bis 1000 Pixel. Die Grenze schützt vor kaputten Kopfdaten.
const MAX_SIDE: u32 = 4096;
const MAX_ALLOC: u64 = 64 << 20;

pub fn raw(bytes: &[u8]) -> Option<RgbImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_ALLOC);
    reader.limits(limits);
    // Bei RGB ohne Kopie.
    Some(reader.decode().ok()?.into_rgb8()).filter(|i| i.width() > 0 && i.height() > 0)
}

/// Längere Kante wird `px`. Nie vergrößert, nie beschnitten.
pub fn shrink(raw: &RgbImage, px: u16) -> ([usize; 2], Vec<u8>) {
    let (w, h) = raw.dimensions();
    let long = w.max(h);
    let rgba = |i: &RgbImage| i.pixels().flat_map(|p| [p[0], p[1], p[2], 255]).collect::<Vec<u8>>();
    if long <= u32::from(px) {
        return ([w as usize, h as usize], rgba(raw));
    }
    let side = |v: u32| ((f64::from(v) * f64::from(px) / f64::from(long)).round() as u32).max(1);
    let small = imageops::resize(raw, side(w), side(h), imageops::FilterType::Lanczos3);
    ([small.width() as usize, small.height() as usize], rgba(&small))
}
