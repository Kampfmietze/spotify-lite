//! Ruheansicht: Ist ein anderes Programm vorn, bleibt nur das Cover, groß und mit Licht im Takt der Musik.
//!
//! Hier steht, wann sie kommt und geht, wie weit sie ist und wie hell das Licht leuchtet. Gezeichnet wird in
//! `lite_ui::calm` und im Glas-Shader.
use egui::{Event as Ev, Id};
use lite_core::{CalmLight, CalmSettings, Oklab, Palette, style};
use std::time::{Duration, Instant};

pub struct Now {
    pub at: Instant,
    pub dt: f32,
    pub focused: bool,
    /// Es gibt einen Titel, und die normale Ansicht ist offen.
    pub song: bool,
    pub playing: bool,
    pub animate: bool,
}

#[derive(Default)]
pub struct Calm {
    /// Seit wann ein anderes Programm vorn ist
    lost: Option<Instant>,
    resting: bool,
    /// 0 = normale Ansicht, 1 = Ruheansicht, gleichmäßig
    t: f32,
    /// Läuft nur bei Musik, daraus folgt das Schweben.
    clock: f32,
    pub glow: Glow,
    /// Tastaturfokus vor dem Wechsel; egui vergisst ihn, sobald das Feld nicht mehr gezeichnet wird.
    focus: Option<Id>,
    /// Verschluckte Tasten, deren Loslassen noch kommt
    held: u8,
    pointer: Option<Ev>,
}

impl Calm {
    pub fn step(&mut self, set: &CalmSettings, n: &Now) {
        if n.focused || !set.on || !n.song {
            self.lost = None;
            self.resting = false;
        } else {
            let since = *self.lost.get_or_insert(n.at);
            self.resting |= n.at.duration_since(since) >= Duration::from_secs(set.wait_s.into());
        }
        // Das erste Bild nach langer Ruhe soll den Übergang nicht überspringen.
        let dt = n.dt.clamp(0.0, 0.05);
        let to = f32::from(u8::from(self.resting));
        self.t = if n.animate {
            let span = if self.resting { style::T_CALM_IN } else { style::T_CALM_OUT };
            self.t + (to - self.t).clamp(-dt / span, dt / span)
        } else {
            to
        };
        if self.t <= 0.0 {
            self.clock = 0.0;
        } else if n.playing && n.animate {
            self.clock += dt;
        }
    }
    /// Für Aufnahmen: fester Stand.
    pub fn freeze(&mut self, t: f32) {
        self.t = t;
        self.resting = t > 0.0;
        self.clock = 1.2;
    }
    /// 0..1, weich an beiden Enden
    pub fn eased(&self) -> f32 {
        self.t * self.t * (3.0 - 2.0 * self.t)
    }
    /// Versatz des Covers in Punkten: sechs Punkte Weg, sechs Sekunden je Runde
    pub fn lift(&self) -> f32 {
        (self.clock * std::f32::consts::TAU / style::CALM_FLOAT_S).sin() * style::CALM_FLOAT / 2.0
    }
    pub fn visible(&self) -> bool {
        self.t > 0.0
    }
    pub fn changing(&self) -> bool {
        self.t > 0.0 && self.t < 1.0 || self.resting && self.t < 1.0
    }
    /// Sekunden, bis die Ansicht von selbst kommt.
    pub fn due(&self, set: &CalmSettings, now: Instant) -> Option<f32> {
        let since = self.lost.filter(|_| !self.resting)?;
        let wait = Duration::from_secs(set.wait_s.into());
        Some(wait.saturating_sub(now.duration_since(since)).as_secs_f32())
    }

