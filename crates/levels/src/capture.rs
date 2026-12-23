//! Mitschnitt eines einzelnen Prozesses (samt Kindern) über WASAPI Process Loopback.
//!
//! Es wird nie Audio aufgehoben: Jedes Paket fließt sofort in die Quadratsumme des laufenden 10-ms-Blocks.
//! Jeder Fehler heißt „stille Linie“; der Thread versucht es mit wachsendem Abstand neu.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use wasapi::{AudioClient, DeviceEnumerator, Direction, SampleType, StreamMode, WasapiError, WaveFormat};

use crate::wave::{SILENCE_DB, Snapshot, Wave, mean_square_db, square, undo_volume};

const RATE: usize = 48_000;
const CHANNELS: usize = 2;
const BLOCK_SAMPLES: usize = RATE / 100 * CHANNELS;
const FRAME_BYTES: usize = 4 * CHANNELS;
const BLOCK_S: f32 = 0.010;
/// Eine halbe Sekunde. Größere Pakete sind ein Fehler des Treibers.
const MAX_PACKET_FRAMES: usize = RATE / 2;

const RETRY_MIN: Duration = Duration::from_secs(1);
const RETRY_MAX: Duration = Duration::from_secs(30);
/// Bleibt es trotz Wiedergabe so lange digital still, wird der Mitschnitt neu aufgebaut.
const DEAF_MIN: Duration = Duration::from_secs(5);
const DEAF_MAX: Duration = Duration::from_secs(60);
/// So lange darf ein Paket ausbleiben, bis Stille eingesetzt wird.
const GAP: Duration = Duration::from_millis(50);
const GAP_BLOCKS: usize = 5;
const FADE_TICK: Duration = Duration::from_millis(10);

/// Misst einen Prozess in einem eigenen Thread. Beginnt in Ruhe mit 100 % Lautstärke; erst
/// `set_active(true)` startet den Mitschnitt. Drop beendet den Thread, ohne auf ihn zu warten.
pub struct Meter {
    shared: Arc<Shared>,
}

impl Meter {
    pub fn start(pid: u32) -> Meter {
        let shared = Arc::new(Shared::new());
        let worker = Arc::clone(&shared);
        // Startet der Thread nicht, bleibt die Linie eben gerade.
        let _ = thread::Builder::new().name("pegel".into()).stack_size(512 * 1024).spawn(move || run(&worker, pid));
        Meter { shared }
    }

    /// Soloists Lautstärke von 0 bis 100. Bei 0 ruht auch der Mitschnitt.
    pub fn set_volume(&self, percent: u8) {
        self.shared.change(|s| s.wave.set_volume(percent));
    }

    /// `false` führt die Linie in 400 ms zur geraden Linie, danach schläft der Thread.
    pub fn set_active(&self, playing: bool) {
        self.shared.change(|s| s.playing = playing);
    }

    pub fn snapshot(&self) -> Snapshot {
        self.shared.lock().wave.snapshot()
    }

    /// Letzter 10-ms-Pegel in dBFS, Lautstärke herausgerechnet. Nur zum Nachmessen.
    pub fn level_db(&self) -> f32 {
        self.shared.lock().level_db
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        self.shared.change(|s| s.stop = true);
    }
}

struct State {
    wave: Wave,
    level_db: f32,
    playing: bool,
    /// Falsch nach einem Fehler, bis der Mitschnitt wieder läuft.
    online: bool,
    stop: bool,
}

impl State {
    fn wanted(&self) -> bool {
        !self.stop && self.playing && self.wave.volume() > 0
    }
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    fn new() -> Self {
        let mut wave = Wave::new();
        wave.set_active(false);
        let state = State { wave, level_db: SILENCE_DB, playing: false, online: true, stop: false };
        Self { state: Mutex::new(state), changed: Condvar::new() }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, edit: impl FnOnce(&mut State)) {
        let mut state = self.lock();
        edit(&mut state);
        let active = state.playing && state.online;
        state.wave.set_active(active);
        if !state.wanted() {
            state.level_db = SILENCE_DB;
        }
        drop(state);
        self.changed.notify_all();
    }

    fn feed(&self, raw_db: f32) {
        let mut state = self.lock();
        let db = undo_volume(raw_db, state.wave.volume());
        state.level_db = db;
        state.wave.feed_db(db);
        state.wave.tick(BLOCK_S);
    }

