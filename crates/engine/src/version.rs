//! Baudatum aus der Ausgabe von `soloist.exe --version`.

/// 1.1.2020 bis 1.1.2100. Nur solche Zahlen gelten als Datum.
const PLAUSIBLE: std::ops::Range<u64> = 1_577_836_800..4_102_444_800;
const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// Unix-Sekunden. Laut Spotifast lautet die Ausgabe `soloist 1.3 build <unix-sekunden> (…)`.
/// Weil Spotify das nirgends festlegt, gelten auch `2026-10-12`, `20261012` und `Oct 12 2026` (dann 0 Uhr UTC).
pub fn build_date(version_output: &str) -> Option<u64> {
    let words: Vec<&str> =
        version_output.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    // Monatsnamen vor `iso`, sonst wird `Oct 12 2026 10:11:12` zum 11. Oktober.
    unix(&words).or_else(|| month_name(&words)).or_else(|| iso(&words)).or_else(|| compact(&words))
}

fn unix(words: &[&str]) -> Option<u64> {
    let plausible = |w: &&str| w.parse().ok().filter(|s| PLAUSIBLE.contains(s));
    let after_build = words.windows(2).find(|w| w[0].eq_ignore_ascii_case("build")).and_then(|w| plausible(&w[1]));
    after_build.or_else(|| words.iter().find_map(plausible))
}

fn iso(words: &[&str]) -> Option<u64> {
    words.windows(3).find_map(|w| {
        // `12T10` aus `2026-10-12T10:00:00Z`
        let day = w[2].split(['T', 't']).next()?;
        if w[0].len() != 4 { None } else { seconds(w[0].parse().ok()?, w[1].parse().ok()?, day.parse().ok()?) }
    })
}

fn compact(words: &[&str]) -> Option<u64> {
    words.iter().filter(|w| w.len() == 8).find_map(|w| {
        let n: u64 = w.parse().ok()?;
        seconds(n / 10_000, n / 100 % 100, n % 100)
    })
}

fn month_name(words: &[&str]) -> Option<u64> {
    words.iter().enumerate().find_map(|(i, w)| {
        let w = w.to_ascii_lowercase();
        let month = MONTHS.iter().position(|m| *m == w || (w.len() == 3 && m.starts_with(&w)))? as u64 + 1;
        let day_at = |i: usize| words.get(i)?.parse().ok().filter(|d| (1..=31).contains(d));
        let day = day_at(i + 1).or_else(|| day_at(i.checked_sub(1)?))?;
        // Zwischen Tag und Jahr kann noch die Uhrzeit stehen.
        words.iter().skip(i + 1).take(8).filter(|w| w.len() == 4).find_map(|y| seconds(y.parse().ok()?, month, day))
    })
}

/// Tage seit 1970 nach Howard Hinnants `days_from_civil`.
fn seconds(year: u64, month: u64, day: u64) -> Option<u64> {
    if !(2020..2100).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let (era, yoe) = (y / 400, y % 400);
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146_097 + doe - 719_468) * 86_400)
}

#[cfg(test)]
mod tests {
    use super::build_date;

    #[test]
    fn versteht_mehrere_schreibweisen() {
        let midnight = Some(1_791_763_200); // 12.10.2026, 0 Uhr UTC
        assert_eq!(build_date("soloist 1.3 build 1791800000 (Mon Oct 12 2026)\r\n"), Some(1_791_800_000));
        for text in [
            "soloist 1.3.0 (2026-10-12)",
            "soloist 1.3.0\nbuilt 2026-10-12T10:11:12Z",
            "soloist 1.3.0-20261012",
            "Soloist 1.3 build Oct 12 2026 10:11:12",
            "Mon Oct 12 10:11:12 UTC 2026",
            "12 October 2026",
            "decoder 1.3 marked 4, 2026-10-12",
        ] {
            assert_eq!(build_date(text), midnight, "{text}");
        }
        assert_eq!(build_date("2024-02-29"), Some(1_709_164_800));
    }

    #[test]
    fn unklares_ergibt_nichts() {
        for text in ["", "soloist 1.3", "soloist 1.3 build nonsense", "build 42", "2026-13-40", "é Jän 1", "octé 1"]
        {
            assert_eq!(build_date(text), None, "{text}");
        }
    }
}
