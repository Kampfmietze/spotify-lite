//! HTTP gegen einen kleinen lokalen Server. Alle Textzeilen sind erfunden.
use super::*;
use lite_core::{AlbumRef, ArtistRef, Covers, Id};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, atomic::AtomicU32, atomic::Ordering},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

/// Pfad mit Abfrage => Status und Inhalt
type Answer = fn(&str) -> (u16, String);

struct Server {
    base: String,
    /// Vollständige Anfrageköpfe
    seen: Arc<Mutex<Vec<String>>>,
}
impl Server {
    async fn start(answer: Answer) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        tokio::spawn(async move {
            loop {
                let (mut s, _) = listener.accept().await.unwrap();
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    head.push(s.read_u8().await.unwrap());
                }
                let head = String::from_utf8(head).unwrap();
                let (code, body) = answer(head.split(' ').nth(1).unwrap());
                log.lock().unwrap().push(head);
                let len = body.len();
                let out = format!("HTTP/1.1 {code} X\r\ncontent-length: {len}\r\nconnection: close\r\n\r\n{body}");
                s.write_all(out.as_bytes()).await.unwrap();
            }
        });
        Self { base, seen }
    }
    fn count(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
}

struct Dir(PathBuf);
impl Dir {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!("lite-lyrics-{}-{n}", std::process::id())))
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn track() -> Track {
    let artist = |n: &str| ArtistRef { id: Id::from_num(1), name: n.into() };
    Track {
        id: Id::from_num(77),
        name: "Blech & Rost?".into(),
        artists: [artist("Die Schrauben"), artist("Zweitstimme")].into(),
        album: Arc::new(AlbumRef { id: Id::from_num(2), name: "Werkstatt".into(), covers: Covers::default() }),
        duration_ms: 180_400,
        explicit: false,
        playable: true,
    }
}
fn synced(text: &str) -> Lyrics {
    Lyrics::Synced(vec![lite_core::LyricLine { at_ms: 1000, text: text.into() }])
}

#[tokio::test]
async fn direkter_treffer_kommt_danach_von_der_platte() {
    let server = Server::start(|_| {
        (200, r#"{"instrumental":false,"syncedLyrics":"[00:01.00]Funken","plainLyrics":"Funken"}"#.into())
    })
    .await;
    let (dir, client) = (Dir::new(), Client::new());
    for _ in 0..2 {
        assert_eq!(fetch_from(&server.base, &client, &dir.0, &track()).await, Ok(synced("Funken")));
    }
    assert_eq!(server.count(), 1);
    let head = server.seen.lock().unwrap()[0].clone();
    assert!(head.starts_with(
        "GET /api/get?track_name=Blech+%26+Rost%3F&artist_name=Die+Schrauben&album_name=Werkstatt&duration=180 "
    ));
    assert!(head.to_lowercase().contains("user-agent: spotify-lite/0.1.0\r\n"));
}

#[tokio::test]
async fn suche_nimmt_nur_passende_laenge_und_lieber_synchronisierte() {
    let server = Server::start(|path| {
        if path.starts_with("/api/get") {
            return (404, "{}".into());
        }
        let hits = r#"[{"duration":190.0,"syncedLyrics":"[00:01.00]zu lang"},
            {"duration":180.4,"plainLyrics":"nur Text"},
            {"duration":182.0,"syncedLyrics":"[00:01.00]weiter weg"},
            {"duration":181.0,"syncedLyrics":"[00:01.00]richtig"},
            {"syncedLyrics":"[00:01.00]ohne Dauer"}]"#;
        (200, hits.into())
    })
    .await;
    let dir = Dir::new();
    assert_eq!(fetch_from(&server.base, &Client::new(), &dir.0, &track()).await, Ok(synced("richtig")));
    let seen = server.seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert!(seen[1].starts_with("GET /api/search?track_name=Blech+%26+Rost%3F&artist_name=Die+Schrauben "));
}

