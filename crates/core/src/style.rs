//! Maße, Schriftgrade und Zeiten aus docs/STYLE.md. Nirgends sonst stehen Zahlen dafür.

pub const GAP: f32 = 8.0;
/// Abstand über dem Player, Platz für die Welle.
pub const GAP_PLAYER: f32 = 14.0;
pub const TITLEBAR_H: f32 = 52.0;
pub const PLAYER_H: f32 = 84.0;
pub const LIBRARY_W: f32 = 256.0;
pub const LIBRARY_W_SMALL: f32 = 72.0;
pub const NOW_W: f32 = 304.0;
pub const CONTENT_MIN_W: f32 = 420.0;
pub const PANE_RADIUS: f32 = 10.0;
pub const POPUP_RADIUS: f32 = 8.0;
pub const ROW_H: f32 = 52.0;
pub const LIBRARY_ROW_H: f32 = 56.0;
pub const WINDOW: [f32; 2] = [1280.0, 800.0];
pub const WINDOW_MIN: [f32; 2] = [940.0, 600.0];
/// Darunter wird „Läuft gerade“ zum Einblendfenster.
pub const BP_NOW: f32 = 1100.0;
/// Darunter zeigt die Bibliothek nur Cover.
pub const BP_LIBRARY: f32 = 1000.0;
/// Auf so vielen Punkten laufen Listen am Scheibenrand aus.
pub const FADE: f32 = 40.0;
pub const COVER_RADIUS: f32 = 4.0;
pub const COVER_RADIUS_BIG: f32 = 8.0;
pub const COLOR_PANEL_W: f32 = 320.0;
/// Erlaubte Abstände
pub const S4: f32 = 4.0;
pub const S8: f32 = 8.0;
pub const S12: f32 = 12.0;
pub const S16: f32 = 16.0;
pub const S24: f32 = 24.0;
pub const S32: f32 = 32.0;
pub const S48: f32 = 48.0;

pub const TEXT_DIM: f32 = 0.72;
pub const TEXT_LYRIC_IDLE: f32 = 0.64;
/// Zeile unter der Maus
pub const TEXT_LYRIC_HOVER: f32 = 0.85;
pub const TEXT_DISABLED: f32 = 0.45;
/// Ruhige Flächen, solange etwas lädt
pub const FILL_LOADING: f32 = 0.06;
/// Feine Kante um Menüs, Hinweise und Farbfeld
pub const POPUP_EDGE: f32 = 0.10;
pub const FILL_HOVER: f32 = 0.07;
pub const FILL_SELECTED: f32 = 0.09;
pub const FILL_PRESSED: f32 = 0.12;
/// Eingabefelder: Schwarz
pub const FILL_INPUT: f32 = 0.28;
/// Menüs, Tooltips, Farbfeld: Grundton auf diese Helligkeit angehoben.
pub const L_POPUP: f32 = 0.20;

pub const GLASS: f32 = 0.35;
pub const GLASS_LYRICS: f32 = 0.50;
/// Eine Stufe der Durchsicht verändert das ganze Glas gemeinsam.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    /// Wie viel vom Desktop durch das Lichtfeld kommt, 0..1
    pub field: f32,
    /// Dasselbe durch die Scheiben
    pub pane: f32,
    /// Kantenlicht, 1 = wie bei deckendem Glas
    pub edge: f32,
    /// Farbkraft des Lichts, 1 = wie bei deckendem Glas. Dünnes Glas braucht mehr, sonst wirkt es ausgewaschen.
    pub tint: f32,
}
const fn look(field: f32, pane: f32, edge: f32, tint: f32) -> Look {
    Look { field, pane, edge, tint }
}
/// Aus, Leicht, Mittel, Stark, Sehr stark
pub const LOOKS: [Look; 5] = [
    look(0.0, 0.0, 1.0, 1.0),
    look(0.15, 0.05, 1.0, 1.0),
    look(0.42, 0.24, 1.4, 1.15),
    look(0.70, 0.48, 1.9, 1.3),
    look(0.96, 0.76, 2.6, 1.5),
];
/// Windows staucht die Helligkeit hinter dem Fenster auf diesen Bereich (gemessen: 54 und 146 von 255), Farben bleiben.
pub const DESKTOP_DARK: f32 = 0.21;
pub const DESKTOP_LIGHT: f32 = 0.58;
/// Hinter Text und Symbolen ist das Glas dichter: Deckkraft, verbleibendes Licht, weicher Rand in Punkten.
pub const VEIL_DENSE: f32 = 0.90;
pub const VEIL_DIM: f32 = 0.60;
/// So viel davon bekommt die ganze Fläche einer Liste.
pub const VEIL_BLOCK: f32 = 0.30;
pub const VEIL_SOFT: f32 = 48.0;

