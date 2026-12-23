//! Anmeldung mit PKCE, Erneuern des Zugangs und die Ablage des Refresh-Tokens.
use crate::{
    cache::DiskMe,
    client::{Area, Inner, Req, lock, net_fault, transient},
    crypto,
    wire::User,
};
use lite_core::{ApiCmd, ApiEvent, Fault, Me};
use reqwest::{StatusCode, Url, header};
use serde::Deserialize;
use std::{
    fmt,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{OwnedMutexGuard, mpsc},
    task::JoinSet,
    time::{sleep, timeout},
};

/// Laut Doku je Endpunkt geprüft. `user-read-private` und `user-read-currently-playing` fehlen mit Absicht:
/// Das erste bringt in der Stufe „Personal“ nichts, das zweite braucht kein Befehl.
pub const SCOPES: &str = "user-library-read user-library-modify playlist-read-private playlist-read-collaborative \
    playlist-modify-private playlist-modify-public user-follow-read user-follow-modify user-top-read \
    user-read-recently-played user-read-playback-state user-modify-playback-state";
const CALLBACK: &str = "/callback";
/// So lange vor dem Ablauf holen wir schon ein neues Access-Token.
const MARGIN: Duration = Duration::from_secs(60);
const TIMEOUT: Duration = Duration::from_secs(20);

/// Token, Code oder Prüfwert. Erscheint nie in `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(Box<str>);
impl Secret {
    pub fn new(s: impl Into<Box<str>>) -> Self {
        Self(s.into())
    }
    pub fn expose(&self) -> &str {
        &self.0
    }
}
impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(…)")
    }
}

/// Ablage des Refresh-Tokens, je Client ID ein Eintrag. Blockiert. `Err` heißt: Windows gibt nichts heraus.
pub trait TokenStore: Send + Sync {
    fn load(&self, client_id: &str) -> Result<Option<Secret>, ()>;
    fn save(&self, client_id: &str, token: &Secret) -> Result<(), ()>;
    fn delete(&self, client_id: &str) -> Result<(), ()>;
}
/// Windows-Anmeldeinformationsverwaltung.
pub struct Keyring {
    pub service: &'static str,
}
impl Keyring {
    fn entry(&self, client_id: &str) -> Result<keyring::Entry, ()> {
        keyring::Entry::new(self.service, client_id).map_err(|_| ())
    }
}
impl TokenStore for Keyring {
    fn load(&self, client_id: &str) -> Result<Option<Secret>, ()> {
        // `set_secret` statt `set_password`: Das legt UTF-8 ab und schöpft die 2560 Byte des Eintrags aus.
        match self.entry(client_id)?.get_secret() {
            Ok(bytes) => Ok(String::from_utf8(bytes).ok().map(Secret::new)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(()),
        }
    }
    fn save(&self, client_id: &str, token: &Secret) -> Result<(), ()> {
        self.entry(client_id)?.set_secret(token.expose().as_bytes()).map_err(|_| ())
    }
    fn delete(&self, client_id: &str) -> Result<(), ()> {
        match self.entry(client_id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(()),
        }
    }
}

#[derive(Debug, Default)]
enum Refresh {
    /// Noch nicht nachgesehen.
    #[default]
    Unknown,
    Missing,
    Token(Secret),
}
#[derive(Debug)]
struct Access {
    token: Secret,
    until: Instant,
}
#[derive(Debug, Default)]
pub struct Auth {
    client_id: Option<Box<str>>,
    refresh: Refresh,
    access: Option<Access>,
    /// Letztes vorübergehendes Scheitern, damit wartende Anfragen nicht alle nacheinander dasselbe versuchen.
    failed: Option<(Instant, Fault)>,
}
impl Auth {
    pub fn new(client_id: Option<String>) -> Self {
        let client_id = client_id.filter(|c| !c.trim().is_empty());
        Self { client_id: client_id.map(|c| c.trim().into()), ..Self::default() }
    }
}

#[derive(Deserialize)]
struct Tokens {
    access_token: Box<str>,
    refresh_token: Option<Box<str>>,
    expires_in: Option<u64>,
}
impl Tokens {
    fn access(&self) -> Access {
        let life = Duration::from_secs(self.expires_in.unwrap_or(3600).min(86_400)).saturating_sub(MARGIN);
        Access { token: Secret::new(self.access_token.clone()), until: Instant::now() + life }
    }
}
#[derive(Deserialize)]
struct TokenFailure {
    error: Box<str>,
}
enum Refused {
    /// `invalid_grant`: abgelaufen (nach 180 Tagen), widerrufen oder schon ersetzt.
    Grant,
    Fault(Fault),
}

fn other(text: &str) -> Fault {
    Fault::Other(text.into())
}
fn form(fields: &[(&str, &str)]) -> Option<String> {
    Url::parse_with_params("http://form/", fields).ok()?.query().map(Into::into)
}

impl Inner {
    /// Gültiges Access-Token. `stale` hat Spotify gerade mit 401 abgelehnt.
    /// Läuft als eigene Aufgabe: Bricht der Aufrufer ab, darf ein schon getauschtes Refresh-Token nicht verloren gehen.
    pub async fn token(self: &Arc<Self>, stale: Option<&Secret>) -> Result<Secret, Fault> {
        let (inner, stale) = (self.clone(), stale.cloned());
        tokio::spawn(async move { inner.token_now(stale).await }).await.unwrap_or(Err(Fault::Server))
    }

