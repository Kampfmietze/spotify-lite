//! Soloists JSON: Befehle bauen, Ereignisse in `EngineEvent` übersetzen. Ohne Netz und Prozess.
//!
//! Gelesen wird über `Value` statt über feste Typen: Fehlt ein Feld oder hat es einen anderen Typ,
//! geht nur dieses Feld verloren und nicht das ganze Ereignis.
use lite_core::{
    AlbumRef, Anchor, ArtistRef, Context, Cover, Covers, EngineCmd, EngineEvent, Id, Kind, PlayStatus, Playback,
    Repeat, Track, Uri,
};
use serde_json::{Value, json};
use std::sync::Arc;

/// So viele Titel holt `RefreshQueue`. Von sich aus schickt Soloist nur zehn.
const QUEUE_LIMIT: u32 = 50;
/// Kam der Anker so kurz vor einem Titelwechsel, gehört er schon zum neuen Titel.
const FRESH_ANCHOR_MS: u64 = 1_000;

/// Nachrichten für einen Befehl, in dieser Reihenfolge zu senden.
pub fn commands(cmd: &EngineCmd) -> Vec<String> {
    let one = |body: Value| vec![body];
    let bodies = match cmd {
        EngineCmd::Play(None) => one(json!({"command": "play"})),
        EngineCmd::Play(Some(uri)) => one(json!({"command": "play", "uri": uri.to_string()})),
        EngineCmd::Pause => one(json!({"command": "pause"})),
        EngineCmd::Next => one(json!({"command": "skip_next"})),
        EngineCmd::Prev => one(json!({"command": "skip_prev"})),
        EngineCmd::Seek(ms) => one(json!({"command": "seek", "position_ms": ms})),
        EngineCmd::Volume(v) => one(json!({"command": "set_volume", "volume": v.min(&100)})),
        EngineCmd::Shuffle(on) => one(json!({"command": "set_shuffle", "enabled": on})),
        // Erst die andere Art aus, dann die gewünschte an: So verlangt es die Doku.
        EngineCmd::Repeat(Repeat::Track) => vec![
            json!({"command": "set_repeat_context", "enabled": false}),
            json!({"command": "set_repeat_track", "enabled": true}),
        ],
        EngineCmd::Repeat(mode) => vec![
            json!({"command": "set_repeat_track", "enabled": false}),
            json!({"command": "set_repeat_context", "enabled": *mode == Repeat::Context}),
        ],
        EngineCmd::Enqueue(uri) => one(json!({"command": "add_to_queue", "uri": uri.to_string()})),
        EngineCmd::RefreshQueue => one(json!({"command": "get_queue", "limit": QUEUE_LIMIT})),
        EngineCmd::Activate => one(json!({"command": "activate"})),
        // Dafür kennt die Schnittstelle keinen Befehl, das macht `supervisor`.
        EngineCmd::Shutdown => vec![],
    };
    bodies.into_iter().map(framed).collect()
}
pub fn get_state() -> String {
    framed(json!({"command": "get_state"}))
}
pub fn deactivate() -> String {
    framed(json!({"command": "deactivate"}))
}
fn framed(mut body: Value) -> String {
    body["type"] = json!("command");
    body.to_string()
}

/// Letzter bekannter Stand. Teilereignisse ändern ihn, gemeldet wird immer ein vollständiger `Playback`.
#[derive(Default)]
pub struct State {
    pub playback: Playback,
    pub logged_in: bool,
    anchor_seen_ms: u64,
}