    /// Der Klick, der das Fenster zurückholt, soll nichts auslösen: Solange die Ansicht zu sehen ist, kommt von der
    /// Maus nichts durch. Eine hier gedrückte Taste gehört bis zum Loslassen dazu.
    pub fn filter(&mut self, raw: &mut egui::RawInput) {
        if !self.visible() && self.held == 0 {
            if let Some(p) = self.pointer.take()
                && !raw.events.iter().any(|e| matches!(e, Ev::PointerMoved(_) | Ev::PointerGone))
            {
                raw.events.insert(0, p);
            }
            return;
        }
        if self.pointer.is_none() {
            // Hover und Tooltips enden.
            raw.events.insert(0, Ev::PointerGone);
            self.pointer = Some(Ev::PointerGone);
        }
        let (held, pointer) = (&mut self.held, &mut self.pointer);
        let mut first = true;
        raw.events.retain(|e| match e {
            Ev::PointerGone if std::mem::take(&mut first) => {
                *pointer = Some(Ev::PointerGone);
                true
            }
            Ev::PointerMoved(_) | Ev::PointerGone => {
                *pointer = Some(e.clone());
                false
            }
            Ev::PointerButton { pressed, .. } => {
                *held = if *pressed { held.saturating_add(1) } else { held.saturating_sub(1) };
                false
            }
            Ev::MouseMoved(_) | Ev::MouseWheel { .. } | Ev::Zoom(_) | Ev::Touch { .. } => false,
            _ => true,
        });
    }
    /// Merkt sich den Tastaturfokus und gibt ihn bei der Rückkehr zurück.
    pub fn keep_focus(&mut self, ctx: &egui::Context) {
        let now = ctx.memory(|m| m.focused());
        if !self.visible() {
            self.focus = now;
        } else if !self.resting
            && now.is_none()
            && let Some(id) = self.focus.take()
        {
            ctx.memory_mut(|m| m.request_focus(id));
        }
    }
}

/// Helligkeit und Farben des Lichts neben dem Cover: Es leuchtet auf und klingt langsam aus, es blitzt nie.
#[derive(Default)]
pub struct Glow {
    pub level: f32,
    target: f32,
    colors: Option<[Oklab; 2]>,
    moving: bool,
}
impl Glow {
    /// `loudness` 0..1 gibt die Grundhelligkeit, `beat` 0..1 das Aufleuchten.
    pub fn step(&mut self, light: CalmLight, playing: bool, loudness: f32, beat: f32, dt: f32) {
        let k = match light {
            CalmLight::Off => 0.0,
            CalmLight::Soft => 0.5,
            CalmLight::Normal => 0.8,
            CalmLight::Strong => 1.2,
        };
        let v = if playing { 0.18 + 0.24 * loudness + 1.10 * beat } else { 0.16 };
        self.target = k * v.min(1.0);
        let tau = if self.target > self.level { style::T_GLOW_UP } else { style::T_GLOW_DOWN };
        self.level += (self.target - self.level) * (1.0 - (-dt.clamp(0.0, 0.1) / tau).exp());
    }
    pub fn colors(&mut self, p: &Palette, dt: f32) -> [Oklab; 2] {
        let to = [p.lights[0], p.lights[1]].map(|c| {
            // Lichter der Palette sind dunkel, weil Text darauf steht. Hier dürfen sie leuchten.
            let k = if c.chroma() < 0.02 { 1.0 } else { 1.5 };
            Oklab { l: 0.66, ..c.with_chroma_scaled(k) }.fit()
        });
        let from = self.colors.unwrap_or(to);
        let k = 1.0 - (-dt.clamp(0.0, 0.1) * 3.0 / style::T_SONG_COLORS).exp();
        let now: [Oklab; 2] = std::array::from_fn(|i| from[i].mix(to[i], k));
        self.moving = now.iter().zip(&to).any(|(a, b)| (a.a - b.a).abs() + (a.b - b.b).abs() > 0.002);
        self.colors = Some(if self.moving { now } else { to });
        now
    }
    /// Ohne Musik: noch nicht am Ziel?
    pub fn settling(&self) -> bool {
        self.moving || (self.target - self.level).abs() > 0.004
    }
    pub fn settle(&mut self) {
        self.level = self.target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Modifiers, PointerButton, RawInput, pos2};

