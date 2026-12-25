//! Blättern: Der alte Inhalt einer Scheibe blendet aus, der neue gleitet herein. Das Glas darunter bleibt stehen.
use crate::widgets;
use egui::{Id, Rect, Ui, Vec2};
use lite_core::style;

pub struct Turn<K> {
    shown: Option<K>,
    /// Deckkraft 0..1
    t: f32,
    /// Von hier gleitet die Seite herein.
    from: Vec2,
}
impl<K> Default for Turn<K> {
    fn default() -> Self {
        Self { shown: None, t: 1.0, from: Vec2::ZERO }
    }
}
impl<K: Clone + PartialEq> Turn<K> {
    pub fn is_new(&self) -> bool {
        self.shown.is_none()
    }
    /// `from` sagt, von wo die neue Seite kommt, wenn vorher die genannte da war. `dt` unendlich: ohne Animation.
    pub fn step(&mut self, want: &K, from: impl FnOnce(&K) -> Vec2, dt: f32) {
        match &self.shown {
            None => *self = Self { shown: Some(want.clone()), ..Self::default() },
            Some(old) if old != want => {
                self.t -= dt / style::T_PAGE_OUT;
                if self.t <= 0.0 {
                    let from = from(old);
                    *self = Self { shown: Some(want.clone()), t: 0.0, from };
                    if dt.is_infinite() {
                        *self = Self { t: 1.0, from: Vec2::ZERO, ..std::mem::take(self) };
                    }
                }
            }
            Some(_) => {
                self.t = (self.t + dt / style::T_PAGE_IN).min(1.0);
                if self.t >= 1.0 {
                    self.from = Vec2::ZERO;
                }
            }
        }
    }
    fn shift(&self) -> Vec2 {
        self.from * (1.0 - self.t).powi(3)
    }
    pub fn show(&self, ui: &mut Ui, id: Id, pane: Rect, alpha: f32, f: impl FnOnce(&mut Ui, Rect, &K)) {
        let Some(k) = &self.shown else { return };
        let shift = self.shift();
        widgets::faded(ui, id, pane, alpha * self.t, |ui| {
            if shift != Vec2::ZERO {
                ui.set_clip_rect(pane.intersect(ui.clip_rect()));
            }
            f(ui, pane.translate(shift), k);
        });
        if self.t < 1.0 {
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    const DT: f32 = 1.0 / 60.0;
    fn go(t: &mut Turn<u8>, want: u8, secs: f32) {
        for _ in 0..(secs / DT).round() as u32 {
            t.step(&want, |_| vec2(28.0, 0.0), DT);
        }
    }
    #[test]
    fn erst_geht_die_alte_seite_dann_kommt_die_neue() {
        let mut t = Turn::default();
        go(&mut t, 1, DT);
        assert_eq!((t.shown, t.t, t.shift()), (Some(1), 1.0, Vec2::ZERO), "die erste steht sofort da");
        go(&mut t, 2, 0.04);
        assert!(t.shown == Some(1) && t.t < 0.7 && t.shift() == Vec2::ZERO);
        go(&mut t, 2, 0.06);
        assert!(t.shown == Some(2) && t.t < 0.4 && t.shift().x > 5.0);
        go(&mut t, 2, 0.25);
        assert_eq!((t.t, t.shift()), (1.0, Vec2::ZERO));
    }
    #[test]
    fn ein_schneller_wechsel_springt_nie() {
        let mut t = Turn::default();
        go(&mut t, 0, DT);
        let mut was = (t.t, t.shown);
        for i in 0..120u32 {
            t.step(&((i / 7 % 3) as u8), |_| vec2(28.0, 0.0), DT);
            if t.shown == was.1 {
                assert!((t.t - was.0).abs() <= DT / style::T_PAGE_OUT + 1e-4);
            } else {
                assert!(was.0 <= DT / style::T_PAGE_OUT + 1e-4, "gewechselt wird nur unsichtbar");
            }
            was = (t.t, t.shown);
        }
    }
    #[test]
    fn ohne_animationen_steht_sie_sofort_da() {
        let mut t = Turn::default();
        t.step(&1, |_| Vec2::ZERO, f32::INFINITY);
        t.step(&2, |_| vec2(28.0, 0.0), f32::INFINITY);
        assert_eq!((t.shown, t.t, t.shift()), (Some(2), 1.0, Vec2::ZERO));
    }
}
