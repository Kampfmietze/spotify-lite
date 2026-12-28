//! Spotify Lite: Fenster, Zusammenbau, Bildtakt.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod backend;
mod demo;
mod fonts;
mod install;
mod leiste;
mod logic;
mod ruhe;
mod shot;
mod szenario;
mod textures;
mod umzug;
mod update;
mod vorn;
mod win;

use backend::Backend;
use egui::ViewportBuilder;
use lite_core::*;
use lite_glass::{Change, Glass, Scene};
use lite_levels::Wave;
use lite_ui::{Cx, View};
use logic::Logic;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
use textures::Textures;

struct App {
    logic: Logic,
    view: View,
    glass: Glass,
    textures: Textures,
    events: mpsc::Receiver<Event>,
    /// Nur in der Demo: die Formel ohne Mitschnitt
    wave: Option<Wave>,
    demo_t: f32,
    feed: f32,
    last: Instant,
    hwnd: isize,
    acrylic: bool,
    acrylic_shown: bool,
    /// Transparenzeffekte in Windows
    clear: bool,
    /// Geladene Schriften: auch die großen, und für welche Sprache
    fonts: (bool, Lang),
    cover_url: String,
    still_since: Instant,
    slow_check: Instant,
    covered: bool,
    calm: ruhe::Calm,
    songs: lite_ui::calm::Songs,
    words: lite_ui::calm::Words,
    /// `--ruhe`: für Aufnahmen und Messläufe
    calm_arg: Option<shot::CalmArg>,
    /// Mit `--szenario` ohne Demo: Bilder, Sekunden und hellster Sprung des Lichts in der Ruheansicht
    calm_log: Option<(u32, f32, f32)>,
    shot: Option<shot::Shot>,
    scenario: Option<szenario::Scenario>,
    cleanup: umzug::Cleanup,
    /// Das Setup möchte, dass die App sich an die Taskleiste heften lässt.
    pin: bool,
    /// Knöpfe in der Vorschau der Taskleiste
    bar: leiste::Bar,
    out: Vec<Action>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, args: shot::Args) -> Result<Self, String> {
        let gl = cc.gl.as_ref().ok_or("OpenGL fehlt")?;
        let hwnd = match cc.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
            _ => 0,
        };
        win::set_icon(hwnd);
        vorn::watch(hwnd);
        // Strg+Plus würde das Fenster rechnerisch unter die Mindestgröße schieben.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let mut settings = if args.demo { Settings::default() } else { Settings::load() };
        if !args.demo {
            umzug::take_over_sign_in(settings.client_id.as_deref());
        }
        args.apply(&mut settings);
        text::set(settings.language.unwrap_or_else(win::language));
        fonts::install(&cc.egui_ctx, text::lang().wide(), text::lang());
        let acrylic = args.shot.is_none() && win::acrylic(hwnd);
        let (tx, events) = mpsc::channel();
        let ctx = cc.egui_ctx.clone();
        let sink: Sink = Arc::new(move |e| {
            if tx.send(e).is_ok() {
                ctx.request_repaint();
            }
        });
        let bar = leiste::Bar::new(hwnd, cc.egui_ctx.clone(), sink.clone());
        let backend = if args.demo { None } else { Some(Backend::start(&settings, sink, hwnd)?) };
        if let Some(b) = backend.as_ref().filter(|_| args.shot.is_none() && args.scenario.is_none()) {
            b.handle().spawn(update::at_start(b.client.clone(), b.sink.clone()));
        }
        let art = backend.as_ref().map(|b| {
            let ctx = cc.egui_ctx.clone();
            lite_artwork::Artwork::start(
                b.handle(),
                b.client.clone(),
                settings::local_dir().join("cache"),
                Arc::new(move || ctx.request_repaint()),
            )
        });
        let mut store = Store::new(settings);
        store.demo = args.demo;
        store.animate = args.shot.is_some() || win::animations_on();
        store.playback.volume = store.settings.volume;
        let glass = Glass::new(gl, store.palette)?;
        let mut logic = Logic::new(cc.egui_ctx.clone(), store, backend);
        let now = Instant::now();
        let mut view = View::default();
        let shot = args.prepare(&mut logic, &mut view);
        Ok(Self {
            wave: logic.store.demo.then(Wave::new),
            logic,
            view,
            glass,
            textures: Textures::new(cc.egui_ctx.clone(), art),
            events,
            demo_t: 0.0,
            feed: 0.0,
            last: now,
            hwnd,
            acrylic,
            acrylic_shown: acrylic,
            clear: win::transparency_on(),
            fonts: (text::lang().wide(), text::lang()),
            cover_url: String::new(),
            still_since: now,
            slow_check: now,
            covered: false,
            calm: ruhe::Calm::default(),
            songs: lite_ui::calm::Songs::default(),
            words: lite_ui::calm::Words::default(),
            calm_arg: args.calm,
            calm_log: args
                .scenario
                .filter(|_| !args.demo || matches!(args.calm, Some(shot::CalmArg::On)))
                .map(|_| (0, 0.0, 0.0)),
            shot,
            scenario: args
                .scenario
                .filter(|_| args.demo)
                .map(|m| szenario::Scenario::new(m, matches!(args.calm, Some(shot::CalmArg::On)))),
            cleanup: umzug::Cleanup::new(),
            pin: !args.demo && win::wants_pin(),
            bar,
            out: Vec::new(),
        })
    }

    fn step_wave(&mut self, dt: f32) {
        let s = &mut self.logic.store;
        if let Some(w) = &mut self.wave {
            w.set_active(s.playback.playing() && self.view.scrub.is_none());
            w.set_volume(s.playback.volume);
            self.feed += dt.min(0.1);
            while self.feed >= 0.01 {
                self.feed -= 0.01;
                self.demo_t += 0.01;
                w.feed_db(demo::level_db(self.demo_t));
                w.tick(0.01);
            }
            let x = w.snapshot();
            s.hist = x.hist;
            s.loudness = x.loudness;
        } else if let Some(m) = self.logic.backend.as_ref().and_then(|b| b.meter.as_ref()) {
            let x = m.snapshot();
            s.hist = x.hist;
            s.loudness = x.loudness;
        } else {
            s.hist = [0.0; style::HIST];
            s.loudness = 0.0;
        }
        if !s.animate {
            s.hist = [0.0; style::HIST];
            s.loudness = 0.0;
        }
    }
    fn update_colors(&mut self) {
        let s = &mut self.logic.store;
        let url = s.playback.track.as_ref().and_then(|t| t.album.covers.best(64)).unwrap_or("").to_owned();
        if url != self.cover_url {
            self.cover_url = url;
            if self.cover_url.is_empty() {
                s.cover_palette = None;
            }
        }
        if !self.cover_url.is_empty()
            && let Some(p) = self.textures.palette(&self.cover_url)
        {
            s.cover_palette = Some(p);
        }
        let target = resolve_palette(&s.settings.colors, s.cover_palette.as_ref());
        let how = if self.shot.is_some() {
            Change::Instant
        } else if std::mem::take(&mut self.logic.colors_by_hand) || !s.animate {
            Change::Direct
        } else if self.calm.visible() {
            Change::Soft
        } else {
            Change::FromCover
        };
        self.glass.set_target(target, how);
        s.palette = self.glass.current();
    }
    /// Schaltet zwischen normaler Ansicht und Ruheansicht und rechnet deren Licht weiter.
    fn step_calm(&mut self, focused: bool, dt: f32) {
        let s = &self.logic.store;
        let mut set = s.settings.calm;
        match self.calm_arg {
            Some(shot::CalmArg::Off) => set.on = false,
            Some(shot::CalmArg::At(t, clock)) => return self.calm.freeze(t, clock),
            Some(shot::CalmArg::On) => {}
            // Aufnahmen und der Demo-Messlauf zeigen die normale Ansicht.
            None => set.on &= self.shot.is_none() && self.scenario.is_none(),
        }
        self.calm.step(
            &set,
            &ruhe::Now {
                at: self.last,
                dt,
                focused,
                fell: focused && vorn::fell_to_us(),
                song: s.playback.track.is_some() && s.setup.is_none(),
                playing: s.playback.on(),
                animate: s.animate,
            },
        );
    }
    /// 60 Bilder bei Musik, 30 ohne Fokus, sonst nur, wenn etwas zu tun ist.
    fn schedule(&mut self, ctx: &egui::Context, focused: bool) {
        let s = &self.logic.store;
        let now = Instant::now();
        let playing = s.playback.playing() && (s.playback.track.is_some());
        if playing || self.view.scrub.is_some() {
            self.still_since = now;
        }
        // Verdeckt kommt ein Bild nur, wenn sich etwas getan hat: dann gleich nachsehen.
        if self.covered || now.duration_since(self.slow_check) > Duration::from_millis(500) {
            self.slow_check = now;
            self.covered = self.hwnd != 0 && self.shot.is_none() && self.scenario.is_none() && win::covered(self.hwnd);
            if self.covered {
                let ctx = ctx.clone();
                win::when_uncovered(self.hwnd, move || ctx.request_repaint());
            }
            self.logic.store.animate = self.shot.is_some() || win::animations_on();
            self.clear = win::transparency_on();
        }
        // Nach dem Stopp schwingt die Linie noch 400 ms aus.
        let settling = now.duration_since(self.still_since) < Duration::from_millis(600);
        let secs: Option<f32> = if self.covered {
            // Nichts zeichnen. `when_uncovered` weckt das Fenster, sobald es wieder frei liegt.
            None
        } else if playing || settling || self.glass.animating() || self.calm_moving() {
            // Ohne Animationseffekte steht in der Ruheansicht alles still.
            let still = self.calm.eased() >= 1.0 && !self.logic.store.animate && !self.glass.animating();
            (!still).then_some(self.frame_s(focused))
        } else {
            self.calm.due(&self.logic.store.settings.calm, now)
        };
        let secs = match (secs, self.logic.tick()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if let Some(t) = secs {
            // Die Zeit für dieses Bild abziehen, sonst wird aus 60 schnell 50.
            let spent = self.last.elapsed().as_secs_f32();
            ctx.request_repaint_after_secs((t - spent).max(0.001));
        }
    }
}

