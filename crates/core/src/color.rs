//! Farben: OKLab/OKLCH, Palette und die eine Stelle, die zwischen Cover und eigener Kombination entscheidet.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Oklab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

pub const C_MAX: f32 = 0.12;
pub const L_BASE: f32 = 0.17;
pub const C_BASE_MAX: f32 = 0.03;
pub const L_ACCENT: f32 = 0.82;
/// Feste Helligkeit der drei Lichter in eigenen Kombinationen.
pub const L_LIGHTS: [f32; 3] = [0.45, 0.46, 0.37];
/// Schrift #F3F4F2
pub const INK: [u8; 3] = [0xF3, 0xF4, 0xF2];

impl Oklab {
    pub fn from_lch(l: f32, c: f32, hue_deg: f32) -> Self {
        let h = hue_deg.to_radians();
        Self { l, a: c * h.cos(), b: c * h.sin() }
    }
    pub fn chroma(self) -> f32 {
        self.a.hypot(self.b)
    }
    /// 0..360
    pub fn hue(self) -> f32 {
        self.b.atan2(self.a).to_degrees().rem_euclid(360.0)
    }
    pub fn from_srgb8(c: [u8; 3]) -> Self {
        let f = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        Self::from_linear([f(c[0]), f(c[1]), f(c[2])])
    }
    pub fn from_linear([r, g, b]: [f32; 3]) -> Self {
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        Self {
            l: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
            a: 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
            b: 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
        }
    }
    /// Lineares sRGB, nicht begrenzt.
    pub fn to_linear(self) -> [f32; 3] {
        let p = |x: f32| x * x * x;
        let l = p(self.l + 0.396_337_78 * self.a + 0.215_803_76 * self.b);
        let m = p(self.l - 0.105_561_346 * self.a - 0.063_854_17 * self.b);
        let s = p(self.l - 0.089_484_18 * self.a - 1.291_485_5 * self.b);
        [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ]
    }
    pub fn to_srgb8(self) -> [u8; 3] {
        self.to_linear().map(|v| {
            let v = v.clamp(0.0, 1.0);
            let e = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
            (e * 255.0).round() as u8
        })
    }
    pub fn in_gamut(self) -> bool {
        self.to_linear().iter().all(|v| (-0.0005..=1.0005).contains(v))
    }
    /// Senkt nur die Buntheit, bis die Farbe in sRGB passt.
    pub fn fit(self) -> Self {
        if self.in_gamut() {
            return self;
        }
        let (h, c) = (self.hue(), self.chroma());
        Self::from_lch(self.l, c.min(max_chroma(self.l, h, c)), h)
    }
    pub fn mix(self, o: Self, t: f32) -> Self {
        let m = |x: f32, y: f32| x + (y - x) * t;
        Self { l: m(self.l, o.l), a: m(self.a, o.a), b: m(self.b, o.b) }
    }
    pub fn with_chroma_scaled(self, k: f32) -> Self {
        Self { l: self.l, a: self.a * k, b: self.b * k }
    }
}

/// Größte Buntheit, die sRGB bei Helligkeit und Farbton hergibt, höchstens `cap`.
pub fn max_chroma(l: f32, hue: f32, cap: f32) -> f32 {
    if Oklab::from_lch(l, cap, hue).in_gamut() {
        return cap;
    }
    let (mut lo, mut hi) = (0.0, cap);
    for _ in 0..18 {
        let mid = (lo + hi) * 0.5;
        if Oklab::from_lch(l, mid, hue).in_gamut() { lo = mid } else { hi = mid }
    }
    lo
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Palette {
    pub base: Oklab,
    pub lights: [Oklab; 3],
    pub accent: Oklab,
}

impl Palette {
    /// Ohne Cover: Grundton #191414, graue Lichter, Akzent = Schrift.
    pub fn neutral() -> Self {
        let g = |l| Oklab { l, a: 0.0, b: 0.0 };
        Self {
            base: Oklab::from_srgb8([0x19, 0x14, 0x14]),
            lights: [g(0.40), g(0.38), g(0.36)],
            accent: Oklab::from_srgb8(INK),
        }
    }
    pub fn mix(&self, o: &Self, t: f32) -> Self {
        Self {
            base: self.base.mix(o.base, t),
            lights: std::array::from_fn(|i| self.lights[i].mix(o.lights[i], t)),
            accent: self.accent.mix(o.accent, t),
        }
    }
}

/// Farbton 0..360, Sättigung 0..100.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct HueSat {
    pub hue: f32,
    pub sat: f32,
}
impl HueSat {
    pub const fn new(hue: f32, sat: f32) -> Self {
        Self { hue, sat }
    }
    pub fn at(self, l: f32) -> Oklab {
        let c = max_chroma(l, self.hue, C_MAX) * (self.sat / 100.0).clamp(0.0, 1.0);
        Oklab::from_lch(l, c, self.hue)
    }
    /// Umkehrung von [`HueSat::at`], für „Vom Cover übernehmen“.
    pub fn from_color(c: Oklab, l: f32) -> Self {
        let hue = c.hue();
        let max = max_chroma(l, hue, C_MAX).max(1e-4);
        let sat = if c.chroma() < 0.004 { 0.0 } else { (c.chroma() / max * 100.0).min(100.0) };
        Self { hue, sat }
    }
}

