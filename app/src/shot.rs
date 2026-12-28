//! `spotify-lite --demo [--shot <ansicht> <datei.png>] [--farben <name>] [--groesse 940x600] [--zoom 1.5] [--maus x,y[,rechts]] [--ruhe aus|an|0..1] [--uhr sekunden] [--nach bilder]
//! [--sprache de|en|…] [--durchsicht aus|leicht|mittel|stark|sehrstark] [--vor weiss|schwarz|bunt|text]`
use crate::{demo, logic::Logic};
use egui::{Event as Ev, PointerButton, ViewportCommand, pos2};
use lite_core::*;
use lite_ui::View;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Default)]
pub enum CalmArg {
    #[default]
    Off,
    /// Fester Stand 0..1 und Sekunden, die das Cover schon schwebt
    At(f32, f32),
    /// Auch im Messlauf der Demo
    On,
}
#[derive(Default)]
pub struct Args {
    pub demo: bool,
    pub shot: Option<(String, String)>,
    pub colors: Option<String>,
    pub size: Option<[f32; 2]>,
    pub zoom: Option<f32>,
    pub mouse: Option<(f32, f32, String)>,
    pub scenario: Option<f32>,
    pub calm: Option<CalmArg>,
    pub level: Option<SeeThrough>,
    pub language: Option<Lang>,
    /// Was in einer Aufnahme hinter dem Fenster liegt
    pub backdrop: Option<String>,
    /// Aufnahme nach so vielen Bildern, etwa mitten in einem Übergang; der Klick aus `--maus` kommt bei Bild 40.
    pub after: Option<u32>,
}
impl Args {
    pub fn parse() -> Self {
        let v: Vec<String> = std::env::args().skip(1).collect();
        let after = |k: &str, n: usize| v.iter().position(|a| a == k).and_then(|i| v.get(i + n)).cloned();
        let pair = |s: String, c: char| {
            let (a, b) = s.split_once(c)?;
            Some((a.parse::<f32>().ok()?, b.to_owned()))
        };
        Self {
            demo: v.iter().any(|a| a == "--demo"),
            shot: after("--shot", 1).zip(after("--shot", 2)),
            colors: after("--farben", 1),
            scenario: after("--szenario", 1).and_then(|s| s.parse().ok()),
            calm: after("--ruhe", 1).map(|s| match s.parse() {
                Ok(t) => CalmArg::At(t, after("--uhr", 1).and_then(|s| s.parse().ok()).unwrap_or(1.2)),
                Err(_) if s == "an" => CalmArg::On,
                Err(_) => CalmArg::Off,
            }),
            after: after("--nach", 1).and_then(|s| s.parse().ok()),
            level: after("--durchsicht", 1).and_then(|s| {
                ["aus", "leicht", "mittel", "stark", "sehrstark"]
                    .iter()
                    .position(|n| *n == s)
                    .map(|i| SeeThrough::ALL[i])
            }),
            language: after("--sprache", 1).and_then(|s| Lang::from_code(&s)),
            backdrop: after("--vor", 1),
            size: after("--groesse", 1).and_then(|s| pair(s, 'x')).and_then(|(w, h)| Some([w, h.parse().ok()?])),
            zoom: after("--zoom", 1).and_then(|s| s.parse().ok()),
            mouse: after("--maus", 1).and_then(|s| pair(s, ',')).and_then(|(x, r)| {
                let (y, k) = r.split_once(',').unwrap_or((&r, ""));
                Some((x, y.parse().ok()?, k.to_owned()))
            }),
        }
    }
    pub fn apply(&self, s: &mut Settings) {
        if self.language.is_some() {
            s.language = self.language;
        }
        if let Some(l) = self.level {
            s.see_through = l;
        }
        if let Some(n) = &self.colors
            && let Some((_, c)) = PRESETS.iter().find(|p| p.0.eq_ignore_ascii_case(n))
        {
            s.colors.mode = ColorMode::Own;
            s.colors.own = *c;
        }
    }
    /// Stellt die gewünschte Ansicht her. Ohne `--shot` bleibt die Demo bedienbar.
    pub fn prepare(&self, l: &mut Logic, looks: &mut View) -> Option<Shot> {
        if !self.demo {
            // Ohne Demo: das echte Programm so aufnehmen, wie es gerade ist.
            return self.shot.as_ref().map(|(_, file)| self.camera(file.clone(), now_ms()));
        }
        let pl = Context::Uri(Uri::new(Kind::Playlist, demo::id(4, 0)));
        l.act(Action::Go(Route::Tracks(pl)));
        for n in [0, 3, 6, 21] {
            let u = demo::track(n * 7).uri();
            l.store.saved.insert(u);
        }
        l.act(Action::PlayContext(pl, Some(demo::track(0).uri())));
        l.store.queue = (1..18).map(|n| demo::track(n * 7)).collect();
        l.store.queue_own = 3;
        let (view, file) = self.shot.clone()?;
        let mut now = 47_300;
        let id = |k, kind, n| Uri::new(kind, demo::id(k, n));
        let play = |l: &mut Logic, n: usize| l.act(Action::PlayTracks(vec![demo::track(n).uri()]));
        match view.as_str() {
            "start" => l.act(Action::Go(Route::Home)),
            "playlist" => {}
            "album" => l.act(Action::Go(Route::Tracks(Context::Uri(id(2, Kind::Album, 1))))),
            "liked" => l.act(Action::Go(Route::Tracks(Context::Liked))),
            "kuenstler" => l.act(Action::Go(Route::Artist(demo::id(3, 0)))),
            "suche" => {
                l.act(Action::Go(Route::Search));
                l.store.search_query = "le".into();
                l.api(ApiCmd::Search { query: "le".into(), offset: 0 });
            }
            "suche-zuletzt" => l.act(Action::FocusSearch),
            "suche-leer" => {
                l.act(Action::FocusSearch);
                l.store.searched.clear();
            }
            "suche-nichts" => {
                l.act(Action::Go(Route::Search));
                l.store.search_query = "Xylophonkeller".into();
                l.api(ApiCmd::Search { query: "Xylophonkeller".into(), offset: 0 });
            }
            "lyrics" => l.store.lyrics_big = true,
            "lyrics-ohne" => {
                l.act(Action::Go(Route::Home));
                play(l, 1);
                l.store.lyrics_big = true;
            }
            "warteschlange" => l.act(Action::ShowSide(Side::Queue)),
            "geraete" => l.act(Action::ShowSide(Side::Devices)),
            "farben" => {
                l.store.color_panel = true;
                l.store.settings.colors.mode = ColorMode::Own;
            }
            "sprache" => {
                l.store.color_panel = true;
                looks.wide_fonts = true;
            }
            "neu" => l.store.update = Some("0.3.0".into()),
            "farben-cover" => l.store.color_panel = true,
            "bibliothek" => {
                l.act(Action::SortLibrary(Sort::Name));
                l.act(Action::Pin(id(4, Kind::Playlist, 0), true));
                l.act(Action::Pin(id(2, Kind::Album, 2), true));
            }
            "leer" => l.act(Action::Go(Route::Tracks(Context::Uri(id(4, Kind::Playlist, 4))))),
            "laden" => {
                l.store.pages.insert(pl, Load::Loading);
                l.store.library = Load::Loading;
            }
            "fehler" => {
                l.store.pages.insert(pl, Load::Failed(Fault::NotAvailable));
                l.store.fault = Some(Fault::Throttled(12));
            }
            "pause" => {
                l.act(Action::TogglePlay);
                now = 0;
            }
            "nichts" => l.store.playback = Playback { volume: 60, ..Default::default() },
            "einrichtung1" => l.store.setup = Some(SetupStep::Account),
            "einrichtung2" => l.store.setup = Some(SetupStep::Soloist { progress: Some(0.42), installed: false }),
            "einrichtung2b" => l.store.setup = Some(SetupStep::Soloist { progress: None, installed: true }),
            "einrichtung3" => {
                l.store.setup = Some(SetupStep::Pair);
                l.store.setup_busy = true;
            }
            v if v.starts_with("cover") => {
                // cover0 … cover19: laufender Titel mit diesem Cover
                let n: usize = v[5..].parse().unwrap_or(0);
                let mut t = (*demo::track(n)).clone();
                t.album = Arc::new(AlbumRef {
                    covers: Covers(Box::new([Cover { px: 640, url: format!("demo:{n}").into() }])),
                    ..(*t.album).clone()
                });
                l.store.playback.track = Some(Arc::new(t));
            }
            _ => {}
        }
        let t0 = now_ms();
        if l.store.playback.playing() {
            l.store.playback.anchor = Anchor { position_ms: now, timestamp_ms: t0, speed: 1.0 };
        }
        Some(self.camera(file, t0))
    }
    fn camera(&self, file: String, now_ms: u64) -> Shot {
        Shot {
            backdrop: self.backdrop.clone(),
            file,
            now_ms,
            n: 0,
            at: self.after.unwrap_or(140),
            zoom: self.zoom.unwrap_or(1.0),
            mouse: self.mouse.clone(),
            done: Arc::default(),
        }
    }
}

