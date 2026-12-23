//! `%APPDATA%\Spotify Lite\settings.json`. Hier steht nie ein Token oder Schlüssel.
use crate::color::ColorSettings;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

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
    pub colors: ColorSettings,
    pub see_through: bool,
    pub calm: CalmSettings,
    /// Client ID der eigenen Spotify-App. Öffentlich, kein Geheimnis.
    pub client_id: Option<String>,
    pub setup_done: bool,
    pub volume: u8,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            colors: ColorSettings::default(),
            see_through: true,
            calm: CalmSettings::default(),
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