/// Eine feste Kombination aus drei Lichtern und einem Akzent.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Combo {
    pub lights: [HueSat; 3],
    pub accent: HueSat,
}
impl Combo {
    pub fn palette(&self) -> Palette {
        let lights = std::array::from_fn(|i| self.lights[i].at(L_LIGHTS[i]));
        let base = Oklab::from_lch(L_BASE, (lights[0].chroma() * 0.3).min(C_BASE_MAX), self.lights[0].hue).fit();
        let accent = if self.accent.sat <= 0.0 { Oklab::from_srgb8(INK) } else { self.accent.at(L_ACCENT) };
        Palette { base, lights, accent }
    }
    pub fn from_palette(p: &Palette) -> Self {
        Self {
            lights: std::array::from_fn(|i| HueSat::from_color(p.lights[i], L_LIGHTS[i])),
            accent: HueSat::from_color(p.accent, L_ACCENT),
        }
    }
}

const fn combo(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> Combo {
    Combo {
        lights: [HueSat::new(a[0], a[1]), HueSat::new(b[0], b[1]), HueSat::new(c[0], c[1])],
        accent: HueSat::new(d[0], d[1]),
    }
}
/// Die fertigen Kombinationen aus STYLE.md.
pub const PRESETS: [(&str, Combo); 6] = [
    ("Nachtfahrt", combo([212.0, 95.0], [64.0, 95.0], [34.0, 85.0], [70.0, 95.0])),
    ("Glut", combo([14.0, 85.0], [36.0, 95.0], [68.0, 70.0], [52.0, 90.0])),
    ("Moos", combo([160.0, 55.0], [98.0, 50.0], [150.0, 55.0], [128.0, 60.0])),
    ("Nordsee", combo([240.0, 60.0], [200.0, 60.0], [262.0, 45.0], [215.0, 55.0])),
    ("Beere", combo([352.0, 75.0], [20.0, 60.0], [325.0, 60.0], [5.0, 75.0])),
    ("Rauch", combo([0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [0.0, 0.0])),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum ColorMode {
    #[default]
    Cover,
    Own,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct SavedCombo {
    pub name: String,
    pub combo: Combo,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorSettings {
    pub mode: ColorMode,
    /// 0..1, wirkt nur im Modus „Vom Cover“.
    pub intensity: f32,
    pub own: Combo,
    /// Akzent folgt auch bei festem Licht dem Cover.
    pub accent_from_cover: bool,
    pub saved: Vec<SavedCombo>,
}
impl Default for ColorSettings {
    fn default() -> Self {
        Self { mode: ColorMode::Cover, intensity: 1.0, own: PRESETS[0].1, accent_from_cover: false, saved: Vec::new() }
    }
}

/// Die einzige Stelle, die zwischen Cover und eigener Kombination entscheidet.
pub fn resolve_palette(s: &ColorSettings, cover: Option<&Palette>) -> Palette {
    let from_cover = || {
        let mut p = cover.copied().unwrap_or_else(Palette::neutral);
        let k = s.intensity.clamp(0.0, 1.0);
        p.base = p.base.with_chroma_scaled(k);
        p.lights = p.lights.map(|c| c.with_chroma_scaled(k));
        let ink = Oklab::from_srgb8(INK);
        p.accent = if k <= 0.0 { ink } else { p.accent.with_chroma_scaled(k) };
        p
    };
    match s.mode {
        ColorMode::Cover => from_cover(),
        ColorMode::Own => {
            let mut p = s.own.palette();
            if s.accent_from_cover {
                p.accent = cover.map_or_else(|| Palette::neutral().accent, |c| c.accent);
            }
            p
        }
    }
}

/// Kontrast nach WCAG aus linearem sRGB.
pub fn contrast(a: [f32; 3], b: [f32; 3]) -> f32 {
    let y = |c: [f32; 3]| 0.2126 * c[0].clamp(0.0, 1.0) + 0.7152 * c[1].clamp(0.0, 1.0) + 0.0722 * c[2].clamp(0.0, 1.0);
    let (x, z) = (y(a), y(b));
    (x.max(z) + 0.05) / (x.min(z) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn umrechnung_ist_umkehrbar() {
        for c in [[0, 0, 0], [255, 255, 255], [200, 30, 90], [12, 240, 200]] {
            assert_eq!(Oklab::from_srgb8(c).to_srgb8(), c);
        }
    }
    #[test]
    fn kombinationen_bleiben_in_den_grenzen() {
        for hue in 0..360 {
            let h = HueSat::new(hue as f32, 100.0);
            let p = Combo { lights: [h; 3], accent: h }.palette();
            assert!(p.base.chroma() <= C_BASE_MAX + 1e-4 && p.base.in_gamut());
            for (c, l) in p.lights.iter().zip(L_LIGHTS) {
                assert!((c.l - l).abs() < 1e-5 && c.chroma() <= C_MAX + 1e-4 && c.in_gamut());
            }
            assert!(p.accent.in_gamut());
        }
    }
    /// Schwächere Textstufe (72 %) auf der hellsten Stelle einer Scheibe (35 % Durchlass, volle Lautheit).
    #[test]
    fn schwacher_text_bleibt_lesbar() {
        let ink = Oklab::from_srgb8(INK).to_srgb8().map(|v| f32::from(v) / 255.0);
        for hue in 0..360 {
            let h = HueSat::new(hue as f32, 100.0);
            for l in (Combo { lights: [h; 3], accent: h }).palette().lights {
                // Der Shader kodiert mit 1/2,2; gemischt wird wie in egui in Gamma.
                let bg = l.to_linear().map(|v| (v.max(0.0) * 1.14 * 0.35 + 0.0).powf(1.0 / 2.2));
                let bg = bg.map(|v| v + (1.0 - v) * 0.12);
                let fg: [f32; 3] = std::array::from_fn(|i| bg[i] + (ink[i] - bg[i]) * 0.72);
                let k = contrast(fg.map(|v| v.powf(2.2)), bg.map(|v| v.powf(2.2)));
                assert!(k >= 4.5, "Farbton {hue}: {k}");
            }
        }
    }
    /// Dieselbe Rechnung wie im Glas-Shader hinter Text, über jedem denkbaren Desktop und in jedem Zustand der Fläche.
    /// Geprüft wird die schwächere Textstufe auf den Scheiben und volle Schrift direkt auf dem Lichtfeld.
    #[test]
    fn text_bleibt_bei_jeder_durchsicht_lesbar() {
        use crate::{SeeThrough, style};
        let ink = Oklab::from_srgb8(INK).to_srgb8().map(|v| f32::from(v) / 255.0);
        let lin = |c: [f32; 3]| c.map(|v| v.powf(2.2));
        // Mit Reserve: gemessen sind 0,58.
        let light_max = style::DESKTOP_LIGHT + 0.12;
        let mut worst = (f32::MAX, SeeThrough::Off, 0, 0.0);
        for level in SeeThrough::ALL {
            let look = level.look();
            // Bei „Aus“ gibt es keine Tönung hinter dem Text, dafür ist das Glas deckend.
            let dim = if level == SeeThrough::Off { 1.0 } else { style::VEIL_DIM };
            for hue in 0..360 {
                let h = HueSat::new(hue as f32, 100.0);
                for l in (Combo { lights: [h; 3], accent: h }).palette().lights {
                    let light = Oklab { a: l.a * look.tint, b: l.b * look.tint, ..l }.to_linear();
                    let places = [
                        (style::GLASS, style::TEXT_DIM, look.pane, style::FILL_PRESSED),
                        (style::GLASS_LYRICS, style::TEXT_LYRIC_IDLE, look.pane, 0.0),
                        (0.92, 1.0, look.field, style::FILL_HOVER),
                    ];
                    for (through, alpha, thru, fill) in places {
                        let glass = light.map(|v| (v.max(0.0) * 1.14 * dim * through).powf(1.0 / 2.2).min(1.0));
                        let o = (1.0 - thru).max(style::VEIL_DENSE);
                        for desk in 0..8 {
                            let bg: [f32; 3] = std::array::from_fn(|i| {
                                let b = glass[i] * o + f32::from(desk >> i & 1u8) * light_max * (1.0 - o);
                                b + (1.0 - b) * fill
                            });
                            let fg = std::array::from_fn(|i| bg[i] + (ink[i] - bg[i]) * alpha);
                            let k = contrast(lin(fg), lin(bg));
                            if k < worst.0 {
                                worst = (k, level, hue, through);
                            }
                        }
                    }
                }
            }
        }
        println!("schlechtester Fall: {worst:?}");
        assert!(worst.0 >= 4.5, "{worst:?}");
    }
    #[test]
    fn stufen_werden_klarer() {
        for w in crate::style::LOOKS.windows(2) {
            assert!(w[1].field > w[0].field + 0.1 && w[1].pane > w[0].pane + 0.04 && w[1].field > w[1].pane);
        }
    }
    #[test]
    fn eigene_kombination_ignoriert_das_cover() {
        let mut s = ColorSettings { mode: ColorMode::Own, own: PRESETS[3].1, ..Default::default() };
        let cover = PRESETS[1].1.palette();
        assert_eq!(resolve_palette(&s, Some(&cover)), PRESETS[3].1.palette());
        s.accent_from_cover = true;
        assert_eq!(resolve_palette(&s, Some(&cover)).accent, cover.accent);
        s.mode = ColorMode::Cover;
        assert_eq!(resolve_palette(&s, Some(&cover)), cover);
    }
    #[test]
    fn uebernehmen_trifft_die_farbe() {
        let p = PRESETS[3].1.palette();
        let q = Combo::from_palette(&p).palette();
        for i in 0..3 {
            assert!((p.lights[i].a - q.lights[i].a).abs() < 0.002);
        }
    }
}
