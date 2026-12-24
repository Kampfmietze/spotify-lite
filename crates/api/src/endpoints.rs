//! Was jeder `ApiCmd` tut: Seiten holen, zwischenspeichern, Ergebnis melden.
use crate::{
    cache::{DiskArtist, DiskHome, DiskLibrary, DiskPage, DiskRows, DiskTracks, Head},
    client::{Area, HeadSlot, Inner, Req, lock, transient},
    wire::{
        Album, AlbumRow, Artist, Devices, Followed, Found, FullAlbum, Page, Playlist, PlaylistRow, SongTrack, TrackRow,
    },
};
use lite_core::{
    ApiCmd, ApiEvent, ArtistPage, Context, Device, Fault, Home, Id, Item, Kind, Library, SearchResults, Track,
    TrackPage, Uri, text,
};
use reqwest::Method;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;
use std::{
    collections::HashSet,
    hash::Hash,
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};

const DAY: Duration = Duration::from_secs(24 * 3600);
/// So lange gilt ein Playlist-Kopf beim erneuten Öffnen, ohne dass wir nach dem Stand fragen.
const HEAD_FRESH: Duration = Duration::from_secs(30);
const DEVICES_FRESH: Duration = Duration::from_secs(8);
/// Mehr nimmt `/me/library` und `/me/library/contains` je Anfrage nicht.
const LIBRARY_CHUNK: usize = 40;
const PLAYLIST_CHUNK: usize = 100;
/// Die Doku nennt keine Grenze für `uris`. Spotifast kappt lose Listen beim selben Wert.
const PLAY_MAX: usize = 500;
const SEARCH_LIMIT: u32 = 10;
/// `offset + limit` darf in der Suche nicht darüber liegen.
const SEARCH_END: u32 = 1000;
/// Alben eines Künstlers gibt es nur zu zehnt. Nach so vielen Seiten ist Schluss, um das Kontingent zu schonen.
const ARTIST_PAGES: u32 = 10;
/// Bei angemeldeten Nutzern zählt laut Doku immer das Land des Kontos. Der Wert schaltet nur `available_markets` ab
/// und `is_playable` ein. Titelseiten fragen wir ohne: Dort könnte Spotify sonst Ersatztitel mit anderer ID liefern.
const MARKET: &str = "DE";

/// So viele Zeilen umfasst eine Seite von `ApiEvent::Tracks`, auch wenn davon einige übersprungen wurden.
pub const fn page_size(of: Context) -> u32 {
    match of {
        Context::Uri(Uri { kind: Kind::Playlist, .. }) => 100,
        _ => 50,
    }
}
/// `offset` für die nächste Seite nach einem `ApiEvent::Tracks`, oder `None` am Ende der Liste.
/// `offset` ist der aus dem Ereignis, nicht die Zahl der geladenen Titel.
pub const fn next_offset(of: Context, offset: u32, total: u32) -> Option<u32> {
    let next = offset.saturating_add(page_size(of));
    if next < total { Some(next) } else { None }
}

