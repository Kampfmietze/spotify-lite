//! Alles, was im Hintergrund läuft: Laufzeit, Web API, Soloist, Mitschnitt, Lyrics, Medientasten.
use crate::install;
use lite_api::Api;
use lite_core::{settings::local_dir, *};
use lite_engine::{Engine, EngineConfig};
use lite_levels::Meter;
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
use std::{
    sync::{Arc, Mutex, PoisonError, mpsc},
    time::Duration,
};

type Slot = Arc<Mutex<Option<Engine>>>;
type Job = Box<dyn FnOnce() + Send>;

/// Das Schloss wird nur zum Hineinlegen und Herausnehmen gehalten, nie beim Warten auf Soloist.
fn put(slot: &Slot, e: Option<Engine>) -> Option<Engine> {
    std::mem::replace(&mut *slot.lock().unwrap_or_else(PoisonError::into_inner), e)
}

/// Was Windows und damit Medientasten, Kopfhörer und Stream Deck sehen. Solange ein Titel dasteht, lässt er sich
/// fortsetzen, auch wenn Soloist nach einer Pause „idle“ meldet: Das ist „angehalten“, nicht „beendet“.
fn media_state(p: &Playback, progress: Option<MediaPosition>) -> MediaPlayback {
    match p.status {
        PlayStatus::Playing | PlayStatus::Buffering => MediaPlayback::Playing { progress },
        PlayStatus::Idle if p.track.is_none() => MediaPlayback::Stopped,
        PlayStatus::Paused | PlayStatus::Idle => MediaPlayback::Paused { progress },
    }
}

pub struct Backend {
    pub sink: Sink,
    pub client: reqwest::Client,
    api: Api,
    engine: Slot,
    /// Starten und Beenden von Soloist dauert bis zu zwei Sekunden, deshalb in eigenem Thread und der Reihe nach.
    jobs: mpsc::Sender<Job>,
    /// Soll Soloist laufen?
    wanted: bool,
    pub meter: Option<Meter>,
    media: Option<MediaControls>,
    // Zuletzt, damit alles andere vorher endet.
    rt: tokio::runtime::Runtime,
}