#[tokio::test]
async fn nicht_gefunden_gilt_sieben_tage() {
    let server =
        Server::start(|p| if p.starts_with("/api/get") { (404, "{}".into()) } else { (200, "[]".into()) }).await;
    let (dir, client, t) = (Dir::new(), Client::new(), track());
    for _ in 0..2 {
        assert_eq!(fetch_from(&server.base, &client, &dir.0, &t).await, Ok(Lyrics::Missing));
    }
    assert_eq!(server.count(), 2);
    let now = lite_core::now_ms();
    cache::write(&dir.0, t.id, &Lyrics::Missing, now - cache::MISSING_MS - 1).await;
    assert_eq!(cache::read(&dir.0, t.id, now).await, None);
    assert_eq!(fetch_from(&server.base, &client, &dir.0, &t).await, Ok(Lyrics::Missing));
    assert_eq!(server.count(), 4);
}

#[tokio::test]
async fn funde_bleiben_dauerhaft_und_kaputte_dateien_zaehlen_nicht() {
    let (dir, id) = (Dir::new(), Id::from_num(5));
    for l in [synced("Öl"), Lyrics::Plain("Öl\nund Eisen".into()), Lyrics::Instrumental] {
        cache::write(&dir.0, id, &l, 0).await;
        assert_eq!(cache::read(&dir.0, id, u64::MAX).await, Some(l));
    }
    std::fs::write(cache::path(&dir.0, id), "{kaputt").unwrap();
    assert_eq!(cache::read(&dir.0, id, 0).await, None);
}

#[tokio::test]
async fn netzfehler_werden_nie_gemerkt() {
    let (dir, client, t) = (Dir::new(), Client::new(), track());
    let answers: [Answer; 4] = [
        |_| (500, String::new()),
        |_| (429, String::new()),
        |_| (200, "kein json".into()),
        |p| if p.starts_with("/api/get") { (404, "{}".into()) } else { (503, String::new()) },
    ];
    for answer in answers {
        let server = Server::start(answer).await;
        assert_eq!(fetch_from(&server.base, &client, &dir.0, &t).await, Err(Fault::LyricsOffline));
    }
    assert_eq!(fetch_from("http://127.0.0.1:1", &client, &dir.0, &t).await, Err(Fault::LyricsOffline));
    assert!(!cache::path(&dir.0, t.id).exists());
}

#[test]
fn bevorzugung_je_eintrag() {
    let make = |instrumental, synced: Option<&str>, plain: Option<&str>| Record {
        duration: None,
        instrumental: Some(instrumental),
        synced_lyrics: synced.map(Into::into),
        plain_lyrics: plain.map(Into::into),
    };
    assert_eq!(make(true, Some("[00:01.00]a"), Some("a")).into_lyrics(), Lyrics::Instrumental);
    assert_eq!(make(false, Some("[00:01.00]a"), Some("b")).into_lyrics(), synced("a"));
    assert_eq!(make(false, Some("ohne Stempel"), Some(" b\r\nc\n")).into_lyrics(), Lyrics::Plain("b\nc".into()));
    assert_eq!(make(false, None, Some("  ")).into_lyrics(), Lyrics::Missing);
}

/// Echte Anfragen, nur von Hand: `cargo test -p lite-lyrics -- --ignored --nocapture`.
/// Gibt nur Art und Zeilenzahl aus, nie den Text.
#[tokio::test]
#[ignore = "braucht Netz"]
async fn echt() {
    let dir = Dir::new();
    let titles = [
        ("Bohemian Rhapsody", "Queen", "A Night at the Opera", 354_000),
        ("Gibtsnicht Xqz", "Niemand Xqz", "-", 100_000),
    ];
    for (i, (name, artist, album, duration_ms)) in titles.into_iter().enumerate() {
        let mut t = track();
        t.id = Id::from_num(i as u128);
        t.name = name.into();
        t.artists = [ArtistRef { id: Id::from_num(1), name: artist.into() }].into();
        t.album = Arc::new(AlbumRef { id: Id::from_num(2), name: album.into(), covers: Covers::default() });
        t.duration_ms = duration_ms;
        let start = std::time::Instant::now();
        let kind = match fetch(&Client::new(), &dir.0, &t).await {
            Ok(Lyrics::Synced(l)) => format!("synchronisiert, {} Zeilen", l.len()),
            Ok(Lyrics::Plain(p)) => format!("nur Text, {} Zeilen", p.lines().count()),
            Ok(Lyrics::Instrumental) => "instrumental".into(),
            Ok(Lyrics::Missing) => "nicht gefunden".into(),
            Err(f) => format!("Fehler {f:?}"),
        };
        println!("Titel {i}: {kind}, {} ms", start.elapsed().as_millis());
    }
}
