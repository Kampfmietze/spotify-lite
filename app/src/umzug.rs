//! Übernahme aus der Zeit, als die App „Saite“ hieß: Einstellungen, Zwischenspeicher, Soloist und Anmeldung.
//!
//! Erst kopieren, dann benutzen, zuletzt löschen: Das Alte verschwindet erst, wenn Spotify und Soloist mit den
//! neuen Orten angemeldet sind. Nur in dieser Datei steht noch der alte Name.
use lite_core::{ApiEvent, EngineEvent, Event, settings};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const OLD: &str = "Saite";
const OLD_MUTEX: &str = "Local\\Saite-eine-Instanz";
/// Gehören zu einem laufenden Soloist und wären im neuen Ordner falsch.
const SKIP: [&str; 3] = ["ws.port", "ws.pid", "soloist.pid"];

/// Alte Ordner neben den neuen: `(alt, neu)`.
fn pairs() -> [(PathBuf, PathBuf); 2] {
    [settings::roaming_dir(), settings::local_dir()].map(|new| (new.with_file_name(OLD), new))
}

/// Vor allem anderen. `Err`: Die alte Fassung läuft noch oder das Kopieren ging schief; der Text ist für den Menschen.
pub fn take_over() -> Result<(), String> {
    let pairs = pairs();
    if !pairs.iter().any(|(old, new)| old.is_dir() && !new.exists()) {
        return Ok(());
    }
    if crate::win::mutex_exists(OLD_MUTEX) {
        return Err(format!("Schließ zuerst {OLD} und starte Spotify Lite dann noch einmal."));
    }
    for (old, new) in &pairs {
        if old.is_dir() && !new.exists() {
            adopt(old, new).map_err(|e| {
                format!("Die bisherigen Daten ließen sich nicht übernehmen: {e}. Es wurde nichts gelöscht.")
            })?;
        }
    }
    Ok(())
}
/// Meldet nur Fehler; ohne Eintrag im Schlüsselbund bleibt die Anmeldung im Browser.
pub fn take_over_sign_in(client_id: Option<&str>) {
    if let Some(id) = client_id {
        lite_api::copy_sign_in(OLD, id);
    }
}

/// Kopiert in einen Nachbarordner, vergleicht und benennt erst dann um. Ein Abbruch hinterlässt nie einen halben Umzug.
fn adopt(old: &Path, new: &Path) -> io::Result<()> {
    let tmp = new.with_extension("neu");
    if tmp.exists() {
        fs::remove_dir_all(&tmp)?;
    }
    copy(old, &tmp)?;
    if size(old)? != size(&tmp)? {
        return Err(io::Error::other("Kopie unvollständig"));
    }
    fs::rename(&tmp, new)
}
fn skip(e: &fs::DirEntry) -> bool {
    e.file_name().to_str().is_some_and(|n| SKIP.contains(&n))
}
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let (kind, target) = (e.file_type()?, to.join(e.file_name()));
        if kind.is_dir() {
            copy(&e.path(), &target)?;
        } else if kind.is_file() && !skip(&e) {
            fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}
/// Dateien und Bytes
fn size(dir: &Path) -> io::Result<(u64, u64)> {
    let mut sum = (0, 0);
    for e in fs::read_dir(dir)? {
        let e = e?;
        let kind = e.file_type()?;
        if kind.is_dir() {
            let s = size(&e.path())?;
            sum = (sum.0 + s.0, sum.1 + s.1);
        } else if kind.is_file() && !skip(&e) {
            sum = (sum.0 + 1, sum.1 + e.metadata()?.len());
        }
    }
    Ok(sum)
}

/// Räumt das Alte weg, sobald beide Anmeldungen am neuen Ort bewiesen sind.
#[derive(Default)]
pub struct Cleanup {
    web: bool,
    device: bool,
    done: bool,
}
impl Cleanup {
    pub fn new() -> Self {
        Self { done: !pairs().iter().any(|(old, _)| old.is_dir()), ..Self::default() }
    }
    fn proven(&mut self, e: &Event) -> bool {
        match e {
            Event::Api(ApiEvent::SignedIn(_)) => self.web = true,
            Event::Engine(EngineEvent::Auth { logged_in: true, .. }) => self.device = true,
            _ => {}
        }
        self.web && self.device && !std::mem::replace(&mut self.done, self.web && self.device)
    }
    pub fn event(&mut self, e: &Event, client_id: Option<&str>) {
        if self.done || !self.proven(e) {
            return;
        }
        let id = client_id.map(str::to_owned);
        // Löschen darf dauern und darf scheitern: Dann räumt der nächste Start weiter auf.
        let _ = std::thread::Builder::new().name("umzug".into()).stack_size(256 * 1024).spawn(move || {
            if crate::win::mutex_exists(OLD_MUTEX) {
                return;
            }
            if let Some(id) = &id {
                lite_api::forget_sign_in(OLD, id);
            }
            for (old, new) in pairs() {
                if new.is_dir() {
                    let _ = fs::remove_dir_all(old);
                }
            }
        });
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lite_core::Me;

    #[test]
    fn uebernimmt_alles_und_laesst_das_alte_stehen() {
        let base = std::env::temp_dir().join(format!("umzug-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (old, new) = (base.join("Alt"), base.join("Neuer Name"));
        fs::create_dir_all(old.join("soloist/data")).unwrap();
        fs::write(old.join("settings.json"), b"{}").unwrap();
        fs::write(old.join("soloist/data/credentials"), b"abc").unwrap();
        fs::write(old.join("soloist/data/ws.port"), b"1").unwrap();
        // Rest eines abgebrochenen Versuchs
        fs::create_dir_all(base.join("Neuer Name.neu/müll")).unwrap();
        adopt(&old, &new).unwrap();
        assert_eq!(size(&new).unwrap(), (2, 5));
        assert_eq!(fs::read(new.join("soloist/data/credentials")).unwrap(), b"abc");
        assert!(!new.join("müll").exists() && !new.join("soloist/data/ws.port").exists());
        assert!(old.join("settings.json").exists() && !base.join("Neuer Name.neu").exists());
        fs::remove_dir_all(&base).unwrap();
    }
    #[test]
    fn loescht_erst_nach_beiden_anmeldungen() {
        let web = Event::Api(ApiEvent::SignedIn(Me { id: "x".into(), name: "x".into(), premium: None }));
        let device = |logged_in| Event::Engine(EngineEvent::Auth { logged_in, active: false });
        let mut c = Cleanup::default();
        assert!(!c.proven(&web) && !c.proven(&device(false)) && !c.proven(&web));
        assert!(c.proven(&device(true)));
        assert!(!c.proven(&device(true)), "nur einmal");
    }
}