    async fn token_now(&self, stale: Option<Secret>) -> Result<Secret, Fault> {
        let mut auth = self.auth.lock().await;
        if let Some(a) = &auth.access
            && a.until > Instant::now()
            && Some(&a.token) != stale.as_ref()
        {
            return Ok(a.token.clone());
        }
        if let Some((at, fault)) = &auth.failed
            && at.elapsed() < Duration::from_secs(2)
        {
            return Err(fault.clone());
        }
        let Some((id, refresh)) = self.stored(&mut auth).await? else { return Err(Fault::SignedOut) };
        let fields = [("grant_type", "refresh_token"), ("refresh_token", refresh.expose()), ("client_id", &id)];
        match self.grant(&fields, 2).await {
            Ok(tokens) => {
                if let Some(new) = tokens.refresh_token.as_deref().map(Secret::new).filter(|n| *n != refresh) {
                    let _ = self.save(&id, &new).await;
                    auth.refresh = Refresh::Token(new);
                }
                let access = tokens.access();
                let token = access.token.clone();
                auth.access = Some(access);
                auth.failed = None;
                Ok(token)
            }
            Err(Refused::Grant) => {
                self.forget(&mut auth).await;
                drop(auth);
                self.new_epoch();
                self.emit(ApiEvent::SignedOut(Some(Fault::SignedOut)));
                Err(Fault::SignedOut)
            }
            Err(Refused::Fault(fault)) => {
                auth.failed = Some((Instant::now(), fault.clone()));
                Err(fault)
            }
        }
    }

    /// Client ID und Refresh-Token; sieht beim ersten Mal in der Anmeldeinformationsverwaltung nach.
    async fn stored(&self, auth: &mut Auth) -> Result<Option<(Box<str>, Secret)>, Fault> {
        let Some(id) = auth.client_id.clone() else { return Ok(None) };
        if matches!(auth.refresh, Refresh::Unknown) {
            let (store, key) = (self.store.clone(), id.clone());
            let found = tokio::task::spawn_blocking(move || store.load(&key)).await.unwrap_or(Err(()));
            auth.refresh = match found {
                Ok(Some(token)) => Refresh::Token(token),
                Ok(None) => Refresh::Missing,
                Err(()) => return Err(other("Windows gibt die gespeicherte Anmeldung nicht frei.")),
            };
        }
        Ok(if let Refresh::Token(t) = &auth.refresh { Some((id, t.clone())) } else { None })
    }
    async fn save(&self, id: &str, token: &Secret) -> Result<(), ()> {
        let (store, id, token) = (self.store.clone(), Box::<str>::from(id), token.clone());
        tokio::task::spawn_blocking(move || store.save(&id, &token)).await.unwrap_or(Err(()))
    }
    async fn forget(&self, auth: &mut Auth) {
        if let Some(id) = auth.client_id.clone() {
            let store = self.store.clone();
            let _ = tokio::task::spawn_blocking(move || store.delete(&id)).await;
        }
        auth.refresh = Refresh::Missing;
        auth.access = None;
        auth.failed = None;
    }

