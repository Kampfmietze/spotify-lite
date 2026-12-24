//! Gegen einen kleinen lokalen HTTP-Server, nie gegen Spotify.
#![allow(clippy::unwrap_used)]
use crate::{
    Api,
    auth::{Auth, Keyring, Secret, TokenStore},
    client::Config,
    crypto, next_offset, page_size,
};
use lite_core::{ApiCmd, ApiEvent, Context, Event, Fault, Id, Kind, Uri};
use reqwest::Url;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, AtomicUsize, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    runtime::Runtime,
};

const CLIENT: &str = "0123456789abcdef0123456789abcdef";

#[derive(Clone, Debug)]
struct Asked {
    method: String,
    path: String,
    query: HashMap<String, String>,
    headers: String,
    body: String,
}
impl Asked {
    fn is(&self, method: &str, path: &str) -> bool {
        self.method == method && self.path == path
    }
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap()
    }
    fn form(&self) -> HashMap<String, String> {
        Url::parse(&format!("http://x/?{}", self.body)).unwrap().query_pairs().into_owned().collect()
    }
    fn offset(&self) -> u32 {
        self.query.get("offset").map_or(0, |o| o.parse().unwrap())
    }
}
struct Reply(u16, &'static str, String);
fn ok(v: Value) -> Reply {
    Reply(200, "", v.to_string())
}
fn status(code: u16, body: &str) -> Reply {
    Reply(code, "", body.into())
}
type Handler = dyn Fn(&Asked) -> Option<Reply> + Send + Sync;

#[derive(Default)]
struct MemoryStore(Mutex<HashMap<String, Secret>>);
impl MemoryStore {
    fn token(&self) -> Option<String> {
        self.0.lock().unwrap().get(CLIENT).map(|s| s.expose().into())
    }
}
impl TokenStore for MemoryStore {
    fn load(&self, id: &str) -> Result<Option<Secret>, ()> {
        Ok(self.0.lock().unwrap().get(id).cloned())
    }
    fn save(&self, id: &str, token: &Secret) -> Result<(), ()> {
        self.0.lock().unwrap().insert(id.into(), token.clone());
        Ok(())
    }
    fn delete(&self, id: &str) -> Result<(), ()> {
        self.0.lock().unwrap().remove(id);
        Ok(())
    }
}

struct Rig {
    rt: Runtime,
    api: Option<Api>,
    events: mpsc::Receiver<ApiEvent>,
    asked: Arc<Mutex<Vec<Asked>>>,
    store: Arc<MemoryStore>,
    dir: PathBuf,
    base: String,
    /// Höchste Zahl gleichzeitiger Anfragen
    peak: Arc<AtomicUsize>,
}
impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Antworten, die fast jeder Test braucht: Token und Konto.
fn basics(a: &Asked) -> Option<Reply> {
    match &*a.path {
        "/api/token" => Some(ok(json!({ "access_token": "ZUGANG-1", "token_type": "Bearer", "expires_in": 3600 }))),
        "/me" => Some(ok(json!({ "id": "oliver", "display_name": "Oliver" }))),
        _ => None,
    }
}

impl Rig {
    /// `token`: Refresh-Token, das schon in der Ablage liegt.
    fn new(token: Option<&str>, handler: impl Fn(&Asked) -> Option<Reply> + Send + Sync + 'static) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("lite-api-test-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Arc::new(MemoryStore::default());
        if let Some(t) = token {
            store.save(CLIENT, &Secret::new(t)).unwrap();
        }
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let (asked, peak) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicUsize::new(0)));
        let listener = rt.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        rt.spawn(serve(listener, asked.clone(), peak.clone(), Arc::new(handler)));
        let mut rig = Self { rt, api: None, events: mpsc::channel().1, asked, store, dir, base, peak };
        rig.start(|_| {});
        rig
    }
    /// Startet die App neu, mit demselben Plattenspeicher und derselben Ablage.
    fn start(&mut self, change: impl FnOnce(&mut Config)) {
        self.api = None;
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let sink: lite_core::Sink = Arc::new(move |e| {
            if let Event::Api(e) = e {
                let _ = tx.lock().unwrap().send(e);
            }
        });
        let mut config = Config {
            api: self.base.clone(),
            accounts: self.base.clone(),
            redirect_port: 0,
            sign_in_limit: Duration::from_secs(20),
            pause: Duration::from_millis(10),
        };
        change(&mut config);
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let id = Some(CLIENT.into());
        let store = self.store.clone();
        self.api = Some(Api::start_with(self.rt.handle(), client, self.dir.clone(), id, sink, config, store));
        self.events = rx;
    }
    fn send(&self, cmd: ApiCmd) {
        self.api.as_ref().unwrap().send(cmd);
    }
    fn next(&self) -> ApiEvent {
        self.events.recv_timeout(Duration::from_secs(20)).expect("kein Ereignis")
    }
    fn quiet(&self) {
        let more = self.events.recv_timeout(Duration::from_millis(300));
        assert!(more.is_err(), "unerwartet: {more:?}");
    }
    fn signed_in(self) -> Self {
        assert!(matches!(self.next(), ApiEvent::SignedIn(me) if &*me.id == "oliver" && me.premium.is_none()));
        self
    }
    fn count(&self, method: &str, path: &str) -> usize {
        self.asked.lock().unwrap().iter().filter(|a| a.is(method, path)).count()
    }
    fn last(&self, method: &str, path: &str) -> Asked {
        self.asked.lock().unwrap().iter().rfind(|a| a.is(method, path)).expect("keine Anfrage").clone()
    }
    fn get(&self, url: &str) -> String {
        self.rt.block_on(async { reqwest::get(url).await.unwrap().text().await.unwrap() })
    }
}

