//! LRC lesen und die aktive Zeile finden.
use saite_core::LyricLine;

/// Versteht `[mm:ss]`, `[mm:ss.xx]` und `[mm:ss.xxx]`, mehrere Stempel je Zeile und `[offset:±ms]`.
/// Zeilen ohne gültigen Stempel fallen weg. Leerer Text bleibt und bedeutet Pause.
pub fn parse_lrc(s: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    let mut offset = 0i64;
    for raw in s.trim_start_matches('\u{feff}').split(['\n', '\r']) {
        let mut rest = raw.trim();
        let first = lines.len();
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(at_ms) = stamp(tag) {
                lines.push(LyricLine { at_ms, text: Box::default() });
            } else if let Some(ms) = offset_tag(tag) {
                offset = ms;
            } else if !tag.starts_with(|c: char| c.is_ascii_digit()) {
                // `[Name]` hinter einem Stempel gehört zum Text.
                break;
            }
            rest = after.trim_start();
        }
        if lines.len() > first {
            let text = without_word_stamps(rest);
            for line in &mut lines[first..] {
                line.text = text.as_str().into();
            }
        }
    }
    for line in &mut lines {
        let at = i64::from(line.at_ms).saturating_sub(offset);
        line.at_ms = at.clamp(0, i64::from(u32::MAX)) as u32;
    }
    lines.sort_by_key(|l| l.at_ms);
    lines
}

/// Letzte Zeile, die bei `pos_ms` schon begonnen hat. `None` vor der ersten.
pub fn active_line(lines: &[LyricLine], pos_ms: u64) -> Option<usize> {
    lines.partition_point(|l| u64::from(l.at_ms) <= pos_ms).checked_sub(1)
}

fn number(s: &str) -> Option<u32> {
    // `parse` allein nähme auch ein Vorzeichen an.
    if s.bytes().all(|b| b.is_ascii_digit()) { s.parse().ok() } else { None }
}

fn stamp(tag: &str) -> Option<u32> {
    let (min, rest) = tag.trim().split_once(':')?;
    let (sec, frac) = rest.split_once(['.', ':']).map_or((rest, None), |(s, f)| (s, Some(f)));
    let sec = number(sec).filter(|s| *s < 60)?;
    let ms = match frac {
        None => 0,
        Some(f) if (1..=3).contains(&f.len()) => number(f)? * 10u32.pow(3 - f.len() as u32),
        Some(_) => return None,
    };
    number(min)?.checked_mul(60_000)?.checked_add(sec * 1000 + ms)
}

fn offset_tag(tag: &str) -> Option<i64> {
    let (key, value) = tag.split_once(':')?;
    if key.trim().eq_ignore_ascii_case("offset") { value.trim().parse().ok() } else { None }
}

/// Entfernt `<mm:ss.xx>`, lässt aber anderes wie `<3` stehen.
fn without_word_stamps(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    let mut removed = false;
    while let Some(i) = rest.find('<') {
        let (before, tail) = rest.split_at(i);
        out.push_str(before);
        match tail[1..].split_once('>') {
            Some((tag, after)) if stamp(tag).is_some() => {
                removed = true;
                rest = after;
            }
            _ => {
                out.push('<');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    // Um entfernte Stempel herum bleiben sonst doppelte Leerzeichen.
    if removed { out.split_whitespace().collect::<Vec<_>>().join(" ") } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(s: &str) -> Vec<(u32, String)> {
        parse_lrc(s).into_iter().map(|l| (l.at_ms, l.text.into())).collect()
    }
    fn own(v: &[(u32, &str)]) -> Vec<(u32, String)> {
        v.iter().map(|(t, s)| (*t, (*s).to_owned())).collect()
    }

    #[test]
    fn formate_und_metazeilen() {
        let s = "\u{feff}[ti:Probe]\r\n[ar:Niemand]\r\n[00:01]Blech\r\n[00:02.5]Draht\r\n[00:03.45]Holz\r\n[01:04.678] Lack \r\n";
        assert_eq!(flat(s), own(&[(1000, "Blech"), (2500, "Draht"), (3450, "Holz"), (64_678, "Lack")]));
    }
    #[test]
    fn mehrere_stempel_sortiert() {
        let s = "[00:30.00][00:10.00] Kehrreim\n[00:20.00]Strophe";
        assert_eq!(flat(s), own(&[(10_000, "Kehrreim"), (20_000, "Strophe"), (30_000, "Kehrreim")]));
    }
    #[test]
    fn offset_verschiebt_alles() {
        // Auch wenn der Versatz erst am Ende steht. Positiv = früher, nie unter null.
        assert_eq!(flat("[00:00.20]a\n[00:02.00]b\n[offset:+500]"), own(&[(0, "a"), (1500, "b")]));
        assert_eq!(flat("[Offset: -250]\n[00:02.00]b"), own(&[(2250, "b")]));
        assert_eq!(flat("[offset:-9223372036854775808]\n[00:02.00]b"), own(&[(u32::MAX, "b")]));
    }
    #[test]
    fn leerzeilen_sind_pausen() {
        assert_eq!(flat("[00:01.00]a\n\n[00:02.00]\n[00:03.00]b"), own(&[(1000, "a"), (2000, ""), (3000, "b")]));
    }
    #[test]
    fn kaputtes_faellt_weg() {
        let s = "ohne Stempel\n[00:01.00\n[xx:01]nein\n[00:61.00]nein\n[00:01.1234]nein\n[+1:02]nein\n[]\n[:]\n[99999999:00]nein\n[00:05.00]ja\n[ä:ö]ß";
        assert_eq!(flat(s), own(&[(5000, "ja")]));
        assert!(parse_lrc("").is_empty());
    }
    #[test]
    fn wortstempel_und_klammern() {
        assert_eq!(flat("[00:01.00]<00:01.00> Rost <00:01.50> frisst"), own(&[(1000, "Rost frisst")]));
        assert_eq!(flat("[00:01.00]Ich <3 Lärm"), own(&[(1000, "Ich <3 Lärm")]));
        assert_eq!(flat("[00:01.00][Alle] Rost"), own(&[(1000, "[Alle] Rost")]));
    }
    #[test]
    fn aktive_zeile_an_den_raendern() {
        let l = parse_lrc("[00:01.00]a\n[00:02.00]b\n[00:03.00]c");
        assert_eq!(active_line(&[], 5), None);
        assert_eq!(active_line(&l, 0), None);
        assert_eq!(active_line(&l, 999), None);
        assert_eq!(active_line(&l, 1000), Some(0));
        assert_eq!(active_line(&l, 1999), Some(0));
        assert_eq!(active_line(&l, 2000), Some(1));
        assert_eq!(active_line(&l, u64::MAX), Some(2));
    }
}
