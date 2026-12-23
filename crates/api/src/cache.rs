//! Plattenspeicher unter `<cache_dir>/api`: kleine JSON-Dateien, je Seite eine. Hier steht nie ein Token.
use crate::wire::Albums;
use saite_core::{
    AlbumRef, ArtistPage, ArtistRef, Cover, Covers, Home, Id, Item, Library, Me, Track, TrackPage, Uri, now_ms,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

/// Bei jeder Änderung an den Formaten unten erhöhen, dann gelten alte Dateien als fehlend.
const FORMAT: u8 = 1;
/// So lange liegt eine Datei höchstens, bevor sie beim Start weggeräumt wird.
const KEEP: Duration = Duration::from_secs(30 * 24 * 3600);

#[derive(Serialize, Deserialize)]
struct Envelope<T> {
    format: u8,
    saved_ms: u64,
    data: T,
}

#[derive(Clone)]
pub struct Cache {
    dir: Arc<Path>,
    counter: Arc<AtomicU32>,
}
impl Cache {
    pub fn new(cache_dir: &Path) -> Self {
        Self { dir: cache_dir.join("api").into(), counter: Arc::default() }
    }
    fn path(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{key}.json"))
    }
    /// Inhalt und Alter. Fehlt die Datei oder ist sie kaputt, `None`.
    pub async fn get<T: DeserializeOwned + Send + 'static>(&self, key: &str) -> Option<(T, Duration)> {
        let path = self.path(key);
        tokio::task::spawn_blocking(move || {
            let e: Envelope<T> = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
            (e.format == FORMAT).then(|| (e.data, Duration::from_millis(now_ms().saturating_sub(e.saved_ms))))
        })
        .await
        .ok()
        .flatten()
    }
    /// Ein Fehler beim Schreiben kostet nur die Zeitersparnis und bleibt deshalb still.
    /// `wanted` läuft direkt vor dem Ablegen: So landet nach dem Abmelden nichts mehr auf der Platte.
    pub async fn put<T: Serialize + Send + 'static>(
        &self,
        key: &str,
        data: T,
        wanted: impl Fn() -> bool + Send + 'static,
    ) {
        let path = self.path(key);
        let tmp = path.with_extension(format!("{}.tmp", self.counter.fetch_add(1, Ordering::Relaxed)));
        let _ = tokio::task::spawn_blocking(move || -> io::Result<()> {
            let bytes = serde_json::to_vec(&Envelope { format: FORMAT, saved_ms: now_ms(), data })?;
            if !wanted() {
                return Ok(());
            }
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&tmp, bytes)?;
            fs::rename(&tmp, &path).inspect_err(|_| {
                let _ = fs::remove_file(&tmp);
            })
        })
        .await;
    }
    /// Entfernt eine Datei oder einen ganzen Ordner; ein leerer Schlüssel meint alles.
    pub async fn remove(&self, key: &str) {
        let (file, dir) = (self.path(key), self.dir.join(key));
        let _ = tokio::task::spawn_blocking(move || {
            let _ = fs::remove_file(file);
            let _ = fs::remove_dir_all(dir);
        })
        .await;
    }
    pub async fn tidy(&self) {
        let dir = self.dir.clone();
        let _ = tokio::task::spawn_blocking(move || tidy_dir(&dir)).await;
    }
}
fn tidy_dir(dir: &Path) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            tidy_dir(&path);
            // Gelingt nur bei leeren Ordnern, genau das ist gewollt.
            let _ = fs::remove_dir(&path);
        } else if meta.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > KEEP) {
            let _ = fs::remove_file(&path);
        }
    }
}

// Spiegelbilder der `core`-Typen, die selbst nicht serialisierbar sind. Kurze Namen halten die Dateien klein.

