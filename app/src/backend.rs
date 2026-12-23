//! Alles, was im Hintergrund läuft: Laufzeit, Web API, Soloist, Mitschnitt, Lyrics, Medientasten.
use crate::install;
use saite_api::Api;
use saite_core::{settings::local_dir, *};
use saite_engine::{Engine, EngineConfig};
use saite_levels::Meter;
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
use std::{sync::Arc, time::Duration};

pub struct Backend {
    pub sink: Sink,
    pub client: reqwest::Client,
    api: Api,
    engine: Option<Engine>,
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
            .user_agent(concat!("Saite/", env!("CARGO_PKG_VERSION")))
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
        let mut b = Self { sink, client, api, engine: None, meter: None, media: None, rt };
        b.media = b.media_keys(hwnd);
        Ok(b)
    }
    pub fn handle(&self) -> &tokio::runtime::Handle {
        self.rt.handle()
    }
    fn media_keys(&self, hwnd: isize) -> Option<MediaControls> {
        let cfg = PlatformConfig { dbus_name: "saite", display_name: text::APP, hwnd: Some(hwnd as *mut _) };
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
        let _ = m.set_playback(match p.status {
            PlayStatus::Playing | PlayStatus::Buffering => MediaPlayback::Playing { progress },
            PlayStatus::Paused => MediaPlayback::Paused { progress },
            PlayStatus::Idle => MediaPlayback::Stopped,
        });
    }
    pub fn api(&self, c: ApiCmd) {
        self.api.send(c);
    }
    pub fn engine(&self, c: EngineCmd) -> bool {
        self.engine.as_ref().is_some_and(|e| {
            e.send(c);
            true
        })
    }
    pub fn start_engine(&mut self, volume: u8) -> Result<(), Fault> {
        self.stop_engine();
        let exe = install::find_exe().ok_or(Fault::SoloistMissing)?;
        let cfg = EngineConfig { exe, data_dir: install::data_dir(), cache_dir: install::dir().join("cache"), volume };
        self.engine = Some(Engine::start(self.rt.handle(), cfg, self.sink.clone()));
        Ok(())
    }
    pub fn stop_engine(&mut self) {
        self.meter = None;
        self.engine = None;
    }
    pub fn start_meter(&mut self, pid: u32, volume: u8, playing: bool) {
        let m = Meter::start(pid);
        m.set_volume(volume);
        m.set_active(playing);
        self.meter = Some(m);
    }
    pub fn install(&mut self) {
        self.stop_engine();
        self.rt.spawn(install::run(self.client.clone(), self.sink.clone()));
    }
    pub fn save_key(&mut self, key: SecretText) {
        self.stop_engine();
        let sink = self.sink.clone();
        self.rt.spawn(async move {
            let r = match install::find_exe() {
                Some(exe) => saite_engine::save_key(&exe, &install::data_dir(), &key).await,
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
                let result = saite_lyrics::fetch(&client, &local_dir().join("cache").join("lyrics"), &t).await;
                sink(Event::Lyrics { track: t.id, result });
            });
        }
        #[cfg(not(feature = "lyrics"))]
        (self.sink)(Event::Lyrics { track: t.id, result: Ok(Lyrics::Missing) });
    }
}