impl State {
    pub fn new(volume: u8) -> Self {
        Self { playback: Playback { volume: volume.min(100), ..Playback::default() }, ..Self::default() }
    }
    /// Übersetzt eine Nachricht. Kaputtes und Unbekanntes ergibt nichts.
    pub fn apply(&mut self, text: &str, now_ms: u64) -> Vec<EngineEvent> {
        let Ok(msg) = serde_json::from_str::<Value>(text) else { return vec![] };
        match msg["type"].as_str().unwrap_or_default() {
            "auth_state" => {
                let was = self.playback.clone();
                self.logged_in = msg["logged_in"].as_bool().unwrap_or(self.logged_in);
                self.set_active(&msg);
                if !self.logged_in {
                    self.playback = Playback { volume: self.playback.volume, ..Playback::default() };
                }
                let mut events = vec![self.auth()];
                if self.playback != was {
                    events.push(self.snapshot());
                }
                events
            }
            "device_changed" => {
                self.set_active(&msg);
                vec![self.auth(), self.snapshot()]
            }
            "playback_state" => {
                self.set_status(&msg);
                self.set_track(&msg, now_ms);
                self.set_context(&msg);
                self.set_anchor(&msg, now_ms);
                self.set_volume(&msg);
                self.set_active(&msg);
                self.set_options(&msg);
                vec![self.snapshot()]
            }
            "playback_changed" if self.set_status(&msg) => vec![self.snapshot()],
            "track_changed" if self.set_track(&msg, now_ms) => vec![self.snapshot()],
            "context_changed" if self.set_context(&msg) => vec![self.snapshot()],
            "position_sync" if self.set_anchor(&msg, now_ms) => vec![EngineEvent::Position(self.playback.anchor)],
            "volume_changed" if self.set_volume(&msg) => vec![EngineEvent::Volume(self.playback.volume)],
            "options_changed" if self.set_options(&msg) => {
                vec![EngineEvent::Options { shuffle: self.playback.shuffle, repeat: self.playback.repeat }]
            }
            "queue_changed" => msg["upcoming"].as_array().map(|q| queue(q)).into_iter().collect(),
            "error" => {
                let text: String = msg["message"].as_str().unwrap_or("unbekannter Fehler").chars().take(200).collect();
                vec![EngineEvent::Rejected(text.into())]
            }
            // `command_result` bestätigt nur den Eingang; die Wirkung melden die Ereignisse oben.
            _ => vec![],
        }
    }

    /// Soloist ist weg: Der Titel bleibt stehen, damit die Oberfläche nicht weiterzählt.
    /// `None`, wenn schon alles stand.
    pub fn halt(&mut self, now_ms: u64) -> Option<EngineEvent> {
        self.logged_in = false;
        let p = &mut self.playback;
        let moving = matches!(p.status, PlayStatus::Playing | PlayStatus::Buffering);
        if !moving && !p.here {
            return None;
        }
        p.anchor = Anchor { position_ms: p.position_ms(now_ms), timestamp_ms: now_ms, speed: 0.0 };
        if moving {
            p.status = PlayStatus::Paused;
        }
        p.here = false;
        Some(self.snapshot())
    }

    fn snapshot(&self) -> EngineEvent {
        EngineEvent::Playback(self.playback.clone())
    }
    fn auth(&self) -> EngineEvent {
        EngineEvent::Auth { logged_in: self.logged_in, active: self.playback.here }
    }

