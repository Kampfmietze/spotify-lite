//! Die vier Kunstsignale aus docs/STYLE.md, als Ton erzeugt und durch die ganze Rechnung geschickt.
//!
//! STYLE.md beschreibt sie nur in Worten. „Klingt in x ms ab“ heißt hier: Zeitkonstante x. Zwei Größen
//! lässt der Text offen, und an ihnen hängt der Hub. Sie sind mit Blick auf die Sollbereiche gewählt, also
//! sichern diese Tests die Formel gegen Änderungen, sie bestätigen die Sollwerte nicht unabhängig:
//! - Pop, Pegel des Akkords: −14 dBFS ergibt rund 9 Punkte, −26 dBFS rund 14,5.
//! - Gitarre, Anschlagstärke: 0,2 bis 1 ergibt rund 5,5 Punkte, 0,6 bis 1 nur rund 4.

use std::f32::consts::TAU;

use saite_levels::{Snapshot, Wave, rms_db, undo_volume};

const RATE: usize = 48_000;
const BLOCK: usize = RATE / 100;
const SECONDS: usize = 42;
/// Einschwingen von `slow` zählt nicht mit.
const SETTLE_S: usize = 4;

/// Kleiner Zufall mit festem Anfang (xorshift), gleichverteilt von −1 bis 1.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

fn seconds(i: usize) -> f32 {
    i as f32 / RATE as f32
}

fn sine(hz: f32, t: f32) -> f32 {
    (TAU * (hz * t).fract()).sin()
}

/// Bringt den mittleren Pegel (RMS über alles) auf `db`.
fn at_level(mut signal: Vec<f32>, db: f32) -> Vec<f32> {
    let gain = 10_f32.powf((db - rms_db(&signal)) / 20.0);
    signal.iter_mut().for_each(|s| *s *= gain);
    signal
}

/// 55-Hz-Schlag alle 0,5 s, Rauschen auf jedem zweiten, leiser Dauerakkord, leicht übersteuert.
fn pop() -> Vec<f32> {
    let mut noise = Noise(0x5A17E);
    let mixed: Vec<f32> = (0..SECONDS * RATE)
        .map(|i| {
            let since = seconds(i % (RATE / 2));
            let decay = (-since / 0.120).exp();
            let kick = sine(55.0, since) * decay;
            let snare = if (i / (RATE / 2)) % 2 == 1 { noise.next() * 0.5 * decay } else { 0.0 };
            let t = seconds(i);
            let chord = (sine(220.0, t) + sine(277.2, t) + sine(329.6, t)) / 6.0;
            // Weiches Übersteuern: Spitzen über 1 werden rund.
            (kick + snare + chord).tanh()
        })
        .collect();
    at_level(mixed, -10.0)
}

/// Zupftöne zwischen 200 und 300 Hz, 300 ms Abklingen, im Mittel 4 je Sekunde, Abstand und Stärke unregelmäßig.
fn guitar(seed: u32) -> Vec<f32> {
    let mut noise = Noise(seed);
    let mut signal = vec![0.0; SECONDS * RATE];
    let mut start = 0.0;
    while start < SECONDS as f32 {
        let hz = 250.0 + 50.0 * noise.next();
        let strength = 0.6 + 0.4 * noise.next();
        let first = (start * RATE as f32) as usize;
        for (i, s) in signal[first..].iter_mut().take(3 * RATE).enumerate() {
            let t = seconds(i);
            *s += sine(hz, t) * strength * (-t / 0.300).exp();
        }
        start += 0.25 * (1.0 + 0.5 * noise.next());
    }
    at_level(signal, -25.0)
}

/// Vier Dauertöne, die alle 7 s gemeinsam an- und abschwellen.
fn strings(db: f32) -> Vec<f32> {
    let signal = (0..SECONDS * RATE)
        .map(|i| {
            let t = seconds(i);
            let swell = 0.6 - 0.4 * (TAU * t / 7.0).cos();
            [196.0, 293.7, 392.0, 493.9].iter().map(|hz| sine(*hz, t)).sum::<f32>() * swell
        })
        .collect();
    at_level(signal, db)
}

/// Schickt den Ton so durch die Rechnung, wie er bei `percent` Lautstärke im Mitschnitt ankäme.
fn play(signal: &[f32], percent: u8) -> Vec<Snapshot> {
    let lost = undo_volume(0.0, percent);
    let gain = if percent == 0 { 0.0 } else { 10_f32.powf(-lost / 20.0) };
    let mut wave = Wave::new();
    wave.set_volume(percent);
    let mut out = Vec::new();
    for block in signal.chunks_exact(BLOCK) {
        let heard: Vec<f32> = block.iter().map(|s| s * gain).collect();
        wave.feed_db(undo_volume(rms_db(&heard), percent));
        wave.tick(0.010);
        out.push(wave.snapshot());
    }
    out.split_off(SETTLE_S * 100)
}

