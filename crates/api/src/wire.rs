//! Antworten der Web API, nur mit den Feldern, die wir brauchen, und ihre Umwandlung in die Typen aus `core`.
//! Fast alles ist wahlfrei: Spotify hat 2026 mehrfach Felder entfernt, und lokale Dateien haben kaum welche.
use saite_core::{AlbumRef, ArtistRef, Cover, Covers, Device, Id, Item, Kind, Me, Track, Uri};
use serde::{Deserialize, de::IgnoredAny};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError, Weak},
};

type Text = Option<Box<str>>;
/// Listen enthalten bei Spotify gelegentlich `null`, etwa für verschwundene Titel oder Playlists.
type List<T> = Vec<Option<T>>;

#[derive(Deserialize)]
pub struct Page<T> {
    #[serde(default = "Vec::new")]
    pub items: List<T>,
    pub next: Option<IgnoredAny>,
    #[serde(default)]
    pub total: u32,
}
#[derive(Deserialize)]
pub struct Image {
    pub url: Text,
    pub width: Option<u32>,
    pub height: Option<u32>,
}
#[derive(Deserialize)]
pub struct Artist {
    pub id: Text,
    pub name: Text,
    pub images: Option<Vec<Image>>,
}
#[derive(Deserialize)]
pub struct Album {
    pub id: Text,
    pub name: Text,
    pub images: Option<Vec<Image>>,
    pub artists: Option<Vec<Artist>>,
    pub release_date: Text,
}
/// Volles Album samt erster Titelseite. Ohne `flatten`, denn das würde auch alles Ungenutzte in den RAM holen.
#[derive(Deserialize)]
pub struct FullAlbum {
    id: Text,
    name: Text,
    images: Option<Vec<Image>>,
    artists: Option<Vec<Artist>>,
    release_date: Text,
    tracks: Option<Page<SongTrack>>,
}
impl FullAlbum {
    pub fn split(self) -> (Album, Option<Page<SongTrack>>) {
        let Self { id, name, images, artists, release_date, tracks } = self;
        (Album { id, name, images, artists, release_date }, tracks)
    }
}
#[derive(Deserialize)]
pub struct SongTrack {
    pub uri: Text,
    pub name: Text,
    pub artists: Option<Vec<Artist>>,
    pub album: Option<Album>,
    pub duration_ms: Option<u32>,
    pub explicit: Option<bool>,
    pub is_playable: Option<bool>,
    pub restrictions: Option<IgnoredAny>,
}
/// Zeile einer Playlist. `item` hieß bis Februar 2026 `track`, das alte Feld gilt als veraltet.
#[derive(Deserialize)]
pub struct PlaylistRow {
    #[serde(default)]
    pub is_local: bool,
    pub item: Option<SongTrack>,
}
/// Zeile der Lieblingssongs und des Verlaufs. Hier heißt das Feld weiter `track`.
#[derive(Deserialize)]
pub struct TrackRow {
    pub track: Option<SongTrack>,
}
#[derive(Deserialize)]
pub struct AlbumRow {
    pub album: Option<Album>,
}
#[derive(Deserialize)]
pub struct User {
    pub id: Text,
    pub display_name: Text,
    /// Die Stufe „Personal“ liefert das Feld laut Doku nicht mehr.
    pub product: Text,
}
#[derive(Deserialize)]
pub struct Playlist {
    pub id: Text,
    pub name: Text,
    pub images: Option<Vec<Image>>,
    pub owner: Option<User>,
    pub collaborative: Option<bool>,
    pub snapshot_id: Text,
}
#[derive(Deserialize)]
pub struct Followed {
    pub artists: CursorPage,
}
#[derive(Deserialize)]
pub struct CursorPage {
    #[serde(default = "Vec::new")]
    pub items: List<Artist>,
    pub cursors: Option<Cursors>,
}
#[derive(Deserialize)]
pub struct Cursors {
    pub after: Text,
}
#[derive(Deserialize)]
pub struct Found {
    pub tracks: Option<Page<SongTrack>>,
    pub artists: Option<Page<Artist>>,
    pub albums: Option<Page<Album>>,
    pub playlists: Option<Page<Playlist>>,
}
#[derive(Deserialize)]
pub struct Devices {
    #[serde(default)]
    pub devices: Vec<WireDevice>,
}
#[derive(Deserialize)]
pub struct WireDevice {
    pub id: Text,
    pub name: Text,
    #[serde(rename = "type")]
    pub kind: Text,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub is_restricted: bool,
    pub volume_percent: Option<u8>,
}
/// `{"error":{"status":403,"message":"…","reason":"…"}}`
#[derive(Deserialize)]
pub struct Failure {
    pub error: FailureBody,
}
#[derive(Deserialize, Default)]
pub struct FailureBody {
    #[serde(default)]
    pub message: Box<str>,
    #[serde(default)]
    pub reason: Box<str>,
}

