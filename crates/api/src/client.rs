//! Eine Anfrage an die Web API: Platz unter den vier, Bremse, Token, Wiederholung, Fehlerdeutung.
use crate::{
    auth::{Auth, Secret, TokenStore},
    cache::{Cache, Head},
    wire::{Albums, Failure, FailureBody},
};
use lite_core::{ApiEvent, Device, Event, Fault, Id, Me, Sink};
use reqwest::{
    Method, StatusCode, Url,
    header::{CONTENT_LENGTH, RETRY_AFTER},
};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::{Mutex as AsyncMutex, Semaphore};

/// Bis hierhin wartet eine gebremste Anfrage still, darüber meldet sie `Fault::Throttled`.
pub const QUIET_WAIT: Duration = Duration::from_secs(5);
const TIMEOUT: Duration = Duration::from_secs(20);

/// Adressen und Zeiten. Nur Tests weichen von `default` ab.
pub struct Config {
    pub api: String,
    pub accounts: String,
    pub redirect_port: u16,
    pub sign_in_limit: Duration,
    /// Pause vor der ersten Wiederholung nach 5xx, danach das Dreifache.
    pub pause: Duration,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            api: "https://api.spotify.com/v1".into(),
            accounts: "https://accounts.spotify.com".into(),
            redirect_port: 8898,
            sign_in_limit: Duration::from_secs(5 * 60),
            pause: Duration::from_millis(600),
        }
    }
}

/// Zu welcher Gruppe eine Anfrage gehört. Das entscheidet, was 403 und 404 bedeuten und was ein erschöpftes
/// Kontingent (`QUOTA_EXCEEDED`) sperrt. Spotify veröffentlicht die echten Gruppen nicht.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Area {
    Me,
    Library,
    Playlist,
    Catalog,
    Search,
    Player,
}

