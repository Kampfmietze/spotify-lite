//! `spotify-lite --demo [--shot <ansicht> <datei.png>] [--farben <name>] [--groesse 940x600] [--zoom 1.5] [--maus x,y[,rechts]] [--ruhe aus|0..1]`
use crate::{demo, logic::Logic};
use egui::{Event as Ev, PointerButton, ViewportCommand, pos2};
use lite_core::*;
use lite_ui::View;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Default)]
pub enum CalmArg {
    #[default]
    Off,
    /// Fester Stand 0..1
    At(f32),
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
            calm: after("--ruhe", 1).map(|s| s.parse().map_or(CalmArg::Off, CalmArg::At)),
            size: after("--groesse", 1).and_then(|s| pair(s, 'x')).and_then(|(w, h)| Some([w, h.parse().ok()?])),
            zoom: after("--zoom", 1).and_then(|s| s.parse().ok()),
            mouse: after("--maus", 1).and_then(|s| pair(s, ',')).and_then(|(x, r)| {
                let (y, k) = r.split_once(',').unwrap_or((&r, ""));
                Some((x, y.parse().ok()?, k.to_owned()))
            }),
        }
    }
    pub fn apply(&self, s: &mut Settings) {
        if let Some(n) = &self.colors
            && let Some((_, c)) = PRESETS.iter().find(|p| p.0.eq_ignore_ascii_case(n))
        {
            s.colors.mode = ColorMode::Own;
            s.colors.own = *c;
        }
    }
    /// Stellt die gewünschte Ansicht her. Ohne `--shot` bleibt die Demo bedienbar.
    pub fn prepare(&self, l: &mut Logic, _view: &mut View) -> Option<Shot> {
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
            "suche-leer" => l.act(Action::Go(Route::Search)),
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
            "farben-cover" => l.store.color_panel = true,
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
        Shot { file, now_ms, n: 0, zoom: self.zoom.unwrap_or(1.0), mouse: self.mouse.clone(), done: Arc::default() }
    }
}

pub struct Shot {
    file: String,
    pub now_ms: u64,
    n: u32,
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
        if self.n == 140 {
            let (file, done) = (self.file.clone(), self.done.clone());
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                let rgba: Vec<u8> = img.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b(), 255]).collect();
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
