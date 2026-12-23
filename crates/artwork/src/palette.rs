//! Farben aus dem Cover: auf 64 × 64 verkleinern, k-Means in OKLab, dann in die Grenzen aus STYLE.md bringen.
use saite_core::{
    Oklab, Palette,
    color::{C_BASE_MAX, C_MAX, INK, L_ACCENT, L_BASE},
};

const SIDE: usize = 64;
const GROUPS: usize = 5;
const ROUNDS: usize = 24;
const L_LIGHT_MIN: f32 = 0.36;
const L_LIGHT_MAX: f32 = 0.46;
const C_ACCENT_MIN: f32 = 0.05;
/// Ab diesem Anteil gilt eine Gruppe als groß genug für den Grundton.
const SHARE_BASE: f32 = 0.10;
/// Darunter sind es oft Mischfarben an Kanten. Sie wären als Licht ein erfundener Farbton.
const SHARE_LIGHT: f32 = 0.02;
/// Der Akzent darf von etwas Kleinem kommen, aber nicht von einzelnen Pixeln.
const SHARE_ACCENT: f32 = 0.005;
/// Unter diesem Anteil bunter Fläche füllen Grautöne die übrigen Lichter statt der bunten Farbe.
const SHARE_COLORFUL: f32 = 0.10;
/// Abstand zwischen zwei Lichtern, unter dem sie gleich aussehen.
const DISTINCT: f32 = 0.03;

#[derive(Clone, Copy)]
struct Group {
    color: Oklab,
    share: f32,
}
impl Group {
    /// Bildrauschen liegt in den 8-Bit-Werten. In OKLab wirkt es bei dunklen Farben viel bunter, als es ist,
    /// deshalb zählt zusätzlich der Abstand der Kanäle.
    fn colorful(&self) -> bool {
        let [r, g, b] = self.color.to_srgb8();
        self.color.chroma() >= 0.012 && r.max(g).max(b) - r.min(g).min(b) >= 8
    }
}

/// `rgb` hat drei Bytes je Pixel, Zeile für Zeile. Gleiche Eingabe ergibt immer die gleiche Palette.
pub fn palette(rgb: &[u8], w: usize, h: usize) -> Palette {
    if w == 0 || h == 0 || rgb.len() < w * h * 3 {
        return Palette::neutral();
    }
    let groups = groups(&shrink(rgb, w, h));
    let colorful = |min: f32| groups.iter().filter(move |g| g.share >= min && g.colorful());

    let darkest = groups.iter().filter(|g| g.share >= SHARE_BASE).min_by(|a, b| a.color.l.total_cmp(&b.color.l));
    let base = darkest.filter(|g| g.colorful()).map_or(gray(L_BASE), |g| at(g.color, L_BASE, 0.0, C_BASE_MAX));

    let accent = colorful(SHARE_ACCENT)
        .max_by(|a, b| a.color.chroma().total_cmp(&b.color.chroma()))
        .map_or_else(|| Oklab::from_srgb8(INK), |g| at(g.color, L_ACCENT, C_ACCENT_MIN, C_MAX));

    let mut sources: Vec<Group> = colorful(SHARE_LIGHT).copied().collect();
    sources.sort_by(|a, b| (b.share * b.color.chroma()).total_cmp(&(a.share * a.color.chroma())));
    if sources.iter().map(|g| g.share).sum::<f32>() < SHARE_COLORFUL {
        let mut grays: Vec<Group> = groups.iter().filter(|g| !g.colorful()).copied().collect();
        grays.sort_by(|a, b| b.share.total_cmp(&a.share));
        sources.extend(grays.into_iter().map(|g| Group { color: gray(g.color.l), ..g }));
    }
    Palette { base, lights: lights(&sources), accent }
}

fn gray(l: f32) -> Oklab {
    Oklab { l, a: 0.0, b: 0.0 }
}

/// Gleicher Farbton bei neuer Helligkeit, Buntheit begrenzt und in sRGB eingepasst.
fn at(c: Oklab, l: f32, c_min: f32, c_max: f32) -> Oklab {
    let chroma = c.chroma();
    if chroma <= 0.0 {
        return gray(l);
    }
    let k = chroma.clamp(c_min, c_max) / chroma;
    Oklab { l, a: c.a * k, b: c.b * k }.fit()
}