    // Die `set_*` melden, ob das Feld da und lesbar war. Sonst gilt der alte Wert weiter.
    fn set_active(&mut self, msg: &Value) {
        self.playback.here = msg["is_active"].as_bool().unwrap_or(self.playback.here);
    }
    fn set_status(&mut self, msg: &Value) -> bool {
        self.playback.status = match msg["status"].as_str() {
            Some("idle") => PlayStatus::Idle,
            Some("playing") => PlayStatus::Playing,
            Some("paused") => PlayStatus::Paused,
            Some("buffering") => PlayStatus::Buffering,
            _ => return false,
        };
        true
    }
    fn set_track(&mut self, msg: &Value, now_ms: u64) -> bool {
        if !msg["item"].is_object() {
            return false;
        }
        let new = track(&msg["item"], &mut vec![]).map(Arc::new);
        let id = |t: &Option<Arc<Track>>| t.as_ref().map(|t| (t.id, t.name.clone()));
        if id(&new) != id(&self.playback.track) && now_ms.saturating_sub(self.anchor_seen_ms) > FRESH_ANCHOR_MS {
            // Bis `position_sync` kommt, zählte sonst die Position des alten Titels weiter.
            self.playback.anchor = Anchor { position_ms: 0, timestamp_ms: now_ms, speed: self.playback.anchor.speed };
        }
        self.playback.track = new;
        true
    }
    fn set_context(&mut self, msg: &Value) -> bool {
        let entity = &msg["context"];
        if !entity.is_object() {
            return false;
        }
        self.playback.context = entity["uri"].as_str().and_then(context);
        self.playback.context_name = name(entity).into();
        true
    }
    fn set_anchor(&mut self, msg: &Value, now_ms: u64) -> bool {
        let position = &msg["position"];
        let Some(position_ms) = whole(&position["position_ms"]) else { return false };
        self.playback.anchor = Anchor {
            position_ms,
            timestamp_ms: whole(&position["timestamp_ms"]).filter(|t| *t > 0).unwrap_or(now_ms),
            speed: position["speed"].as_f64().unwrap_or(0.0).clamp(0.0, 4.0) as f32,
        };
        self.anchor_seen_ms = now_ms;
        true
    }
    fn set_volume(&mut self, msg: &Value) -> bool {
        let Some(volume) = whole(&msg["volume"]) else { return false };
        self.playback.volume = volume.min(100) as u8;
        true
    }
    fn set_options(&mut self, msg: &Value) -> bool {
        let options = &msg["options"];
        self.playback.shuffle = options["shuffle"].as_bool().unwrap_or(self.playback.shuffle);
        self.playback.repeat = match options["repeat"].as_str() {
            Some("off") => Repeat::Off,
            Some("context") => Repeat::Context,
            Some("track") => Repeat::Track,
            _ => self.playback.repeat,
        };
        options.is_object()
    }
}

/// Nicht negative Zahl, auch wenn sie als Kommazahl kommt.
fn whole(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64))
}
fn name(entity: &Value) -> &str {
    entity["decorations"]["identity"]["name"].as_str().unwrap_or_default()
}
fn id(entity: &Value, kind: Kind) -> Option<Id> {
    Uri::parse(entity["uri"].as_str()?).filter(|u| u.kind == kind).map(|u| u.id)
}
fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn context(uri: &str) -> Option<Context> {
    let parts: Vec<&str> = uri.split(':').collect();
    match parts[..] {
        ["spotify", "collection", ..] | ["spotify", "user", _, "collection"] => Some(Context::Liked),
        // Alte Schreibweise für Playlists
        ["spotify", "user", _, "playlist", id] => Id::parse(id).map(|id| Context::Uri(Uri::new(Kind::Playlist, id))),
        _ => Uri::parse(uri).map(Context::Uri),
    }
}

fn queue(entries: &[Value]) -> EngineEvent {
    let mut albums = vec![];
    let mut tracks = vec![];
    let mut own = None;
    for e in entries {
        // Ohne Titel-ID kann die Liste mit dem Eintrag nichts anfangen.
        let Some(t) = track(&e["item"], &mut albums).filter(|t| t.playable) else { continue };
        if e["source"] == "autoplay" {
            own.get_or_insert(tracks.len());
        }
        tracks.push(Arc::new(t));
    }
    EngineEvent::Queue { own: own.unwrap_or(tracks.len()), tracks }
}

