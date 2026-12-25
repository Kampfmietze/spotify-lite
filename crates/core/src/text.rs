//! Alle Texte der Oberfläche. Kurz, konkret, normale Satzschreibung, keine Ausrufezeichen.
use crate::model::Fault;

macro_rules! texts { ($($n:ident = $v:literal;)*) => { $(pub const $n: &str = $v;)* } }
texts! {
    APP = "Spotify Lite";
    LIBRARY = "Bibliothek"; NOW = "Läuft gerade"; HOME = "Start"; SEARCH = "Suche"; QUEUE = "Warteschlange"; RECOMMENDED = "Empfohlen";
    DEVICES = "Geräte"; LYRICS = "Lyrics"; COLORS = "Farben"; LIKED = "Lieblingssongs";
    SEARCH_HINT = "Titel, Künstler, Alben"; FILTER_HINT = "Bibliothek filtern";
    PLAYLISTS = "Playlists"; ALBUMS = "Alben"; ARTISTS = "Künstler"; TRACKS = "Titel";
    COL_NUMBER = "Nr."; COL_TITLE = "Titel"; COL_ALBUM = "Album"; COL_TIME = "Dauer";
    PLAY = "Abspielen"; PAUSE = "Pause"; NEXT = "Nächster Titel"; PREV = "Voriger Titel";
    SHUFFLE = "Zufallswiedergabe"; REPEAT = "Wiederholen"; REPEAT_ONE = "Titel wiederholen"; VOLUME = "Lautstärke"; MUTE = "Stumm"; UNMUTE = "Ton an";
    POSITION = "Position im Titel";
    ENQUEUE = "Zur Warteschlange"; ADD_TO_PLAYLIST = "Zu Playlist hinzufügen"; TO_ALBUM = "Zum Album"; TO_ARTIST = "Zum Künstler";
    COPY_LINK = "Link kopieren"; OPEN_IN_SPOTIFY = "In Spotify öffnen"; LIKE = "Zu Lieblingssongs"; UNLIKE = "Aus Lieblingssongs entfernen";
    REMOVE_FROM_PLAYLIST = "Aus Playlist entfernen"; NEW_PLAYLIST = "Neue Playlist"; RENAME = "Umbenennen"; DELETE = "Löschen";
    CREATE = "Anlegen"; CANCEL = "Abbrechen"; SAVE = "Speichern"; CLOSE = "Schließen"; BACK = "Zurück"; FORWARD = "Vor"; RETRY = "Erneut versuchen";
    MINIMIZE = "Minimieren"; MAXIMIZE = "Maximieren"; RESTORE = "Verkleinern";
    PLAYLIST_NAME = "Name der Playlist";
    DELETE_PLAYLIST_ASK = "Playlist aus deiner Bibliothek löschen?";
    RECENT = "Zuletzt gehört"; TOP_ARTISTS = "Deine Künstler"; TOP_TRACKS = "Deine Titel";
    EMPTY_LIBRARY = "Hier stehen deine Playlists, Alben und Künstler, sobald du welche gespeichert hast.";
    EMPTY_FILTER = "Nichts in deiner Bibliothek passt dazu."; EMPTY_LIST = "Rechtsklick auf einen Titel und „Zu Playlist hinzufügen“, oder zieh ihn links auf die Playlist."; EMPTY_LIST_TITLE = "Noch keine Titel";
    EMPTY_LIKED = "Das Herz neben einem Titel legt ihn hier ab.";
    EMPTY_SEARCH = "Such nach einem Titel, einem Künstler oder einem Album. Titel, die du aus der Suche abspielst, stehen danach hier."; EMPTY_QUEUE = "Die Warteschlange ist leer. Rechtsklick auf einen Titel fügt ihn hinzu.";
    EMPTY_HOME = "Hier stehen deine zuletzt gehörten Titel, sobald du etwas gespielt hast.";
    SEARCH_TITLE = "Suche"; SEARCHED = "Zuletzt gesucht"; NO_RESULTS_TITLE = "Nichts gefunden"; HOME_TITLE = "Noch nichts gehört"; FAULT_TITLE = "Das hat nicht geklappt";
    NOT_AVAILABLE_TITLE = "Hier nicht verfügbar";
    NOTHING_PLAYING = "Gerade läuft nichts. Doppelklick auf einen Titel spielt ihn ab.";
    QUEUE_NOTE = "Spotify erlaubt hier nur Anzeigen und Hinzufügen.";
    NO_DEVICES = "Kein Gerät gefunden. Öffne Spotify auf dem Gerät, dann erscheint es hier."; THIS_DEVICE = "Dieser Rechner"; REFRESH = "Aktualisieren";
    LOADING = "Lädt"; LOAD_MORE = "Mehr laden";
    SAVE_ITEM = "In Bibliothek speichern"; UNSAVE = "Aus Bibliothek entfernen"; NOT_PLAYABLE = "Diesen Titel gibt es bei Spotify gerade nicht.";
    SPOTIFY_CREDIT = "Musik und Cover von Spotify"; PLAYING_ON = "Spielt auf einem anderen Gerät";
    LYRICS_MISSING = "Für diesen Titel gibt es bei LRCLIB keinen Text."; LYRICS_INSTRUMENTAL = "Dieser Titel ist instrumental."; LYRICS_SOURCE = "Quelle: LRCLIB";
    LYRICS_FOLLOW = "Zur aktuellen Zeile"; LYRICS_BIG = "Lyrics groß zeigen";
    COLORS_COVER = "Vom Cover"; COLORS_OWN = "Eigene"; INTENSITY = "Intensität"; HUE = "Farbton"; SATURATION = "Sättigung";
    LIGHT_1 = "Licht 1"; LIGHT_2 = "Licht 2"; LIGHT_3 = "Licht 3"; ACCENT = "Akzent"; ACCENT_FROM_COVER = "Akzent vom Cover";
    TAKE_FROM_COVER = "Vom Cover übernehmen"; COMBO_NAME = "Name der Kombination"; SEE_THROUGH = "Durchsicht";
    CALM = "Ruheansicht"; CALM_HINT = "Großes Cover, wenn ein anderes Programm vorn ist"; CALM_WAIT = "Beginnt nach"; CALM_LIGHT = "Licht im Takt";
    CALM_3 = "3 s"; CALM_10 = "10 s"; CALM_30 = "30 s";
    LEVEL_OFF = "Aus"; LEVEL_SOFT = "Leicht"; LEVEL_NORMAL = "Normal"; LEVEL_STRONG = "Stark"; LEVEL_MEDIUM = "Mittel"; LEVEL_MAX = "Sehr stark";
    SIGN_IN = "Anmelden"; SIGN_OUT = "Abmelden"; CONTINUE = "Weiter"; DONE = "Fertig"; COPY = "Kopieren";
    SETUP_TITLE = "Spotify Lite einrichten"; SETUP_1 = "Konto verbinden"; SETUP_2 = "Soloist laden"; SETUP_3 = "Gerät koppeln";
    SETUP_1_TEXT = "Leg im Spotify-Dashboard eine App mit „Web API“ an. Trag die Adresse unten als Redirect-URI ein und füg hier die Client ID ein.";
    SETUP_REDIRECT = "http://127.0.0.1:8898/callback"; CLIENT_ID = "Client ID"; OPEN_DASHBOARD = "Dashboard öffnen";
    SETUP_WAIT_BROWSER = "Bestätige die Anmeldung im Browser.";
    SETUP_2_TEXT = "Den Ton spielt Spotify Soloist, ein eigenes Programm von Spotify. Spotify Lite lädt es direkt von dort."; SETUP_2_KEY = "Erzeug auf der Soloist-Seite einen Schlüssel und füg ihn hier ein. Er bleibt auf diesem Rechner."; CHANGE_KEY = "Schlüssel ändern"; LATER = "Später";
    OPEN_SOLOIST = "Soloist-Seite öffnen"; SOLOIST_KEY = "Soloist-Schlüssel"; DOWNLOAD_SOLOIST = "Soloist laden";
    SETUP_3_TEXT = "Spiel in der Spotify-App auf diesem Rechner einen Titel und wähl in der Geräteliste „Spotify Lite“. Das ist nur einmal nötig.";
    SETUP_WAIT_PAIR = "Warte auf die Kopplung."; SETUP_PAIRED = "Gekoppelt.";
    LINK_COPIED = "Link kopiert"; ADDED_TO_QUEUE = "Zur Warteschlange hinzugefügt"; ADDED_TO_PLAYLIST = "Zur Playlist hinzugefügt";
}

