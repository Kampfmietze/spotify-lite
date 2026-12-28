//! Reihenfolge der Bibliothek: angeheftete Einträge oben, der Rest sortiert oder von Hand gelegt.
use crate::{Item, Library, Uri};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Sort {
    /// Wie Spotify die Bibliothek liefert
    #[default]
    Spotify,
    Name,
    /// Nach Besitzer oder Künstler
    Creator,
    /// Von Hand verschoben
    Own,
}
impl Sort {
    pub const ALL: [Self; 4] = [Self::Spotify, Self::Name, Self::Creator, Self::Own];
    const fn code(self) -> &'static str {
        match self {
            Self::Spotify => "spotify",
            Self::Name => "name",
            Self::Creator => "creator",
            Self::Own => "own",
        }
    }
}
impl Serialize for Sort {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.code())
    }
}
/// Ein unbekannter Wert darf nicht die übrigen Einstellungen kosten.
impl<'de> Deserialize<'de> for Sort {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Ok(Self::ALL.into_iter().find(|v| v.code() == s).unwrap_or_default())
    }
}
mod uris {
    use super::*;
    pub fn serialize<S: Serializer>(v: &[Uri], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(v.iter().map(Uri::to_string))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Uri>, D::Error> {
        Ok(Vec::<String>::deserialize(d)?.iter().filter_map(|s| Uri::parse(s)).collect())
    }
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ShelfSettings {
    pub sort: Sort,
    #[serde(with = "uris")]
    pub pinned: Vec<Uri>,
    /// Gilt bei `Sort::Own`. Was hier fehlt, ist neu und steht oben.
    #[serde(with = "uris")]
    pub order: Vec<Uri>,
}
impl ShelfSettings {
    pub fn is_pinned(&self, u: Uri) -> bool {
        self.pinned.contains(&u)
    }
    /// Neu Angeheftetes kommt unter das, was schon oben hängt.
    pub fn pin(&mut self, u: Uri, on: bool) {
        self.pinned.retain(|p| *p != u);
        if on {
            self.pinned.push(u);
        }
    }
    /// Alle Einträge in der Reihenfolge der Anzeige; die ersten `n` sind angeheftet.
    pub fn arrange<'a>(&self, l: &'a Library) -> (Vec<&'a Item>, usize) {
        let groups = [&l.playlists, &l.albums, &l.artists];
        let find = |u: &Uri| groups.into_iter().flatten().find(|i| i.uri == *u);
        let mut out: Vec<&Item> = self.pinned.iter().filter_map(find).collect();
        let n = out.len();
        let pinned: HashSet<Uri> = self.pinned.iter().copied().collect();
        let place: HashMap<Uri, usize> = match self.sort {
            Sort::Own => self.order.iter().enumerate().map(|(i, u)| (*u, i + 1)).collect(),
            _ => HashMap::new(),
        };
        for g in groups {
            let from = out.len();
            out.extend(g.iter().filter(|i| !pinned.contains(&i.uri)));
            let part = &mut out[from..];
            match self.sort {
                Sort::Spotify => {}
                Sort::Name => part.sort_by_cached_key(|i| i.name.to_lowercase()),
                Sort::Creator => part.sort_by_cached_key(|i| (i.sub.to_lowercase(), i.name.to_lowercase())),
                Sort::Own => part.sort_by_key(|i| place.get(&i.uri).copied().unwrap_or(0)),
            }
        }
        (out, n)
    }
    /// Legt `u` vor `before`, ohne `before` ans Ende seines Abschnitts. Angeheftetes bleibt unter sich, sonst bleibt
    /// jede Art unter sich; ab dann gilt die eigene Reihenfolge, ausgehend von der, die gerade zu sehen ist.
    pub fn place(&mut self, l: &Library, u: Uri, before: Option<Uri>) {
        if before == Some(u) || before.is_some_and(|b| !self.together(u, b)) {
            return;
        }
        if self.is_pinned(u) {
            insert(&mut self.pinned, u, before, |_| true);
            return;
        }
        let (all, n) = self.arrange(l);
        let mut order: Vec<Uri> = all[n..].iter().map(|i| i.uri).collect();
        if order.contains(&u) {
            insert(&mut order, u, before, |x| x.kind == u.kind);
            self.order = order;
            self.sort = Sort::Own;
        }
    }
    /// Stehen beide im selben Abschnitt?
    pub fn together(&self, a: Uri, b: Uri) -> bool {
        match (self.is_pinned(a), self.is_pinned(b)) {
            (false, false) => a.kind == b.kind,
            (x, y) => x && y,
        }
    }
}
fn insert(v: &mut Vec<Uri>, u: Uri, before: Option<Uri>, same: impl Fn(&Uri) -> bool) {
    v.retain(|x| *x != u);
    let end = v.iter().rposition(same).map_or(v.len(), |i| i + 1);
    let at = before.and_then(|b| v.iter().position(|x| *x == b)).unwrap_or(end);
    v.insert(at, u);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Covers, Id, Kind, Settings};