/// Nachgestellter Desktop, schon weichgezeichnet: einfarbig oder mit großen bunten Flecken.
fn desktop(kind: &str, x: usize, y: usize) -> [f32; 3] {
    let (x, y) = (x as f32, y as f32);
    match kind {
        "weiss" => [style::DESKTOP_LIGHT; 3],
        "bunt" => {
            let wave = |a: f32, b: f32, c: f32| 0.5 + 0.5 * ((x * a + y * b).sin() * (y * a - x * b + c).cos());
            [wave(0.006, 0.004, 0.0), wave(0.004, -0.007, 2.0), wave(-0.005, 0.006, 4.0)]
                .map(|v| ((v - 0.5) * 1.2 + 0.42).clamp(0.05, 0.85))
        }
        _ => [style::DESKTOP_DARK; 3],
    }
}

pub struct Shot {
    file: String,
    pub now_ms: u64,
    pub backdrop: Option<String>,
    n: u32,
    at: u32,
    zoom: f32,
    mouse: Option<(f32, f32, String)>,
    done: Arc<Mutex<bool>>,
}
impl Shot {
    /// Tut so, als läge die Maus an einer Stelle.
    pub fn inject(&mut self, raw: &mut egui::RawInput) {
        raw.events.retain(|e| !matches!(e, Ev::PointerMoved(_) | Ev::PointerGone | Ev::PointerButton { .. }));
        raw.time = Some(f64::from(self.n) / 60.0);
        raw.focused = true;
        let Some((x, y, kind)) = &self.mouse else { return };
        let pos = pos2(*x, *y);
        // Nur einmal bewegen, sonst erscheinen Tooltips nie.
        if self.n <= 1 {
            raw.events.push(Ev::PointerMoved(pos));
        }
        let button = if kind == "rechts" { PointerButton::Secondary } else { PointerButton::Primary };
        if !kind.is_empty() && (self.n == 40 || self.n == 42) {
            raw.events.push(Ev::PointerButton { pos, button, pressed: self.n == 40, modifiers: egui::Modifiers::NONE });
        }
    }
    /// Zählt Bilder; nach zwei Sekunden Einschwingen wird aufgenommen. `true` = fertig.
    pub fn frame(&mut self, ctx: &egui::Context) -> bool {
        self.n += 1;
        if self.n == 1 && self.zoom != 1.0 {
            ctx.set_zoom_factor(self.zoom / ctx.native_pixels_per_point().unwrap_or(1.0));
        }
        if self.n == self.at {
            let (file, done, behind) = (self.file.clone(), self.done.clone(), self.backdrop.clone());
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                let w = img.width();
                let rgba: Vec<u8> = img
                    .pixels()
                    .iter()
                    .enumerate()
                    .flat_map(|(i, c)| {
                        // Wie Windows: vormultipliziert über den weichgezeichneten Desktop
                        let b = behind.as_deref().map_or([0.0; 3], |k| desktop(k, i % w, i / w));
                        let mix = |v: u8, b: f32| {
                            (f32::from(v) + b * (255.0 - f32::from(c.a()))).round().clamp(0.0, 255.0) as u8
                        };
                        [mix(c.r(), b[0]), mix(c.g(), b[1]), mix(c.b(), b[2]), 255]
                    })
                    .collect();
                let r =
                    image::save_buffer(&file, &rgba, img.width() as u32, img.height() as u32, image::ColorType::Rgba8);
                if let Err(e) = r {
                    eprintln!("{e}");
                }
                if let Ok(mut d) = done.lock() {
                    *d = true;
                }
            })));
        }
        self.n > 400 || self.done.lock().is_ok_and(|d| *d)
    }
}