pub fn fault(f: &Fault) -> String {
    match f {
        Fault::Offline => "Keine Verbindung zum Internet. Prüf dein Netz, Spotify Lite versucht es weiter.".into(),
        Fault::Throttled(s) => format!("Spotify bremst gerade. Neuer Versuch in {}.", seconds(*s)),
        Fault::Server => "Spotify antwortet nicht. Versuch es gleich noch einmal.".into(),
        Fault::SignedOut => "Deine Anmeldung ist abgelaufen. Melde dich neu an.".into(),
        Fault::NeedsPremium => "Spotify Lite braucht Spotify Premium. Prüf dein Abo auf spotify.com.".into(),
        Fault::NotAvailable => {
            "Diese Playlist gibt Spotify nicht an andere Apps weiter. In Spotify kannst du sie öffnen.".into()
        }
        Fault::NoDevice => "Kein Gerät bereit. Wähl eines in der Geräteliste.".into(),
        Fault::SoloistMissing => "Soloist fehlt. Lade es in der Einrichtung.".into(),
        Fault::SoloistExpired => "Diese Soloist-Version ist abgelaufen. Lade die neue.".into(),
        Fault::SoloistNotPaired => {
            "Soloist ist nicht mit deinem Konto gekoppelt. Wähl in der Spotify-App das Gerät „Spotify Lite“.".into()
        }
        Fault::SoloistCrashed => "Soloist wurde unerwartet beendet. Spotify Lite startet es neu.".into(),
        Fault::LyricsOffline => "LRCLIB antwortet nicht. Versuch es gleich noch einmal.".into(),
        Fault::Other(s) => format!("Das hat nicht geklappt: {s}"),
    }
}
pub fn seconds(s: u32) -> String {
    if s == 1 { "1 Sekunde".into() } else { format!("{s} Sekunden") }
}
pub fn soloist_expires(days: u32) -> String {
    match days {
        0 => "Soloist läuft heute ab. Lade die neue Version.".into(),
        1 => "Soloist läuft morgen ab. Lade die neue Version.".into(),
        d => format!("Soloist läuft in {d} Tagen ab. Lade die neue Version."),
    }
}
pub fn percent(v: u8) -> String {
    format!("{v} %")
}
pub fn no_results(q: &str) -> String {
    format!(
        "Für „{}“ gibt es bei Spotify keinen Treffer. Prüf die Schreibweise oder such nach weniger Wörtern.",
        q.trim()
    )
}
pub fn track_count(n: u32) -> String {
    format!("{n} Titel")
}
pub fn selected(n: usize) -> String {
    format!("{n} ausgewählt")
}
/// 3:42 oder 1:02:07
pub fn time(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}
