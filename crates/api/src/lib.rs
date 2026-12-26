//! Spotify Web API: Anmeldung, Endpunkte, Zwischenspeicher.
//!
//! `Api::send` blockiert nie. Lesende Befehle laufen nebeneinander, Änderungen nacheinander in der Reihenfolge
//! des Absendens, Wiedergabebefehle ebenso in einer eigenen Reihe.
//!
//! Was `app` wissen muss:
//! - `Library` und `Home` melden beim ersten Mal erst den Stand von der Platte, dann den frischen. Kommt danach
//!   `Err`, gilt der gezeigte Stand weiter.
//! - `Tracks` lädt mit [`next_offset`] weiter, also `offset + page_size`: `tracks` kann kürzer sein als die Seite,
//!   weil lokale Dateien und Podcasts fehlen. `total` zählt sie mit.
//! - `Failed` nennt bei Sammelbefehlen nur den Rest, der nicht mehr ausgeführt wurde.
//! - Nach `SignedIn` und `SignedOut` verfallen offene Befehle ohne Antwort.
mod auth;
mod cache;
mod client;
mod crypto;
mod endpoints;
#[cfg(test)]
mod tests;
mod wire;

pub use crypto::sha256;
pub use endpoints::{next_offset, page_size};

use auth::{Keyring, TokenStore};
use cache::Cache;
use client::{Config, Inner, lock};
use endpoints::Job;
use lite_core::{ApiCmd, Sink};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, atomic::Ordering},
};
use tokio::{
    runtime::Handle,
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    task::{JoinHandle, JoinSet},
};

/// Unter diesem Namen steht die Anmeldung in der Windows-Anmeldeinformationsverwaltung.
const SERVICE: &str = "Spotify Lite";

/// Übernimmt die Anmeldung aus einem früheren Dienstnamen, falls es hier noch keine gibt. Die alte bleibt stehen.
pub fn copy_sign_in(from: &'static str, client_id: &str) -> bool {
    copy_token(&Keyring { service: from }, &Keyring { service: SERVICE }, client_id)
}
fn copy_token(old: &dyn TokenStore, new: &dyn TokenStore, client_id: &str) -> bool {
    match (new.load(client_id), old.load(client_id)) {
        (Ok(None), Ok(Some(t))) => new.save(client_id, &t).is_ok() && new.load(client_id) == Ok(Some(t)),
        _ => false,
    }
}
pub fn forget_sign_in(service: &'static str, client_id: &str) {
    let _ = Keyring { service }.delete(client_id);
}

pub struct Api {
    inner: Arc<Inner>,
    rt: Handle,
    session: UnboundedSender<ApiCmd>,
    changes: UnboundedSender<(Job, ApiCmd)>,
    player: UnboundedSender<(Job, ApiCmd)>,
    searches: Mutex<JoinSet<()>>,
}

impl Api {
    pub fn start(
        rt: &Handle,
        client: reqwest::Client,
        cache_dir: PathBuf,
        client_id: Option<String>,
        sink: Sink,
    ) -> Api {
        let store = Arc::new(Keyring { service: SERVICE });
        Self::start_with(rt, client, cache_dir, client_id, sink, Config::default(), store)
    }

    fn start_with(
        rt: &Handle,
        client: reqwest::Client,
        cache_dir: PathBuf,
        client_id: Option<String>,
        sink: Sink,
        config: Config,
        store: Arc<dyn TokenStore>,
    ) -> Api {
        let inner = Arc::new(Inner::new(client, config, sink, Cache::new(&cache_dir), store, client_id));
        let (session, commands) = unbounded_channel();
        rt.spawn(run_session(inner.clone(), commands));
        let (changes, queue) = unbounded_channel();
        rt.spawn(run_queue(queue));
        let (player, queue) = unbounded_channel();
        rt.spawn(run_queue(queue));
        rt.spawn(inner.clone().resume());
        let cache = inner.cache.clone();
        rt.spawn(async move { cache.tidy().await });
        Api { inner, rt: rt.clone(), session, changes, player, searches: Mutex::default() }
    }

    pub fn send(&self, cmd: ApiCmd) {
        let job = Job { inner: self.inner.clone(), epoch: self.inner.epoch() };
        // Die Empfänger leben so lange wie `self`, ein Fehler kommt nur beim Herunterfahren der Laufzeit vor.
        match cmd {
            ApiCmd::SignIn { .. } | ApiCmd::SignOut => drop(self.session.send(cmd)),
            ApiCmd::Transfer { .. } | ApiCmd::PlayContext { .. } | ApiCmd::PlayTracks { .. } => {
                drop(self.player.send((job, cmd)));
            }
            ApiCmd::SetSaved { .. }
            | ApiCmd::CreatePlaylist { .. }
            | ApiCmd::RenamePlaylist { .. }
            | ApiCmd::AddToPlaylist { .. }
            | ApiCmd::RemoveFromPlaylist { .. }
            | ApiCmd::Unfollow(_) => drop(self.changes.send((job, cmd))),
            ApiCmd::Search { query, offset } => {
                let mut running = lock(&self.searches);
                let mut latest = lock(&self.inner.search);
                // Ein neuer Text macht alle laufenden Suchen überflüssig, Weiterblättern im selben nicht.
                if *latest != query {
                    *latest = query.clone();
                    *running = JoinSet::new();
                }
                while running.try_join_next().is_some() {}
                running.spawn_on(job.search(query, offset), &self.rt);
            }
            ApiCmd::Library
            | ApiCmd::Home
            | ApiCmd::Tracks { .. }
            | ApiCmd::Artist(_)
            | ApiCmd::Searched
            | ApiCmd::KeepSearched(_)
            | ApiCmd::Devices
            | ApiCmd::CheckSaved(_) => drop(self.rt.spawn(job.run(cmd))),
        }
    }
}
impl Drop for Api {
    /// Laufende Aufgaben enden still, `resume` hört auf zu warten.
    fn drop(&mut self) {
        self.inner.epoch.fetch_add(1, Ordering::SeqCst);
    }
}

async fn run_queue(mut queue: UnboundedReceiver<(Job, ApiCmd)>) {
    while let Some((job, cmd)) = queue.recv().await {
        job.run(cmd).await;
    }
}

/// An- und Abmelden nacheinander. Jeder neue Befehl bricht eine wartende Anmeldung ab.
async fn run_session(inner: Arc<Inner>, mut commands: UnboundedReceiver<ApiCmd>) {
    let mut running: Option<JoinHandle<()>> = None;
    loop {
        let cmd = commands.recv().await;
        if let Some(old) = running.take() {
            old.abort();
            // Erst danach ist der Anschluss 8898 wieder frei.
            let _ = old.await;
        }
        match cmd {
            Some(ApiCmd::SignIn { client_id }) => running = Some(tokio::spawn(inner.clone().sign_in(client_id))),
            Some(ApiCmd::SignOut) => inner.sign_out().await,
            Some(_) => {}
            None => return,
        }
    }
}