async fn serve(listener: TcpListener, asked: Arc<Mutex<Vec<Asked>>>, peak: Arc<AtomicUsize>, handler: Arc<Handler>) {
    let open = Arc::new(AtomicUsize::new(0));
    loop {
        let (stream, _) = listener.accept().await.unwrap();
        let (asked, handler, open, peak) = (asked.clone(), handler.clone(), open.clone(), peak.clone());
        tokio::spawn(async move {
            peak.fetch_max(open.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            let _ = answer(stream, asked, handler, open).await;
        });
    }
}
async fn answer(
    mut stream: TcpStream,
    asked: Arc<Mutex<Vec<Asked>>>,
    handler: Arc<Handler>,
    open: Arc<AtomicUsize>,
) -> std::io::Result<()> {
    let mut raw = Vec::new();
    let end = loop {
        stream.read_buf(&mut raw).await?;
        if let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let headers = String::from_utf8_lossy(&raw[..end]).to_lowercase();
    let length = headers.lines().find_map(|l| l.strip_prefix("content-length: ")?.trim().parse().ok()).unwrap_or(0);
    while raw.len() < end + length {
        stream.read_buf(&mut raw).await?;
    }
    let head = String::from_utf8_lossy(&raw[..end]).into_owned();
    let mut line = head.lines().next().unwrap().split(' ');
    let (method, target) = (line.next().unwrap().to_owned(), line.next().unwrap());
    let url = Url::parse(&format!("http://x{target}")).unwrap();
    let ask = Asked {
        method,
        path: url.path().into(),
        query: url.query_pairs().into_owned().collect(),
        headers: head,
        body: String::from_utf8_lossy(&raw[end..]).into_owned(),
    };
    asked.lock().unwrap().push(ask.clone());
    // Etwas Dauer, damit sich gleichzeitige Anfragen auch überschneiden.
    tokio::time::sleep(Duration::from_millis(15)).await;
    let Reply(code, extra, body) = handler(&ask).or_else(|| basics(&ask)).unwrap_or(status(404, "{}"));
    let text = format!(
        "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nConnection: close\r\n{extra}Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    open.fetch_sub(1, Ordering::SeqCst);
    stream.write_all(text.as_bytes()).await?;
    stream.shutdown().await
}

fn id(n: u32) -> Id {
    Id::from_num(u128::from(n) + 1)
}
fn uri(kind: Kind, n: u32) -> Uri {
    Uri::new(kind, id(n))
}
fn song(n: u32) -> Value {
    json!({
        "id": id(n).to_string(), "uri": uri(Kind::Track, n).to_string(), "type": "track", "name": format!("Titel {n}"),
        "duration_ms": 1000 + n, "explicit": n == 1, "available_markets": ["DE"],
        "artists": [{ "id": id(900).to_string(), "name": "Mira Sol" }, { "id": null, "name": "Ohne ID" }],
        "album": album(n / 10),
    })
}
fn album(n: u32) -> Value {
    json!({
        "id": id(5000 + n).to_string(), "name": format!("Album {n}"), "release_date": "2019-04-05",
        "artists": [{ "id": id(900).to_string(), "name": "Mira Sol" }],
        "images": [{ "url": "https://i/640", "width": 640, "height": 640 }, { "url": "https://i/x", "width": null, "height": null }],
    })
}
/// Seite wie bei Spotify, geschnitten aus allen Zeilen.
fn page(rows: &[Value], offset: u32, limit: u32) -> Value {
    let (from, to) = ((offset as usize).min(rows.len()), ((offset + limit) as usize).min(rows.len()));
    let next = (to < rows.len()).then_some("https://api.spotify.com/v1/weiter");
    json!({ "items": rows[from..to], "next": next, "offset": offset, "limit": limit, "total": rows.len() })
}
fn playlist(n: u32, owner: &str, snapshot: &str) -> Value {
    json!({
        "id": id(n).to_string(), "name": format!("Liste {n}"), "images": null, "collaborative": false,
        "owner": { "id": owner, "display_name": "Jemand" }, "snapshot_id": snapshot,
    })
}
fn tracks(of: Context, offset: u32) -> ApiCmd {
    ApiCmd::Tracks { of, offset }
}
fn loaded(e: ApiEvent) -> (u32, lite_core::TrackPage) {
    match e {
        ApiEvent::Tracks { offset, page: Ok(page), .. } => (offset, page),
        other => panic!("{other:?}"),
    }
}

// Anmeldung

fn browser(rig: &Rig) -> (String, HashMap<String, String>) {
    let ApiEvent::OpenBrowser(url) = rig.next() else { panic!("Browser fehlt") };
    let url = Url::parse(&url).unwrap();
    assert_eq!(url.path(), "/authorize");
    let q: HashMap<_, _> = url.query_pairs().into_owned().collect();
    (q["redirect_uri"].clone(), q)
}
fn tokens(refresh: &str) -> Reply {
    ok(json!({ "access_token": "ZUGANG-1", "refresh_token": refresh, "expires_in": 3600 }))
}

#[test]
fn anmeldung_mit_falschem_state() {
    let rig = Rig::new(None, |a| (a.path == "/api/token").then(|| tokens("DAUER-1")));
    assert_eq!(rig.next(), ApiEvent::SignedOut(None));
    rig.send(ApiCmd::SignIn { client_id: CLIENT.into() });
    let (redirect, q) = browser(&rig);
    assert!(redirect.starts_with("http://127.0.0.1:") && redirect.ends_with("/callback"), "{redirect}");
    assert_eq!((&*q["code_challenge_method"], &*q["response_type"], &*q["client_id"]), ("S256", "code", CLIENT));
    assert_eq!(q["scope"].split(' ').count(), 12);

    // Eine vorab geöffnete Verbindung, das Symbol, ein fremder `state`: nichts davon beendet den Versuch.
    let port = Url::parse(&redirect).unwrap().port().unwrap();
    let _idle = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    rig.get(&format!("http://127.0.0.1:{port}/favicon.ico"));
    let page = rig.get(&format!("{redirect}?code=FREMD&state=falsch"));
    assert!(page.contains("gehört nicht zum laufenden Versuch"));
    assert_eq!(rig.count("POST", "/api/token"), 0);
    rig.quiet();

    let page = rig.get(&format!("{redirect}?code=CODE-1&state={}", q["state"]));
    assert!(page.contains("Angemeldet. Du kannst dieses Fenster schließen."));
    let rig = rig.signed_in();
    let form = rig.last("POST", "/api/token").form();
    assert_eq!((&*form["code"], &*form["redirect_uri"], &*form["client_id"]), ("CODE-1", &*redirect, CLIENT));
    assert_eq!(crypto::base64url(&crypto::sha256(form["code_verifier"].as_bytes())), q["code_challenge"]);
    assert!(!form.contains_key("client_secret"));
    assert_eq!(rig.store.token().as_deref(), Some("DAUER-1"));
    // Der Listener nimmt nach der einen Anfrage nichts mehr an.
    assert!(std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(1)).is_err());
}

#[test]
fn anmeldung_abgelehnt_abgelaufen_und_ersetzt() {
    let mut rig = Rig::new(None, |a| (a.path == "/api/token").then(|| tokens("DAUER-1")));
    assert_eq!(rig.next(), ApiEvent::SignedOut(None));
    rig.send(ApiCmd::SignIn { client_id: CLIENT.into() });
    let (first, _) = browser(&rig);
    rig.send(ApiCmd::SignIn { client_id: CLIENT.into() });
    let (second, q) = browser(&rig);
    let port = Url::parse(&first).unwrap().port().unwrap();
    assert!(std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(1)).is_err());
    let page = rig.get(&format!("{second}?error=access_denied&state={}", q["state"]));
    assert!(page.contains("nicht geklappt"));
    assert!(matches!(rig.next(), ApiEvent::SignedOut(Some(Fault::Other(_)))));

    rig.start(|c| c.sign_in_limit = Duration::from_millis(100));
    assert_eq!(rig.next(), ApiEvent::SignedOut(None));
    rig.send(ApiCmd::SignIn { client_id: CLIENT.into() });
    browser(&rig);
    assert!(matches!(rig.next(), ApiEvent::SignedOut(Some(Fault::Other(_)))));
    rig.send(ApiCmd::SignIn { client_id: " ".into() });
    assert!(matches!(rig.next(), ApiEvent::SignedOut(Some(Fault::Other(_)))));
}

#[test]
fn gescheiterte_neuanmeldung_laesst_alte_sitzung_bestehen() {
    let mut rig = Rig::new(Some("DAUER-0"), |_| None).signed_in();
    rig.start(|c| c.sign_in_limit = Duration::from_millis(100));
    let rig = rig.signed_in();
    rig.send(ApiCmd::SignIn { client_id: CLIENT.into() });
    browser(&rig);
    assert!(matches!(rig.next(), ApiEvent::Failed { cmd: ApiCmd::SignIn { .. }, .. }));
    assert_eq!(rig.store.token().as_deref(), Some("DAUER-0"));
    rig.send(ApiCmd::SignOut);
    assert_eq!(rig.next(), ApiEvent::SignedOut(None));
    assert_eq!(rig.store.token(), None);
    assert!(!rig.dir.join("api").exists(), "Zwischenspeicher bleibt nach dem Abmelden liegen");
}

#[test]
fn start_erneuert_still_und_uebernimmt_neues_token() {
    let rig = Rig::new(Some("DAUER-0"), |a| (a.path == "/api/token").then(|| tokens("DAUER-1"))).signed_in();
    let form = rig.last("POST", "/api/token").form();
    assert_eq!((&*form["grant_type"], &*form["refresh_token"]), ("refresh_token", "DAUER-0"));
    assert_eq!(rig.store.token().as_deref(), Some("DAUER-1"));
    assert!(rig.last("GET", "/me").headers.to_lowercase().contains("authorization: bearer zugang-1"));
}

#[test]
fn widerrufenes_token_meldet_ab() {
    let bad = |a: &Asked| (a.path == "/api/token").then(|| status(400, r#"{"error":"invalid_grant"}"#));
    let rig = Rig::new(Some("DAUER-0"), bad);
    assert_eq!(rig.next(), ApiEvent::SignedOut(Some(Fault::SignedOut)));
    assert_eq!(rig.store.token(), None);
    rig.quiet();
    rig.send(ApiCmd::Devices);
    assert_eq!(rig.next(), ApiEvent::Devices(Err(Fault::SignedOut)));
}

#[test]
fn unbekannte_client_id_behaelt_das_token() {
    let bad = |a: &Asked| (a.path == "/api/token").then(|| status(400, r#"{"error":"invalid_client"}"#));
    let rig = Rig::new(Some("DAUER-0"), bad);
    assert!(matches!(rig.next(), ApiEvent::SignedOut(Some(Fault::Other(_)))));
    assert!(rig.store.token().is_some());
}

#[test]
fn start_ohne_netz_ist_kein_abmelden() {
    let mut rig = Rig::new(Some("DAUER-0"), |_| None).signed_in();
    let offline = |c: &mut Config| {
        c.api = "http://127.0.0.1:9".into();
        c.accounts = c.api.clone();
    };
    rig.start(offline);
    let mut rig = rig.signed_in();
    rig.send(ApiCmd::Devices);
    assert_eq!(rig.next(), ApiEvent::Devices(Err(Fault::Offline)));
    // Ohne gemerktes Konto bleibt es still, Befehle melden den Grund.
    std::fs::remove_dir_all(rig.dir.join("api")).unwrap();
    rig.start(offline);
    rig.send(ApiCmd::Devices);
    assert_eq!(rig.next(), ApiEvent::Devices(Err(Fault::Offline)));
    rig.quiet();
    assert!(rig.store.token().is_some());
}

// Eine Anfrage

#[test]
fn bei_401_einmal_erneuern() {
    let count = AtomicU32::new(0);
    let rig = Rig::new(Some("DAUER-0"), move |a| match &*a.path {
        "/api/token" => {
            let n = count.fetch_add(1, Ordering::SeqCst);
            Some(ok(json!({ "access_token": format!("ZUGANG-{n}"), "expires_in": 3600 })))
        }
        "/me/player/devices" if a.headers.contains("ZUGANG-0") => Some(status(401, "{}")),
        "/me/player/devices" => Some(ok(json!({ "devices": [] }))),
        "/me/library/contains" => Some(status(401, "{}")),
        _ => None,
    })
    .signed_in();
    // Zwei Anfragen mit demselben alten Token tauschen es nur einmal.
    rig.send(ApiCmd::Devices);
    rig.send(ApiCmd::Devices);
    assert_eq!(rig.next(), ApiEvent::Devices(Ok(vec![])));
    assert_eq!(rig.next(), ApiEvent::Devices(Ok(vec![])));
    assert_eq!(rig.count("POST", "/api/token"), 2);
    rig.send(ApiCmd::CheckSaved(vec![uri(Kind::Track, 1)]));
    assert!(matches!(rig.next(), ApiEvent::Failed { fault: Fault::SignedOut, .. }));
    assert_eq!(rig.count("GET", "/me/library/contains"), 2);
}

#[test]
fn kurze_drosselung_wartet_lange_meldet() {
    let hits = AtomicU32::new(0);
    let rig = Rig::new(Some("DAUER-0"), move |a| match &*a.path {
        "/me/player/devices" if hits.fetch_add(1, Ordering::SeqCst) == 0 => {
            Some(Reply(429, "Retry-After: 1\r\n", r#"{"error":{"status":429}}"#.into()))
        }
        "/me/player/devices" => Some(ok(json!({ "devices": [] }))),
        "/search" => Some(Reply(429, "Retry-After: 30\r\n", r#"{"error":{"status":429}}"#.into())),
        _ => None,
    })
    .signed_in();
    let start = Instant::now();
    rig.send(ApiCmd::Devices);
    assert_eq!(rig.next(), ApiEvent::Devices(Ok(vec![])));
    assert!(start.elapsed() >= Duration::from_secs(1));
    rig.send(ApiCmd::Search { query: "a".into(), offset: 0 });
    assert!(matches!(rig.next(), ApiEvent::Search { results: Err(Fault::Throttled(30)), .. }));
    // Jetzt wartet alles, ohne Spotify weiter zu fragen.
    rig.send(ApiCmd::Devices);
    assert!(matches!(rig.next(), ApiEvent::Devices(Err(Fault::Throttled(29 | 30)))));
    assert_eq!(rig.count("GET", "/me/player/devices"), 2);
}

#[test]
fn erschoepftes_kontingent_sperrt_nur_seine_gruppe() {
    let rig = Rig::new(Some("DAUER-0"), |a| match &*a.path {
        "/search" => Some(Reply(429, "Retry-After: 1\r\n", r#"{"error":{"reason":"QUOTA_EXCEEDED"}}"#.into())),
        "/me/player/devices" => Some(ok(json!({ "devices": [] }))),
        _ => None,
    })
    .signed_in();
    rig.send(ApiCmd::Search { query: "a".into(), offset: 0 });
    assert!(matches!(rig.next(), ApiEvent::Search { results: Err(Fault::Throttled(1)), .. }));
    assert_eq!(rig.count("GET", "/search"), 1);
    rig.send(ApiCmd::Devices);
    assert_eq!(rig.next(), ApiEvent::Devices(Ok(vec![])));
}

#[test]
fn serverfehler_wiederholen() {
    let hits = AtomicU32::new(0);
    let rig = Rig::new(Some("DAUER-0"), move |a| match (&*a.method, &*a.path) {
        (_, "/me/player/devices") if hits.fetch_add(1, Ordering::SeqCst) < 2 => Some(status(502, "")),
        (_, "/me/player/devices") => Some(ok(json!({ "devices": [] }))),
        _ => (a.path != "/me" && a.path != "/api/token").then(|| status(503, "kaputt")),
    })
    .signed_in();
    rig.send(ApiCmd::Devices);
    assert_eq!(rig.next(), ApiEvent::Devices(Ok(vec![])));
    rig.send(ApiCmd::Search { query: "a".into(), offset: 0 });
    assert!(matches!(rig.next(), ApiEvent::Search { results: Err(Fault::Server), .. }));
    assert_eq!(rig.count("GET", "/search"), 3);
    // Speichern darf einmal wiederholt werden, Anlegen gar nicht: Es könnte schon geschehen sein.
    let cmd = ApiCmd::SetSaved { uris: vec![uri(Kind::Track, 1)], saved: true };
    rig.send(cmd.clone());
    assert_eq!(rig.next(), ApiEvent::Failed { cmd, fault: Fault::Server });
    assert_eq!(rig.count("PUT", "/me/library"), 2);
    rig.send(ApiCmd::CreatePlaylist { name: "Neu".into() });
    assert!(matches!(rig.next(), ApiEvent::Failed { fault: Fault::Server, .. }));
    assert_eq!(rig.count("POST", "/me/playlists"), 1);
}

#[test]
fn leere_und_kaputte_antworten() {
    let rig = Rig::new(Some("DAUER-0"), |a| match &*a.path {
        "/me/player/devices" => Some(status(200, "")),
        "/search" => Some(status(200, r#"{"tracks":{"items":[{"uri":"#)),
        "/me/tracks" => Some(ok(json!({ "items": [], "total": 0, "next": null }))),
        p if p.starts_with("/artists/") => Some(status(200, "<html>Wartung</html>")),
        p if p.starts_with("/playlists/") => Some(ok(json!({}))),
        _ => None,
    })
    .signed_in();
    rig.send(ApiCmd::Devices);
    assert!(matches!(rig.next(), ApiEvent::Devices(Err(Fault::Other(_)))));
    rig.send(ApiCmd::Search { query: "a".into(), offset: 0 });
    assert!(matches!(rig.next(), ApiEvent::Search { results: Err(Fault::Other(_)), .. }));
    rig.send(ApiCmd::Artist(id(1)));
    assert!(matches!(rig.next(), ApiEvent::Artist { page: Err(Fault::Other(_)), .. }));
    rig.send(tracks(Context::Liked, 0));
    let (_, page) = loaded(rig.next());
    assert_eq!((page.total, page.tracks.len(), &*page.by), (0, 0, "Oliver"));
    rig.send(tracks(Context::Uri(uri(Kind::Playlist, 1)), 0));
    assert_eq!(loaded(rig.next()).1.total, 0);
}

// Listen

#[test]
fn bibliothek_blaettert_und_meldet_erst_die_platte() {
    let mut rig = Rig::new(Some("DAUER-0"), |a| match &*a.path {
        "/me/playlists" => {
            let mut rows: Vec<Value> =
                (0..120).map(|n| playlist(n, if n == 3 { "oliver" } else { "x" }, "s")).collect();
            rows[7] = Value::Null;
            Some(ok(page(&rows, a.offset(), 50)))
        }
        "/me/albums" => {
            let rows: Vec<Value> = (0..51).map(|n| json!({ "album": album(n) })).collect();
            Some(ok(page(&rows, a.offset(), 50)))
        }
        "/me/following" => {
            let artist = |n: u32| json!({ "id": id(n).to_string(), "name": format!("Künstler {n}") });
            Some(ok(match a.query.get("after") {
                None => json!({ "artists": { "items": [artist(1), artist(2)], "cursors": { "after": "weiter" } } }),
                Some(c) if c == "weiter" => {
                    json!({ "artists": { "items": [artist(3)], "cursors": { "after": null } } })
                }
                _ => return None,
            }))
        }
        _ => None,
    })
    .signed_in();
    rig.send(ApiCmd::Library);
    let ApiEvent::Library(Ok(first)) = rig.next() else { panic!() };
    assert_eq!((first.playlists.len(), first.albums.len(), first.artists.len()), (119, 51, 3));
    assert_eq!(first.playlists.iter().filter(|p| p.editable).count(), 1);
    assert_eq!((&*first.playlists[0].sub, &*first.albums[0].sub), ("Jemand", "Mira Sol"));
    assert!(rig.peak.load(Ordering::SeqCst) <= 4);
    rig.quiet();
    rig.start(|_| {});
    let rig = rig.signed_in();
    rig.send(ApiCmd::Library);
    let before = rig.count("GET", "/me/playlists");
    assert_eq!(rig.next(), ApiEvent::Library(Ok(first.clone())), "Stand von der Platte");
    assert!(rig.count("GET", "/me/playlists") <= before + 1);
    assert_eq!(rig.next(), ApiEvent::Library(Ok(first)));
}

#[test]
fn hoechstens_vier_gleichzeitig() {
    let rig = Rig::new(Some("DAUER-0"), |a| {
        a.path.starts_with("/albums/").then(|| {
            let mut full = album(1);
            full["tracks"] = page(&[song(1)], 0, 50);
            ok(full)
        })
    })
    .signed_in();
    for n in 0..20 {
        rig.send(tracks(Context::Uri(uri(Kind::Album, n)), 0));
    }
    for _ in 0..20 {
        loaded(rig.next());
    }
    let peak = rig.peak.load(Ordering::SeqCst);
    assert!((2..=4).contains(&peak), "{peak}");
}

#[test]
fn startseite_ohne_doppelte() {
    let rig = Rig::new(Some("DAUER-0"), |a| match &*a.path {
        "/me/player/recently-played" => {
            let row = |n| json!({ "track": song(n), "played_at": "2026-12-01T10:00:00Z" });
            Some(ok(json!({ "items": [row(1), row(2), row(1)], "next": null })))
        }
        "/me/top/artists" => Some(ok(page(&[json!({ "id": id(900).to_string(), "name": "Mira Sol" })], 0, 20))),
        "/me/top/tracks" => Some(ok(page(&[song(2), song(3)], 0, 20))),
        _ => None,
    })
    .signed_in();
    rig.send(ApiCmd::Home);
    let ApiEvent::Home(Ok(home)) = rig.next() else { panic!() };
    assert_eq!((home.recent.len(), home.top_artists.len(), home.top_tracks.len()), (2, 1, 2));
    assert!(Arc::ptr_eq(&home.recent[0].album, &home.top_tracks[1].album), "Alben werden geteilt");
    rig.send(ApiCmd::Home);
    assert_eq!(rig.next(), ApiEvent::Home(Ok(home)));
    rig.quiet();
}

#[test]
fn gesuchte_titel_ueberleben_den_neustart_aber_nicht_das_abmelden() {
    let mut rig = Rig::new(Some("DAUER-0"), |a| match &*a.path {
        "/me/top/tracks" => Some(ok(page(&[song(2), song(3)], 0, 20))),
        "/me/player/recently-played" | "/me/top/artists" => Some(ok(page(&[], 0, 20))),
        _ => None,
    })
    .signed_in();
    rig.send(ApiCmd::Searched);
    assert_eq!(rig.next(), ApiEvent::Searched(Vec::new()));
    rig.send(ApiCmd::Home);
    let ApiEvent::Home(Ok(home)) = rig.next() else { panic!() };
    rig.send(ApiCmd::KeepSearched(home.top_tracks.clone()));
    let kept = |rig: &Rig| {
        rig.send(ApiCmd::Searched);
        rig.next()
    };
    // Das Schreiben läuft nebenher.
    let until = Instant::now() + Duration::from_secs(5);
    while kept(&rig) != ApiEvent::Searched(home.top_tracks.clone()) {
        assert!(Instant::now() < until);
    }
    rig.start(|_| {});
    let rig = rig.signed_in();
    assert_eq!(kept(&rig), ApiEvent::Searched(home.top_tracks));
    rig.send(ApiCmd::SignOut);
    assert_eq!(rig.next(), ApiEvent::SignedOut(None));
    assert_eq!(kept(&rig), ApiEvent::Searched(Vec::new()));
}

#[test]
fn playlist_mit_lokalen_dateien_und_zwischenspeicher() {
    let snapshot = Arc::new(Mutex::new("s1".to_owned()));
    let current = snapshot.clone();
    let list = uri(Kind::Playlist, 7);
    let (details, items) = (format!("/playlists/{}", list.id), format!("/playlists/{}/items", list.id));
    let (d, i) = (details.clone(), items.clone());
    let mut rig = Rig::new(Some("DAUER-0"), move |a| {
        if a.path == d {
            return Some(ok(playlist(7, "oliver", &current.lock().unwrap())));
        }
        (a.path == i).then(|| {
            let mut rows: Vec<Value> = (0..230).map(|n| json!({ "is_local": false, "item": song(n) })).collect();
            rows[3] = json!({ "is_local": true, "item": { "id": null, "uri": "spotify:local:a:b:c:10", "name": "Lokal", "album": { "id": null, "images": [] }, "artists": [{ "id": null, "name": "b" }] } });
            rows[4] = json!({ "is_local": false, "item": { "uri": format!("spotify:episode:{}", id(4)), "type": "episode", "name": "Folge" } });
            rows[5] = json!({ "is_local": false, "item": null });
            rows[6]["item"]["restrictions"] = json!({ "reason": "market" });
            assert_eq!(a.query["limit"], "100");
            assert!(a.query["fields"].contains("item(uri,name"));
            ok(page(&rows, a.offset(), 100))
        })
    })
    .signed_in();
    let of = Context::Uri(list);
    rig.send(tracks(of, 0));
    let (offset, first) = loaded(rig.next());
    assert_eq!((offset, first.total, first.tracks.len()), (0, 230, 97));
    assert_eq!((&*first.name, &*first.by, first.editable), ("Liste 7", "Jemand", true));
    assert!(!first.tracks[3].playable && first.tracks[4].playable);
    assert_eq!(first.tracks[0].artists.len(), 1, "Künstler ohne ID fallen weg");
    assert!(Arc::ptr_eq(&first.tracks[0].album, &first.tracks[1].album));

    // Wer die geladenen Titel zählt (97), landet trotzdem auf der nächsten Seite.
    rig.send(tracks(of, 97));
    let (offset, second) = loaded(rig.next());
    assert_eq!((offset, second.tracks.len(), &*second.name), (100, 100, "Liste 7"));
    assert_eq!(next_offset(of, 100, second.total), Some(200));
    assert_eq!(next_offset(of, 200, second.total), None);
    rig.send(tracks(of, 200));
    assert_eq!(loaded(rig.next()).1.tracks.len(), 30);
    assert_eq!((rig.count("GET", &details), rig.count("GET", &items)), (1, 3));

    // Neustart, gleicher Stand: nur die Details, keine Titel.
    rig.start(|_| {});
    let mut rig = rig.signed_in();
    rig.send(tracks(of, 0));
    assert_eq!(loaded(rig.next()).1, first);
    assert_eq!((rig.count("GET", &details), rig.count("GET", &items)), (2, 3));

    // Ohne Netz gilt der gespeicherte Stand.
    rig.start(|c| c.api = "http://127.0.0.1:9".into());
    let mut rig = rig.signed_in();
    rig.send(tracks(of, 100));
    assert_eq!(loaded(rig.next()).1.tracks.len(), 100);

    // Neuer Stand: neu laden.
    *snapshot.lock().unwrap() = "s2".into();
    rig.start(|_| {});
    let rig = rig.signed_in();
    rig.send(tracks(of, 0));
    loaded(rig.next());
    assert_eq!(rig.count("GET", &items), 4);
}

#[test]
fn spotifys_eigene_playlists_gibt_es_nicht() {
    let rig = Rig::new(Some("DAUER-0"), |_| None).signed_in();
    rig.send(tracks(Context::Uri(uri(Kind::Playlist, 1)), 0));
    assert!(matches!(rig.next(), ApiEvent::Tracks { page: Err(Fault::NotAvailable), .. }));
}

#[test]
fn langes_album_und_tagesspeicher() {
    let of = uri(Kind::Album, 5);
    let (full, more) = (format!("/albums/{}", of.id), format!("/albums/{}/tracks", of.id));
    let (f, m) = (full.clone(), more.clone());
    let rig = Rig::new(Some("DAUER-0"), move |a| {
        let rows: Vec<Value> = (0..70)
            .map(|n| {
                let mut s = song(n);
                s.as_object_mut().unwrap().remove("album");
                s
            })
            .collect();
        if a.path == f {
            let mut all = album(5);
            all["tracks"] = page(&rows, 0, 50);
            return Some(ok(all));
        }
        (a.path == m).then(|| ok(page(&rows, a.offset(), 50)))
    })
    .signed_in();
    let of = Context::Uri(of);
    assert_eq!(page_size(of), 50);
    rig.send(tracks(of, 0));
    let (_, first) = loaded(rig.next());
    assert_eq!((first.total, first.tracks.len(), first.year, first.by_artist), (70, 50, Some(2019), Some(id(900))));
    rig.send(tracks(of, 50));
    let (_, second) = loaded(rig.next());
    assert_eq!((second.total, second.tracks.len(), &*second.name), (70, 20, "Album 5"));
    rig.send(tracks(of, 0));
    assert_eq!(loaded(rig.next()).1, first);
    assert_eq!((rig.count("GET", &full), rig.count("GET", &more)), (1, 1));
}

#[test]
fn kuenstler_in_zehnerschritten() {
    let path = format!("/artists/{}/albums", id(900));
    let p = path.clone();
    let rig = Rig::new(Some("DAUER-0"), move |a| {
        if a.path == p {
            let rows: Vec<Value> = (0..25).map(album).collect();
            assert_eq!(a.query["limit"], "10");
            return Some(ok(page(&rows, a.offset(), 10)));
        }
        a.path.starts_with("/artists/").then(|| ok(json!({ "id": id(900).to_string(), "name": "Mira Sol" })))
    })
    .signed_in();
    for _ in 0..2 {
        rig.send(ApiCmd::Artist(id(900)));
        let ApiEvent::Artist { page: Ok(page), .. } = rig.next() else { panic!() };
        assert_eq!((&*page.name, page.albums.len()), ("Mira Sol", 25));
    }
    assert_eq!(rig.count("GET", &path), 3, "zweites Mal von der Platte");
}

#[test]
fn suche_verwirft_veraltetes() {
    let rig = Rig::new(Some("DAUER-0"), |a| {
        (a.path == "/search").then(|| {
            assert_eq!(a.query["limit"], "10");
            let rows: Vec<Value> = (0..25).map(song).collect();
            ok(json!({
                "tracks": page(&rows, a.offset(), 10),
                "playlists": { "items": [null, playlist(1, "oliver", "s")], "next": null, "total": 2 },
            }))
        })
    })
    .signed_in();
    rig.send(ApiCmd::Search { query: "mi".into(), offset: 0 });
    rig.send(ApiCmd::Search { query: "mira".into(), offset: 0 });
    rig.send(ApiCmd::Search { query: "mira".into(), offset: 20 });
    let mut seen = Vec::new();
    for _ in 0..2 {
        let ApiEvent::Search { query, offset, results: Ok(r) } = rig.next() else { panic!() };
        assert_eq!(&*query, "mira");
        assert_eq!((r.playlists.len(), r.playlists[0].editable), (1, true));
        seen.push((offset, r.tracks.len(), r.more));
    }
    seen.sort_unstable();
    assert_eq!(seen, [(0, 10, true), (20, 5, false)]);
    rig.quiet();
}

// Ändern und abspielen

#[test]
fn speichern_in_bloecken() {
    let puts = AtomicU32::new(0);
    let rig = Rig::new(Some("DAUER-0"), move |a| {
        let n = a.query.get("uris").map_or(0, |u| u.split(',').count());
        assert!(n <= 40);
        match (&*a.method, &*a.path) {
            ("GET", "/me/library/contains") => Some(ok(json!(vec![n == 40; n]))),
            ("PUT", "/me/library") if puts.fetch_add(1, Ordering::SeqCst) == 1 => Some(status(400, "{}")),
            ("PUT" | "DELETE", "/me/library") => Some(status(200, "")),
            _ => None,
        }
    })
    .signed_in();
    let uris: Vec<Uri> = (0..50).map(|n| uri(Kind::Track, n)).collect();
    rig.send(ApiCmd::CheckSaved(uris.clone()));
    assert_eq!(rig.next(), ApiEvent::Saved(uris[..40].iter().map(|u| (*u, true)).collect()));
    assert_eq!(rig.next(), ApiEvent::Saved(uris[40..].iter().map(|u| (*u, false)).collect()));
    rig.send(ApiCmd::SetSaved { uris: uris.clone(), saved: true });
    assert_eq!(rig.next(), ApiEvent::Saved(uris[..40].iter().map(|u| (*u, true)).collect()));
    let ApiEvent::Failed { cmd: ApiCmd::SetSaved { uris: rest, saved: true }, .. } = rig.next() else { panic!() };
    assert_eq!(rest, uris[40..]);
    assert!(rig.last("PUT", "/me/library").headers.to_lowercase().contains("content-length: 0"));
    let list = uri(Kind::Playlist, 1);
    rig.send(ApiCmd::Unfollow(list));
    assert_eq!(rig.next(), ApiEvent::Saved(vec![(list, false)]));
    assert_eq!(rig.last("DELETE", "/me/library").query["uris"], list.to_string());
}

#[test]
fn playlists_aendern() {
    let list = id(7);
    let (details, items) = (format!("/playlists/{list}"), format!("/playlists/{list}/items"));
    let (d, i) = (details.clone(), items.clone());
    let rig = Rig::new(Some("DAUER-0"), move |a| match &*a.method {
        "POST" if a.path == "/me/playlists" => Some(Reply(201, "", playlist(8, "oliver", "s").to_string())),
        "POST" if a.path == i => Some(status(201, r#"{"snapshot_id":"s2"}"#)),
        "DELETE" if a.path == i => Some(status(403, "{}")),
        "PUT" if a.path == d => Some(status(200, "")),
        _ => None,
    })
    .signed_in();
    rig.send(ApiCmd::CreatePlaylist { name: " Abend ".into() });
    let ApiEvent::PlaylistCreated(item) = rig.next() else { panic!() };
    assert!(item.editable && item.uri == uri(Kind::Playlist, 8));
    assert_eq!(rig.last("POST", "/me/playlists").json(), json!({ "name": "Abend", "public": false }));
    rig.send(ApiCmd::RenamePlaylist { id: list, name: "Nacht".into() });
    assert_eq!(rig.next(), ApiEvent::PlaylistChanged { id: list });
    assert_eq!(rig.last("PUT", &details).json(), json!({ "name": "Nacht" }));
    let t = uri(Kind::Track, 1);
    rig.send(ApiCmd::AddToPlaylist { id: list, tracks: vec![t; 101] });
    assert_eq!(rig.next(), ApiEvent::PlaylistChanged { id: list });
    assert_eq!(rig.count("POST", &items), 2);
    assert_eq!(rig.last("POST", &items).json(), json!({ "uris": [t.to_string()] }));
    let cmd = ApiCmd::RemoveFromPlaylist { id: list, tracks: vec![t] };
    rig.send(cmd.clone());
    assert_eq!(rig.next(), ApiEvent::Failed { cmd, fault: Fault::NotAvailable });
    assert_eq!(rig.last("DELETE", &items).json(), json!({ "items": [{ "uri": t.to_string() }] }));
    rig.send(ApiCmd::RenamePlaylist { id: list, name: " ".into() });
    assert!(matches!(rig.next(), ApiEvent::Failed { fault: Fault::Other(_), .. }));
}

#[test]
fn abspielen_auf_einem_geraet() {
    let asked = AtomicU32::new(0);
    let rig = Rig::new(Some("DAUER-0"), move |a| match &*a.path {
        "/me/player/devices" => {
            let id = if asked.fetch_add(1, Ordering::SeqCst) == 0 { "alt" } else { "neu" };
            let device = |id: &str, name: &str, off: bool| {
                json!({ "id": id, "name": name, "type": "Computer", "is_active": false, "is_restricted": off, "volume_percent": 40 })
            };
            Some(ok(json!({ "devices": [device("fern", "Fernseher", true), device(id, "Spotify Lite", false)] })))
        }
        "/me/player/play" => Some(match a.query.get("device_id").map(|d| &**d) {
            Some("alt") => status(404, r#"{"error":{"status":404,"message":"Device not found"}}"#),
            Some("neu") => status(204, ""),
            _ => status(404, r#"{"error":{"status":404,"reason":"NO_ACTIVE_DEVICE"}}"#),
        }),
        "/me/player" => {
            Some(status(403, r#"{"error":{"status":403,"message":"Player command failed","reason":"PREMIUM_REQUIRED"}}"#))
        }
        _ => None,
    })
    .signed_in();
    let (t, list) = (uri(Kind::Track, 1), uri(Kind::Playlist, 2));
    // Die gemerkte ID ist veraltet: einmal neu suchen, dann klappt es ohne Meldung.
    rig.send(ApiCmd::PlayContext { of: Context::Uri(list), track: Some(t), device: "spotify lite".into() });
    rig.quiet();
    assert_eq!(rig.count("PUT", "/me/player/play"), 2);
    let ask = rig.last("PUT", "/me/player/play");
    assert_eq!(ask.query["device_id"], "neu");
    assert_eq!(ask.json(), json!({ "context_uri": list.to_string(), "offset": { "uri": t.to_string() } }));

    rig.send(ApiCmd::PlayContext { of: Context::Liked, track: None, device: "neu".into() });
    rig.quiet();
    assert_eq!(rig.last("PUT", "/me/player/play").json(), json!({ "context_uri": "spotify:user:oliver:collection" }));
    rig.send(ApiCmd::PlayTracks { tracks: vec![t, list], device: "Spotify Lite".into() });
    rig.quiet();
    assert_eq!(rig.last("PUT", "/me/player/play").json(), json!({ "uris": [t.to_string()] }));
    assert_eq!(rig.count("GET", "/me/player/devices"), 2, "Namen werden kurz gemerkt");

    let failed = |rig: &Rig| match rig.next() {
        ApiEvent::Failed { fault, .. } => fault,
        other => panic!("{other:?}"),
    };
    rig.send(ApiCmd::PlayTracks { tracks: vec![t], device: "".into() });
    assert_eq!(failed(&rig), Fault::NoDevice);
    rig.send(ApiCmd::PlayTracks { tracks: vec![t], device: "Küche".into() });
    assert_eq!(failed(&rig), Fault::NoDevice);
    rig.send(ApiCmd::Transfer { device: "Spotify Lite".into(), play: true });
    assert_eq!(failed(&rig), Fault::NeedsPremium);
    assert_eq!(rig.last("PUT", "/me/player").json(), json!({ "device_ids": ["neu"], "play": true }));
    rig.send(ApiCmd::Devices);
    let ApiEvent::Devices(Ok(list)) = rig.next() else { panic!() };
    assert_eq!((list.len(), &*list[0].kind, list[0].volume), (1, "computer", Some(40)));
}

// Geheimnisse

#[test]
fn kein_token_in_debug_oder_auf_der_platte() {
    assert_eq!(format!("{:?}", Secret::new("GEHEIM")), "Secret(…)");
    let rig = Rig::new(Some("DAUER-GEHEIM"), |a| match &*a.path {
        "/api/token" => Some(ok(json!({ "access_token": "ZUGANG-GEHEIM", "refresh_token": "DAUER-GEHEIM-2" }))),
        // Selbst wenn Spotify es zurückspiegelt, gelangt es nicht in den Fehlertext.
        "/search" => Some(status(400, r#"{"error":{"message":"Bearer ZUGANG-GEHEIM"}}"#)),
        "/me/playlists" | "/me/albums" => Some(ok(page(&[], 0, 50))),
        "/me/following" => Some(ok(json!({ "artists": { "items": [], "cursors": null } }))),
        _ => None,
    })
    .signed_in();
    rig.send(ApiCmd::Search { query: "a".into(), offset: 0 });
    let mut text = format!("{:?}", rig.next());
    rig.send(ApiCmd::Library);
    text += &format!("{:?}", rig.next());
    let api = rig.api.as_ref().unwrap();
    let auth: Auth = rig.rt.block_on(async { std::mem::take(&mut *api.inner.auth.lock().await) });
    text += &format!("{auth:?}");
    for file in std::fs::read_dir(rig.dir.join("api")).unwrap() {
        text += &std::fs::read_to_string(file.unwrap().path()).unwrap();
    }
    assert!(text.contains("Secret(…)") && text.contains("oliver"));
    assert!(!text.contains("GEHEIM"), "{text}");
}

#[test]
fn anmeldung_zieht_um_und_ueberschreibt_nichts() {
    let (old, new) = (MemoryStore::default(), MemoryStore::default());
    assert!(!super::copy_token(&old, &new, "id"), "nichts da");
    old.save("id", &Secret::new("alt")).unwrap();
    assert!(super::copy_token(&old, &new, "id"));
    assert_eq!((old.load("id"), new.load("id")), (Ok(Some(Secret::new("alt"))), Ok(Some(Secret::new("alt")))));
    new.save("id", &Secret::new("neu")).unwrap();
    assert!(!super::copy_token(&old, &new, "id"), "die neue Anmeldung bleibt");
    assert_eq!(new.load("id"), Ok(Some(Secret::new("neu"))));
}

#[test]
fn anmeldeinformationsverwaltung() {
    let store = Keyring { service: "Spotify-Lite-Test-Api" };
    let client = format!("test-{}", std::process::id());
    let token = Secret::new("x".repeat(2000));
    let _ = store.delete(&client);
    let result = (store.load(&client), store.save(&client, &token), store.load(&client));
    let cleaned = store.delete(&client);
    assert_eq!(result, (Ok(None), Ok(()), Ok(Some(token))));
    assert_eq!((cleaned, store.load(&client)), (Ok(()), Ok(None)));
}
