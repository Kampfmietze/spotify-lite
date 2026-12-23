//! Spotify Lite: Fenster, Zusammenbau, Bildtakt.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod backend;
mod demo;
mod fonts;
mod install;
mod logic;
mod shot;
mod szenario;
mod textures;
mod umzug;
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
    wide_fonts: bool,
    cover_url: String,
    still_since: Instant,
    slow_check: Instant,
    covered: bool,
    shot: Option<shot::Shot>,
    scenario: Option<szenario::Scenario>,
    cleanup: umzug::Cleanup,
    out: Vec<Action>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, args: shot::Args) -> Result<Self, String> {
        let gl = cc.gl.as_ref().ok_or("OpenGL fehlt")?;
        let hwnd = match cc.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
            _ => 0,
        };
        fonts::install(&cc.egui_ctx, false);
        // Strg+Plus würde das Fenster rechnerisch unter die Mindestgröße schieben.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let mut settings = if args.demo { Settings::default() } else { Settings::load() };
        if !args.demo {
            umzug::take_over_sign_in(settings.client_id.as_deref());
        }
        args.apply(&mut settings);
        let acrylic = args.shot.is_none() && window_vibrancy::apply_acrylic(cc, None).is_ok();
        let (tx, events) = mpsc::channel();
        let ctx = cc.egui_ctx.clone();
        let sink: Sink = Arc::new(move |e| {
            if tx.send(e).is_ok() {
                ctx.request_repaint();
            }
        });
        let backend = if args.demo { None } else { Some(Backend::start(&settings, sink, hwnd)?) };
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
            wide_fonts: false,
            cover_url: String::new(),
            still_since: now,
            slow_check: now,
            covered: false,
            shot,
            scenario: args.scenario.filter(|_| args.demo).map(szenario::Scenario::new),
            cleanup: umzug::Cleanup::new(),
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
        } else {
            Change::FromCover
        };
        self.glass.set_target(target, how);
        s.palette = self.glass.current();
    }
    /// 60 Bilder bei Musik, 30 ohne Fokus, sonst nur, wenn etwas zu tun ist.
    fn schedule(&mut self, ctx: &egui::Context, focused: bool) {
        let s = &self.logic.store;
        let now = Instant::now();
        let playing = s.playback.playing() && (s.playback.track.is_some());
        if playing || self.view.scrub.is_some() {
            self.still_since = now;
        }
        if now.duration_since(self.slow_check) > Duration::from_millis(500) {
            self.slow_check = now;
            self.covered = self.hwnd != 0 && self.shot.is_none() && self.scenario.is_none() && win::covered(self.hwnd);
            self.logic.store.animate = self.shot.is_some() || win::animations_on();
        }
        // Nach dem Stopp schwingt die Linie noch 400 ms aus.
        let settling = now.duration_since(self.still_since) < Duration::from_millis(600);
        let secs: Option<f32> = if self.covered {
            // Selten nachsehen, ob das Fenster wieder frei liegt.
            if playing { Some(0.5) } else { None }
        } else if playing || settling || self.glass.animating() {
            let fps = if focused || self.glass.animating() { 60.0 } else { 30.0 };
            Some(1.0 / fps)
        } else {
            None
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
        if let Some(t) = self.logic.tick() {
            ctx.request_repaint_after_secs(t);
        }
        // Langsamer Takt ohne Zeichnen: Kommt das Fenster zurück, während eframe es noch für minimiert hält,
        // fordert sonst niemand mehr ein Bild an, und es bliebe stehen.
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if minimized || self.logic.store.playback.playing() {
            ctx.request_repaint_after_secs(0.5);
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        self.textures.poll();
        if self.logic.wants_wide_fonts && !self.wide_fonts {
            self.wide_fonts = true;
            fonts::install(&ctx, true);
        }
        let (focused, maximized) = ctx.input(|i| (i.focused, i.viewport().maximized.unwrap_or(false)));
        self.logic.store.maximized = maximized;
        let dt = if let Some(s) = &self.shot {
            self.logic.store.now_ms = s.now_ms;
            1.0 / 60.0
        } else {
            self.logic.store.now_ms = now_ms();
            dt
        };
        self.step_wave(dt);
        self.update_colors();

        let window = ctx.content_rect();
        let store = &self.logic.store;
        let l = lite_ui::layout(&ctx, window, store);
        let glass_mid = if store.lyrics_big { style::GLASS_LYRICS } else { style::GLASS };
        let mouse = ctx.pointer_hover_pos().filter(|_| focused || self.shot.is_some());
        let scene = Scene {
            rect: window,
            panes: [(l.library, style::GLASS), (l.content, glass_mid), (l.side, style::GLASS)],
            player: l.player,
            origin: l.cover.center(),
            position: lite_ui::bar_position(store, &self.view),
            hist: store.hist,
            loudness: store.loudness,
            bar_hover: self.view.bar_hover,
            mouse: mouse.filter(|m| window.contains(*m)),
            see_through: if self.acrylic && store.settings.see_through { style::SEE_THROUGH } else { 0.0 },
            moving: store.playback.playing() && store.animate && self.shot.is_none(),
        };
        self.glass.paint(ui.painter(), &scene, dt);

        let accent = lite_ui::widgets::rgb(store.palette.accent);
        let mut cx = Cx { store, view: &mut self.view, covers: &mut self.textures, out: &mut self.out, accent };
        lite_ui::show(ui, &l, &mut cx);
        for f in lite_ui::widgets::take_fades(&ctx) {
            f.set(self.glass.fade(f.rect, f.bottom));
        }
        for a in std::mem::take(&mut self.out) {
            self.logic.act(a);
        }
        if let Some(s) = &mut self.shot {
            if s.frame(&ctx) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint();
        } else {
            self.schedule(&ctx, focused);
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
        self.logic.flush();
        if let Some(b) = &mut self.logic.backend {
            b.shutdown();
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
    let mut vp = ViewportBuilder::default()
        .with_title(title)
        .with_inner_size(size)
        .with_min_inner_size(style::WINDOW_MIN)
        .with_decorations(false)
        .with_transparent(args.shot.is_none())
        // Aufnahmen und Messläufe sollen niemandem den Fokus stehlen.
        .with_active(args.shot.is_none() && args.scenario.is_none())
        .with_window_level(if args.shot.is_some() || args.scenario.is_some() {
            egui::WindowLevel::AlwaysOnBottom
        } else {
            egui::WindowLevel::Normal
        });
    if let Some(i) = icon() {
        vp = vp.with_icon(i);
    }
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: vp,
        centered: true,
        multisampling: 0,
        ..Default::default()
    };
    eframe::run_native(title, options, Box::new(move |cc| Ok(Box::new(App::new(cc, args)?))))
}
/// 64 × 64 genügt für Titelleiste und Alt+Tab; die Taskleiste nimmt das Symbol aus der exe.
fn icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(include_bytes!("../assets/logo-64.png")).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData { rgba: img.into_raw(), width, height })
}