    async fn grant(&self, fields: &[(&str, &str)], mut repeats: u32) -> Result<Tokens, Refused> {
        let url = format!("{}/api/token", self.config.accounts);
        let body = form(fields).ok_or(Refused::Fault(Fault::Server))?;
        let mut pause = self.config.pause;
        loop {
            let ask = self.http.post(&url).timeout(TIMEOUT);
            let ask = ask.header(header::CONTENT_TYPE, "application/x-www-form-urlencoded").body(body.clone());
            let answer = ask.send().await.map_err(|e| Refused::Fault(net_fault(&e)))?;
            let status = answer.status();
            if status.is_server_error() && repeats > 0 {
                repeats -= 1;
                sleep(pause).await;
                pause *= 3;
                continue;
            }
            let wait = answer.headers().get(header::RETRY_AFTER).and_then(|v| v.to_str().ok()?.parse().ok());
            let bytes = answer.bytes().await.map_err(|e| Refused::Fault(net_fault(&e)))?;
            if status.is_success() {
                let unreadable = |_| Refused::Fault(other("Die Antwort von Spotify war unlesbar."));
                return serde_json::from_slice(&bytes).map_err(unreadable);
            }
            let error = serde_json::from_slice::<TokenFailure>(&bytes).map(|f| f.error).unwrap_or_default();
            return Err(match (&*error, status) {
                ("invalid_grant", _) => Refused::Grant,
                ("invalid_client", _) => {
                    Refused::Fault(other("Spotify kennt diese Client ID nicht. Prüf sie im Spotify-Dashboard."))
                }
                (_, StatusCode::TOO_MANY_REQUESTS) => Refused::Fault(Fault::Throttled(wait.unwrap_or(5))),
                (_, s) if s.is_server_error() => Refused::Fault(Fault::Server),
                _ => Refused::Fault(other("Spotify hat die Anmeldung abgelehnt.")),
            });
        }
    }

    /// Mein Konto. Wird einmal je Sitzung geholt; ohne Netz genügt der Stand von der Platte.
    pub async fn who(self: &Arc<Self>) -> Result<Me, Fault> {
        let _turn = self.me_turn.lock().await;
        if let Some(me) = lock(&self.me).clone() {
            return Ok(me);
        }
        let epoch = self.epoch();
        let me = match self.json::<User>(Req::get(Area::Me, "/me")).await {
            Ok(user) => user.into_me().ok_or_else(|| other("Die Antwort von Spotify war unlesbar."))?,
            Err(f) if transient(&f) => return self.cache.get::<DiskMe>("me").await.map(|(m, _)| m.into()).ok_or(f),
            Err(f) => return Err(f),
        };
        let inner = self.clone();
        self.cache.put("me", DiskMe::from(&me), move || inner.epoch() == epoch).await;
        if self.epoch() == epoch {
            *lock(&self.me) = Some(me.clone());
        }
        Ok(me)
    }

    /// Beim Programmstart: still erneuern und melden, ob wir angemeldet sind.
    pub async fn resume(self: Arc<Self>) {
        let epoch = self.epoch();
        let mut pause = Duration::from_secs(5);
        loop {
            let stored = {
                let mut auth = self.auth.lock().await;
                self.stored(&mut auth).await
            };
            let result = match stored {
                Ok(Some(_)) => self.who().await,
                Ok(None) if self.epoch() == epoch => return self.emit(ApiEvent::SignedOut(None)),
                Ok(None) => return,
                Err(f) => Err(f),
            };
            // Inzwischen kam eine Anmeldung, Abmeldung oder `invalid_grant`: Die haben selbst gemeldet.
            if self.epoch() != epoch {
                return;
            }
            match result {
                Ok(me) => return self.emit(ApiEvent::SignedIn(me)),
                // Kein Netz ist kein Abmelden: weiter versuchen, bis Spotify antwortet.
                Err(f) if transient(&f) => {
                    sleep(if let Fault::Throttled(s) = f { Duration::from_secs(s.into()).max(pause) } else { pause })
                        .await;
                    pause = (pause * 2).min(Duration::from_secs(60));
                }
                Err(f) => return self.emit(ApiEvent::SignedOut(Some(f))),
            }
        }
    }

    pub async fn sign_out(&self) {
        let mut auth = self.auth.lock().await;
        self.forget(&mut auth).await;
        self.new_epoch();
        drop(auth);
        self.cache.remove("").await;
        self.emit(ApiEvent::SignedOut(None));
    }

    /// Eine Anmeldung im Browser. Abbrechen darf man sie jederzeit, dann bleibt die bisherige Sitzung unberührt.
    pub async fn sign_in(self: Arc<Self>, client_id: Box<str>) {
        let epoch = self.epoch();
        let Err(fault) = self.sign_in_steps(client_id.trim()).await else { return };
        let mut auth = self.auth.lock().await;
        let still_in = self.epoch() == epoch && matches!(self.stored(&mut auth).await, Ok(Some(_)));
        drop(auth);
        self.emit(if still_in {
            ApiEvent::Failed { cmd: ApiCmd::SignIn { client_id }, fault }
        } else {
            ApiEvent::SignedOut(Some(fault))
        });
    }