    struct Run {
        calm: Calm,
        set: CalmSettings,
        at: Instant,
        animate: bool,
        song: bool,
    }
    impl Run {
        fn new() -> Self {
            Self { calm: Calm::default(), set: CalmSettings::default(), at: Instant::now(), animate: true, song: true }
        }
        fn go(&mut self, focused: bool, secs: f32) {
            for _ in 0..(secs * 60.0).round() as u32 {
                self.at += Duration::from_secs_f32(1.0 / 60.0);
                let n =
                    Now { at: self.at, dt: 1.0 / 60.0, focused, song: self.song, playing: true, animate: self.animate };
                self.calm.step(&self.set, &n);
            }
        }
    }
    fn click(pressed: bool) -> Ev {
        Ev::PointerButton { pos: pos2(5.0, 5.0), button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }
    fn raw(events: Vec<Ev>) -> RawInput {
        RawInput { events, ..Default::default() }
    }

    #[test]
    fn kommt_nach_der_wartezeit_und_geht_schnell() {
        let mut r = Run::new();
        r.go(false, 2.9);
        assert!(!r.calm.visible());
        r.go(true, 0.1);
        r.go(false, 2.9);
        assert!(!r.calm.visible(), "Rückkehr setzt die Wartezeit zurück");
        r.go(false, 0.4);
        assert!(r.calm.changing());
        r.go(false, 0.4);
        assert_eq!(r.calm.eased(), 1.0);
        r.go(true, 0.2);
        assert!(r.calm.changing());
        r.go(true, 0.1);
        assert!(!r.calm.visible());
    }
    #[test]
    fn ohne_lied_oder_ausgeschaltet_bleibt_alles_normal() {
        let mut r = Run::new();
        r.song = false;
        r.go(false, 5.0);
        assert!(!r.calm.visible());
        r.song = true;
        r.set.on = false;
        r.go(false, 5.0);
        assert!(!r.calm.visible());
    }
    #[test]
    fn ohne_animationen_springt_es_und_schwebt_nicht() {
        let mut r = Run::new();
        r.animate = false;
        r.go(false, 3.1);
        assert_eq!((r.calm.eased(), r.calm.lift()), (1.0, 0.0));
        r.go(false, 2.0);
        assert_eq!(r.calm.lift(), 0.0);
    }
    #[test]
    fn schwebt_sechs_punkte() {
        let mut r = Run::new();
        r.go(false, 3.6);
        let (mut lo, mut hi) = (0.0f32, 0.0f32);
        for _ in 0..360 {
            r.go(false, 1.0 / 60.0);
            (lo, hi) = (lo.min(r.calm.lift()), hi.max(r.calm.lift()));
        }
        assert!((hi - lo - 6.0).abs() < 0.05, "{lo} {hi}");
    }
    #[test]
    fn der_klick_zum_zurueckholen_loest_nichts_aus() {
        let mut r = Run::new();
        r.go(false, 4.0);
        let mut a = raw(vec![Ev::PointerMoved(pos2(5.0, 5.0)), click(true)]);
        r.calm.filter(&mut a);
        assert_eq!(a.events, [Ev::PointerGone]);
        r.go(true, 1.0);
        // Erst nach der Rückkehr losgelassen: gehört noch dazu.
        let mut b = raw(vec![click(false)]);
        r.calm.filter(&mut b);
        assert!(b.events.is_empty());
        // Danach liegt die Maus wieder dort, wo sie ist, und Klicks gelten.
        let mut c = raw(vec![click(true)]);
        r.calm.filter(&mut c);
        assert_eq!(c.events, [Ev::PointerMoved(pos2(5.0, 5.0)), click(true)]);
    }
    /// 10 bis 90 % des Wegs, bei 30 Bildern je Sekunde
    #[test]
    fn licht_leuchtet_und_blitzt_nicht() {
        let time = |from: f32, up: bool| {
            let mut g = Glow { level: from, ..Default::default() };
            let (loud, beat) = if up { (1.0, 1.0) } else { (0.0, 0.0) };
            g.step(CalmLight::Normal, true, loud, beat, 0.0);
            let (a, b) = (g.level, g.target);
            let at = |k: f32| a + (b - a) * k;
            let (mut t, mut start) = (0.0, None);
            loop {
                g.step(CalmLight::Normal, true, loud, beat, 0.001);
                t += 1.0;
                let past = |v: f32| if up { g.level >= v } else { g.level <= v };
                if start.is_none() && past(at(0.1)) {
                    start = Some(t);
                }
                if past(at(0.9)) {
                    return t - start.unwrap_or(0.0);
                }
            }
        };
        let (up, down) = (time(0.2, true), time(0.8, false));
        assert!((80.0..200.0).contains(&up), "Anstieg {up} ms");
        assert!((400.0..700.0).contains(&down), "Abfall {down} ms");
    }
}