/// Hub: Abstand vom 5. zum 95. Perzentil am Abspielkopf, in Punkten.
fn travel(frames: &[Snapshot]) -> f32 {
    let mut y: Vec<f32> = frames.iter().map(|f| 11.0 * f.hist[0]).collect();
    y.sort_by(f32::total_cmp);
    let at = |p: f32| y[((y.len() - 1) as f32 * p).round() as usize];
    at(0.95) - at(0.05)
}

fn measure(name: &str, signal: &[f32]) -> f32 {
    let points = travel(&play(signal, 100));
    println!("{name}: {:.1} dBFS, Hub {points:.2} Punkte", rms_db(signal));
    points
}

#[test]
fn pop_moves_7_to_10_points() {
    let points = measure("Pop", &pop());
    assert!((7.0..=10.0).contains(&points), "{points}");
}

#[test]
fn guitar_moves_5_to_8_points() {
    // Drei Zufallsfolgen, damit es nicht an einer glücklichen hängt
    for seed in [0x6172, 77, 12_345] {
        let points = measure("Gitarre", &guitar(seed));
        assert!((5.0..=8.0).contains(&points), "{points}");
    }
}

#[test]
fn strings_move_less_than_3_points() {
    let points = measure("Streicher", &strings(-28.0));
    assert!(points < 3.0, "{points}");
}

#[test]
fn almost_silent_strings_do_not_move() {
    let points = measure("Leise Streicher", &strings(-54.0));
    assert_eq!(points, 0.0);
}

#[test]
fn at_20_percent_the_travel_is_about_half() {
    let signal = pop();
    let ratio = travel(&play(&signal, 20)) / travel(&play(&signal, 100));
    println!("20 % zu 100 %: {ratio:.2}");
    assert!((0.45..=0.6).contains(&ratio), "{ratio}");
}

#[test]
fn muted_is_flat() {
    assert!(play(&pop(), 0).iter().all(|f| *f == Snapshot::default()));
    // Auch wenn trotz 0 % ein Pegel gemeldet wird.
    let mut wave = Wave::new();
    wave.set_volume(0);
    for _ in 0..200 {
        wave.feed_db(0.0);
        wave.tick(0.010);
    }
    assert_eq!(wave.snapshot(), Snapshot::default());
}

#[test]
fn pause_straightens_the_whole_string_in_400_ms_and_music_returns() {
    let signal = pop();
    let mut wave = Wave::new();
    let run = |wave: &mut Wave, blocks: usize| {
        for block in signal.chunks_exact(BLOCK).take(blocks) {
            wave.feed_db(rms_db(block));
            wave.tick(0.010);
        }
    };
    let peak = |wave: &Wave| wave.snapshot().hist.iter().fold(0.0_f32, |m, h| m.max(h.abs()));
    run(&mut wave, 400);
    let before = wave.snapshot();
    assert!(peak(&wave) > 0.3 && before.loudness > 0.5);

    wave.set_active(false);
    assert_eq!(wave.snapshot(), before, "kein Sprung beim Pausieren");
    run(&mut wave, 20);
    assert!(peak(&wave) > 0.0 && !wave.is_still());
    run(&mut wave, 20);
    assert_eq!(wave.snapshot(), Snapshot::default());
    assert!(wave.is_still());

    wave.set_active(true);
    assert_eq!(wave.snapshot(), Snapshot::default(), "kein Sprung beim Weiterspielen");
    run(&mut wave, 100);
    assert!(peak(&wave) > 0.3 && wave.snapshot().loudness > 0.5);
}

#[test]
fn nothing_ever_becomes_nan() {
    let odd = [f32::NEG_INFINITY, 0.0, f32::NAN, f32::INFINITY, -1e30, 1e30, f32::MIN, f32::MAX, -20.0];
    let mut wave = Wave::new();
    for round in 0..2_000_usize {
        let percent = (round * 7 % 256) as u8;
        wave.set_volume(percent);
        wave.set_active(round % 97 > 30);
        let db = odd[round % odd.len()];
        assert!(undo_volume(db, percent).is_finite());
        wave.feed_db(db);
        wave.tick([0.010, f32::NAN, -1.0, f32::INFINITY, 0.0, 0.016][round % 6]);
        let shot = wave.snapshot();
        assert!(shot.hist.iter().all(|h| h.is_finite() && h.abs() < 2.0));
        assert!((0.0..=1.0).contains(&shot.loudness));
    }
}