/// Drei Lichter aus den ersten Gruppen. Sind es weniger oder sehen zwei gleich aus, ändert sich nur die Helligkeit.
fn lights(sources: &[Group]) -> [Oklab; 3] {
    let mut out = [gray(L_LIGHT_MAX); 3];
    for i in 0..3 {
        let source = if sources.is_empty() { gray(L_LIGHT_MAX) } else { sources[i % sources.len()].color };
        let light = |l: f32| at(source, l, 0.0, C_MAX);
        let gap = |c: Oklab| {
            let near = |o: &Oklab| (c.l - o.l).hypot((c.a - o.a).hypot(c.b - o.b));
            out[..i].iter().map(near).fold(f32::INFINITY, f32::min)
        };
        let mut best = light(source.l.clamp(L_LIGHT_MIN, L_LIGHT_MAX));
        if gap(best) < DISTINCT {
            for step in 0..=10 {
                let c = light(L_LIGHT_MAX - 0.01 * step as f32);
                if gap(c) > gap(best) {
                    best = c;
                }
            }
        }
        out[i] = best;
    }
    out
}

/// Mittelt in linearem Licht auf höchstens 64 × 64. Rauschen und Druckraster gleichen sich dabei aus.
fn shrink(rgb: &[u8], w: usize, h: usize) -> Vec<Oklab> {
    let linear: [f32; 256] = std::array::from_fn(|v| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    });
    let (tw, th) = (w.min(SIDE), h.min(SIDE));
    let mut sums = vec![([0.0f32; 3], 0.0f32); tw * th];
    for (y, row) in rgb.chunks_exact(w * 3).take(h).enumerate() {
        let line = &mut sums[y * th / h * tw..][..tw];
        for (x, p) in row.chunks_exact(3).enumerate() {
            let (sum, n) = &mut line[x * tw / w];
            for (s, v) in sum.iter_mut().zip(p) {
                *s += linear[usize::from(*v)];
            }
            *n += 1.0;
        }
    }
    sums.into_iter().map(|(s, n)| Oklab::from_linear(s.map(|v| v / n))).collect()
}

fn dist2(a: Oklab, b: Oklab) -> f32 {
    let (l, x, y) = (a.l - b.l, a.a - b.a, a.b - b.b);
    l * l + x * x + y * y
}

/// k-Means mit k-means++-Start aus festem Zufall. Hat das Bild weniger Farben, werden es weniger Gruppen.
fn groups(points: &[Oklab]) -> Vec<Group> {
    let mut seed = 0x5341_4954_4521u64;
    let mut random = || {
        // splitmix64
        seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    };
    let mut centers = vec![points[(random() * points.len() as f32) as usize % points.len()]];
    let mut near: Vec<f32> = points.iter().map(|p| dist2(*p, centers[0])).collect();
    while centers.len() < GROUPS {
        // Punkte, die praktisch auf einem Zentrum liegen, eröffnen keine neue Gruppe.
        let weight = |d: f32| if d > 1e-5 { d } else { 0.0 };
        let total: f32 = near.iter().map(|d| weight(*d)).sum();
        if total <= 0.0 {
            break;
        }
        let mut left = random() * total;
        let mut pick = None;
        for (i, d) in near.iter().enumerate().filter(|(_, d)| weight(**d) > 0.0) {
            pick = Some(i);
            left -= d;
            if left <= 0.0 {
                break;
            }
        }
        let Some(center) = pick.map(|i| points[i]) else { break };
        centers.push(center);
        for (d, p) in near.iter_mut().zip(points) {
            *d = d.min(dist2(*p, center));
        }
    }

    let mut counts = vec![0.0f32; centers.len()];
    for _ in 0..ROUNDS {
        let mut sums = vec![Oklab::default(); centers.len()];
        counts.fill(0.0);
        for p in points {
            let mut best = (0, f32::INFINITY);
            for (i, c) in centers.iter().enumerate() {
                let d = dist2(*p, *c);
                if d < best.1 {
                    best = (i, d);
                }
            }
            let s = &mut sums[best.0];
            *s = Oklab { l: s.l + p.l, a: s.a + p.a, b: s.b + p.b };
            counts[best.0] += 1.0;
        }
        let mut moved = 0.0f32;
        for ((c, s), n) in centers.iter_mut().zip(&sums).zip(&counts).filter(|(_, n)| **n > 0.0) {
            let next = Oklab { l: s.l / n, a: s.a / n, b: s.b / n };
            moved = moved.max(dist2(*c, next));
            *c = next;
        }
        if moved < 1e-8 {
            break;
        }
    }
    let all = points.len() as f32;
    centers
        .into_iter()
        .zip(counts)
        .filter(|(_, n)| *n > 0.0)
        .map(|(color, n)| Group { color, share: n / all })
        .collect()
}

#[cfg(test)]
#[path = "palette_tests.rs"]
mod tests;
