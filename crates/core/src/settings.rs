//! `%APPDATA%\Spotify Lite\settings.json`. Hier steht nie ein Token oder Schlüssel.
use crate::{color::ColorSettings, shelf::ShelfSettings, text::Lang};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

/// Durchsicht zum Desktop. Was jede Stufe am Glas ändert, steht in `style::LOOKS`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum SeeThrough {
    Off,
    Soft,
    #[default]
    Medium,
    Strong,
    Max,
}
impl SeeThrough {
    pub const ALL: [Self; 5] = [Self::Off, Self::Soft, Self::Medium, Self::Strong, Self::Max];
    pub fn look(self) -> crate::style::Look {
        crate::style::LOOKS[self as usize]
    }
}
/// Früher gab es nur an und aus: „an“ wird die neue Voreinstellung.
fn see_through<'de, D: serde::Deserializer<'de>>(d: D) -> Result<SeeThrough, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Switch(bool),
        Level(SeeThrough),
    }
    Ok(match Stored::deserialize(d)? {
        Stored::Switch(true) => SeeThrough::default(),
        Stored::Switch(false) => SeeThrough::Off,
        Stored::Level(l) => l,
    })
}

/// Ein unbekanntes Kürzel darf nicht die übrigen Einstellungen kosten.
fn language<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Lang>, D::Error> {
    Ok(Option::<String>::deserialize(d)?.and_then(|s| Lang::from_code(&s)))
}

/// Stärke des Lichts in der Ruheansicht
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum CalmLight {
    Off,
    Soft,
    #[default]
    Normal,
    Strong,
}
/// Ruheansicht: großes Cover, wenn ein anderes Programm vorn ist.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct CalmSettings {
    pub on: bool,
    pub wait_s: u8,
    pub light: CalmLight,
}
impl Default for CalmSettings {
    fn default() -> Self {
        Self { on: true, wait_s: 3, light: CalmLight::Normal }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `None`: wie Windows
    #[serde(deserialize_with = "language")]
    pub language: Option<Lang>,
    pub colors: ColorSettings,
    #[serde(deserialize_with = "see_through")]
    pub see_through: SeeThrough,
    pub calm: CalmSettings,
    /// Bibliothek: Angeheftetes und Reihenfolge
    pub shelf: ShelfSettings,
    /// Client ID der eigenen Spotify-App. Öffentlich, kein Geheimnis.
    pub client_id: Option<String>,
    pub setup_done: bool,
    pub volume: u8,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: None,
            colors: ColorSettings::default(),
            see_through: SeeThrough::default(),
            calm: CalmSettings::default(),
            shelf: ShelfSettings::default(),
            client_id: None,
            setup_done: false,
            volume: 60,
        }
    }
}
/// `%APPDATA%\Spotify Lite`
pub fn roaming_dir() -> PathBuf {
    std::env::var_os("APPDATA").map_or_else(std::env::temp_dir, PathBuf::from).join("Spotify Lite")
}
/// `%LOCALAPPDATA%\Spotify Lite`: Zwischenspeicher und Soloist (`soloist\soloist.exe`, `soloist\data`, `soloist\cache`).
pub fn local_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from).join("Spotify Lite")
}
impl Settings {
    fn path() -> PathBuf {
        roaming_dir().join("settings.json")
    }
    /// Fehlt die Datei oder ist sie kaputt, gelten die Voreinstellungen.
    pub fn load() -> Self {
        fs::read(Self::path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    /// Erst in eine Nachbardatei, dann umbenennen: Ein Absturz hinterlässt nie eine halbe Datei.
    pub fn save(&self) -> io::Result<()> {
        fs::create_dir_all(roaming_dir())?;
        let tmp = Self::path().with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, Self::path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sprache_bleibt_und_unbekannte_schadet_nicht() {
        let read = |s: &str| serde_json::from_str::<Settings>(s).ok().map(|s| (s.language, s.volume));
        assert_eq!(read(r#"{"volume":5}"#), Some((None, 5)));
        assert_eq!(read(r#"{"language":"xx","volume":5}"#), Some((None, 5)));
        for l in Lang::ALL {
            let s = Settings { language: Some(*l), volume: 5, ..Settings::default() };
            assert_eq!(serde_json::to_string(&s).ok().as_deref().and_then(read), Some((Some(*l), 5)));
        }
    }
    #[test]
    fn alte_durchsicht_wird_uebernommen() {
        let read = |s: &str| serde_json::from_str::<Settings>(s).map(|s| s.see_through).ok();
        assert_eq!(read(r#"{"see_through":true}"#), Some(SeeThrough::Medium));
        assert_eq!(read(r#"{"see_through":false}"#), Some(SeeThrough::Off));
        assert_eq!(read("{}"), Some(SeeThrough::Medium));
        for l in SeeThrough::ALL {
            let s = Settings { see_through: l, ..Settings::default() };
            assert_eq!(serde_json::to_string(&s).ok().as_deref().and_then(read), Some(l));
        }
    }
}
