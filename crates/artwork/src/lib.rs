//! Cover: laden, in Anzeigegröße dekodieren, Farbpalette ableiten.
#![cfg_attr(test, allow(clippy::unwrap_used))]
mod decode;
mod disk;
mod loader;
mod lru;
mod palette;

pub use loader::{Artwork, Decoded};
pub use lru::Lru;
pub use palette::palette;

#[cfg(test)]
mod tests;
