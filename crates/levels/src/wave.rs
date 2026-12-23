//! Die Formel der Saite, ohne Windows und ohne Uhr: Pegel hinein, Verlauf heraus.

/// Länge des Verlaufs: 1,6 Sekunden bei 60 Werten je Sekunde.
pub const HIST: usize = 96;
/// Steht für digitale Stille, damit nirgends −∞ gerechnet wird.
pub const SILENCE_DB: f32 = -120.0;

/// Der bereinigte Pegel bleibt in diesen Grenzen. Unter −42 dB ist die Saite ohnehin still; ein tieferer
/// Boden würde `slow` nach einer Pause nur länger klettern lassen. Oben fängt es eine falsche Lautstärke ab.
const DB_MIN: f32 = -80.0;
const DB_MAX: f32 = 60.0;

/// Abstand der Pegelwerte in Sekunden.
const BLOCK_S: f32 = 0.010;
const FAST_UP_S: f32 = 0.005;
const FAST_DOWN_S: f32 = 0.090;
const SLOW_S: f32 = 0.600;
const STIFFNESS: f32 = 900.0;
const DAMPING: f32 = 36.0;

/// Die Feder läuft in 960 Schritten je Sekunde, jeder sechzehnte Wert kommt in den Verlauf (60 Hz).
const STEPS_PER_S: f64 = 960.0;
const STEPS_PER_VALUE: u32 = 16;
/// 400 ms bis zur geraden Linie, in Federschritten.
const CALM_STEPS: u16 = 384;
/// Nach einem Aussetzer nicht mehr nachrechnen, als der Verlauf fasst.
const MAX_TICK_S: f32 = 2.0;

/// Ein Bild der Saite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snapshot {
    /// `h`, geglättet, neuester Wert zuerst, 60 Werte je Sekunde, ohne den Faktor 11.
    pub hist: [f32; HIST],
    /// `laut` von 0 bis 1.
    pub loudness: f32,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self { hist: [0.0; HIST], loudness: 0.0 }
    }
}

/// Die gezupfte Saite. Beginnt aktiv, gerade und mit 100 % Lautstärke.
#[derive(Clone, Debug)]
pub struct Wave {
    fast: f32,
    slow: f32,
    h: f32,
    speed: f32,
    /// Ringpuffer; `newest` zeigt auf den jüngsten Wert.
    hist: [f32; HIST],
    newest: usize,
    /// Noch nicht gerechnete Zeit in Sekunden.
    rest: f64,
    steps: u32,
    /// `CALM_STEPS` = volle Bewegung, 0 = gerade Linie.
    presence: u16,
    volume: u8,
    active: bool,
}

impl Default for Wave {
    fn default() -> Self {
        Self::new()
    }
}

impl Wave {
    pub fn new() -> Self {
        Self {
            fast: DB_MIN,
            slow: DB_MIN,
            h: 0.0,
            speed: 0.0,
            hist: [0.0; HIST],
            newest: 0,
            rest: 0.0,
            steps: 0,
            presence: CALM_STEPS,
            volume: 100,
            active: true,
        }
    }

    /// Alle 10 ms ein Pegel in dBFS, die Lautstärke schon herausgerechnet (siehe [`undo_volume`]).
    /// In Ruhe bleibt der letzte Stand stehen: Nach einer Pause geht es ohne neues Einpendeln weiter.
    pub fn feed_db(&mut self, db: f32) {
        if !self.moving() {
            return;
        }
        let db = if db.is_nan() { DB_MIN } else { db.clamp(DB_MIN, DB_MAX) };
        let fast_s = if db > self.fast { FAST_UP_S } else { FAST_DOWN_S };
        self.fast += (db - self.fast) * (1.0 - (-BLOCK_S / fast_s).exp());
        self.slow += (db - self.slow) * (1.0 - (-BLOCK_S / SLOW_S).exp());
    }

    /// Lässt `dt_s` Sekunden vergehen. Der Verlauf hängt nur an dieser Zeit, nicht an der Zahl der Aufrufe.
    pub fn tick(&mut self, dt_s: f32) {
        if self.is_still() || dt_s.is_nan() || dt_s <= 0.0 {
            return;
        }
        self.rest += f64::from(dt_s.min(MAX_TICK_S));
        // Der kleine Zuschlag fängt Rundung ab, sonst fehlt bei 40 × 0,01 s der letzte Schritt.
        let steps = (self.rest * STEPS_PER_S + 1e-3).floor();
        self.rest -= steps / STEPS_PER_S;
        let target = self.target();
        for _ in 0..steps as u32 {
            self.step(target);
        }
    }

    pub fn set_volume(&mut self, percent: u8) {
        self.volume = percent.min(100);
    }

    /// `false` führt die ganze Saite in 400 ms zur geraden Linie, `true` ebenso weich zurück.
    pub fn set_active(&mut self, playing: bool) {
        self.active = playing;
    }

    /// Gerade Linie, und ohne `set_active(true)` und Lautstärke über 0 bleibt es dabei.
    pub fn is_still(&self) -> bool {
        !self.moving() && self.presence == 0
    }

    pub fn snapshot(&self) -> Snapshot {
        let x = f32::from(self.presence) / f32::from(CALM_STEPS);
        let presence = x * x * (3.0 - 2.0 * x);
        let mut hist = [0.0; HIST];
        for (age, value) in hist.iter_mut().enumerate() {
            *value = self.hist[(self.newest + HIST - age) % HIST] * presence;
        }
        Snapshot { hist: smooth(&smooth(&hist)), loudness: self.loudness() * presence }
    }

    pub(crate) fn volume(&self) -> u8 {
        self.volume
    }