    async fn sign_in_steps(self: &Arc<Self>, client_id: &str) -> Result<(), Fault> {
        if client_id.is_empty() {
            return Err(other("Die Client ID fehlt."));
        }
        let listener = listen(self.config.redirect_port).await?;
        let port = listener.local_addr().map_or(self.config.redirect_port, |a| a.port());
        let redirect = format!("http://127.0.0.1:{port}{CALLBACK}");
        let no_random = || other("Windows liefert keine Zufallszahlen.");
        let verifier = Secret::new(crypto::random_token::<48>().ok_or_else(no_random)?);
        let state = crypto::random_token::<24>().ok_or_else(no_random)?;
        let challenge = crypto::base64url(&crypto::sha256(verifier.expose().as_bytes()));
        let params = [
            ("client_id", client_id),
            ("response_type", "code"),
            ("redirect_uri", &redirect),
            ("state", &state),
            ("scope", SCOPES),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge),
        ];
        let url = Url::parse_with_params(&format!("{}/authorize", self.config.accounts), params)
            .map_err(|_| other("Die Client ID ist ungültig."))?;
        self.emit(ApiEvent::OpenBrowser(String::from(url).into()));

        let (stream, code) = timeout(self.config.sign_in_limit, wait_for_redirect(&listener, &state))
            .await
            .map_err(|_| other("Die Anmeldung hat zu lange gedauert. Versuch es noch einmal."))?;
        drop(listener);
        let result = match code {
            Ok(code) => self.exchange(client_id, &code, &verifier, &redirect).await,
            Err(fault) => Err(fault),
        };
        let page = if result.is_ok() { DONE } else { FAILED };
        respond(stream, "200 OK", page).await;
        let saved = result?;

        // Jede Anfrage der alten Sitzung verfällt, auch wenn dasselbe Konto wiederkommt.
        let before = self.cache.get::<DiskMe>("me").await.map(|(m, _)| Me::from(m));
        self.new_epoch();
        self.cache.remove("me").await;
        match self.who().await {
            Ok(me) => {
                if before.is_some_and(|b| b.id != me.id) {
                    self.cache.remove("").await;
                }
                self.emit(ApiEvent::SignedIn(me));
            }
            Err(fault) => {
                let mut auth = self.auth.lock().await;
                self.forget(&mut auth).await;
                return Err(fault);
            }
        }
        if saved.is_err() {
            self.emit(ApiEvent::Failed {
                cmd: ApiCmd::SignIn { client_id: client_id.into() },
                fault: other("Windows hat die Anmeldung nicht gespeichert. Nach dem nächsten Start fehlt sie."),
            });
        }
        Ok(())
    }

    /// Tauscht den Code und übernimmt die neue Sitzung in einem Zug. Das innere Ergebnis sagt, ob Windows sie ablegte.
    async fn exchange(
        self: &Arc<Self>,
        client_id: &str,
        code: &Secret,
        verifier: &Secret,
        redirect: &str,
    ) -> Result<Result<(), ()>, Fault> {
        let fields = [
            ("grant_type", "authorization_code"),
            ("code", code.expose()),
            ("redirect_uri", redirect),
            ("client_id", client_id),
            ("code_verifier", verifier.expose()),
        ];
        let tokens = self.grant(&fields, 0).await.map_err(|r| match r {
            Refused::Grant => other("Spotify hat die Anmeldung abgelehnt. Versuch es noch einmal."),
            Refused::Fault(f) => f,
        })?;
        let Some(refresh) = tokens.refresh_token.as_deref().map(Secret::new) else {
            return Err(other("Spotify hat keine dauerhafte Anmeldung geliefert."));
        };
        // Erst die Sperre, dann die eigene Aufgabe: Ein Abbruch trifft entweder davor oder gar nicht mehr.
        let auth = self.auth.clone().lock_owned().await;
        let (inner, id) = (self.clone(), Box::<str>::from(client_id));
        let commit = async move { inner.commit(auth, id, refresh, tokens.access()).await };
        Ok(tokio::spawn(commit).await.unwrap_or(Err(())))
    }
    async fn commit(
        &self,
        mut auth: OwnedMutexGuard<Auth>,
        id: Box<str>,
        refresh: Secret,
        access: Access,
    ) -> Result<(), ()> {
        if auth.client_id.as_ref().is_some_and(|old| *old != id) {
            self.forget(&mut auth).await;
        }
        let saved = self.save(&id, &refresh).await;
        *auth = Auth { client_id: Some(id), refresh: Refresh::Token(refresh), access: Some(access), failed: None };
        saved
    }
}

