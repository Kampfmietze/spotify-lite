//! Demo-Modus: erfundene Bibliothek, erzeugte Cover, künstlicher Pegel. Kein Konto, kein Netz.
use lite_core::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

const ARTISTS: [&str; 8] = [
    "Nora Feldt",
    "Kiesgrube",
    "Halbe Treppe",
    "Marlis & die Gezeiten",
    "Ostkreuz Trio",
    "Iven Brandt",
    "Salzlager",
    "宵の港",
];
const ALBUMS: [&str; 10] = [
    "Lange Fahrt nach Norden",
    "Zweiter Gang",
    "Leuchtfeuer",
    "Kalter Tee",
    "Straßenbahn 11",
    "Morgens um vier",
    "Rücklicht",
    "Papierhäuser",
    "Unter dem Deich",
    "夜明けの灯台",
];
const TITLES: [&str; 24] = [
    "Küstennebel",
    "Zweiter Gang",
    "Leuchtfeuer",
    "Ölpapier",
    "Straßenbahn 11",
    "Kalter Tee",
    "Rücklicht",
    "Morgens um vier",
    "Fähre ohne Namen",
    "Sieben Laternen",
    "Halbmast",
    "Wintergarten",
    "Treibholz",
    "Nachtdienst",
    "Schienenersatzverkehr",
    "Blaue Stunde",
    "港の朝",
    "Der ganze lange Weg von der letzten Haltestelle bis nach Hause, wenn kein Bus mehr fährt (Fassung für Streicher)",
    "Pfützen",
    "Unter dem Deich",
    "Kopfsteinpflaster",
    "Zimmer mit Aussicht",
    "Letzte Runde",
    "Grüne Welle",
];
/// Eigens für die Demo geschrieben.
const LINES: [&str; 14] = [
    "Der Hafen macht das Licht aus",
    "und wir zählen die Laternen",
    "",
    "Du hältst die Karte falsch herum",
    "der Norden liegt im Kaffee",
    "Wir fahren trotzdem weiter",
    "bis die Straße nach Salz riecht",
    "",
    "Küstennebel, nimm mich mit",
    "ich habe nichts dabei",
    "nur ein Fenster, das nicht schließt",
    "und einen Rest von gestern",
    "Küstennebel, bleib noch hier",
    "der Morgen kommt auch ohne uns",
];