    fn moving(&self) -> bool {
        self.active && self.volume > 0
    }

    fn loudness(&self) -> f32 {
        ((self.slow + 42.0) / 34.0).clamp(0.0, 1.0)
    }

    fn target(&self) -> f32 {
        if !self.moving() {
            return 0.0;
        }
        let pluck = ((self.fast - self.slow) / 8.0).clamp(-1.0, 1.0);
        self.loudness() * pluck * (0.4 + 0.6 * f32::from(self.volume) / 100.0)
    }

    fn step(&mut self, target: f32) {
        let dt = (1.0 / STEPS_PER_S) as f32;
        // Erst die Geschwindigkeit, dann der Weg: so bleibt die Feder stabil.
        self.speed += (STIFFNESS * (target - self.h) - DAMPING * self.speed) * dt;
        self.h += self.speed * dt;
        self.steps += 1;
        if self.steps == STEPS_PER_VALUE {
            self.steps = 0;
            self.newest = (self.newest + 1) % HIST;
            self.hist[self.newest] = self.h;
        }
        if self.moving() {
            self.presence = (self.presence + 1).min(CALM_STEPS);
        } else if self.presence > 0 {
            self.presence -= 1;
            if self.presence == 0 {
                self.straighten();
            }
        }
    }

    fn straighten(&mut self) {
        self.fast = self.slow;
        self.h = 0.0;
        self.speed = 0.0;
        self.hist = [0.0; HIST];
    }
}

/// Einmal [1 2 1]/4; am Rand zählt der Randwert doppelt.
fn smooth(values: &[f32; HIST]) -> [f32; HIST] {
    std::array::from_fn(|i| {
        let before = values[i.saturating_sub(1)];
        let after = values[(i + 1).min(HIST - 1)];
        (before + 2.0 * values[i] + after) / 4.0
    })
}

/// Pegel über alle übergebenen Werte in dBFS, nie unter [`SILENCE_DB`], nie NaN.
pub fn rms_db(samples: &[f32]) -> f32 {
    let sum = samples.iter().map(|s| square(*s)).sum();
    mean_square_db(sum, samples.len())
}

/// Unbrauchbare Werte zählen als Stille.
pub(crate) fn square(sample: f32) -> f64 {
    if sample.is_finite() { f64::from(sample) * f64::from(sample) } else { 0.0 }
}

pub(crate) fn mean_square_db(sum: f64, count: usize) -> f32 {
    if count == 0 || sum <= 0.0 {
        return SILENCE_DB;
    }
    ((10.0 * (sum / count as f64).log10()) as f32).max(SILENCE_DB)
}

/// Rechnet Soloists Lautstärkeregler aus einem gemessenen Pegel heraus.
///
/// Von 100 bis 10 % sind es 0,5 dB je Prozentpunkt. Darunter blendet Soloist die Amplitude geradlinig aus
/// (5 % = −51 dB, 1 % = −65 dB); diesen Verlauf hat Spotifast gemessen (MIT, `soloist/native.rs`).
/// Bei 0 % ist nichts mehr zu retten: Stille.
pub fn undo_volume(db: f32, percent: u8) -> f32 {
    // Auch verstärkte Stille bleibt Stille.
    if percent == 0 || db.is_nan() || db <= SILENCE_DB {
        return SILENCE_DB;
    }
    let percent = f32::from(percent.min(100));
    let lost = if percent >= 10.0 { (100.0 - percent) * 0.5 } else { 45.0 + 20.0 * (10.0 / percent).log10() };
    (db + lost).min(DB_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rms_of_known_signals() {
        assert_eq!(rms_db(&[]), SILENCE_DB);
        assert_eq!(rms_db(&[0.0; 960]), SILENCE_DB);
        assert_eq!(rms_db(&[f32::NAN, f32::INFINITY]), SILENCE_DB);
        assert!(rms_db(&[1.0, -1.0]).abs() < 1e-4);
        assert!((rms_db(&[0.1; 960]) + 20.0).abs() < 1e-3);
    }

    #[test]
    fn volume_is_undone() {
        for (percent, lost) in [(100, 0.0), (72, 14.0), (40, 30.0), (10, 45.0), (5, 51.02), (1, 65.0)] {
            assert!((undo_volume(-70.0, percent) - (lost - 70.0)).abs() < 0.01, "{percent} %");
        }
        assert_eq!(undo_volume(-10.0, 0), SILENCE_DB);
        assert_eq!(undo_volume(f32::NEG_INFINITY, 1), SILENCE_DB);
        assert_eq!(undo_volume(f32::NAN, 50), SILENCE_DB);
        assert_eq!(undo_volume(-10.0, 200), -10.0);
    }

    #[test]
    fn history_does_not_depend_on_the_frame_rate() {
        // Pegel fest, damit nur der Takt zählt: 1 s in 25, 60, 240 Bildern.
        let run = |frames: u32| {
            let mut wave = Wave::new();
            (0..100).for_each(|_| wave.feed_db(-10.0));
            (0..frames).for_each(|_| wave.tick(1.0 / frames as f32));
            wave.snapshot()
        };
        let reference = run(60);
        assert!(reference.hist[0] > 0.1);
        for frames in [25, 240] {
            let other = run(frames);
            assert!(reference.hist.iter().zip(other.hist).all(|(a, b)| (a - b).abs() < 1e-5), "{frames}");
        }
        // Eine Sekunde sind genau 60 Werte, davor ist die Saite gerade (2 Werte Rand durch die Glättung).
        assert!(reference.hist[62..].iter().all(|h| *h == 0.0));
        assert!(reference.hist[59] != 0.0);
    }
}