    /// Wartet, bis `done` gilt oder `until` erreicht ist, und lässt die Linie dabei ausklingen. Liegt sie
    /// gerade, schläft der Thread ohne Takt. Falsch heißt: Der `Meter` ist weg.
    fn wait(&self, until: Option<Instant>, done: impl Fn(&State) -> bool) -> bool {
        let mut last = Instant::now();
        let mut state = self.lock();
        loop {
            let now = Instant::now();
            state.wave.tick((now - last).as_secs_f32());
            last = now;
            if state.stop {
                return false;
            }
            if done(&state) || until.is_some_and(|t| now >= t) {
                return true;
            }
            let nap = if state.wave.is_still() { until.map(|t| t - now) } else { Some(FADE_TICK) };
            state = match nap {
                Some(nap) => self.changed.wait_timeout(state, nap).unwrap_or_else(PoisonError::into_inner).0,
                None => self.changed.wait(state).unwrap_or_else(PoisonError::into_inner),
            };
        }
    }
}

/// COM gilt je Thread und muss die WASAPI-Objekte überleben.
struct Com(bool);

impl Com {
    fn new() -> Self {
        Self(wasapi::initialize_mta().is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: Gleicher Thread, Aufruf war erfolgreich, und alle WASAPI-Objekte leben nur in `record`.
            unsafe { wasapi::deinitialize() };
        }
    }
}

enum End {
    /// Pause, stumm oder Ende.
    NotWanted,
    /// Zu lange digitale Stille.
    Deaf,
}

fn run(shared: &Shared, pid: u32) {
    let _com = Com::new();
    let mut retry = RETRY_MIN;
    let mut patience = DEAF_MIN;
    while shared.wait(None, State::wanted) {
        let mut heard = false;
        let end = record(shared, pid, patience, &mut heard);
        if heard {
            retry = RETRY_MIN;
            patience = DEAF_MIN;
        }
        match end {
            Ok(End::NotWanted) => {}
            Ok(End::Deaf) => patience = (patience * 2).min(DEAF_MAX),
            Err(_) => {
                shared.change(|s| s.online = false);
                // Drückt jemand Pause und wieder Play, geht es sofort weiter.
                if !shared.wait(Some(Instant::now() + retry), |s| !s.wanted()) {
                    return;
                }
                retry = (retry * 2).min(RETRY_MAX);
            }
        }
    }
}

/// Hält den Strom an, bevor das Ereignis geschlossen wird, das er auslöst.
struct Running<'a>(&'a AudioClient);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        let _ = self.0.stop_stream();
    }
}

/// Ein Mitschnitt vom Aufbau bis zum Ende. Nach jeder Pause entsteht er neu: So überlebt er Gerätewechsel,
/// hält in Ruhe nichts fest und braucht kein `Reset`, das den Process Loopback verstummen lassen kann.
fn record(shared: &Shared, pid: u32, patience: Duration, heard: &mut bool) -> Result<End, WasapiError> {
    let format = WaveFormat::new(32, 32, SampleType::Float, RATE, CHANNELS, None);
    let mut client = AudioClient::new_application_loopback_client(pid, true)?;
    let mode = StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 200_000 };
    client.initialize_client(&format, Direction::Capture, mode, None)?;
    let event = client.set_get_eventhandle()?;
    let packets = client.get_audiocaptureclient()?;
    client.start_stream()?;
    let _running = Running(&client);
    shared.change(|s| s.online = true);

    let mut bytes = vec![0; BLOCK_SAMPLES * 4];
    let mut block = Block::default();
    let mut last_packet = Instant::now();
    let mut last_sound = Instant::now();
    loop {
        // Auch ohne Ereignis weiter: Pause und Ende müssen bemerkt werden.
        let _ = event.wait_for_event(GAP.as_millis() as u32);
        if !shared.lock().wanted() {
            return Ok(End::NotWanted);
        }
        while let Some(frames @ 1..) = packets.get_next_packet_size()? {
            let len = frames as usize * FRAME_BYTES;
            if frames as usize > MAX_PACKET_FRAMES {
                return Err(WasapiError::DataLengthTooShort { received: MAX_PACKET_FRAMES, expected: frames as usize });
            }
            if bytes.len() < len {
                bytes.resize(len, 0);
            }
            let (read, _) = packets.read_from_device(&mut bytes)?;
            last_packet = Instant::now();
            for sample in bytes[..read as usize * FRAME_BYTES].as_chunks::<4>().0 {
                if let Some(db) = block.push(f32::from_le_bytes(*sample)) {
                    if db > SILENCE_DB {
                        if !*heard {
                            // Erst jetzt gibt es die Sitzung sicher.
                            let _ = name_session(pid);
                        }
                        *heard = true;
                        last_sound = last_packet;
                    }
                    shared.feed(db);
                }
            }
        }
        if last_packet.elapsed() >= GAP {
            last_packet = Instant::now();
            (0..GAP_BLOCKS).for_each(|_| shared.feed(SILENCE_DB));
        }
        if last_sound.elapsed() >= patience {
            return Ok(End::Deaf);
        }
    }
}

