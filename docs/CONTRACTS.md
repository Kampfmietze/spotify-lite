# Vertrag

`crates/core` ist der Vertrag. Während einer Welle ändert ihn niemand. Fehlt etwas: melden, nicht einbauen.
Die Typen stehen in `ids.rs`, `model.rs`, `msg.rs`, `state.rs`, `color.rs`, `style.rs`, `settings.rs`, `text.rs`. Lies die Dateien, die du brauchst.

## Regeln
- Jedes Crate kennt nur `saite-core`. `app` verbindet sie.
- Der UI-Thread besitzt `Store`. Hintergrundarbeit meldet `Event`s über `Sink`. Im UI-Thread blockiert nichts.
- Ansichten lesen `&Store` und schieben `Action`s in `&mut Vec<Action>`. Sie ändern nichts selbst.
- Kein `unwrap` bei Netz, Dateien, Prozessen. Tokens und Schlüssel erscheinen nie in Log, Fehlertext oder `Debug`.
- Texte der Oberfläche nur aus `core::text`, Maße nur aus `core::style`, Farben nur aus `Store::palette`.
- Kommentare auf Deutsch und nur, wo der Grund nicht offensichtlich ist. `cargo fmt`, `cargo clippy -p <crate> --all-targets -- -D warnings`.

## Öffentliche Schnittstellen der Bausteine
```rust
// engine
pub struct Engine;                       // Drop beendet Soloist
impl Engine {
    pub fn start(rt: &tokio::runtime::Handle, cfg: EngineConfig, sink: Sink) -> Engine;
    pub fn send(&self, cmd: EngineCmd);  // blockiert nie
}
pub struct EngineConfig { pub exe: PathBuf, pub data_dir: PathBuf, pub cache_dir: PathBuf, pub volume: u8 }
pub async fn save_key(exe: &Path, data_dir: &Path, key: &SecretText) -> Result<(), Fault>; // über stdin
pub fn build_date(version_output: &str) -> Option<u64>;  // Unix-Sekunden

// api
pub struct Api;
impl Api {
    pub fn start(rt: &tokio::runtime::Handle, client: reqwest::Client, cache_dir: PathBuf, client_id: Option<String>, sink: Sink) -> Api;
    pub fn send(&self, cmd: ApiCmd);
}

// levels
pub struct Meter;                        // Drop beendet den Mitschnitt
impl Meter {
    pub fn start(pid: u32) -> Meter;     // eigener Thread; Fehler => stille Saite, nie Absturz
    pub fn set_volume(&self, percent: u8);
    pub fn set_active(&self, playing: bool);   // false => in 400 ms gerade
    pub fn snapshot(&self) -> Snapshot;
}
pub struct Snapshot { pub hist: [f32; 96], pub loudness: f32 }   // hist geglättet, neuester Wert zuerst
pub struct Wave;                         // reine Formel, ohne Windows, auch für die Demo

// lyrics
pub async fn fetch(client: &reqwest::Client, cache_dir: &Path, track: &Track) -> Result<Lyrics, Fault>;
pub fn parse_lrc(s: &str) -> Vec<LyricLine>;
pub fn active_line(lines: &[LyricLine], pos_ms: u64) -> Option<usize>;

// artwork
pub struct Artwork;                      // laden, dekodieren in Anzeigegröße, Plattencache; Ergebnis über Kanal
pub struct Decoded { pub url: Arc<str>, pub px: u16, pub size: [usize; 2], pub rgba: Vec<u8>, pub palette: Option<Palette> }
impl Artwork {
    pub fn start(rt: &tokio::runtime::Handle, client: reqwest::Client, cache_dir: PathBuf, wake: Arc<dyn Fn() + Send + Sync>) -> Artwork;
    pub fn request(&self, url: &str, px: u16, want_palette: bool);   // mehrfach gleiche Anfrage = einmal laden
    pub fn poll(&self) -> Vec<Decoded>;
}
pub fn palette(rgb: &[u8], w: usize, h: usize) -> Palette;            // rein, für Tests und Demo
pub struct Lru<T>;                       // nach Bytes begrenzt; `app` legt darin Texturen ab
```

`glass` und `ui` beschreiben ihre Schnittstelle selbst am Anfang von `lib.rs`.
