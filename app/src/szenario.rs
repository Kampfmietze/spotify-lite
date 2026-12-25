//! `spotify-lite --demo --szenario <minuten>`: Messlauf aus Kapitel 5. Schreibt privaten Arbeitssatz und CPU nach stdout.
use crate::{demo, logic::Logic, win};
use egui::{Event as Ev, MouseWheelUnit, TouchPhase, pos2, vec2};
use lite_core::*;
use std::time::Instant;

const SCROLL_S: f32 = 7.0;
const SKIPS: u32 = 10;

pub struct Scenario {
    start: Instant,
    music_s: f32,
    step: u32,
    frames: u32,
    slow: u32,
    /// Sekunden ohne Bild, etwa weil das Fenster minimiert war. Solche Läufe zählen nicht.
    hidden: f32,
    done: bool,
    last_log: f32,
    last_cpu: f64,
    scrolling: bool,
    /// Mit `--ruhe an`: wie ein Fenster im Hintergrund, ohne Mausrad
    calm: bool,
}
impl Scenario {
    pub fn new(minutes: f32, calm: bool) -> Self {
        demo::one_cover_per_track();
        println!(
            "Zeit s; privat MB; Cover MB; CPU % (ganzer Rechner); Bilder/s; Bilder > 25 ms; unsichtbar s; Schritt"
        );
        Self {
            start: Instant::now(),
            music_s: minutes * 60.0,
            step: 0,
            frames: 0,
            slow: 0,
            hidden: 0.0,
            done: false,
            last_log: 0.0,
            last_cpu: win::cpu_seconds(),
            scrolling: false,
            calm,
        }
    }
    pub fn inject(&self, raw: &mut egui::RawInput) {
        raw.focused = !self.calm;
        if self.scrolling && !self.calm {
            raw.events.push(Ev::PointerMoved(pos2(600.0, 500.0)));
            raw.events.push(Ev::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, -120.0),
                phase: TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: egui::Modifiers::NONE,
            });
        }
    }
    /// Beim Schließen: Ein vorzeitiges Ende soll in der Messdatei stehen.
    pub fn close(&self) {
        if !self.done {
            println!("ABGEBROCHEN nach {:.0} s: Fenster vorzeitig geschlossen", self.start.elapsed().as_secs_f32());
        }
    }
    fn log(&mut self, t: f32, textures: usize, what: &str) {
        let cpu = win::cpu_seconds();
        let span = (t - self.last_log).max(0.01);
        let cores = std::thread::available_parallelism().map_or(1.0, |n| n.get() as f64);
        println!(
            "{t:.0}; {:.1}; {:.1}; {:.2}; {:.0}; {}; {:.0}; {what}",
            win::private_working_set() as f64 / 1048576.0,
            textures as f64 / 1048576.0,
            (cpu - self.last_cpu) / f64::from(span) / cores * 100.0,
            self.frames as f32 / span,
            self.slow,
            self.hidden,
        );
        (self.last_log, self.last_cpu, self.frames, self.slow) = (t, cpu, 0, 0);
    }
    /// Einmal je Bild. `true` = fertig.
    pub fn frame(&mut self, l: &mut Logic, textures: usize, dt: f32) -> bool {
        self.frames += 1;
        self.slow += u32::from(dt > 0.025);
        if dt > 2.0 {
            self.hidden += dt;
        }
        let t = self.start.elapsed().as_secs_f32();
        let skips_at = 3.0 + 3.0 * SCROLL_S;
        let lyrics_at = skips_at + SKIPS as f32;
        let music_at = lyrics_at + 6.0;
        let pause_at = music_at + self.music_s;
        // Zeitpunkt des nächsten Schritts
        let due = match self.step {
            0 => 3.0,
            n @ 1..=3 => 3.0 + n as f32 * SCROLL_S,
            n @ 4..=13 => skips_at + (n - 3) as f32,
            14 => lyrics_at + 3.0,
            15 => music_at,
            16 => pause_at,
            17 => pause_at + 2.0,
            _ => pause_at + 12.0,
        };
        if t < due {
            if self.step == 16 && t - self.last_log >= 60.0 {
                self.log(t, textures, "Musik");
            }
            return false;
        }
        match self.step {
            0 => self.log(t, textures, "nach dem Start"),
            1..=3 => self.log(t, textures, "Playlist gescrollt"),
            13 => self.log(t, textures, "zehn Titelwechsel"),
            15 => self.log(t, textures, "Lyrics auf und zu"),
            16 => self.log(t, textures, "Musik, Ende"),
            // Ausschwingen nicht mitzählen
            17 => self.log(t, textures, "Übergang zur Pause"),
            18 => {
                self.log(t, textures, "Pause, 10 s");
                self.done = true;
                return true;
            }
            _ => {}
        }
        match self.step {
            n @ 0..=2 => {
                self.scrolling = true;
                l.act(Action::Go(Route::Tracks(Context::Uri(Uri::new(Kind::Playlist, demo::id(4, n as usize))))));
            }
            n @ 3..=12 => {
                self.scrolling = false;
                let _ = n;
                l.act(Action::Next);
            }
            13 | 14 => l.act(Action::ToggleLyrics),
            16 => l.act(Action::TogglePlay),
            _ => {}
        }
        self.step += 1;
        false
    }
}