pub struct Req {
    method: Method,
    area: Area,
    url: String,
    query: Vec<(&'static str, String)>,
    body: Option<Value>,
}
impl Req {
    pub fn new(method: Method, area: Area, path: impl Into<String>) -> Self {
        Self { method, area, url: path.into(), query: Vec::new(), body: None }
    }
    pub fn get(area: Area, path: impl Into<String>) -> Self {
        Self::new(Method::GET, area, path)
    }
    pub fn query(mut self, name: &'static str, value: impl ToString) -> Self {
        self.query.push((name, value.to_string()));
        self
    }
    pub fn body(mut self, body: Value) -> Self {
        self.body = Some(body);
        self
    }
    /// So oft darf die Anfrage nach 429 bzw. 5xx noch einmal laufen.
    /// `POST` legt etwas an: Nach 5xx ist unklar, ob es schon geschah, also nie doppelt.
    fn repeats(&self) -> (u32, u32) {
        match self.method {
            Method::GET => (3, 2),
            Method::POST => (1, 0),
            _ => (1, 1),
        }
    }
}

/// Bis wann nichts mehr hinausgeht: einmal für alle, dazu je Gruppe für erschöpfte Kontingente.
#[derive(Default)]
pub struct Gate(Mutex<Closed>);
#[derive(Default)]
struct Closed {
    all: Option<Instant>,
    areas: Vec<(Area, Instant)>,
}
impl Gate {
    fn close(&self, area: Option<Area>, wait: Duration) {
        // Gedeckelt, damit eine absurde Antwort die Uhr nicht überlaufen lässt.
        let until = Instant::now() + wait.min(Duration::from_secs(7 * 86_400));
        let mut g = lock(&self.0);
        match area {
            None => g.all = g.all.max(Some(until)),
            Some(a) => {
                g.areas.retain(|(b, _)| *b != a);
                g.areas.push((a, until));
            }
        }
    }
    fn wait(&self, area: Area) -> Option<Duration> {
        let g = lock(&self.0);
        let own = g.areas.iter().find(|(a, _)| *a == area).map(|(_, t)| *t);
        let left = g.all.max(own)?.saturating_duration_since(Instant::now());
        (!left.is_zero()).then_some(left)
    }
}
fn throttled(wait: Duration) -> Fault {
    Fault::Throttled(u32::try_from(wait.as_millis().div_ceil(1000)).unwrap_or(u32::MAX))
}

/// Ein Absturz in einer anderen Aufgabe macht die Daten hier nicht falsch.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub type HeadSlot = Arc<AsyncMutex<Option<(Instant, Head)>>>;

pub struct Inner {
    pub http: reqwest::Client,
    pub config: Config,
    pub sink: Sink,
    pub cache: Cache,
    pub store: Arc<dyn TokenStore>,
    pub auth: Arc<AsyncMutex<Auth>>,
    pub me: Mutex<Option<Me>>,
    /// Höchstens eine Abfrage zugleich nach dem Konto bzw. den Geräten.
    pub me_turn: AsyncMutex<()>,
    pub devices_turn: AsyncMutex<()>,
    pub gate: Gate,
    permits: Semaphore,
    /// Steigt bei jeder An- und Abmeldung. Ergebnisse einer früheren Sitzung verfallen.
    pub epoch: AtomicU64,
    pub albums: Albums,
    pub heads: Mutex<HashMap<Id, HeadSlot>>,
    pub devices: Mutex<Option<(Instant, Vec<Device>)>>,
    /// Text der neuesten Suche.
    pub search: Mutex<Box<str>>,
    pub library_shown: AtomicBool,
    pub home_shown: AtomicBool,
}
impl Inner {
    pub fn new(
        http: reqwest::Client,
        config: Config,
        sink: Sink,
        cache: Cache,
        store: Arc<dyn TokenStore>,
        client_id: Option<String>,
    ) -> Self {
        Self {
            http,
            config,
            sink,
            cache,
            store,
            auth: Arc::new(AsyncMutex::new(Auth::new(client_id))),
            me: Mutex::default(),
            me_turn: AsyncMutex::default(),
            devices_turn: AsyncMutex::default(),
            gate: Gate::default(),
            permits: Semaphore::new(4),
            epoch: AtomicU64::new(0),
            albums: Albums::default(),
            heads: Mutex::default(),
            devices: Mutex::default(),
            search: Mutex::default(),
            library_shown: AtomicBool::new(false),
            home_shown: AtomicBool::new(false),
        }
    }
    pub fn emit(&self, event: ApiEvent) {
        (self.sink)(Event::Api(event));
    }
    pub fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::SeqCst)
    }
    /// Beginnt eine neue Sitzung: Alles Gemerkte gehört zur alten. Wartet auf nichts, denn wer das ruft,
    /// kann selbst mitten in einer Abfrage stecken.
    pub fn new_epoch(&self) {
        self.epoch.fetch_add(1, Ordering::SeqCst);
        lock(&self.heads).clear();
        *lock(&self.devices) = None;
        *lock(&self.me) = None;
        self.library_shown.store(false, Ordering::SeqCst);
        self.home_shown.store(false, Ordering::SeqCst);
    }

    pub async fn json<T: DeserializeOwned>(self: &Arc<Self>, req: Req) -> Result<T, Fault> {
        let bytes = self.call(req).await?;
        serde_json::from_slice(&bytes).map_err(|_| Fault::Other("Die Antwort von Spotify war unlesbar.".into()))
    }

    pub async fn call(self: &Arc<Self>, req: Req) -> Result<Vec<u8>, Fault> {
        let url = Url::parse_with_params(&format!("{}{}", self.config.api, req.url), &req.query)
            .map_err(|_| Fault::Other("Die Adresse der Anfrage ist ungültig.".into()))?;
        let (mut after_429, mut after_5xx) = req.repeats();
        let mut stale: Option<Secret> = None;
        let mut pause = self.config.pause;
        loop {
            let permit = self.permits.acquire().await.map_err(|_| Fault::Server)?;
            if let Some(wait) = self.gate.wait(req.area) {
                drop(permit);
                if wait > QUIET_WAIT {
                    return Err(throttled(wait));
                }
                tokio::time::sleep(wait).await;
                continue;
            }
            let token = self.token(stale.as_ref()).await?;
            let mut out =
                self.http.request(req.method.clone(), url.clone()).timeout(TIMEOUT).bearer_auth(token.expose());
            out = match &req.body {
                Some(body) => out.json(body),
                // Von allein lässt hyper die Länge weg, und viele Server lehnen `PUT` ohne Länge mit 411 ab.
                None if req.method != Method::GET => out.header(CONTENT_LENGTH, 0),
                None => out,
            };
            let answer = out.send().await.map_err(|e| net_fault(&e))?;
            let status = answer.status();
            if status.is_success() {
                return answer.bytes().await.map(Vec::from).map_err(|e| net_fault(&e));
            }
            let retry_after = answer.headers().get(RETRY_AFTER).and_then(|v| v.to_str().ok()?.trim().parse().ok());
            // Der Text dient nur zur Unterscheidung und verlässt diese Datei nicht.
            let body = answer.bytes().await.unwrap_or_default();
            drop(permit);
            let failure = serde_json::from_slice::<Failure>(&body).map(|f| f.error).unwrap_or_default();
            match status {
                StatusCode::UNAUTHORIZED if stale.is_none() => stale = Some(token),
                StatusCode::UNAUTHORIZED => return Err(Fault::SignedOut),
                StatusCode::TOO_MANY_REQUESTS => {
                    let quota = &*failure.reason == "QUOTA_EXCEEDED";
                    let wait = Duration::from_secs(retry_after.unwrap_or(if quota { 60 } else { 1 }));
                    self.gate.close(quota.then_some(req.area), wait);
                    if quota || wait > QUIET_WAIT || after_429 == 0 {
                        return Err(throttled(wait));
                    }
                    after_429 -= 1;
                    // Schreibbefehle laufen insgesamt höchstens zweimal.
                    if req.method != Method::GET {
                        after_5xx = 0;
                    }
                }
                s if s.is_server_error() => {
                    if after_5xx == 0 {
                        return Err(Fault::Server);
                    }
                    after_5xx -= 1;
                    if req.method != Method::GET {
                        after_429 = 0;
                    }
                    tokio::time::sleep(pause).await;
                    pause *= 3;
                }
                s => return Err(meaning(s, req.area, &failure)),
            }
        }
    }
}