/// Folgen, Werbung und lokale Dateien haben keine Titel-ID. Sie behalten Name und Cover,
/// bekommen aber die ID 0 und `playable: false`.
fn track(entity: &Value, albums: &mut Vec<Arc<AlbumRef>>) -> Option<Track> {
    let track_id = id(entity, Kind::Track);
    if track_id.is_none() && name(entity).is_empty() {
        return None;
    }
    let decorations = &entity["decorations"];
    let parent = &decorations["parent"]["entity"];
    let mut cover = covers(entity);
    if cover.0.is_empty() {
        cover = covers(parent);
    }
    let album =
        AlbumRef { id: id(parent, Kind::Album).unwrap_or(Id::from_num(0)), name: name(parent).into(), covers: cover };
    let album = match albums.iter().find(|a| ***a == album) {
        Some(known) => known.clone(),
        None => {
            albums.push(Arc::new(album));
            albums[albums.len() - 1].clone()
        }
    };
    let artists = list(&decorations["creators"]).map(|c| &c["entity"]).filter(|a| !name(a).is_empty());
    Some(Track {
        id: track_id.unwrap_or(Id::from_num(0)),
        name: name(entity).into(),
        artists: artists
            .map(|a| ArtistRef { id: id(a, Kind::Artist).unwrap_or(Id::from_num(0)), name: name(a).into() })
            .collect(),
        album,
        duration_ms: whole(&decorations["playback"]["duration_ms"]).map_or(0, |ms| ms.min(u32::MAX.into()) as u32),
        explicit: list(&decorations["playback"]["content_ratings"]).any(|r| r == "explicit"),
        playable: track_id.is_some(),
    })
}

fn covers(entity: &Value) -> Covers {
    let images = list(&entity["decorations"]["visual_identity"]["cover"]);
    Covers(
        images
            .filter_map(|image| {
                let url = image["url"].as_str().filter(|u| u.starts_with("https://"))?;
                Some(Cover { px: cover_px(url, image["size"].as_str().unwrap_or_default()), url: url.into() })
            })
            .collect(),
    )
}