/// Ein Befehl in der Sitzung, in der er abgeschickt wurde.
#[derive(Clone)]
pub struct Job {
    pub inner: Arc<Inner>,
    pub epoch: u64,
}
impl Job {
    fn emit(&self, event: ApiEvent) {
        if self.inner.epoch() == self.epoch {
            self.inner.emit(event);
        }
    }
    async fn json<T: DeserializeOwned>(&self, req: Req) -> Result<T, Fault> {
        self.inner.json(req).await
    }
    async fn keep<T: Serialize + Send + 'static>(&self, key: &str, data: T) {
        let job = self.clone();
        self.inner.cache.put(key, data, move || job.inner.epoch() == job.epoch).await;
    }

    pub async fn run(self, cmd: ApiCmd) {
        match cmd {
            ApiCmd::Library => self.library().await,
            ApiCmd::Home => self.home().await,
            ApiCmd::Tracks { of, offset } => {
                // Auf den Seitenanfang aufrunden: So lädt auch richtig weiter, wer die geladenen Titel zählt.
                let offset = offset.div_ceil(page_size(of)).saturating_mul(page_size(of));
                let page = self.tracks(of, offset).await;
                self.emit(ApiEvent::Tracks { of, offset, page });
            }
            ApiCmd::Artist(id) => {
                let page = self.artist(id).await;
                self.emit(ApiEvent::Artist { id, page });
            }
            ApiCmd::Searched => {
                let old = self.inner.cache.get::<DiskTracks>("searched").await;
                let tracks = old.map(|(t, _)| t.load(&self.inner.albums)).unwrap_or_default();
                self.emit(ApiEvent::Searched(tracks));
            }
            ApiCmd::KeepSearched(tracks) => self.keep("searched", DiskTracks::new(&tracks)).await,
            ApiCmd::Devices => {
                let devices = self.devices(true).await;
                self.emit(ApiEvent::Devices(devices));
            }
            ApiCmd::CheckSaved(uris) => self.check_saved(uris).await,
            ApiCmd::SetSaved { uris, saved } => self.set_saved(uris, saved).await,
            ApiCmd::Unfollow(uri) => match self.library_write(&[uri], false).await {
                Ok(()) => self.emit(ApiEvent::Saved(vec![(uri, false)])),
                Err(fault) => self.emit(ApiEvent::Failed { cmd: ApiCmd::Unfollow(uri), fault }),
            },
            ApiCmd::AddToPlaylist { id, tracks } => self.edit_playlist(id, tracks, true).await,
            ApiCmd::RemoveFromPlaylist { id, tracks } => self.edit_playlist(id, tracks, false).await,
            other => {
                let result = match &other {
                    ApiCmd::CreatePlaylist { name } => self.create_playlist(name).await,
                    ApiCmd::RenamePlaylist { id, name } => self.rename_playlist(*id, name).await,
                    ApiCmd::Transfer { device, play } => self.transfer(device, *play).await,
                    ApiCmd::PlayContext { of, track, device } => self.play_context(*of, *track, device).await,
                    ApiCmd::PlayTracks { tracks, device } => self.play_tracks(tracks, device).await,
                    // Anmeldung und Suche gehen eigene Wege, siehe `lib.rs`.
                    _ => Ok(()),
                };
                if let Err(fault) = result {
                    self.emit(ApiEvent::Failed { cmd: other, fault });
                }
            }
        }
    }

    // Bibliothek und Startseite

    async fn library(&self) {
        if !self.inner.library_shown.load(Ordering::SeqCst)
            && let Some((old, _)) = self.inner.cache.get::<DiskLibrary>("library").await
        {
            self.emit(ApiEvent::Library(Ok(old.into())));
        }
        let fresh = async {
            let me = self.inner.who().await?;
            let (playlists, albums, artists) =
                tokio::join!(self.playlists(&me.id), self.saved_albums(), self.followed());
            Ok(Library { playlists: playlists?, albums: albums?, artists: artists? })
        };
        let fresh = fresh.await;
        if let Ok(library) = &fresh {
            self.inner.library_shown.store(true, Ordering::SeqCst);
            self.keep("library", DiskLibrary::from(library)).await;
        }
        self.emit(ApiEvent::Library(fresh));
    }
    /// Alle Seiten zu 50. Ändert sich die Liste währenddessen, verschieben sich Zeilen: Doppelte fallen heraus.
    async fn all_pages<T: DeserializeOwned>(
        &self,
        path: &str,
        market: bool,
        item: impl Fn(T) -> Option<Item>,
    ) -> Result<Vec<Item>, Fault> {
        let (mut out, mut offset) = (Vec::new(), 0);
        loop {
            let mut req = Req::get(Area::Library, path).query("limit", 50).query("offset", offset);
            if market {
                req = req.query("market", MARKET);
            }
            let page: Page<T> = self.json(req).await?;
            offset += 50;
            let done = page.next.is_none() || page.items.is_empty();
            out.extend(page.items.into_iter().flatten().filter_map(&item));
            if done {
                return Ok(unique(out, |i: &Item| i.uri));
            }
        }
    }
    async fn playlists(&self, me: &str) -> Result<Vec<Item>, Fault> {
        self.all_pages("/me/playlists", false, |p: Playlist| p.into_item(me)).await
    }
    async fn saved_albums(&self) -> Result<Vec<Item>, Fault> {
        self.all_pages("/me/albums", true, |r: AlbumRow| r.album.and_then(Album::into_item)).await
    }
    async fn followed(&self) -> Result<Vec<Item>, Fault> {
        let mut out = Vec::new();
        let mut after: Option<Box<str>> = None;
        loop {
            let mut req = Req::get(Area::Library, "/me/following").query("type", "artist").query("limit", 50);
            if let Some(a) = &after {
                req = req.query("after", a);
            }
            let page = self.json::<Followed>(req).await?.artists;
            let next = page.cursors.and_then(|c| c.after).filter(|n| Some(n) != after.as_ref());
            let done = next.is_none() || page.items.is_empty();
            after = next;
            out.extend(page.items.into_iter().flatten().filter_map(Artist::into_item));
            if done {
                return Ok(unique(out, |i: &Item| i.uri));
            }
        }
    }

    async fn home(&self) {
        let share = &self.inner.albums;
        if !self.inner.home_shown.load(Ordering::SeqCst)
            && let Some((old, _)) = self.inner.cache.get::<DiskHome>("home").await
        {
            self.emit(ApiEvent::Home(Ok(old.load(share))));
        }
        let recent = Req::get(Area::Library, "/me/player/recently-played").query("limit", 50).query("market", MARKET);
        let artists = Req::get(Area::Library, "/me/top/artists").query("limit", 20);
        let tracks = Req::get(Area::Library, "/me/top/tracks").query("limit", 20);
        let (recent, artists, tracks) = tokio::join!(
            self.json::<Page<TrackRow>>(recent),
            self.json::<Page<Artist>>(artists),
            self.json::<Page<SongTrack>>(tracks)
        );
        let fresh = (|| {
            let recent = recent?.items.into_iter().flatten().filter_map(|r| r.track?.into_track(None, share)).collect();
            Ok(Home {
                recent: unique(recent, |t: &Arc<Track>| t.id),
                top_artists: artists?.items.into_iter().flatten().filter_map(Artist::into_item).collect(),
                top_tracks: self.songs(tracks?),
            })
        })();
        if let Ok(home) = &fresh {
            self.inner.home_shown.store(true, Ordering::SeqCst);
            self.keep("home", DiskHome::new(home)).await;
        }
        self.emit(ApiEvent::Home(fresh));
    }
    fn songs(&self, page: Page<SongTrack>) -> Vec<Arc<Track>> {
        page.items.into_iter().flatten().filter_map(|t| t.into_track(None, &self.inner.albums)).collect()
    }

    // Titelseiten

    async fn tracks(&self, of: Context, offset: u32) -> Result<TrackPage, Fault> {
        match of {
            Context::Liked => self.liked(offset).await,
            Context::Uri(Uri { kind: Kind::Playlist, id }) => self.playlist(id, offset).await,
            Context::Uri(Uri { kind: Kind::Album, id }) => self.album(id, offset).await,
            Context::Uri(_) => Err(Fault::Other("Dafür gibt es keine Titelliste.".into())),
        }
    }

    async fn liked(&self, offset: u32) -> Result<TrackPage, Fault> {
        let key = format!("liked/{offset}");
        let fresh = async {
            let me = self.inner.who().await?;
            let req = Req::get(Area::Library, "/me/tracks").query("limit", 50).query("offset", offset);
            let page: Page<TrackRow> = self.json(req).await?;
            let share = &self.inner.albums;
            Ok(TrackPage {
                name: text::LIKED.into(),
                by: me.name,
                by_artist: None,
                year: None,
                covers: Default::default(),
                editable: false,
                total: page.total,
                tracks: page.items.into_iter().flatten().filter_map(|r| r.track?.into_track(None, share)).collect(),
            })
        };
        // Lieblingssongs haben keinen Stand zum Vergleichen. Die Platte hilft deshalb nur ohne Verbindung.
        match fresh.await {
            Ok(page) => {
                self.keep(&key, DiskPage::new(&page)).await;
                Ok(page)
            }
            Err(f) => self.stale_page(&key, f).await,
        }
    }
    async fn stale_page(&self, key: &str, fault: Fault) -> Result<TrackPage, Fault> {
        if transient(&fault)
            && let Some((old, _)) = self.inner.cache.get::<DiskPage>(key).await
        {
            return Ok(old.load(&self.inner.albums));
        }
        Err(fault)
    }

    async fn playlist(&self, id: Id, offset: u32) -> Result<TrackPage, Fault> {
        let key = format!("playlist/{id}/{offset}");
        let share = &self.inner.albums;
        let head = match self.head(id, offset == 0).await {
            Ok(head) => head,
            Err(f) if transient(&f) => {
                let head = self.inner.cache.get::<Head>(&format!("playlist/{id}/head")).await;
                let rows = self.inner.cache.get::<DiskRows>(&key).await;
                let (Some((head, _)), Some((rows, _))) = (head, rows) else { return Err(f) };
                return Ok(head.page(rows.tracks.load(share), rows.total));
            }
            Err(f) => return Err(f),
        };
        if head.snapshot.is_some()
            && let Some((rows, _)) = self.inner.cache.get::<DiskRows>(&key).await
            && rows.snapshot == head.snapshot
        {
            return Ok(head.page(rows.tracks.load(share), rows.total));
        }
        let fields = "total,items(is_local,item(uri,name,duration_ms,explicit,is_playable,restrictions(reason),\
                      artists(id,name),album(id,name,images(url,width,height))))";
        let req = Req::get(Area::Playlist, format!("/playlists/{id}/items"))
            .query("limit", 100)
            .query("offset", offset)
            .query("fields", fields);
        let page: Page<PlaylistRow> = self.json(req).await?;
        let song = |r: PlaylistRow| if r.is_local { None } else { r.item?.into_track(None, share) };
        let tracks: Vec<_> = page.items.into_iter().flatten().filter_map(song).collect();
        if head.snapshot.is_some() {
            let rows =
                DiskRows { snapshot: head.snapshot.clone(), total: page.total, tracks: DiskTracks::new(&tracks) };
            self.keep(&key, rows).await;
        }
        Ok(head.page(tracks, page.total))
    }
    /// Name, Besitzer, Cover und Stand. Wird je Playlist nur einmal geholt; `fresh` fragt nach kurzer Zeit neu.
    async fn head(&self, id: Id, fresh: bool) -> Result<Head, Fault> {
        let slot: HeadSlot = {
            let mut heads = lock(&self.inner.heads);
            if heads.len() >= 200 {
                heads.clear();
            }
            heads.entry(id).or_default().clone()
        };
        let mut slot = slot.lock().await;
        if let Some((at, head)) = &*slot
            && (!fresh || at.elapsed() < HEAD_FRESH)
        {
            return Ok(head.clone());
        }
        let me = self.inner.who().await?;
        let req = Req::get(Area::Playlist, format!("/playlists/{id}"))
            .query("fields", "id,name,images(url,width,height),owner(id,display_name),collaborative,snapshot_id");
        let mut list: Playlist = self.json(req).await?;
        let (covers, by, editable) = (list.take_covers(), list.owner_name(), list.editable(&me.id));
        let head = Head::new(list.name.unwrap_or_default(), by, &covers, editable, list.snapshot_id);
        self.keep(&format!("playlist/{id}/head"), head.clone()).await;
        *slot = Some((Instant::now(), head.clone()));
        Ok(head)
    }

    async fn album(&self, id: Id, offset: u32) -> Result<TrackPage, Fault> {
        let key = format!("album/{id}/{offset}");
        let share = &self.inner.albums;
        if let Some((page, age)) = self.inner.cache.get::<DiskPage>(&key).await
            && age < DAY
        {
            return Ok(page.load(share));
        }
        let fresh = async {
            let first = format!("album/{id}/0");
            // Für spätere Seiten genügt der Kopf der ersten, auch wenn sie älter ist.
            let known = if offset > 0 { self.inner.cache.get::<DiskPage>(&first).await } else { None };
            let mut page = match known {
                Some((page, _)) => page.load(share),
                None => {
                    let page = self.album_start(id).await?;
                    self.keep(&first, DiskPage::new(&page)).await;
                    page
                }
            };
            if offset > 0 {
                let album = lite_core::AlbumRef { id, name: page.name.clone(), covers: page.covers.clone() };
                let rest = self.album_rows(id, offset).await?;
                page.total = rest.total;
                page.tracks = self.album_songs(rest, &share.share(album));
                self.keep(&key, DiskPage::new(&page)).await;
            }
            Ok(page)
        };
        match fresh.await {
            Ok(page) => Ok(page),
            Err(f) => self.stale_page(&key, f).await,
        }
    }
    async fn album_start(&self, id: Id) -> Result<TrackPage, Fault> {
        let full: FullAlbum = self.json(Req::get(Area::Catalog, format!("/albums/{id}"))).await?;
        let (album, rows) = full.split();
        let mut rows = rows.unwrap_or(Page { items: Vec::new(), next: None, total: 0 });
        // Die Doku sagt nicht, wie viele Titel im Album selbst stecken. Fehlen welche zur vollen Seite, holen wir sie.
        if (rows.items.len() as u32) < rows.total.min(50) {
            rows = self.album_rows(id, 0).await?;
        }
        let (by, by_artist, year) = (album.by(), album.by_artist(), album.year());
        let album = album
            .into_ref(&self.inner.albums)
            .ok_or_else(|| Fault::Other("Die Antwort von Spotify war unlesbar.".into()))?;
        Ok(TrackPage {
            name: album.name.clone(),
            by,
            by_artist,
            year,
            covers: album.covers.clone(),
            editable: false,
            total: rows.total,
            tracks: self.album_songs(rows, &album),
        })
    }
    async fn album_rows(&self, id: Id, offset: u32) -> Result<Page<SongTrack>, Fault> {
        let path = format!("/albums/{id}/tracks");
        self.json(Req::get(Area::Catalog, path).query("limit", 50).query("offset", offset)).await
    }
    fn album_songs(&self, rows: Page<SongTrack>, album: &Arc<lite_core::AlbumRef>) -> Vec<Arc<Track>> {
        let share = &self.inner.albums;
        rows.items.into_iter().flatten().filter_map(|t| t.into_track(Some(album), share)).collect()
    }

    async fn artist(&self, id: Id) -> Result<ArtistPage, Fault> {
        let key = format!("artist/{id}");
        let old = self.inner.cache.get::<DiskArtist>(&key).await;
        let old = match old {
            Some((page, age)) if age < DAY => return Ok(page.into()),
            old => old,
        };
        let albums = async {
            let mut out = Vec::new();
            for n in 0..ARTIST_PAGES {
                let req = Req::get(Area::Catalog, format!("/artists/{id}/albums"))
                    .query("include_groups", "album,single")
                    .query("market", MARKET)
                    .query("limit", 10)
                    .query("offset", n * 10);
                let page: Page<Album> = self.json(req).await?;
                let done = page.next.is_none() || page.items.is_empty();
                out.extend(page.items.into_iter().flatten().filter_map(Album::into_item));
                if done {
                    break;
                }
            }
            Ok(unique(out, |i: &Item| i.uri))
        };
        let about = self.json::<Artist>(Req::get(Area::Catalog, format!("/artists/{id}")));
        let fresh = match tokio::try_join!(about, albums) {
            Ok((about, albums)) => about.into_item().map(|i| ArtistPage { name: i.name, covers: i.covers, albums }),
            Err(f) if transient(&f) && old.is_some() => return old.map(|(p, _)| p.into()).ok_or(f),
            Err(f) => return Err(f),
        };
        let page = fresh.ok_or_else(|| Fault::Other("Die Antwort von Spotify war unlesbar.".into()))?;
        self.keep(&key, DiskArtist::from(&page)).await;
        Ok(page)
    }

    // Suche

    pub async fn search(self, query: Box<str>, offset: u32) {
        let results = self.find(&query, offset).await;
        // Der Abbruch einer veralteten Suche greift erst beim nächsten Warten, deshalb hier noch einmal nachsehen.
        if **lock(&self.inner.search) == *query {
            self.emit(ApiEvent::Search { query, offset, results });
        }
    }
    async fn find(&self, query: &str, offset: u32) -> Result<SearchResults, Fault> {
        // Die Doku begrenzt den Suchtext auf 250 Zeichen.
        let wanted: String = query.trim().chars().take(250).collect();
        if wanted.is_empty() || offset + SEARCH_LIMIT > SEARCH_END {
            return Ok(SearchResults::default());
        }
        let req = Req::get(Area::Search, "/search")
            .query("q", wanted)
            .query("type", "track,artist,album,playlist")
            .query("market", MARKET)
            .query("limit", SEARCH_LIMIT)
            .query("offset", offset);
        let found: Found = self.json(req).await?;
        let more = [
            found.tracks.as_ref().is_some_and(|p| p.next.is_some()),
            found.artists.as_ref().is_some_and(|p| p.next.is_some()),
            found.albums.as_ref().is_some_and(|p| p.next.is_some()),
            found.playlists.as_ref().is_some_and(|p| p.next.is_some()),
        ];
        // Ohne Konto wüssten wir nicht, was bearbeitbar ist. Für Treffer genügt dann „nein“.
        let me = lock(&self.inner.me).as_ref().map(|m| m.id.clone()).unwrap_or_default();
        Ok(SearchResults {
            tracks: found.tracks.map(|p| self.songs(p)).unwrap_or_default(),
            artists: items(found.artists, Artist::into_item),
            albums: items(found.albums, Album::into_item),
            playlists: items(found.playlists, |p| p.into_item(&me)),
            more: more.contains(&true) && offset + 2 * SEARCH_LIMIT <= SEARCH_END,
        })
    }

    // Geräte und Wiedergabe

    async fn devices(&self, fresh: bool) -> Result<Vec<Device>, Fault> {
        let _turn = self.inner.devices_turn.lock().await;
        if !fresh
            && let Some((at, known)) = &*lock(&self.inner.devices)
            && at.elapsed() < DEVICES_FRESH
        {
            return Ok(known.clone());
        }
        let list: Devices = self.json(Req::get(Area::Player, "/me/player/devices")).await?;
        let list: Vec<Device> = list.devices.into_iter().filter_map(|d| d.into_device()).collect();
        *lock(&self.inner.devices) = Some((Instant::now(), list.clone()));
        Ok(list)
    }
    /// Findet zu Name oder ID die ID. Bei gleichen Namen gewinnt das aktive Gerät.
    async fn device_id(&self, wanted: &str, fresh: bool) -> Result<Box<str>, Fault> {
        let find = |list: &[Device]| {
            let by_id = list.iter().find(|d| *d.id == *wanted);
            let named = || list.iter().filter(|d| d.name.eq_ignore_ascii_case(wanted)).max_by_key(|d| d.active);
            by_id.or_else(named).map(|d| d.id.clone())
        };
        if !fresh && let Some(id) = find(&self.devices(false).await?) {
            return Ok(id);
        }
        // Soloist meldet sich nach dem Start erst nach kurzer Zeit bei Spotify, deshalb noch einmal frisch.
        find(&self.devices(true).await?).ok_or(Fault::NoDevice)
    }
    /// Schickt einen Befehl an ein Gerät. Kennt Spotify die gemerkte ID nicht mehr, suchen wir sie einmal neu.
    async fn on_device(&self, device: &str, req: impl Fn(Option<&str>) -> Req) -> Result<(), Fault> {
        if device.trim().is_empty() {
            return self.inner.call(req(None)).await.map(drop);
        }
        let id = self.device_id(device, false).await?;
        match self.inner.call(req(Some(&id))).await {
            Err(Fault::NoDevice) => {
                let again = self.device_id(device, true).await?;
                if again == id {
                    return Err(Fault::NoDevice);
                }
                self.inner.call(req(Some(&again))).await.map(drop)
            }
            result => result.map(drop),
        }
    }
    async fn transfer(&self, device: &str, play: bool) -> Result<(), Fault> {
        if device.trim().is_empty() {
            return Err(Fault::NoDevice);
        }
        self.on_device(device, |id| {
            Req::new(Method::PUT, Area::Player, "/me/player").body(json!({ "device_ids": [id], "play": play }))
        })
        .await?;
        // Welches Gerät aktiv ist, hat sich gerade geändert.
        *lock(&self.inner.devices) = None;
        Ok(())
    }
    async fn play(&self, device: &str, body: serde_json::Value) -> Result<(), Fault> {
        self.on_device(device, |id| {
            let req = Req::new(Method::PUT, Area::Player, "/me/player/play").body(body.clone());
            if let Some(id) = id { req.query("device_id", id) } else { req }
        })
        .await
    }
    async fn play_context(&self, of: Context, track: Option<Uri>, device: &str) -> Result<(), Fault> {
        let context = match of {
            Context::Uri(uri) if uri.kind == Kind::Track => return self.play_tracks(&[uri], device).await,
            Context::Uri(uri) => uri.to_string(),
            // Undokumentiert. Laut Spotifast kann Soloist diesen Kontext nicht laden, siehe `docs/API_STATUS.md`.
            Context::Liked => format!("spotify:user:{}:collection", self.inner.who().await?.id),
        };
        let mut body = json!({ "context_uri": context });
        // Bei Künstlern erlaubt Spotify keinen Startpunkt.
        if let Some(track) = track
            && !matches!(of, Context::Uri(Uri { kind: Kind::Artist, .. }))
        {
            body["offset"] = json!({ "uri": track.to_string() });
        }
        self.play(device, body).await
    }
    async fn play_tracks(&self, tracks: &[Uri], device: &str) -> Result<(), Fault> {
        let uris: Vec<String> =
            tracks.iter().filter(|u| u.kind == Kind::Track).take(PLAY_MAX).map(Uri::to_string).collect();
        if uris.is_empty() {
            return Ok(());
        }
        self.play(device, json!({ "uris": uris })).await
    }

    // Speichern und Playlists ändern

    async fn check_saved(&self, uris: Vec<Uri>) {
        let uris = unique(uris, |u| *u);
        for (n, part) in uris.chunks(LIBRARY_CHUNK).enumerate() {
            let req = Req::get(Area::Library, "/me/library/contains").query("uris", join(part));
            match self.json::<Vec<bool>>(req).await {
                Ok(flags) => self.emit(ApiEvent::Saved(part.iter().copied().zip(flags).collect())),
                Err(fault) => {
                    let cmd = ApiCmd::CheckSaved(uris[n * LIBRARY_CHUNK..].to_vec());
                    return self.emit(ApiEvent::Failed { cmd, fault });
                }
            }
        }
    }
    async fn library_write(&self, part: &[Uri], saved: bool) -> Result<(), Fault> {
        let method = if saved { Method::PUT } else { Method::DELETE };
        self.inner.call(Req::new(method, Area::Library, "/me/library").query("uris", join(part))).await.map(drop)
    }
    /// Scheitert ein späterer Block, nennt `Failed` nur die Einträge, die nicht mehr geändert wurden.
    async fn set_saved(&self, uris: Vec<Uri>, saved: bool) {
        let uris = unique(uris, |u| *u);
        for (n, part) in uris.chunks(LIBRARY_CHUNK).enumerate() {
            match self.library_write(part, saved).await {
                Ok(()) => self.emit(ApiEvent::Saved(part.iter().map(|u| (*u, saved)).collect())),
                Err(fault) => {
                    let cmd = ApiCmd::SetSaved { uris: uris[n * LIBRARY_CHUNK..].to_vec(), saved };
                    return self.emit(ApiEvent::Failed { cmd, fault });
                }
            }
        }
    }

    async fn create_playlist(&self, name: &str) -> Result<(), Fault> {
        // Ohne die Angabe legt Spotify die Playlist öffentlich an.
        let body = json!({ "name": playlist_name(name)?, "public": false });
        let list: Playlist = self.json(Req::new(Method::POST, Area::Library, "/me/playlists").body(body)).await?;
        let mut item = list
            .into_item("")
            .ok_or_else(|| Fault::Other("Die Playlist ist angelegt, aber die Antwort war unlesbar.".into()))?;
        item.editable = true;
        self.emit(ApiEvent::PlaylistCreated(item));
        Ok(())
    }
    async fn rename_playlist(&self, id: Id, name: &str) -> Result<(), Fault> {
        let body = json!({ "name": playlist_name(name)? });
        self.inner.call(Req::new(Method::PUT, Area::Playlist, format!("/playlists/{id}")).body(body)).await?;
        self.playlist_changed(id).await;
        Ok(())
    }
    async fn edit_playlist(&self, id: Id, tracks: Vec<Uri>, add: bool) {
        let mut tracks: Vec<Uri> = tracks.into_iter().filter(|u| u.kind == Kind::Track).collect();
        if !add {
            tracks = unique(tracks, |u| *u);
        }
        for (n, part) in tracks.chunks(PLAYLIST_CHUNK).enumerate() {
            let uris = part.iter().map(Uri::to_string);
            let (method, body) = if add {
                (Method::POST, json!({ "uris": uris.collect::<Vec<_>>() }))
            } else {
                (Method::DELETE, json!({ "items": uris.map(|u| json!({ "uri": u })).collect::<Vec<_>>() }))
            };
            let req = Req::new(method, Area::Playlist, format!("/playlists/{id}/items")).body(body);
            if let Err(fault) = self.inner.call(req).await {
                if n > 0 {
                    self.playlist_changed(id).await;
                }
                let tracks = tracks[n * PLAYLIST_CHUNK..].to_vec();
                let cmd =
                    if add { ApiCmd::AddToPlaylist { id, tracks } } else { ApiCmd::RemoveFromPlaylist { id, tracks } };
                return self.emit(ApiEvent::Failed { cmd, fault });
            }
        }
        if !tracks.is_empty() {
            self.playlist_changed(id).await;
        }
    }
    async fn playlist_changed(&self, id: Id) {
        lock(&self.inner.heads).remove(&id);
        self.inner.cache.remove(&format!("playlist/{id}")).await;
        self.emit(ApiEvent::PlaylistChanged { id });
    }
}

fn playlist_name(name: &str) -> Result<&str, Fault> {
    Some(name.trim()).filter(|n| !n.is_empty()).ok_or_else(|| Fault::Other("Der Name fehlt.".into()))
}
fn join(uris: &[Uri]) -> String {
    uris.iter().map(Uri::to_string).collect::<Vec<_>>().join(",")
}
fn items<T>(page: Option<Page<T>>, item: impl Fn(T) -> Option<Item>) -> Vec<Item> {
    page.into_iter().flat_map(|p| p.items).flatten().filter_map(item).collect()
}
/// Behält je Schlüssel den ersten Eintrag und die Reihenfolge.
fn unique<T, K: Eq + Hash>(mut list: Vec<T>, key: impl Fn(&T) -> K) -> Vec<T> {
    let mut seen = HashSet::new();
    list.retain(|t| seen.insert(key(t)));
    list
}
