use super::*;
use saite_core::color::contrast;

const S: usize = 128;

fn paint(f: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
    (0..S * S).flat_map(|i| f(i % S, i / S)).collect()
}
fn of(f: impl Fn(usize, usize) -> [u8; 3]) -> Palette {
    palette(&paint(f), S, S)
}
/// Fester Zufall 0..n je Pixel und Kanal.
fn noise(x: usize, y: usize, k: usize, n: u32) -> u8 {
    let mut z = ((x * 73_856_093) ^ (y * 19_349_663) ^ (k * 83_492_791)) as u32;
    z = (z ^ (z >> 15)).wrapping_mul(0x2c1b_3c6d);
    z = (z ^ (z >> 12)).wrapping_mul(0x297a_2d39);
    ((z ^ (z >> 15)) % n) as u8
}
fn hue_gap(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}
fn gap(a: Oklab, b: Oklab) -> f32 {
    dist2(a, b).sqrt()
}

/// Alle Grenzen aus STYLE.md und der Kontrast wie im Test in `core::color`.
fn check(name: &str, p: &Palette) {
    let e = 1e-3;
    assert!((p.base.l - L_BASE).abs() < e && p.base.chroma() <= C_BASE_MAX + e && p.base.in_gamut(), "{name}: {p:?}");
    let ink = Oklab::from_srgb8(INK);
    if p.accent != ink {
        assert!((p.accent.l - L_ACCENT).abs() < e && p.accent.in_gamut(), "{name}: {p:?}");
        assert!((C_ACCENT_MIN - e..=C_MAX + e).contains(&p.accent.chroma()), "{name}: {p:?}");
    }
    let ink = ink.to_srgb8().map(|v| f32::from(v) / 255.0);
    for (i, l) in p.lights.iter().enumerate() {
        assert!((L_LIGHT_MIN - e..=L_LIGHT_MAX + e).contains(&l.l) && l.chroma() <= C_MAX + e, "{name}: {p:?}");
        assert!(l.in_gamut(), "{name}: {p:?}");
        assert!(p.lights[..i].iter().all(|o| gap(*o, *l) > 0.02), "{name}: gleiche Lichter {p:?}");
        let bg = l.to_linear().map(|v| (v.max(0.0) * 1.14 * 0.35).powf(1.0 / 2.2));
        let bg = bg.map(|v| v + (1.0 - v) * 0.12);
        let fg: [f32; 3] = std::array::from_fn(|i| bg[i] + (ink[i] - bg[i]) * 0.72);
        let k = contrast(fg.map(|v| v.powf(2.2)), bg.map(|v| v.powf(2.2)));
        assert!(k >= 4.5, "{name}: Kontrast {k}");
    }
}
fn check_gray(name: &str, p: &Palette) {
    check(name, p);
    assert_eq!(p.accent, Oklab::from_srgb8(INK), "{name}");
    assert!(p.lights.iter().chain([&p.base]).all(|c| c.chroma() == 0.0), "{name}: {p:?}");
}

#[test]
fn schwarz_weiss_grau_bleiben_grau() {
    for v in [0u8, 1, 12, 90, 128, 200, 254, 255] {
        check_gray(&format!("grau {v}"), &of(|_, _| [v; 3]));
    }
    check_gray("verlauf", &of(|x, _| [(x * 2) as u8; 3]));
    check_gray("schachbrett", &of(|x, y| [((x / 16 + y / 16) % 2 * 255) as u8; 3]));
}

#[test]
fn rauschen_ergibt_keinen_farbton() {
    for v in [0u8, 6, 30, 120, 249] {
        check_gray(&format!("rauschen {v}"), &of(|x, y| std::array::from_fn(|k| v + noise(x, y, k, 7))));
    }
    // Ein echtes JPEG in schlechter Güte aus einem verrauschten Graubild.
    let rgb = paint(|x, y| std::array::from_fn(|k| (x as u8) + noise(x, y, k, 9)));
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 30)
        .encode(&rgb, S as u32, S as u32, image::ExtendedColorType::Rgb8)
        .unwrap();
    let raw = crate::decode::raw(&jpeg).unwrap();
    check_gray("jpeg", &palette(raw.as_raw(), S, S));
}

#[test]
fn neon_behaelt_den_farbton() {
    for c in [[255, 0, 255], [0, 255, 0], [0, 255, 255], [255, 255, 0], [255, 0, 0], [0, 0, 255], [255, 20, 147]] {
        let p = of(|_, _| c);
        check(&format!("neon {c:?}"), &p);
        let hue = Oklab::from_srgb8(c).hue();
        for l in p.lights.iter().chain([&p.accent, &p.base]) {
            assert!(hue_gap(l.hue(), hue) < 2.0, "{c:?}: {p:?}");
        }
    }
}

#[test]
fn zwei_farben_erfinden_keine_dritte() {
    let (a, b) = ([230u8, 90, 20], [20u8, 60, 190]);
    let p = of(|x, _| if x < 50 { a } else { b });
    check("zwei", &p);
    let hues = [a, b].map(|c| Oklab::from_srgb8(c).hue());
    for l in &p.lights {
        assert!(hues.iter().any(|h| hue_gap(*h, l.hue()) < 2.0), "{p:?}");
    }
    assert!(hues.iter().all(|h| p.lights.iter().any(|l| hue_gap(*h, l.hue()) < 2.0)), "{p:?}");
    assert!(hue_gap(p.base.hue(), hues[1]) < 3.0, "Grundton kommt von der dunkleren Fläche: {p:?}");
}

#[test]
fn kleines_logo_faerbt_den_akzent_aber_nicht_das_licht() {
    let p = of(|x, y| if x < 14 && y < 14 { [220, 30, 30] } else { [240; 3] });
    check("logo", &p);
    assert!(hue_gap(p.accent.hue(), Oklab::from_srgb8([220, 30, 30]).hue()) < 3.0);
    assert!(p.lights.iter().all(|l| l.chroma() < 1e-6), "{p:?}");
}

#[test]
fn zwanzig_erzeugte_bilder() {
    for n in 0..20usize {
        let c = |i: usize| -> [f32; 3] { std::array::from_fn(|k| f32::from(noise(n, i, k, 256))) };
        let (a, b, d) = (c(1), c(2), c(3));
        let f = |x: usize, y: usize| -> [u8; 3] {
            let (u, v) = (x as f32 / S as f32, y as f32 / S as f32);
            let spot = (u - 0.6).hypot(v - 0.4) < 0.1 + n as f32 * 0.015;
            std::array::from_fn(|k| {
                let base = if spot { d[k] } else { a[k] + (b[k] - a[k]) * (u * 0.7 + v * 0.3) };
                (base + f32::from(noise(x, y, k, 24)) - 12.0) as u8
            })
        };
        let p = of(f);
        check(&format!("bild {n}"), &p);
        assert_eq!(p, of(f), "nicht deterministisch");
    }
}

#[test]
fn ungewoehnliche_masse() {
    assert_eq!(palette(&[], 0, 0), Palette::neutral());
    assert_eq!(palette(&[1, 2, 3], 5, 5), Palette::neutral());
    check("ein pixel", &palette(&[200, 40, 40], 1, 1));
    let long: Vec<u8> = (0..700).flat_map(|i| [(i % 256) as u8, 90, 30]).collect();
    check("streifen", &palette(&long, 700, 1));
    check("streifen hoch", &palette(&long, 1, 700));
}