/// Spotifys Albumcover tragen ihre Größe in der Bild-ID. Sie geht vor, denn das Beispiel der Doku
/// nennt ein 300er-Bild `large`.
fn cover_px(url: &str, size: &str) -> u16 {
    match url.rsplit('/').next().and_then(|image| image.get(..16)) {
        Some("ab67616d00004851") => 64,
        Some("ab67616d00001e02") => 300,
        Some("ab67616d0000b273") => 640,
        _ => match size {
            "small" => 64,
            "default" => 300,
            "large" | "xlarge" => 640,
            _ => 0,
        },
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    macro_rules! fixture {
        ($name:literal) => {
            include_str!(concat!("../../../fixtures/soloist_", $name, ".json"))
        };
    }
    fn uri(s: &str) -> Uri {
        Uri::parse(s).unwrap()
    }
    fn full() -> State {
        let mut state = State::default();
        state.apply(fixture!("playback_state"), 1_000_000);
        state
    }
    /// Wendet ein Ereignis an, das genau einen `Playback` ergeben muss.
    fn playback(state: &mut State, text: &str, now: u64) -> Playback {
        match &state.apply(text, now)[..] {
            [EngineEvent::Playback(p)] => p.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn voller_schnappschuss() {
        let p = playback(&mut State::default(), fixture!("playback_state"), 0);
        let t = p.track.clone().unwrap();
        assert_eq!(t.uri(), uri("spotify:track:2JRo0gjbX4GrCqBYdRohoo"));
        assert_eq!((&*t.name, t.duration_ms, t.explicit, t.playable), ("My Song", 210_000, true, true));
        assert_eq!(t.artist_line(), "Artist Name, No Id");
        assert_eq!(t.artists[1].id, Id::from_num(0));
        assert_eq!((t.album.id.to_string().as_str(), &*t.album.name), ("4aawyAB9vmqN3uQ7FjRGTy", "Album Name"));
        assert_eq!(t.album.covers.0.iter().map(|c| c.px).collect::<Vec<_>>(), [64, 300, 640]);
        assert_eq!(p.context, Some(Context::Uri(uri("spotify:playlist:37i9dQZF1DXcBWIGoYBM5M"))));
        assert_eq!(&*p.context_name, "Today's Top Hits");
        assert_eq!(p.anchor, Anchor { position_ms: 45_000, timestamp_ms: 1_747_654_321_000, speed: 1.0 });
        assert_eq!((p.status, p.volume, p.here, p.shuffle), (PlayStatus::Playing, 65, true, false));
    }

    #[test]
    fn teilereignisse_ergeben_volle_schnappschuesse() {
        let mut state = full();
        let p = playback(&mut state, fixture!("playback_changed"), 1_000_000);
        assert_eq!((p.status, &*p.track.unwrap().name), (PlayStatus::Paused, "My Song"));
        let p = playback(&mut state, fixture!("context_changed"), 1_000_000);
        assert_eq!((p.context, &*p.context_name), (Some(Context::Liked), "Liked Songs"));

        let anchor = Anchor { position_ms: 46_000, timestamp_ms: 1_747_654_322_000, speed: 0.0 };
        assert_eq!(state.apply(fixture!("position_sync"), 0), [EngineEvent::Position(anchor)]);
        assert_eq!(state.apply(fixture!("volume_changed"), 0), [EngineEvent::Volume(42)]);
        assert_eq!(
            state.apply(fixture!("options_changed"), 0),
            [EngineEvent::Options { shuffle: true, repeat: Repeat::Track }]
        );
        let events = state.apply(fixture!("device_changed"), 0);
        assert!(matches!(&events[..], [EngineEvent::Auth { active: false, .. }, EngineEvent::Playback(p)]
            if !p.here && p.volume == 42 && p.shuffle && p.repeat == Repeat::Track && p.anchor == anchor));
        assert_eq!(
            state.apply(fixture!("error"), 0),
            [EngineEvent::Rejected("command requires authentication".into())]
        );
        assert_eq!(state.apply(fixture!("command_result"), 0), []);
    }

    #[test]
    fn neuer_titel_beginnt_vorn_ausser_der_anker_ist_schon_neu() {
        let p = playback(&mut full(), fixture!("track_changed"), 1_005_000);
        assert_eq!(p.anchor, Anchor { position_ms: 0, timestamp_ms: 1_005_000, speed: 1.0 });
        assert_eq!(p.track.unwrap().album.id, Id::from_num(0));
        assert_eq!(playback(&mut full(), fixture!("track_changed"), 1_000_100).anchor.position_ms, 45_000);
    }

    #[test]
    fn warteschlange_teilt_alben_und_laesst_folgen_weg() {
        let events = State::default().apply(fixture!("queue_changed"), 0);
        let [EngineEvent::Queue { tracks, own }] = &events[..] else { panic!("{events:?}") };
        assert_eq!(tracks.iter().map(|t| &*t.name).collect::<Vec<_>>(), ["Next Song", "Third Song"]);
        assert!(Arc::ptr_eq(&tracks[0].album, &tracks[1].album));
        assert_eq!(*own, 2, "die Folge aus Autoplay zählt nicht");
    }

    #[test]
    fn warteschlange_trennt_empfehlungen() {
        let entry = |source: &str, id: &str| json!({"source": source, "item": {"uri": format!("spotify:track:{id}"), "decorations": {}}});
        let (a, b, c) = ("6rqhFgbbKwnb9MLmUQDhG6", "2fFlmlePz9hrVMv4LvdQxN", "2JRo0gjbX4GrCqBYdRohoo");
        let own = |upcoming: Value| {
            let text = json!({"type": "queue_changed", "upcoming": upcoming}).to_string();
            match &State::default().apply(&text, 0)[..] {
                [EngineEvent::Queue { tracks, own }] => (tracks.len(), *own),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(own(json!([entry("queue", a), entry("autoplay", b), entry("autoplay", c)])), (3, 1));
        assert_eq!(own(json!([entry("autoplay", a)])), (1, 0));
        // Eine unbekannte Herkunft ist keine Empfehlung.
        assert_eq!(own(json!([entry("context", a), entry("neu", b)])), (2, 2));
    }

    #[test]
    fn abmeldung_leert_den_stand() {
        let mut state = full();
        assert_eq!(state.apply(fixture!("auth_state"), 0), [EngineEvent::Auth { logged_in: true, active: true }]);
        let events = state.apply(r#"{"type":"auth_state","logged_in":false,"is_active":false}"#, 0);
        let empty = Playback { volume: 65, ..Playback::default() };
        assert_eq!(events, [EngineEvent::Auth { logged_in: false, active: false }, EngineEvent::Playback(empty)]);
    }

    #[test]
    fn kaputtes_und_fehlendes_aendert_nichts() {
        let mut state = full();
        let before = state.playback.clone();
        for text in [
            "",
            "{",
            "[]",
            "null",
            "7",
            r#"{"type":7}"#,
            r#"{"type":"brandneu","volume":3}"#,
            r#"{"type":"volume_changed"}"#,
            r#"{"type":"volume_changed","volume":"laut"}"#,
            r#"{"type":"volume_changed","volume":-4}"#,
            r#"{"type":"playback_changed","status":"schwebend"}"#,
            r#"{"type":"track_changed","item":3}"#,
            r#"{"type":"context_changed"}"#,
            r#"{"type":"position_sync","position":[]}"#,
            r#"{"type":"options_changed","options":null}"#,
            r#"{"type":"queue_changed","upcoming":{}}"#,
        ] {
            assert_eq!(state.apply(text, 0), [], "{text}");
        }
        assert_eq!(playback(&mut state, r#"{"type":"playback_state"}"#, 0), before);
        // Leere Entität heißt: gerade nichts.
        let p = playback(&mut state, r#"{"type":"track_changed","item":{"uri":"","entity_type":""}}"#, 0);
        assert_eq!(p.track, None);
        let queue = r#"{"type":"queue_changed","upcoming":[null,{},{"item":{"uri":"spotify:track:kurz"}}]}"#;
        assert_eq!(state.apply(queue, 0), [EngineEvent::Queue { tracks: vec![], own: 0 }]);
    }

    #[test]
    fn folgen_behalten_ihren_namen() {
        let text = r#"{"type":"track_changed","item":{"uri":"spotify:episode:512ojhOuo1ktJprKbVcKyQ",
            "decorations":{"identity":{"name":"Folge 1"},"playback":{"duration_ms":1500.7}}}}"#;
        let t = playback(&mut State::default(), text, 0).track.unwrap();
        assert_eq!((&*t.name, t.id, t.playable, t.duration_ms), ("Folge 1", Id::from_num(0), false, 1500));
    }

    #[test]
    fn kontexte() {
        for liked in ["spotify:user:oliver:collection", "spotify:collection", "spotify:collection:tracks"] {
            assert_eq!(context(liked), Some(Context::Liked), "{liked}");
        }
        let playlist = Some(Context::Uri(uri("spotify:playlist:37i9dQZF1DXcBWIGoYBM5M")));
        assert_eq!(context("spotify:user:spotify:playlist:37i9dQZF1DXcBWIGoYBM5M"), playlist);
        for none in ["", "spotify:webapi:x", "spotify:show:512ojhOuo1ktJprKbVcKyQ", "spotify:user:oliver"] {
            assert_eq!(context(none), None, "{none}");
        }
    }

    #[test]
    fn cover_ohne_bekannte_bild_id_nach_groessenwort() {
        let url = "https://i.scdn.co/image/unbekannt";
        assert_eq!(["small", "default", "large", "xlarge", "neu"].map(|s| cover_px(url, s)), [64, 300, 640, 640, 0]);
        assert_eq!(cover_px("https://i.scdn.co/image/ab67616d00001e02ff", "large"), 300);
        assert_eq!(cover_px("https://i.scdn.co/image/äöüäöüäöüäöü", "small"), 64);
    }

    #[test]
    fn anhalten_friert_die_position_ein() {
        let mut state = full();
        state.playback.anchor = Anchor { position_ms: 1_000, timestamp_ms: 5_000, speed: 1.0 };
        let Some(EngineEvent::Playback(p)) = state.halt(7_000) else { panic!() };
        assert_eq!((p.status, p.here, p.position_ms(99_000)), (PlayStatus::Paused, false, 3_000));
        assert!(p.track.is_some());
        assert_eq!(state.halt(8_000), None);
    }
}