/// Schriftgrad: Größe, Zeilenhöhe, Gewicht. Andere gibt es nicht.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Type {
    pub size: f32,
    pub line: f32,
    pub weight: f32,
}
const fn t(size: f32, line: f32, weight: f32) -> Type {
    Type { size, line, weight }
}
pub const PAGE_TITLE: Type = t(40.0, 44.0, 600.0);
pub const LYRICS_BIG: Type = t(34.0, 44.0, 600.0);
pub const SECTION: Type = t(20.0, 26.0, 600.0);
pub const LYRICS_SMALL: Type = t(19.0, 28.0, 600.0);
pub const PANE_TITLE: Type = t(16.0, 24.0, 600.0);
pub const BODY: Type = t(14.0, 20.0, 400.0);
/// Laufender Titel: wie BODY, aber halbfett.
pub const BODY_STRONG: Type = t(14.0, 20.0, 600.0);
pub const SMALL: Type = t(13.0, 18.0, 400.0);
pub const TINY: Type = t(12.0, 16.0, 400.0);

/// Zeiten in Sekunden
pub const T_SONG_COLORS: f32 = 0.9;
pub const T_MANUAL_COLORS: f32 = 0.20;
pub const T_MOUSE_LIGHT: f32 = 0.08;
pub const T_FIELD_MOUSE: f32 = 0.6;
pub const T_HOVER_IN: f32 = 0.12;
pub const T_HOVER_OUT: f32 = 0.16;
pub const T_PANE: f32 = 0.20;
pub const PANE_SLIDE: f32 = 24.0;
/// Seitenwechsel: Die alte Seite geht, die neue kommt aus der Richtung, in die man blättert.
pub const T_PAGE_OUT: f32 = 0.07;
pub const T_PAGE_IN: f32 = 0.20;
pub const PAGE_SLIDE: f32 = 28.0;
pub const T_LYRIC_FADE: f32 = 0.20;
pub const T_LYRIC_MOVE: f32 = 0.35;
pub const T_STRING_REST: f32 = 0.4;
/// Ruheansicht: hinein, hinaus
pub const T_CALM_IN: f32 = 0.5;
pub const T_CALM_OUT: f32 = 0.25;
/// So lange darf die Musik in der Ruheansicht aussetzen, etwa zwischen zwei Titeln, bevor die normale Ansicht kommt.
pub const CALM_STOP_S: f32 = 1.0;
/// Das Cover macht den Lyrics Platz.
pub const T_CALM_LYRICS: f32 = 0.6;
/// Rand, Abstand zwischen Cover und Lyrics, größte Breite der Spalte
pub const CALM_MARGIN: f32 = 64.0;
pub const CALM_COLUMN_MAX: f32 = 680.0;
/// So viel vom Licht bleibt auf der Seite, auf der die Lyrics stehen.
pub const CALM_GLOW_TEXT: f32 = 0.30;
/// Licht neben dem Cover, als Zeitkonstanten: 10 bis 90 % dauern das 2,2-Fache, also 110 und 480 ms.
pub const T_GLOW_UP: f32 = 0.05;
pub const T_GLOW_DOWN: f32 = 0.22;
/// Cover der Ruheansicht im Verhältnis zur kleineren Fensterseite
pub const CALM_COVER: f32 = 0.60;
/// Schweben: Weg in Punkten, Dauer einer Runde
pub const CALM_FLOAT: f32 = 6.0;
pub const CALM_FLOAT_S: f32 = 6.0;

/// Soundbar
pub const BAR_HIT_H: f32 = 20.0;
pub const WAVE_PT: f32 = 11.0;
pub const HIST: usize = 96;
pub const SEEK_WHEEL_MS: i64 = 5000;
pub const VOLUME_WHEEL: i32 = 5;
