//! Daten, die alle Crates teilen. Texte liegen als `Box<str>` (zwei statt drei Worte, kein Reservespeicher).
use crate::ids::{Id, Uri};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, PartialEq, Debug)]
pub struct Cover {
    /// Kantenlänge in Pixeln, 0 = unbekannt.
    pub px: u16,
    /// `https://…` oder im Demo-Modus `demo:<nummer>`.
    pub url: Box<str>,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Covers(pub Box<[Cover]>);
impl Covers {
    /// Kleinstes Bild, das mindestens `px` breit ist, sonst das größte.
    pub fn best(&self, px: u32) -> Option<&str> {
        let fits = self.0.iter().filter(|c| u32::from(c.px) >= px).min_by_key(|c| c.px);
        fits.or_else(|| self.0.iter().max_by_key(|c| c.px)).map(|c| &*c.url)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct ArtistRef {
    pub id: Id,
    pub name: Box<str>,
}
#[derive(Clone, PartialEq, Debug)]
pub struct AlbumRef {
    pub id: Id,
    pub name: Box<str>,
    pub covers: Covers,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Track {
    pub id: Id,
    pub name: Box<str>,
    pub artists: Box<[ArtistRef]>,
    /// Alben werden zwischen Titeln geteilt.
    pub album: Arc<AlbumRef>,
    pub duration_ms: u32,
    pub explicit: bool,
    pub playable: bool,
}
impl Track {
    pub fn uri(&self) -> Uri {
        Uri::new(crate::Kind::Track, self.id)
    }
    pub fn artist_line(&self) -> String {
        self.artists.iter().map(|a| &*a.name).collect::<Vec<_>>().join(", ")
    }
}

/// Eintrag für Bibliothek, Startseite und Suche: Playlist, Album oder Künstler.
#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    pub uri: Uri,
    pub name: Box<str>,
    /// Zweite Zeile: Besitzer oder Künstler. Leer bei Künstlern.
    pub sub: Box<str>,
    pub covers: Covers,
    /// Nur bei Playlists: Darf ich sie bearbeiten?
    pub editable: bool,
    /// Nur bei Playlists: Stand für den Zwischenspeicher.
    pub snapshot: Option<Box<str>>,
}

/// Was gerade gespielt wird: Album, Playlist, Künstler oder Lieblingssongs.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Context {
    Uri(Uri),
    Liked,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Me {
    pub id: Box<str>,
    pub name: Box<str>,
    /// `None`, wenn Spotify die Angabe nicht liefert.
    pub premium: Option<bool>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Device {
    pub id: Box<str>,
    pub name: Box<str>,
    /// Typ laut Spotify, klein geschrieben: `computer`, `smartphone`, `speaker`, …
    pub kind: Box<str>,
    pub active: bool,
    pub volume: Option<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Repeat {
    #[default]
    Off,
    Context,
    Track,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PlayStatus {
    #[default]
    Idle,
    Playing,
    Paused,
    Buffering,
}

/// Positionsanker von Soloist. Dazwischen rechnen wir selbst.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Anchor {
    pub position_ms: u64,
    /// Unix-Zeit in Millisekunden
    pub timestamp_ms: u64,
    pub speed: f32,
}
impl Anchor {
    pub fn at(&self, now_ms: u64, duration_ms: u32) -> u64 {
        let gone = now_ms.saturating_sub(self.timestamp_ms) as f64 * f64::from(self.speed);
        (self.position_ms + gone.max(0.0) as u64).min(u64::from(duration_ms))
    }
}
pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Playback {
    pub status: PlayStatus,
    pub track: Option<Arc<Track>>,
    pub context: Option<Context>,
    pub context_name: Box<str>,
    pub anchor: Anchor,
    /// 0..=100
    pub volume: u8,
    pub shuffle: bool,
    pub repeat: Repeat,
    /// Spielt Soloist selbst oder ein anderes Gerät?
    pub here: bool,
}
impl Playback {
    /// Läuft oder soll laufen: Auch beim Puffern hält „Pause“ an.
    pub fn on(&self) -> bool {
        matches!(self.status, PlayStatus::Playing | PlayStatus::Buffering)
    }
    pub fn playing(&self) -> bool {
        self.status == PlayStatus::Playing
    }
    pub fn position_ms(&self, now: u64) -> u64 {
        self.track.as_ref().map_or(0, |t| self.anchor.at(now, t.duration_ms))
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct LyricLine {
    pub at_ms: u32,
    pub text: Box<str>,
}
#[derive(Clone, PartialEq, Debug)]
pub enum Lyrics {
    /// Nach Zeit sortiert.
    Synced(Vec<LyricLine>),
    Plain(Box<str>),
    Instrumental,
    /// LRCLIB hat nichts.
    Missing,
}

/// Seitenkopf plus Titel. Titel kommen seitenweise, deshalb kann `tracks` kürzer sein als `total`.
#[derive(Clone, PartialEq, Debug)]
pub struct TrackPage {
    pub name: Box<str>,
    /// Besitzer oder Künstler
    pub by: Box<str>,
    pub by_artist: Option<Id>,
    /// Jahr bei Alben
    pub year: Option<u16>,
    pub covers: Covers,
    pub editable: bool,
    pub tracks: Vec<Arc<Track>>,
    pub total: u32,
}
#[derive(Clone, PartialEq, Debug)]
pub struct ArtistPage {
    pub name: Box<str>,
    pub covers: Covers,
    pub albums: Vec<Item>,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Library {
    pub playlists: Vec<Item>,
    pub albums: Vec<Item>,
    pub artists: Vec<Item>,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Home {
    pub recent: Vec<Arc<Track>>,
    pub top_artists: Vec<Item>,
    pub top_tracks: Vec<Arc<Track>>,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct SearchResults {
    pub tracks: Vec<Arc<Track>>,
    pub artists: Vec<Item>,
    pub albums: Vec<Item>,
    pub playlists: Vec<Item>,
    /// Ob es für die Art noch mehr gibt.
    pub more: bool,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Load<T> {
    #[default]
    Idle,
    Loading,
    Ready(T),
    Failed(Fault),
}
impl<T> Load<T> {
    pub fn ready(&self) -> Option<&T> {
        if let Self::Ready(t) = self { Some(t) } else { None }
    }
}

/// Fehler, wie ihn die Oberfläche braucht. Den Text dazu liefert `text::fault`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Fault {
    Offline,
    /// 429, wieder versuchen nach so vielen Sekunden
    Throttled(u32),
    /// Spotify antwortet mit 5xx oder gar nicht
    Server,
    /// Anmeldung abgelaufen oder widerrufen
    SignedOut,
    NeedsPremium,
    /// 403/404 auf Playlists, die Spotify selbst erstellt
    NotAvailable,
    NoDevice,
    SoloistMissing,
    /// Exit-Code 10
    SoloistExpired,
    SoloistNotPaired,
    SoloistCrashed,
    LyricsOffline,
    Other(Box<str>),
}