#[derive(Serialize, Deserialize)]
pub struct DiskMe {
    id: Box<str>,
    name: Box<str>,
    premium: Option<bool>,
}
impl From<&Me> for DiskMe {
    fn from(m: &Me) -> Self {
        Self { id: m.id.clone(), name: m.name.clone(), premium: m.premium }
    }
}
impl From<DiskMe> for Me {
    fn from(m: DiskMe) -> Self {
        Self { id: m.id, name: m.name, premium: m.premium }
    }
}

type DiskCovers = Vec<(u16, Box<str>)>;
fn to_covers(c: &Covers) -> DiskCovers {
    c.0.iter().map(|c| (c.px, c.url.clone())).collect()
}
fn from_covers(c: DiskCovers) -> Covers {
    Covers(c.into_iter().map(|(px, url)| Cover { px, url }).collect())
}

#[derive(Serialize, Deserialize)]
pub struct DiskItem {
    u: Box<str>,
    n: Box<str>,
    s: Box<str>,
    c: DiskCovers,
    e: bool,
    v: Option<Box<str>>,
}
fn to_items(items: &[Item]) -> Vec<DiskItem> {
    let one = |i: &Item| DiskItem {
        u: i.uri.to_string().into(),
        n: i.name.clone(),
        s: i.sub.clone(),
        c: to_covers(&i.covers),
        e: i.editable,
        v: i.snapshot.clone(),
    };
    items.iter().map(one).collect()
}
fn from_items(items: Vec<DiskItem>) -> Vec<Item> {
    let one = |i: DiskItem| {
        Some(Item {
            uri: Uri::parse(&i.u)?,
            name: i.n,
            sub: i.s,
            covers: from_covers(i.c),
            editable: i.e,
            snapshot: i.v,
        })
    };
    items.into_iter().filter_map(one).collect()
}

#[derive(Serialize, Deserialize)]
struct DiskTrack {
    i: Box<str>,
    n: Box<str>,
    a: Vec<(Box<str>, Box<str>)>,
    /// Stelle in `DiskTracks::albums`
    l: usize,
    d: u32,
    e: bool,
    p: bool,
}
/// Titel mit einer gemeinsamen Albumtabelle.
#[derive(Serialize, Deserialize)]
pub struct DiskTracks {
    albums: Vec<(Box<str>, Box<str>, DiskCovers)>,
    tracks: Vec<DiskTrack>,
}
impl DiskTracks {
    pub fn new(tracks: &[Arc<Track>]) -> Self {
        let mut albums = Vec::new();
        let mut known: HashMap<Id, usize> = HashMap::new();
        let one = |t: &Arc<Track>| DiskTrack {
            i: t.id.to_string().into(),
            n: t.name.clone(),
            a: t.artists.iter().map(|a| (a.id.to_string().into(), a.name.clone())).collect(),
            l: *known.entry(t.album.id).or_insert_with(|| {
                albums.push((t.album.id.to_string().into(), t.album.name.clone(), to_covers(&t.album.covers)));
                albums.len() - 1
            }),
            d: t.duration_ms,
            e: t.explicit,
            p: t.playable,
        };
        let tracks = tracks.iter().map(one).collect();
        Self { albums, tracks }
    }
    pub fn load(self, share: &Albums) -> Vec<Arc<Track>> {
        let album = |(id, name, covers): (Box<str>, Box<str>, DiskCovers)| {
            Some(share.share(AlbumRef { id: Id::parse(&id)?, name, covers: from_covers(covers) }))
        };
        let albums: Vec<Option<Arc<AlbumRef>>> = self.albums.into_iter().map(album).collect();
        let artist = |(id, name): (Box<str>, Box<str>)| Some(ArtistRef { id: Id::parse(&id)?, name });
        let one = |t: DiskTrack| {
            Some(Arc::new(Track {
                id: Id::parse(&t.i)?,
                name: t.n,
                artists: t.a.into_iter().filter_map(artist).collect(),
                album: albums.get(t.l)?.clone()?,
                duration_ms: t.d,
                explicit: t.e,
                playable: t.p,
            }))
        };
        self.tracks.into_iter().filter_map(one).collect()
    }
}

