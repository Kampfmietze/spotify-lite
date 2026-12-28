//! Zustand der Oberfläche. `app` besitzt und ändert ihn, Ansichten lesen ihn und melden `Action`s.
use crate::{
    color::*,
    ids::*,
    model::*,
    settings::{CalmSettings, SeeThrough, Settings},
    shelf::Sort,
    style::HIST,
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Route {
    Home,
    Search,
    Tracks(Context),
    Artist(Id),
}
/// Was rechts bzw. im Einblendfenster steht.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Side {
    #[default]
    Now,
    Queue,
    Devices,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub enum SetupStep {
    /// 1: Client ID eintragen und anmelden
    #[default]
    Account,
    /// 2: Soloist laden, Schlüssel ablegen. `None` = noch nicht begonnen.
    Soloist { progress: Option<f32>, installed: bool },
    /// 3: in der Spotify-App koppeln
    Pair,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Notice {
    pub text: String,
    /// Unix-Millisekunden, ab dann verschwindet der Hinweis. `None` = bleibt.
    pub until_ms: Option<u64>,
    pub action: Option<(String, Action)>,
}

pub struct Store {
    pub settings: Settings,
    pub me: Option<Me>,
    /// `Some` = Einrichtung statt der normalen Ansicht zeigen.
    pub setup: Option<SetupStep>,
    pub setup_busy: bool,
    pub setup_fault: Option<Fault>,
    pub library: Load<Library>,
    pub home: Load<Home>,
    pub pages: HashMap<Context, Load<TrackPage>>,
    pub artists: HashMap<Id, Load<ArtistPage>>,
    pub search_query: String,
    pub search: Load<SearchResults>,
    /// Titel, die aus Suchtreffern gespielt oder eingereiht wurden, neuester zuerst
    pub searched: Vec<Arc<Track>>,
    pub saved: HashSet<Uri>,
    pub playback: Playback,
    pub queue: Vec<Arc<Track>>,
    /// Ab hier stehen in `queue` Empfehlungen von Spotify.
    pub queue_own: usize,
    pub devices: Load<Vec<Device>>,
    pub lyrics: Load<Lyrics>,
    /// Farben des laufenden Covers, vor `resolve_palette`.
    pub cover_palette: Option<Palette>,
    /// Ergebnis von `resolve_palette`, während eines Wechsels schon das Ziel.
    pub palette: Palette,
    pub hist: [f32; HIST],
    /// 0..1
    pub loudness: f32,
    pub route: Route,
    pub can_back: bool,
    pub can_forward: bool,
    /// Zuletzt ging es zurück; danach richtet sich, woher die neue Seite kommt.
    pub went_back: bool,
    pub side: Side,
    /// Unter 1100 Breite: Ist das Einblendfenster offen?
    pub side_open: bool,
    pub lyrics_big: bool,
    pub color_panel: bool,
    pub notices: Vec<Notice>,
    /// Bleibende Störung, etwa kein Netz oder Soloist abgelaufen.
    pub fault: Option<Fault>,
    /// Tage bis Soloist abläuft, nur gesetzt ab 14 Tagen vorher.
    pub soloist_days_left: Option<u32>,
    /// Diese neuere Fassung liegt bereit.
    pub update: Option<Box<str>>,
    /// Nach dem Schließen gleich wieder starten
    pub restart: bool,
    /// Animationen in Windows eingeschaltet?
    pub animate: bool,
    pub maximized: bool,
    pub demo: bool,
    /// Zeit in Unix-Millisekunden; im Screenshot-Modus fest.
    pub now_ms: u64,
}
impl Store {
    pub fn new(settings: Settings) -> Self {
        let palette = resolve_palette(&settings.colors, None);
        Self {
            settings,
            me: None,
            setup: None,
            setup_busy: false,
            setup_fault: None,
            library: Load::Idle,
            home: Load::Idle,
            pages: HashMap::new(),
            artists: HashMap::new(),
            search_query: String::new(),
            search: Load::Idle,
            searched: Vec::new(),
            saved: HashSet::new(),
            playback: Playback::default(),
            queue: Vec::new(),
            queue_own: 0,
            devices: Load::Idle,
            lyrics: Load::Idle,
            cover_palette: None,
            palette,
            hist: [0.0; HIST],
            loudness: 0.0,
            route: Route::Home,
            can_back: false,
            can_forward: false,
            went_back: false,
            side: Side::Now,
            side_open: false,
            lyrics_big: false,
            color_panel: false,
            notices: Vec::new(),
            fault: None,
            soloist_days_left: None,
            update: None,
            restart: false,
            animate: true,
            maximized: false,
            demo: false,
            now_ms: now_ms(),
        }
    }
    pub fn is_current(&self, id: Id) -> bool {
        self.playback.track.as_ref().is_some_and(|t| t.id == id)
    }
}

/// Alles, was eine Ansicht auslösen kann. `app` führt es aus und ändert den Zustand sofort (mit Rücknahme bei Fehlern).
#[derive(Clone, PartialEq, Debug)]
pub enum Action {
    Go(Route),
    Back,
    Forward,
    /// Sucht verzögert während des Tippens.
    SearchText(String),
    SearchMore,
    /// Klick ins Suchfeld oder Strg+K. Von einer anderen Seite aus beginnt die Suche leer.
    FocusSearch,
    LoadMore(Context),
    Retry,
    /// Kontext ab einem Titel spielen; `None` = von vorn.
    PlayContext(Context, Option<Uri>),
    /// Einen Titel spielen, danach geht es mit Spotifys Empfehlungen dazu weiter.
    PlaySong(Uri),
    /// Genau diese losen Titel ohne Kontext, etwa eine Auswahl.
    PlayTracks(Vec<Uri>),
    TogglePlay,
    Next,
    Prev,
    Seek(u64),
    /// Beim Ziehen an der Soundbar: Linie beruhigen.
    Scrubbing(bool),
    Volume(u8),
    ToggleMute,
    ToggleShuffle,
    CycleRepeat,
    Enqueue(Vec<Uri>),
    SetSaved(Vec<Uri>, bool),
    /// Neue Playlist, auf Wunsch gleich mit diesen Titeln.
    CreatePlaylist(String, Vec<Uri>),
    RenamePlaylist(Id, String),
    DeletePlaylist(Id),
    AddToPlaylist(Id, Vec<Uri>),
    RemoveFromPlaylist(Id, Vec<Uri>),
    ShowSide(Side),
    CloseSide,
    ToggleLyrics,
    ToggleColorPanel,
    /// Neue Farbeinstellung; wirkt sofort und wird gespeichert.
    SetColors(ColorSettings),
    SetSeeThrough(SeeThrough),
    SetCalm(CalmSettings),
    /// In der Bibliothek oben anheften oder lösen
    Pin(Uri, bool),
    SortLibrary(Sort),
    /// In der Bibliothek vor einen anderen Eintrag legen, `None` = ans Ende des Abschnitts.
    MoveInLibrary(Uri, Option<Uri>),
    /// `None`: wie Windows
    SetLanguage(Option<crate::Lang>),
    /// Mit der neuen Fassung weitermachen
    Restart,
    HideUpdate,
    SelectDevice(Box<str>),
    RefreshDevices,
    CopyLink(Uri),
    OpenInSpotify(Uri),
    OpenUrl(String),
    DismissNotice(usize),
    /// Esc: schließt das oberste offene Element.
    Escape,
    SetupClientId(String),
    SetupInstall,
    /// Soloist-Schlüssel. Wird nur an Soloist gereicht, nie gespeichert oder protokolliert.
    SetupKey(SecretText),
    /// Kopplung (noch einmal) versuchen.
    SetupPair,
    /// Zurück zum Schlüsselfeld.
    SetupChangeKey,
    /// Einrichtung verlassen, wenn sie schon einmal fertig war.
    SetupCancel,
    SetupDone,
    /// Hinweis auf den Ablauf von Soloist bis zum nächsten Start ausblenden.
    HideExpiry,
    SignOut,
    Minimize,
    ToggleMaximize,
    CloseWindow,
    DragWindow,
}
/// Text, der in `Debug` nie auftaucht.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretText(pub String);
impl std::fmt::Debug for SecretText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretText(…)")
    }
}