/// Gibt der Tonsitzung dieses Prozesses Namen und Symbol der App, damit der Lautstärkemixer nicht „soloist“ zeigt.
fn name_session(pid: u32) -> Result<(), WasapiError> {
    let icon = std::env::current_exe().map(|p| format!("{},0", p.display())).unwrap_or_default();
    let devices = DeviceEnumerator::new()?.get_device_collection(Direction::Render)?;
    // Ein störrisches Gerät hält die anderen nicht auf.
    for device in (&devices).into_iter().flatten() {
        let Ok(sessions) = device.get_iaudiosessionmanager().and_then(|m| m.get_audiosessionenumerator()) else {
            continue;
        };
        for s in (0..sessions.get_count()?).filter_map(|i| sessions.get_session(i).ok()) {
            if s.get_process_id().is_ok_and(|p| p == pid) {
                s.set_display_name(lite_core::text::APP)?;
                s.set_icon_path(&icon)?;
            }
        }
    }
    Ok(())
}

/// Quadratsumme des laufenden 10-ms-Blocks.
#[derive(Default)]
struct Block {
    sum: f64,
    count: usize,
}

impl Block {
    fn push(&mut self, sample: f32) -> Option<f32> {
        self.sum += square(sample);
        self.count += 1;
        if self.count < BLOCK_SAMPLES {
            return None;
        }
        let db = mean_square_db(self.sum, self.count);
        *self = Self::default();
        Some(db)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rms_db;

    fn until(what: &str, done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(5), "{what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn block_measures_like_rms_db() {
        let samples: Vec<f32> = (0..BLOCK_SAMPLES).map(|i| (i as f32 * 0.1).sin() * 0.3).collect();
        let mut block = Block::default();
        let levels: Vec<f32> = samples.iter().chain(&samples).filter_map(|s| block.push(*s)).collect();
        assert_eq!(levels, [rms_db(&samples); 2]);
    }

    #[test]
    fn drop_ends_the_thread_asleep_and_awake() {
        for playing in [false, true] {
            let meter = Meter::start(std::process::id());
            meter.set_active(playing);
            thread::sleep(Duration::from_millis(100));
            let shared = Arc::downgrade(&meter.shared);
            drop(meter);
            until("Thread läuft noch", || shared.strong_count() == 0);
        }
    }

    #[test]
    fn unknown_process_is_a_still_string() {
        // Ungerade Nummern vergibt Windows nie.
        let meter = Meter::start(0xFFFF_FFF1);
        meter.set_active(true);
        thread::sleep(Duration::from_millis(300));
        assert_eq!(meter.snapshot(), Snapshot::default());
    }

    #[test]
    fn failure_and_pause_calm_the_string_within_400_ms() {
        for failure in [false, true] {
            let shared = Shared::new();
            shared.change(|s| s.playing = true);
            (0..100).for_each(|i| shared.feed(if i % 50 < 10 { -5.0 } else { -30.0 }));
            assert!(shared.lock().wave.snapshot().hist.iter().any(|h| h.abs() > 0.05));
            shared.change(|s| if failure { s.online = false } else { s.playing = false });
            let start = Instant::now();
            assert!(shared.wait(None, |s| s.wave.is_still()));
            let took = start.elapsed().as_millis();
            assert!((380..600).contains(&took), "{took} ms");
            assert_eq!(shared.lock().wave.snapshot(), Snapshot::default());
        }
    }
}