/// Kopf einer Playlist samt Stand.
#[derive(Clone, Serialize, Deserialize)]
pub struct Head {
    pub name: Box<str>,
    pub by: Box<str>,
    covers: DiskCovers,
    pub editable: bool,
    pub snapshot: Option<Box<str>>,
}
impl Head {
    pub fn new(name: Box<str>, by: Box<str>, covers: &Covers, editable: bool, snapshot: Option<Box<str>>) -> Self {
        Self { name, by, covers: to_covers(covers), editable, snapshot }
    }
    pub fn page(self, tracks: Vec<Arc<Track>>, total: u32) -> TrackPage {
        TrackPage {
            name: self.name,
            by: self.by,
            by_artist: None,
            year: None,
            covers: from_covers(self.covers),
            editable: self.editable,
            tracks,
            total,
        }
    }
}
/// Eine Titelseite einer Playlist, gültig für genau einen Stand.
#[derive(Serialize, Deserialize)]
pub struct DiskRows {
    pub snapshot: Option<Box<str>>,
    pub total: u32,
    pub tracks: DiskTracks,
}

/// Eine vollständige Seite samt Kopf, für Alben und Lieblingssongs.
#[derive(Serialize, Deserialize)]
pub struct DiskPage {
    name: Box<str>,
    by: Box<str>,
    by_artist: Option<Box<str>>,
    year: Option<u16>,
    covers: DiskCovers,
    editable: bool,
    total: u32,
    tracks: DiskTracks,
}
impl DiskPage {
    pub fn new(p: &TrackPage) -> Self {
        Self {
            name: p.name.clone(),
            by: p.by.clone(),
            by_artist: p.by_artist.map(|a| a.to_string().into()),
            year: p.year,
            covers: to_covers(&p.covers),
            editable: p.editable,
            total: p.total,
            tracks: DiskTracks::new(&p.tracks),
        }
    }
    pub fn load(self, share: &Albums) -> TrackPage {
        TrackPage {
            name: self.name,
            by: self.by,
            by_artist: self.by_artist.and_then(|a| Id::parse(&a)),
            year: self.year,
            covers: from_covers(self.covers),
            editable: self.editable,
            tracks: self.tracks.load(share),
            total: self.total,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct DiskLibrary {
    playlists: Vec<DiskItem>,
    albums: Vec<DiskItem>,
    artists: Vec<DiskItem>,
}
impl From<&Library> for DiskLibrary {
    fn from(l: &Library) -> Self {
        Self { playlists: to_items(&l.playlists), albums: to_items(&l.albums), artists: to_items(&l.artists) }
    }
}
impl From<DiskLibrary> for Library {
    fn from(l: DiskLibrary) -> Self {
        Self { playlists: from_items(l.playlists), albums: from_items(l.albums), artists: from_items(l.artists) }
    }
}

#[derive(Serialize, Deserialize)]
pub struct DiskHome {
    recent: DiskTracks,
    top_artists: Vec<DiskItem>,
    top_tracks: DiskTracks,
}
impl DiskHome {
    pub fn new(h: &Home) -> Self {
        Self {
            recent: DiskTracks::new(&h.recent),
            top_artists: to_items(&h.top_artists),
            top_tracks: DiskTracks::new(&h.top_tracks),
        }
    }
    pub fn load(self, share: &Albums) -> Home {
        Home {
            recent: self.recent.load(share),
            top_artists: from_items(self.top_artists),
            top_tracks: self.top_tracks.load(share),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct DiskArtist {
    name: Box<str>,
    covers: DiskCovers,
    albums: Vec<DiskItem>,
}
impl From<&ArtistPage> for DiskArtist {
    fn from(a: &ArtistPage) -> Self {
        Self { name: a.name.clone(), covers: to_covers(&a.covers), albums: to_items(&a.albums) }
    }
}
impl From<DiskArtist> for ArtistPage {
    fn from(a: DiskArtist) -> Self {
        Self { name: a.name, covers: from_covers(a.covers), albums: from_items(a.albums) }
    }
}