/// `reqwest::Error` nennt die Adresse, deshalb geht sein Text nie weiter.
pub fn net_fault(e: &reqwest::Error) -> Fault {
    if e.is_connect() || !(e.is_timeout() || e.is_body() || e.is_decode()) { Fault::Offline } else { Fault::Server }
}

fn meaning(status: StatusCode, area: Area, failure: &FailureBody) -> Fault {
    let message = failure.message.to_lowercase();
    let premium = &*failure.reason == "PREMIUM_REQUIRED" || message.contains("premium");
    match status {
        StatusCode::FORBIDDEN if premium => Fault::NeedsPremium,
        StatusCode::FORBIDDEN if message.contains("scope") => {
            Fault::Other("Spotify Lite fehlt eine Berechtigung. Melde dich neu an.".into())
        }
        StatusCode::FORBIDDEN | StatusCode::NOT_FOUND if area == Area::Playlist => Fault::NotAvailable,
        StatusCode::NOT_FOUND if area == Area::Player => Fault::NoDevice,
        StatusCode::FORBIDDEN if area == Area::Player => {
            Fault::Other("Das Gerät nimmt den Befehl gerade nicht an.".into())
        }
        StatusCode::FORBIDDEN => Fault::Other(
            "Spotify verweigert den Zugriff. Prüf im Spotify-Dashboard, ob dein Konto freigeschaltet ist.".into(),
        ),
        StatusCode::NOT_FOUND => Fault::Other("Das gibt es bei Spotify nicht mehr.".into()),
        s => Fault::Other(format!("Spotify lehnt die Anfrage ab (Fehler {}).", s.as_u16()).into()),
    }
}

/// Vorübergehend: Der Stand von der Platte ist dann besser als nichts.
pub fn transient(f: &Fault) -> bool {
    matches!(f, Fault::Offline | Fault::Server | Fault::Throttled(_))
}