pub fn id(kind: u128, n: usize) -> Id {
    Id::from_num((kind << 96) | ((n as u128 + 1) * 0x9E37_79B9_7F4A_7C15))
}
fn covers(n: usize) -> Covers {
    Covers(Box::new([Cover { px: 640, url: format!("demo:{n}").into() }]))
}
fn artist_ref(n: usize) -> ArtistRef {
    let n = n % ARTISTS.len();
    ArtistRef { id: id(3, n), name: ARTISTS[n].into() }
}
static VARIED: AtomicBool = AtomicBool::new(false);
/// Für Messläufe: jeder Titel mit eigenem Cover, damit der Cover-Speicher wirklich voll wird.
pub fn one_cover_per_track() {
    VARIED.store(true, Ordering::Relaxed);
}
pub fn track(n: usize) -> Arc<Track> {
    let a = n % ALBUMS.len();
    let mut artists = vec![artist_ref(a)];
    if n % 5 == 2 {
        artists.push(artist_ref(n + 3));
    }
    Arc::new(Track {
        id: id(1, n),
        name: TITLES[n % TITLES.len()].into(),
        artists: artists.into(),
        album: Arc::new(AlbumRef {
            id: id(2, a),
            name: ALBUMS[a].into(),
            covers: covers(if VARIED.load(Ordering::Relaxed) { 100 + n } else { a }),
        }),
        duration_ms: 142_000 + (n as u32 * 37_211) % 190_000,
        explicit: false,
        playable: n % 23 != 19,
    })
}
fn item(kind: Kind, n: usize) -> Item {
    let (name, sub): (&str, &str) = match kind {
        Kind::Playlist => (
            ["Unterwegs", "Küche, Sonntag", "Zum Arbeiten", "Regenliste", "Alte Kassetten", "Laufen", "Für Mama"]
                [n % 7],
            if n % 7 == 3 { "Iven Brandt" } else { "Oliver" },
        ),
        Kind::Album => (ALBUMS[n % ALBUMS.len()], ARTISTS[n % ARTISTS.len()]),
        _ => (ARTISTS[n % ARTISTS.len()], ""),
    };
    let k = match kind {
        Kind::Playlist => 4,
        Kind::Album => 2,
        _ => 3,
    };
    let c = match kind {
        Kind::Playlist => 20 + n,
        Kind::Album => n % ALBUMS.len(),
        _ => 40 + n,
    };
    Item {
        uri: Uri::new(kind, id(k, n)),
        name: name.into(),
        sub: sub.into(),
        covers: covers(c),
        editable: kind == Kind::Playlist && n % 7 != 3,
        snapshot: None,
    }
}
fn page(ctx: Context) -> TrackPage {
    let (name, by, by_artist, year, cov, list): (&str, &str, _, _, _, Vec<usize>) = match ctx {
        Context::Liked => (text::t().liked, "", None, None, Covers::default(), (0..40).map(|i| i * 3 + 1).collect()),
        Context::Uri(u) if u.kind == Kind::Album => {
            let a = (0..ALBUMS.len()).find(|n| id(2, *n) == u.id).unwrap_or(0);
            let ar = artist_ref(a);
            (
                ALBUMS[a],
                ARTISTS[a % ARTISTS.len()],
                Some(ar.id),
                Some(2019 + a as u16 % 7),
                covers(a),
                (0..11).map(|i| a + i * ALBUMS.len()).collect(),
            )
        }
        Context::Uri(u) => {
            let p = (0..7).find(|n| id(4, *n) == u.id).unwrap_or(0);
            let i = item(Kind::Playlist, p);
            // Lang genug für den Speichertest
            let n = if p == 4 { 0 } else { 620 };
            return TrackPage {
                name: i.name,
                by: i.sub,
                by_artist: None,
                year: None,
                covers: i.covers,
                editable: i.editable,
                tracks: (0..n).map(|k| track(k * 7 + p)).collect(),
                total: n as u32,
            };
        }
    };
    let total = list.len() as u32;
    TrackPage {
        name: name.into(),
        by: by.into(),
        by_artist,
        year,
        covers: cov,
        editable: false,
        tracks: list.into_iter().map(track).collect(),
        total,
    }
}
/// Beantwortet eine Anfrage sofort, so wie später die Web API.
pub fn answer(cmd: &ApiCmd) -> Vec<ApiEvent> {
    match cmd {
        ApiCmd::Library => vec![ApiEvent::Library(Ok(Library {
            playlists: (0..7).map(|n| item(Kind::Playlist, n)).collect(),
            albums: (0..10).map(|n| item(Kind::Album, n)).collect(),
            artists: (0..8).map(|n| item(Kind::Artist, n)).collect(),
        }))],
        ApiCmd::Home => vec![ApiEvent::Home(Ok(Home {
            recent: (0..6).map(|n| track(n * 3 + 2)).collect(),
            top_artists: (0..8).map(|n| item(Kind::Artist, n)).collect(),
            top_tracks: (0..12).map(track).collect(),
        }))],
        ApiCmd::Tracks { of, .. } => vec![ApiEvent::Tracks { of: *of, offset: 0, page: Ok(page(*of)) }],
        ApiCmd::Artist(a) => {
            let n = (0..ARTISTS.len()).find(|n| id(3, *n) == *a).unwrap_or(0);
            let albums =
                (0..7).map(|i| Item { sub: (2025 - i).to_string().into(), ..item(Kind::Album, n + i * 3) }).collect();
            vec![ApiEvent::Artist {
                id: *a,
                page: Ok(ArtistPage { name: ARTISTS[n].into(), covers: covers(40 + n), albums }),
            }]
        }
        ApiCmd::Search { query, offset } => {
            let q = query.to_lowercase();
            let hit = |s: &str| s.to_lowercase().contains(&q);
            let r = SearchResults {
                tracks: (0..24).map(track).filter(|t| hit(&t.name) || hit(&t.artist_line())).take(10).collect(),
                artists: (0..8).map(|n| item(Kind::Artist, n)).filter(|i| hit(&i.name)).collect(),
                albums: (0..10).map(|n| item(Kind::Album, n)).filter(|i| hit(&i.name) || hit(&i.sub)).collect(),
                playlists: (0..7).map(|n| item(Kind::Playlist, n)).filter(|i| hit(&i.name)).collect(),
                more: false,
            };
            vec![ApiEvent::Search { query: query.clone(), offset: *offset, results: Ok(r) }]
        }
        ApiCmd::Searched => vec![ApiEvent::Searched((0..8).map(|n| track(n * 5 + 1)).collect())],
        ApiCmd::Devices => vec![ApiEvent::Devices(Ok(vec![
            Device { id: "1".into(), name: text::APP.into(), kind: "computer".into(), active: true, volume: Some(60) },
            Device {
                id: "2".into(),
                name: "Küchenradio".into(),
                kind: "speaker".into(),
                active: false,
                volume: Some(35),
            },
            Device { id: "3".into(), name: "Telefon".into(), kind: "smartphone".into(), active: false, volume: None },
        ]))],
        _ => Vec::new(),
    }
}
pub fn lyrics(t: &Track) -> Lyrics {
    match TITLES.iter().position(|x| *x == &*t.name).unwrap_or(0) % 4 {
        1 => Lyrics::Missing,
        2 => Lyrics::Instrumental,
        3 => Lyrics::Plain(LINES.join("\n").into()),
        _ => Lyrics::Synced(
            (0..42)
                .map(|i| LyricLine { at_ms: 6_000 + i as u32 * 3_900, text: LINES[i % LINES.len()].into() })
                .collect(),
        ),
    }
}