impl Backend {
    pub fn start(settings: &Settings, sink: Sink, hwnd: isize) -> Result<Self, String> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(4)
            .thread_stack_size(1024 * 1024)
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let client = reqwest::Client::builder()
            .user_agent(concat!("Spotify-Lite/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(10))
            .pool_max_idle_per_host(2)
            .build()
            .map_err(|e| e.to_string())?;
        let api = Api::start(
            rt.handle(),
            client.clone(),
            local_dir().join("cache"),
            settings.client_id.clone(),
            sink.clone(),
        );
        let (jobs, todo) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("soloist".into())
            .stack_size(512 * 1024)
            .spawn(move || todo.into_iter().for_each(|job| job()))
            .map_err(|e| e.to_string())?;
        let mut b =
            Self { sink, client, api, engine: Slot::default(), jobs, wanted: false, meter: None, media: None, rt };
        b.media = b.media_keys(hwnd);
        Ok(b)
    }
    pub fn handle(&self) -> &tokio::runtime::Handle {
        self.rt.handle()
    }
    fn media_keys(&self, hwnd: isize) -> Option<MediaControls> {
        let cfg = PlatformConfig { dbus_name: "spotify-lite", display_name: text::APP, hwnd: Some(hwnd as *mut _) };
        let mut m = MediaControls::new(cfg).ok()?;
        let sink = self.sink.clone();
        m.attach(move |e| {
            let k = match e {
                MediaControlEvent::Toggle => MediaKey::Toggle,
                MediaControlEvent::Play => MediaKey::Play,
                MediaControlEvent::Pause | MediaControlEvent::Stop => MediaKey::Pause,
                MediaControlEvent::Next => MediaKey::Next,
                MediaControlEvent::Previous => MediaKey::Prev,
                MediaControlEvent::SetPosition(MediaPosition(d)) => MediaKey::SeekTo(d.as_millis() as u64),
                _ => return,
            };
            sink(Event::Media(k));
        })
        .ok()?;
        Some(m)
    }
    pub fn show_media(&mut self, p: &Playback, new_track: bool) {
        let Some(m) = &mut self.media else { return };
        if new_track && let Some(t) = &p.track {
            let artist = t.artist_line();
            let _ = m.set_metadata(MediaMetadata {
                title: Some(&t.name),
                artist: Some(&artist),
                album: Some(&t.album.name),
                cover_url: t.album.covers.best(300),
                duration: Some(Duration::from_millis(u64::from(t.duration_ms))),
            });
        }
        let progress = Some(MediaPosition(Duration::from_millis(p.position_ms(now_ms()))));
        let _ = m.set_playback(media_state(p, progress));
    }
    pub fn api(&self, c: ApiCmd) {
        self.api.send(c);
    }
    /// `false`: Soloist soll gar nicht laufen.
    pub fn engine(&self, c: EngineCmd) -> bool {
        if let Some(e) = &*self.engine.lock().unwrap_or_else(PoisonError::into_inner) {
            e.send(c);
        }
        self.wanted
    }
    pub fn engine_wanted(&self) -> bool {
        self.wanted
    }
    /// Der Aufseher hat aufgegeben; erst ein neuer Start hilft.
    pub fn engine_gave_up(&mut self) {
        self.wanted = false;
        self.meter = None;
    }
    fn job(&self, f: impl FnOnce() + Send + 'static) {
        // Scheitert nur, wenn der Thread fehlt, und der endet erst mit der App.
        let _ = self.jobs.send(Box::new(f));
    }
    pub fn start_engine(&mut self, volume: u8) -> Result<(), Fault> {
        let exe = install::find_exe().ok_or(Fault::SoloistMissing)?;
        let cfg = EngineConfig { exe, data_dir: install::data_dir(), cache_dir: install::dir().join("cache"), volume };
        self.meter = None;
        self.wanted = true;
        let (slot, rt, sink) = (self.engine.clone(), self.rt.handle().clone(), self.sink.clone());
        self.job(move || {
            drop(put(&slot, None));
            put(&slot, Some(Engine::start(&rt, cfg, sink)));
        });
        Ok(())
    }
    pub fn stop_engine(&mut self) {
        self.meter = None;
        self.wanted = false;
        let slot = self.engine.clone();
        self.job(move || drop(put(&slot, None)));
    }
    /// Beim Schließen: Soloist ordentlich beenden, höchstens zwei Sekunden lang.
    pub fn shutdown(&mut self) {
        self.meter = None;
        drop(put(&self.engine, None));
    }
    pub fn start_meter(&mut self, pid: u32, volume: u8, playing: bool) {
        let m = Meter::start(pid);
        m.set_volume(volume);
        m.set_active(playing);
        self.meter = Some(m);
    }
    /// Lädt neben dem laufenden Soloist her und hält es erst zum Austauschen an.
    pub fn install(&mut self) {
        let (slot, rt) = (self.engine.clone(), self.rt.handle().clone());
        let (client, sink) = (self.client.clone(), self.sink.clone());
        self.job(move || {
            let r = rt.block_on(install::download(&client, &sink)).and_then(|()| {
                drop(put(&slot, None));
                install::swap()
            });
            sink(Event::Install(r.map(|()| InstallStep::Installed)));
        });
    }
    pub fn save_key(&mut self, key: SecretText) {
        self.stop_engine();
        let (rt, sink) = (self.rt.handle().clone(), self.sink.clone());
        self.job(move || {
            let r = match install::find_exe() {
                Some(exe) => rt.block_on(lite_engine::save_key(&exe, &install::data_dir(), &key)),
                None => Err(Fault::SoloistMissing),
            };
            sink(Event::Install(r.map(|()| InstallStep::KeySaved)));
        });
    }
    pub fn lyrics(&self, t: Arc<Track>) {
        #[cfg(feature = "lyrics")]
        {
            let (client, sink) = (self.client.clone(), self.sink.clone());
            self.rt.spawn(async move {
                let result = lite_lyrics::fetch(&client, &local_dir().join("cache").join("lyrics"), &t).await;
                sink(Event::Lyrics { track: t.id, result });
            });
        }
        #[cfg(not(feature = "lyrics"))]
        (self.sink)(Event::Lyrics { track: t.id, result: Ok(Lyrics::Missing) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ein_stehender_titel_gilt_windows_als_angehalten() {
        let state = |status, track: bool| {
            let track = track.then(|| crate::demo::track(0));
            media_state(&Playback { status, track, ..Playback::default() }, None)
        };
        assert_eq!(state(PlayStatus::Playing, true), MediaPlayback::Playing { progress: None });
        assert_eq!(state(PlayStatus::Paused, true), MediaPlayback::Paused { progress: None });
        assert_eq!(state(PlayStatus::Idle, true), MediaPlayback::Paused { progress: None });
        assert_eq!(state(PlayStatus::Idle, false), MediaPlayback::Stopped);
    }
}
