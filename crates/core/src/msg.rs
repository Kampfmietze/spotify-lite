//! Befehle und Ereignisse zwischen den Crates.
use crate::{ids::*, model::*};
use std::sync::Arc;

/// Ereignisse laufen über diese Senke in den UI-Thread. `app` legt sie in einen Kanal und fordert ein Bild an.
pub type Sink = Arc<dyn Fn(Event) + Send + Sync>;

/// Befehle an Soloist.
#[derive(Clone, PartialEq, Debug)]
pub enum EngineCmd {
    Play(Option<Uri>),
    Pause,
    Next,
    Prev,
    Seek(u64),
    Volume(u8),
    Shuffle(bool),
    Repeat(Repeat),
    Enqueue(Uri),
    RefreshQueue,
    /// Dieses Gerät aktiv schalten.
    Activate,
    Shutdown,
}

#[derive(Clone, PartialEq, Debug)]
pub enum EngineEvent {
    /// Prozess läuft; `pid` braucht der Mitschnitt.
    Started {
        pid: u32,
    },
    /// `auth_state`: gekoppelt oder nicht.
    Auth {
        logged_in: bool,
        active: bool,
    },
    /// Voller Schnappschuss. Cover, Album und Künstler kommen aus den `decorations`.
    Playback(Playback),
    Position(Anchor),
    Volume(u8),
    Options {
        shuffle: bool,
        repeat: Repeat,
    },
    /// `own`: So viele stehen vorn, weil sie jemand ausgesucht hat. Den Rest empfiehlt Spotify.
    Queue {
        tracks: Vec<Arc<Track>>,
        own: usize,
    },
    /// Spotify oder Soloist hat einen Befehl abgelehnt.
    Rejected(Box<str>),
    Stopped {
        fault: Fault,
        retry_in_s: Option<u32>,
    },
    /// Baudatum als Unix-Sekunden, gelesen aus `--version`.
    Build {
        built_at_s: u64,
    },
}

/// Anfragen an die Web API.
#[derive(Clone, PartialEq, Debug)]
pub enum ApiCmd {
    /// Browser-Anmeldung mit PKCE beginnen.
    SignIn {
        client_id: Box<str>,
    },
    SignOut,
    Library,
    Home,
    /// Playlist, Album oder Lieblingssongs ab `offset`.
    Tracks {
        of: Context,
        offset: u32,
    },
    Artist(Id),
    /// `offset` in Zehnerschritten
    Search {
        query: Box<str>,
        offset: u32,
    },
    /// Gemerkte Titel aus früheren Suchen laden
    Searched,
    /// … und ablegen, neuester zuerst
    KeepSearched(Vec<Arc<Track>>),
    Devices,
    Transfer {
        device: Box<str>,
        play: bool,
    },
    /// Abspielen ab einer Zeile. `device`: Name oder ID des Zielgeräts.
    PlayContext {
        of: Context,
        track: Option<Uri>,
        device: Box<str>,
    },
    PlayTracks {
        tracks: Vec<Uri>,
        device: Box<str>,
    },
    SetSaved {
        uris: Vec<Uri>,
        saved: bool,
    },
    CheckSaved(Vec<Uri>),
    CreatePlaylist {
        name: Box<str>,
    },
    RenamePlaylist {
        id: Id,
        name: Box<str>,
    },
    AddToPlaylist {
        id: Id,
        tracks: Vec<Uri>,
    },
    RemoveFromPlaylist {
        id: Id,
        tracks: Vec<Uri>,
    },
    /// Playlist aus der Bibliothek nehmen (so löscht Spotify auch eigene).
    Unfollow(Uri),
}

#[derive(Clone, PartialEq, Debug)]
pub enum ApiEvent {
    /// Diese Adresse im Browser öffnen.
    OpenBrowser(Box<str>),
    SignedIn(Me),
    SignedOut(Option<Fault>),
    Library(Result<Library, Fault>),
    Home(Result<Home, Fault>),
    /// Seite ab `offset`; an vorhandene Titel anhängen.
    Tracks {
        of: Context,
        offset: u32,
        page: Result<TrackPage, Fault>,
    },
    Artist {
        id: Id,
        page: Result<ArtistPage, Fault>,
    },
    Search {
        query: Box<str>,
        offset: u32,
        results: Result<SearchResults, Fault>,
    },
    /// Zuletzt gesuchte Titel, ersetzt die bisherigen.
    Searched(Vec<Arc<Track>>),
    Devices(Result<Vec<Device>, Fault>),
    Saved(Vec<(Uri, bool)>),
    PlaylistChanged {
        id: Id,
    },
    PlaylistCreated(Item),
    /// Eine Änderung ging schief: `cmd` rückgängig machen und den Grund zeigen.
    Failed {
        cmd: ApiCmd,
        fault: Fault,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Engine(EngineEvent),
    Api(ApiEvent),
    Lyrics {
        track: Id,
        result: Result<Lyrics, Fault>,
    },
    /// Fortschritt beim Soloist-Download 0..1, `Ok(true)` = fertig.
    Install(Result<InstallStep, Fault>),
    /// Diese neuere Fassung liegt bereit und gilt ab dem nächsten Start.
    Updated(Box<str>),
    /// Medientasten und Windows-Mediensteuerung
    Media(MediaKey),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum InstallStep {
    Progress(f32),
    Installed,
    KeySaved,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MediaKey {
    Toggle,
    Play,
    Pause,
    Next,
    Prev,
    SeekTo(u64),
}