/// Erzeugtes Cover: ruhige Farbflächen, je Nummer andere Farben und Formen. Dazu Weiß, Schwarz, Grau und Neon.
pub fn cover_rgb(n: usize, side: usize) -> Vec<u8> {
    let hues = [215.0, 55.0, 20.0, 150.0, 340.0, 95.0, 265.0, 185.0, 40.0, 300.0];
    let h = hues[n % 10] + (n / 10) as f32 * 23.0;
    let (l, c) = match n % 13 {
        7 => (0.95, 0.0),
        9 => (0.08, 0.0),
        11 => (0.55, 0.0),
        12 => (0.88, 0.25),
        _ => (0.45, 0.13),
    };
    let col = |dl: f32, dh: f32, k: f32| Oklab::from_lch((l + dl).clamp(0.03, 0.97), c * k, h + dh).fit();
    let (bg, a, b, d) = (col(-0.22, 0.0, 0.6), col(0.1, 28.0, 1.0), col(0.3, 60.0, 0.9), col(-0.05, -35.0, 1.0));
    let mut out = Vec::with_capacity(side * side * 3);
    let s = side as f32;
    for y in 0..side {
        for x in 0..side {
            let (u, v) = ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
            let edge = |d: f32| (0.5 - d * s).clamp(0.0, 1.0);
            let mut p = bg.mix(d, v * 0.7);
            match n % 4 {
                0 => {
                    p = p.mix(a, edge(0.62 + 0.09 * (u * 7.0 + n as f32).sin() - v));
                    p = p.mix(b, edge(((u - 0.68).powi(2) + (v - 0.3).powi(2)).sqrt() - 0.13));
                }
                1 => {
                    for i in 0..5 {
                        let k = i as f32 * 0.17 + 0.12;
                        p = p.mix(if i % 2 == 0 { a } else { b }, edge((u - k - v * 0.12).abs() - 0.035));
                    }
                }
                2 => {
                    p = p.mix(a, edge((u - 0.5).abs().max((v - 0.55).abs()) - 0.27));
                    p = p.mix(b, edge((u - 0.5).abs() + (v - 0.55).abs() - 0.2));
                }
                _ => {
                    p = p.mix(a, edge(v - u * 0.8 - 0.1));
                    p = p.mix(b, edge(v - u * 0.35 + 0.02));
                }
            }
            out.extend_from_slice(&p.to_srgb8());
        }
    }
    out
}

/// Künstlicher Pegel: Schläge über einem leisen Grund, 100 Werte pro Sekunde.
pub fn level_db(t: f32) -> f32 {
    let beat = t % 0.5;
    let snare = (t + 0.5) % 1.0;
    let e = 0.42 * (-beat / 0.12).exp() + 0.22 * (-snare / 0.07).exp() + 0.12;
    20.0 * e.log10()
}