/// Ohne Fokus in der Regel höchstens 30 Bilder je Sekunde
const UNFOCUSED_S: f32 = 1.0 / 30.0;

impl App {
    fn calm_moving(&self) -> bool {
        self.calm.changing()
            || self.calm.visible() && (self.calm.glow.settling() || self.songs.changing() || self.words.moving())
    }
    /// Ohne Fokus reichen 30 Bilder, außer in der Ruheansicht bewegt sich etwas über größere Strecken.
    fn frame_s(&self, focused: bool) -> f32 {
        let gliding = self.calm.changing() || self.calm.visible() && self.words.moving();
        if focused || gliding { 1.0 / 60.0 } else { UNFOCUSED_S }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
    fn raw_input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(s) = &mut self.shot {
            s.inject(raw);
        }
        if let Some(s) = &self.scenario {
            s.inject(raw);
        }
        self.calm.filter(raw);
    }
    /// Läuft vor jedem Bild und auch, wenn das Fenster minimiert ist: Medientasten und Soloist brauchen kein Bild.
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        while let Ok(e) = self.events.try_recv() {
            if !self.logic.store.demo {
                self.cleanup.event(&e, self.logic.store.settings.client_id.as_deref());
            }
            self.logic.event(e);
        }
        // In der Demo gibt es niemanden, der den nächsten Titel startet.
        if self.logic.store.demo && self.shot.is_none() {
            let p = &self.logic.store.playback;
            if p.playing() && p.track.as_ref().is_some_and(|t| p.position_ms(now_ms()) >= u64::from(t.duration_ms)) {
                self.logic.act(Action::Next);
            }
        }
        self.bar.sync(&self.logic.store.playback);
        if let Some(t) = self.logic.tick() {
            ctx.request_repaint_after_secs(t);
        }
        // Langsamer Takt ohne Zeichnen: Kommt das Fenster zurück, während eframe es noch für minimiert hält,
        // fordert sonst niemand mehr ein Bild an, und es bliebe stehen.
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if minimized || self.logic.store.playback.playing() && !self.covered {
            ctx.request_repaint_after_secs(0.5);
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let focused = ctx.input(|i| i.focused);
        if !focused && self.shot.is_none() {
            // Auch Mausbewegungen und Ereignisse fordern Bilder an; ohne Fokus bleibt es trotzdem beim Takt.
            let rest = Duration::from_secs_f32(self.frame_s(false)).saturating_sub(self.last.elapsed());
            std::thread::sleep(rest.saturating_sub(Duration::from_millis(1)));
        }
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        self.textures.poll();
        let lang = text::lang();
        let fonts = (self.fonts.0 || lang.wide() || self.logic.wants_wide_fonts || self.view.wide_fonts, lang);
        if fonts != self.fonts {
            self.fonts = fonts;
            fonts::install(&ctx, fonts.0, lang);
        }
        self.logic.store.maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let dt = if let Some(s) = &self.shot {
            self.logic.store.now_ms = s.now_ms;
            1.0 / 60.0
        } else {
            self.logic.store.now_ms = now_ms();
            dt
        };
        self.step_wave(dt);
        self.step_calm(focused, dt);
        self.calm.keep_focus(&ctx);
        self.update_colors();

        let window = ctx.content_rect();
        let store = &self.logic.store;
        let l = lite_ui::layout(&ctx, window, store);
        let calm = self.calm.eased();
        self.words.step(store, self.calm.visible() && self.shot.is_none(), dt);
        let cover = lite_ui::calm::rect(window, l.cover, calm, self.calm.lift(), &self.words);
        // Beim Schweben spränge Text sonst von Pixel zu Pixel, während das Cover gleitet. Ab 0,6 ist von der normalen
        // Ansicht nichts mehr zu sehen, vorher bleibt ihre Schrift auf ganzen Pixeln scharf.
        ctx.options_mut(|o| o.tessellation_options.round_text_to_pixels = calm < 0.6);
        self.calm.cover = Some(cover);
        let light = {
            // Die Lautstärke steckt schon im Ausschlag der Soundbar und soll das Licht nicht dämpfen.
            let beat = store.hist[0].max(0.0) / (0.4 + 0.6 * f32::from(store.playback.volume) / 100.0);
            let kind = if store.animate { store.settings.calm.light } else { CalmLight::Off };
            let colors = self.calm.glow.colors(store.cover_palette.as_ref().unwrap_or(&store.palette), dt);
            let before = self.calm.glow.level;
            self.calm.glow.step(kind, store.playback.playing(), store.loudness, beat, dt);
            if self.calm_arg.is_some() && self.shot.is_some() {
                self.calm.glow.settle();
            }
            if let Some((n, secs, jump)) = &mut self.calm_log
                && calm >= 1.0
                && store.playback.playing()
            {
                *n += 1;
                *secs += dt;
                *jump = jump.max((self.calm.glow.level - before).abs());
            }
            colors
        };
        // Aufnahmen haben keinen Desktop hinter sich, es sei denn, `--vor` legt einen darunter.
        let through = match &self.shot {
            Some(s) => s.backdrop.is_some(),
            None => self.clear && self.acrylic,
        };
        let look = if through { store.settings.see_through } else { SeeThrough::Off }.look();
        let glass_mid = ctx.animate_value_with_time(
            egui::Id::unique("glass-mid"),
            if store.lyrics_big { style::GLASS_LYRICS } else { style::GLASS },
            if store.animate { style::T_PANE } else { 0.0 },
        );
        let mouse = ctx.pointer_hover_pos().filter(|_| focused || self.shot.is_some());
        let scene = Scene {
            rect: window,
            panes: [(l.library, style::GLASS), (l.content, glass_mid), (l.side, style::GLASS)],
            player: l.player,
            origin: l.cover.center(),
            position: store.playback.track.is_some().then(|| lite_ui::bar_position(store, &self.view)),
            hist: store.hist,
            loudness: store.loudness,
            bar_hover: self.view.bar_hover,
            mouse: mouse.filter(|m| window.contains(*m)),
            calm: self.calm.visible().then(|| lite_glass::Calm {
                t: calm,
                cover,
                glow: light.map(|c| c.to_linear().map(|v| v.clamp(0.0, 1.0))),
                shine: self.calm.glow.level,
                dim: self.words.dim(),
            }),
            look,
            moving: store.playback.playing() && store.animate && self.shot.is_none(),
        };
        self.glass.paint(ui.painter(), &scene, dt);

        let accent = lite_ui::widgets::rgb(store.palette.accent);
        self.view.opacity = 1.0 - (calm / 0.6).min(1.0);
        self.view.cover_away = self.calm.visible();
        if calm < 1.0 {
            let mut cx = Cx { store, view: &mut self.view, covers: &mut self.textures, out: &mut self.out, accent };
            lite_ui::show(ui, &l, &mut cx);
            ui.set_opacity(1.0);
        }
        let track = store.playback.track.as_ref();
        if self.calm.visible() {
            let f = lite_ui::calm::Frame {
                window,
                player: l.cover,
                rect: cover,
                e: calm,
                track,
                dt,
                animate: store.animate,
            };
            lite_ui::calm::show(ui, &f, &mut self.songs, &mut self.words, &mut self.textures);
        } else {
            self.songs.follow(track);
            if let Some(t) = track.filter(|_| self.calm.due(&store.settings.calm, self.last).is_some()) {
                lite_ui::calm::preload(ui, window, t, &mut self.textures);
            }
        }
        self.glass.set_veils(lite_ui::widgets::take_veils(&ctx));
        // Beim Ausschalten erst, wenn das Glas ganz deckt
        let shown = through && (look.field > 0.0 || self.glass.animating());
        if self.acrylic && shown != self.acrylic_shown {
            self.acrylic_shown = shown;
            win::show_acrylic(self.hwnd, shown);
        }
        for f in lite_ui::widgets::take_fades(&ctx) {
            f.set(self.glass.fade(f.rect, f.bottom));
        }
        for a in std::mem::take(&mut self.out) {
            self.logic.act(a);
        }
        self.bar.sync(&self.logic.store.playback);
        if self.logic.store.restart {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if let Some(s) = &mut self.shot {
            if s.frame(&ctx) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint();
        } else {
            self.schedule(&ctx, focused);
        }
        if self.pin && focused {
            // Erst wenn das Fenster steht, sonst lehnt Windows ab.
            if ctx.input(|i| i.time) > 1.5 {
                self.pin = false;
                win::ask_to_pin();
            } else {
                ctx.request_repaint_after_secs(0.5);
            }
        }
        if let Some(m) = &mut self.scenario
            && m.frame(&mut self.logic, self.textures.bytes(), dt)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.scenario.is_some() {
            // Der Messlauf muss auch in der Pause weiterzählen.
            ctx.request_repaint_after_secs(1.0);
        }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if let Some(s) = &self.scenario {
            s.close();
        }
        if let Some((n, secs, jump)) = self.calm_log.filter(|l| l.0 > 0) {
            println!(
                "Ruheansicht: {:.1} Bilder/s über {secs:.0} s; größter Lichtsprung je Bild {jump:.2}",
                n as f32 / secs
            );
        }
        self.logic.flush();
        if let Some(b) = &mut self.logic.backend {
            b.shutdown();
            if self.logic.store.restart {
                update::start_again();
            }
        }
        // Netzabfragen und Aufträge im Hintergrund nicht abwarten; Dateien schreibt hier niemand mehr.
        std::process::exit(0);
    }
}

fn main() -> eframe::Result {
    let args = shot::Args::parse();
    let title = text::APP;
    win::set_app_id();
    if !args.demo {
        if !win::first_instance(title) {
            return Ok(());
        }
        if let Err(e) = umzug::take_over() {
            win::tell(title, &e);
            return Ok(());
        }
    }
    let size = args.size.unwrap_or(style::WINDOW);
    let vp = ViewportBuilder::default()
        .with_title(title)
        .with_inner_size(size)
        .with_min_inner_size(style::WINDOW_MIN)
        .with_decorations(false)
        // Leer: Das Symbol setzt `win::set_icon` selbst, ohne Umrechnen und auch ohne Fokus.
        .with_icon(egui::IconData::default())
        .with_transparent(args.shot.is_none() || args.backdrop.is_some())
        // Aufnahmen und Messläufe sollen niemandem den Fokus stehlen.
        .with_active(args.shot.is_none() && args.scenario.is_none())
        .with_window_level(if args.shot.is_some() || args.scenario.is_some() {
            egui::WindowLevel::AlwaysOnBottom
        } else {
            egui::WindowLevel::Normal
        });
    // Tests laufen auf einem Nebenbildschirm, der Hauptbildschirm gehört dem Menschen davor.
    let aside = (args.shot.is_some() || args.scenario.is_some()).then(win::side_screen).flatten();
    let vp = if let Some(p) = aside { vp.with_position(p) } else { vp };
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: vp,
        centered: aside.is_none(),
        multisampling: 0,
        ..Default::default()
    };
    eframe::run_native(title, options, Box::new(move |cc| Ok(Box::new(App::new(cc, args)?))))
}