    fn u(kind: Kind, n: u128) -> Uri {
        Uri::new(kind, Id::from_num(n))
    }
    fn p(n: u128) -> Uri {
        u(Kind::Playlist, n)
    }
    fn library() -> Library {
        let item = |uri, name: &str, sub: &str| Item {
            uri,
            name: name.into(),
            sub: sub.into(),
            covers: Covers::default(),
            editable: true,
            snapshot: None,
        };
        Library {
            playlists: vec![item(p(1), "Regen", "b"), item(p(2), "abend", "c"), item(p(3), "Meer", "a")],
            albums: vec![item(u(Kind::Album, 4), "Zug", "x"), item(u(Kind::Album, 5), "Bahn", "y")],
            artists: vec![],
        }
    }
    fn seen(s: &ShelfSettings, l: &Library) -> Vec<u128> {
        s.arrange(l).0.iter().map(|i| u128::from_be_bytes(i.uri.id.0)).collect()
    }

    #[test]
    fn sortiert_je_art() {
        let l = library();
        for (sort, want) in [
            (Sort::Spotify, [1, 2, 3, 4, 5]),
            (Sort::Name, [2, 3, 1, 5, 4]),
            (Sort::Creator, [3, 1, 2, 4, 5]),
            (Sort::Own, [1, 2, 3, 4, 5]),
        ] {
            assert_eq!(seen(&ShelfSettings { sort, ..Default::default() }, &l), want, "{sort:?}");
        }
    }
    #[test]
    fn angeheftetes_steht_oben_und_nur_einmal() {
        let l = library();
        let mut s = ShelfSettings { sort: Sort::Name, ..Default::default() };
        s.pin(p(3), true);
        s.pin(u(Kind::Album, 4), true);
        s.pin(p(3), true);
        // Was es in der Bibliothek nicht mehr gibt, fehlt einfach.
        s.pin(p(99), true);
        assert_eq!((seen(&s, &l), s.arrange(&l).1), (vec![4, 3, 2, 1, 5], 2));
        s.place(&l, p(3), Some(u(Kind::Album, 4)));
        assert_eq!(seen(&s, &l), [3, 4, 2, 1, 5]);
        assert_eq!(s.sort, Sort::Name, "der Rest bleibt sortiert");
        s.pin(p(3), false);
        assert_eq!(seen(&s, &l), [4, 2, 3, 1, 5]);
    }
    #[test]
    fn verschieben_beginnt_bei_der_sichtbaren_reihenfolge() {
        let l = library();
        let mut s = ShelfSettings { sort: Sort::Name, ..Default::default() };
        s.place(&l, p(1), Some(p(2)));
        assert_eq!((seen(&s, &l), s.sort), (vec![1, 2, 3, 5, 4], Sort::Own));
        s.place(&l, p(1), None);
        assert_eq!(seen(&s, &l), [2, 3, 1, 5, 4], "Ende der Playlists, nicht der Bibliothek");
        s.place(&l, p(1), Some(u(Kind::Album, 4)));
        assert_eq!(seen(&s, &l), [2, 3, 1, 5, 4], "Playlists bleiben unter sich");
        let mut more = library();
        more.playlists.push(Item { uri: p(6), ..more.playlists[0].clone() });
        assert_eq!(seen(&s, &more), [6, 2, 3, 1, 5, 4], "Neues steht oben");
    }
    #[test]
    fn bleibt_gespeichert_und_unbekanntes_schadet_nicht() {
        let shelf = ShelfSettings { sort: Sort::Own, pinned: vec![p(1)], order: vec![p(3), p(2)] };
        let s = Settings { shelf: shelf.clone(), volume: 5, ..Settings::default() };
        let read = |s: &str| serde_json::from_str::<Settings>(s).ok().map(|s| (s.shelf, s.volume));
        assert_eq!(serde_json::to_string(&s).ok().as_deref().and_then(read), Some((shelf, 5)));
        assert_eq!(read(r#"{"volume":5}"#), Some((ShelfSettings::default(), 5)), "Datei von 0.2.0");
        let odd = r#"{"shelf":{"sort":"mond","pinned":["quatsch"]},"volume":5}"#;
        assert_eq!(read(odd), Some((ShelfSettings::default(), 5)));
    }
}