fn id(text: &Text) -> Option<Id> {
    Id::parse(text.as_deref()?)
}
fn covers(images: Option<Vec<Image>>) -> Covers {
    let list = images.into_iter().flatten().filter_map(|i| {
        let px = i.width.or(i.height).unwrap_or(0).min(u32::from(u16::MAX)) as u16;
        Some(Cover { px, url: i.url? })
    });
    Covers(list.collect())
}
fn names(artists: &Option<Vec<Artist>>) -> Box<str> {
    let list: Vec<&str> = artists.iter().flatten().filter_map(|a| a.name.as_deref()).collect();
    list.join(", ").into()
}

impl Artist {
    fn into_ref(self) -> Option<ArtistRef> {
        Some(ArtistRef { id: id(&self.id)?, name: self.name? })
    }
    pub fn into_item(self) -> Option<Item> {
        Some(Item {
            uri: Uri::new(Kind::Artist, id(&self.id)?),
            name: self.name.unwrap_or_default(),
            sub: "".into(),
            covers: covers(self.images),
            editable: false,
            snapshot: None,
        })
    }
}
impl Album {
    pub fn into_item(self) -> Option<Item> {
        Some(Item {
            uri: Uri::new(Kind::Album, id(&self.id)?),
            name: self.name.unwrap_or_default(),
            sub: names(&self.artists),
            covers: covers(self.images),
            editable: false,
            snapshot: None,
        })
    }
    pub fn by(&self) -> Box<str> {
        names(&self.artists)
    }
    pub fn by_artist(&self) -> Option<Id> {
        self.artists.iter().flatten().find_map(|a| id(&a.id))
    }
    pub fn year(&self) -> Option<u16> {
        self.release_date.as_deref()?.get(..4)?.parse().ok().filter(|y| *y > 0)
    }
    pub fn into_ref(self, albums: &Albums) -> Option<Arc<AlbumRef>> {
        let id = id(&self.id)?;
        Some(albums.share(AlbumRef { id, name: self.name.unwrap_or_default(), covers: covers(self.images) }))
    }
}
impl SongTrack {
    /// `None` bei allem, was kein Katalogtitel ist: lokale Dateien, Podcastfolgen, Titel ohne Album.
    /// `album` ersetzt das fehlende Album in Albumantworten.
    pub fn into_track(self, album: Option<&Arc<AlbumRef>>, albums: &Albums) -> Option<Arc<Track>> {
        let uri = Uri::parse(self.uri.as_deref()?).filter(|u| u.kind == Kind::Track)?;
        let album = match album {
            Some(a) => a.clone(),
            None => self.album?.into_ref(albums)?,
        };
        Some(Arc::new(Track {
            id: uri.id,
            name: self.name.unwrap_or_default(),
            artists: self.artists.into_iter().flatten().filter_map(Artist::into_ref).collect(),
            album,
            duration_ms: self.duration_ms.unwrap_or(0),
            explicit: self.explicit.unwrap_or(false),
            playable: self.is_playable.unwrap_or(self.restrictions.is_none()),
        }))
    }
}
impl Playlist {
    pub fn owner_name(&self) -> Box<str> {
        self.owner.as_ref().and_then(|o| o.display_name.clone().or_else(|| o.id.clone())).unwrap_or_default()
    }
    pub fn editable(&self, me: &str) -> bool {
        self.collaborative == Some(true) || self.owner.as_ref().and_then(|o| o.id.as_deref()) == Some(me)
    }
    pub fn take_covers(&mut self) -> Covers {
        covers(self.images.take())
    }
    pub fn into_item(mut self, me: &str) -> Option<Item> {
        Some(Item {
            uri: Uri::new(Kind::Playlist, id(&self.id)?),
            sub: self.owner_name(),
            covers: self.take_covers(),
            editable: self.editable(me),
            name: self.name.unwrap_or_default(),
            snapshot: self.snapshot_id,
        })
    }
}
impl User {
    pub fn into_me(self) -> Option<Me> {
        let id = self.id.filter(|i| !i.is_empty())?;
        Some(Me {
            name: self.display_name.unwrap_or_else(|| id.clone()),
            premium: self.product.map(|p| &*p == "premium"),
            id,
        })
    }
}
impl WireDevice {
    /// `None` bei Geräten, die Spotify über die Web API nicht steuern lässt.
    pub fn into_device(self) -> Option<Device> {
        if self.is_restricted {
            return None;
        }
        Some(Device {
            id: self.id?,
            name: self.name.unwrap_or_default(),
            kind: self.kind.unwrap_or_default().to_lowercase().into(),
            active: self.is_active,
            volume: self.volume_percent,
        })
    }
}

/// Teilt gleiche Alben zwischen allen Seiten, solange noch jemand sie hält.
#[derive(Default)]
pub struct Albums(Mutex<(HashMap<Id, Weak<AlbumRef>>, usize)>);
impl Albums {
    pub fn share(&self, album: AlbumRef) -> Arc<AlbumRef> {
        let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (map, tidy_at) = &mut *guard;
        if let Some(known) = map.get(&album.id).and_then(Weak::upgrade).filter(|k| **k == album) {
            return known;
        }
        if map.len() >= *tidy_at {
            map.retain(|_, a| a.strong_count() > 0);
            *tidy_at = map.len() * 2 + 256;
        }
        let album = Arc::new(album);
        map.insert(album.id, Arc::downgrade(&album));
        album
    }
}