async fn listen(port: u16) -> Result<TcpListener, Fault> {
    // Nach einem abgebrochenen Versuch gibt Windows den Anschluss manchmal erst kurz danach frei.
    for _ in 0..10 {
        if let Ok(listener) = TcpListener::bind(("127.0.0.1", port)).await {
            return Ok(listener);
        }
        sleep(Duration::from_millis(100)).await;
    }
    Err(Fault::Other(format!("Ein anderes Programm belegt Port {port}. Beende es und versuch es noch einmal.").into()))
}

const DONE: &str = "Angemeldet. Du kannst dieses Fenster schließen.";
const FAILED: &str = "Die Anmeldung hat nicht geklappt. Versuch es in Spotify Lite noch einmal.";
const FOREIGN: &str = "Diese Anmeldung gehört nicht zum laufenden Versuch. Starte sie in Spotify Lite neu.";

/// Wartet auf die eine echte Weiterleitung. Vorab geöffnete Verbindungen, Symbolabfragen und fremde `state`-Werte
/// beenden den Versuch nicht, sonst könnte ihn jede Webseite stören.
async fn wait_for_redirect(listener: &TcpListener, state: &str) -> (TcpStream, Result<Secret, Fault>) {
    let (tx, mut rx) = mpsc::channel(4);
    let mut readers = JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) if readers.len() < 32 => {
                    let tx = tx.clone();
                    readers.spawn(async move {
                        if let Ok(Some(hit)) = timeout(Duration::from_secs(10), read_target(stream)).await {
                            let _ = tx.send(hit).await;
                        }
                    });
                }
                Ok(_) => {}
                Err(_) => sleep(Duration::from_millis(100)).await,
            },
            Some((stream, target)) = rx.recv() => match judge(&target, state) {
                Hit::Answer(result) => return (stream, result),
                Hit::Foreign => respond(stream, "400 Bad Request", FOREIGN).await,
                Hit::Unknown => respond(stream, "404 Not Found", "Nicht gefunden.").await,
            },
            Some(_) = readers.join_next() => {}
        }
    }
}
enum Hit {
    Answer(Result<Secret, Fault>),
    Foreign,
    Unknown,
}
fn judge(target: &str, state: &str) -> Hit {
    let Some(url) = Url::parse(&format!("http://127.0.0.1{target}")).ok().filter(|u| u.path() == CALLBACK) else {
        return Hit::Unknown;
    };
    let get = |name: &str| url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned());
    if get("state").as_deref() != Some(state) {
        return Hit::Foreign;
    }
    Hit::Answer(match (get("code"), get("error").as_deref()) {
        (Some(code), None) if !code.is_empty() => Ok(Secret::new(code)),
        (_, Some("access_denied")) => Err(other("Du hast die Anmeldung bei Spotify abgelehnt.")),
        _ => Err(other("Spotify hat die Anmeldung abgelehnt.")),
    })
}
/// Liest den ganzen Kopf, sonst bricht Windows die Verbindung beim Schließen hart ab.
async fn read_target(mut stream: TcpStream) -> Option<(TcpStream, String)> {
    let mut head = Vec::with_capacity(1024);
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        if head.len() > 16 * 1024 || stream.read_buf(&mut head).await.ok()? == 0 {
            return None;
        }
    }
    let line = std::str::from_utf8(&head).ok()?.lines().next()?;
    let target = line.strip_prefix("GET ")?.split(' ').next()?.to_owned();
    target.starts_with('/').then_some((stream, target))
}
async fn respond(mut stream: TcpStream, status: &str, text: &str) {
    let page = format!(
        "<!doctype html><html lang=\"de\"><meta charset=\"utf-8\"><title>Spotify Lite</title>\
         <body style=\"font:18px 'Segoe UI',sans-serif;margin:4rem\"><p>{text}</p></body></html>"
    );
    let answer = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         Referrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\n\
         Connection: close\r\n\r\n{page}",
        page.len()
    );
    let _ = timeout(Duration::from_secs(2), async {
        stream.write_all(answer.as_bytes()).await?;
        stream.shutdown().await
    })
    .await;
}
