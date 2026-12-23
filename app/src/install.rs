//! Lädt Soloist direkt von Spotify und entpackt es. Das Programm liegt nie der App bei.
use lite_core::{Event, Fault, InstallStep, Sink, settings::local_dir};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

const URL: &str = "https://soloist-builds.spotifycdn.com/soloist_release_windows_x86_64.zip";

/// Hier landet der Download, bis er vollständig ist.
const NEW: &str = "neu";

pub fn dir() -> PathBuf {
    local_dir().join("soloist")
}
pub fn data_dir() -> PathBuf {
    dir().join("data")
}
/// Sucht `soloist.exe` im Ordner und eine Ebene tiefer.
pub fn find_exe() -> Option<PathBuf> {
    find_in(&dir())
}
fn find_in(d: &Path) -> Option<PathBuf> {
    let direct = d.join("soloist.exe");
    if direct.is_file() {
        return Some(direct);
    }
    let sub = |e: std::fs::DirEntry| (e.file_name() != NEW).then(|| e.path().join("soloist.exe"));
    std::fs::read_dir(d).ok()?.flatten().filter_map(sub).find(|p| p.is_file())
}
/// Liegt schon ein Schlüssel oder eine Kopplung im Datenordner?
pub fn has_data() -> bool {
    std::fs::read_dir(data_dir()).is_ok_and(|mut d| d.next().is_some())
}

/// Lädt und entpackt nach `neu`. Eine vorhandene Fassung bleibt unberührt und darf weiterlaufen.
pub async fn download(client: &reqwest::Client, sink: &Sink) -> Result<(), Fault> {
    let r = fetch(client, sink).await;
    if r.is_err() {
        let _ = std::fs::remove_dir_all(dir().join(NEW));
    }
    r
}
/// Tauscht die neue Fassung ein. Soloist darf dabei nicht laufen. Klappt etwas nicht, bleibt die alte.
pub fn swap() -> Result<(), Fault> {
    let (new, old) = (dir().join(NEW), dir().join("alt"));
    let r = swap_files(&new, &old);
    let _ = std::fs::remove_dir_all(&new);
    let _ = std::fs::remove_dir_all(&old);
    r
}
fn io(e: std::io::Error) -> Fault {
    Fault::Other(e.to_string().into())
}
fn swap_files(new: &Path, old: &Path) -> Result<(), Fault> {
    let exe = in_new(new).ok_or_else(broken)?;
    let from = exe.parent().unwrap_or(new).to_path_buf();
    let _ = std::fs::remove_dir_all(old);
    std::fs::create_dir_all(old).map_err(io)?;
    let mut done: Vec<PathBuf> = Vec::new();
    for e in std::fs::read_dir(&from).map_err(io)?.flatten().filter(|e| e.path().is_file()) {
        let to = dir().join(e.file_name());
        let kept = !to.exists() || std::fs::rename(&to, old.join(e.file_name())).is_ok();
        let moved = if kept { std::fs::rename(e.path(), &to) } else { Err(std::io::ErrorKind::ResourceBusy.into()) };
        if let Err(err) = moved {
            // Alles zurück
            for p in &done {
                let _ = std::fs::remove_file(p);
            }
            for o in std::fs::read_dir(old).map_err(io)?.flatten() {
                let _ = std::fs::rename(o.path(), dir().join(o.file_name()));
            }
            return Err(io(err));
        }
        done.push(to);
    }
    Ok(())
}
fn in_new(new: &Path) -> Option<PathBuf> {
    let direct = new.join("soloist.exe");
    if direct.is_file() { Some(direct) } else { find_in(new) }
}
fn broken() -> Fault {
    Fault::Other("Das Archiv enthält kein soloist.exe.".into())
}
async fn fetch(client: &reqwest::Client, sink: &Sink) -> Result<(), Fault> {
    let mut r = client.get(URL).send().await.map_err(|_| Fault::Offline)?;
    if !r.status().is_success() {
        return Err(Fault::Server);
    }
    let total = r.content_length().unwrap_or(0).max(1) as f32;
    let new = dir().join(NEW);
    // Reste eines abgebrochenen Versuchs; der Ordner gehört nur diesem Vorgang.
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new).map_err(io)?;
    let zip = new.join("soloist.zip");
    let mut f = std::fs::File::create(&zip).map_err(io)?;
    let (mut got, mut told) = (0.0f32, 0.0f32);
    while let Some(b) = r.chunk().await.map_err(|_| Fault::Offline)? {
        f.write_all(&b).map_err(io)?;
        got += b.len() as f32;
        if got / total - told > 0.01 {
            told = got / total;
            sink(Event::Install(Ok(InstallStep::Progress(told * 0.95))));
        }
    }
    drop(f);
    // Windows bringt bsdtar mit, das auch ZIP entpackt.
    let tar =
        PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("System32\\tar.exe");
    let ok = tokio::process::Command::new(tar)
        .arg("-xf")
        .arg(&zip)
        .arg("-C")
        .arg(&new)
        .creation_flags(0x0800_0000)
        .status()
        .await
        .map_err(io)?;
    let _ = std::fs::remove_file(&zip);
    if ok.success() && in_new(&new).is_some() { Ok(()) } else { Err(broken()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// Lädt wirklich von Spotify: `cargo test -p spotify-lite -- --ignored`
    #[test]
    #[ignore = "braucht Netz und schreibt nach %LOCALAPPDATA%"]
    fn loads_soloist() {
        let seen: Arc<Mutex<Vec<Event>>> = Arc::default();
        let s = seen.clone();
        let sink: Sink = Arc::new(move |e| {
            if let Ok(mut v) = s.lock() {
                v.push(e);
            }
        });
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("Laufzeit");
        let r = rt.block_on(download(&reqwest::Client::new(), &sink)).and_then(|()| swap());
        assert!(r.is_ok(), "{r:?}");
        let v = seen.lock().expect("Ereignisse");
        assert!(v.len() > 10, "Fortschritt fehlt");
        assert!(find_exe().is_some());
        assert!(!dir().join(NEW).exists() && !dir().join("alt").exists());
    }
}
