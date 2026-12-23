//! Lädt Soloist direkt von Spotify und entpackt es. Das Programm liegt nie bei Saite selbst.
use saite_core::{Event, Fault, InstallStep, Sink, settings::local_dir};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

const URL: &str = "https://soloist-builds.spotifycdn.com/soloist_release_windows_x86_64.zip";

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
    std::fs::read_dir(d).ok()?.flatten().map(|e| e.path().join("soloist.exe")).find(|p| p.is_file())
}
/// Liegt schon ein Schlüssel oder eine Kopplung im Datenordner?
pub fn has_data() -> bool {
    std::fs::read_dir(data_dir()).is_ok_and(|mut d| d.next().is_some())
}

pub async fn run(client: reqwest::Client, sink: Sink) {
    let r = fetch(&client, &sink).await;
    sink(Event::Install(r.map(|()| InstallStep::Installed)));
}
async fn fetch(client: &reqwest::Client, sink: &Sink) -> Result<(), Fault> {
    let io = |e: std::io::Error| Fault::Other(e.to_string().into());
    let mut r = client.get(URL).send().await.map_err(|_| Fault::Offline)?;
    if !r.status().is_success() {
        return Err(Fault::Server);
    }
    let total = r.content_length().unwrap_or(0).max(1) as f32;
    let new = dir().join("neu");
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
    let exe = find_in(&new)
        .filter(|_| ok.success())
        .ok_or_else(|| Fault::Other("Das Archiv enthält kein soloist.exe.".into()))?;
    let from = exe.parent().unwrap_or(&new).to_path_buf();
    for e in std::fs::read_dir(&from).map_err(io)?.flatten() {
        let p = e.path();
        if p == zip || !p.is_file() {
            continue;
        }
        let to = dir().join(e.file_name());
        let _ = std::fs::remove_file(&to);
        std::fs::rename(&p, &to).map_err(io)?;
    }
    let _ = std::fs::remove_dir_all(&new);
    Ok(())
}
