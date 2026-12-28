//! Sucht beim Start auf GitHub nach einer neueren Fassung, lädt sie und tauscht die exe aus. Das offene Fenster läuft
//! mit der alten weiter, die neue gilt ab dem nächsten Start. Klappt etwas nicht, bleibt alles, wie es ist, und der
//! nächste Start versucht es wieder.
use lite_core::{Event, Sink};
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// `latest.txt` nennt Version und SHA-256 der exe. Beides legt der Release-Lauf ab, auch das Setup liest es.
const RELEASE: &str = "https://github.com/Kampfmietze/spotify-lite/releases/latest/download";
const OWN: &str = env!("CARGO_PKG_VERSION");
const NEW: &str = "neu.tmp";

/// Nur für eingerichtete Fassungen: Was cargo gebaut hat, tauscht sich nicht selbst aus.
fn installed() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.file_name()?;
    (!["release", "debug", "deps"].iter().any(|d| dir == *d)).then_some(exe)
}
pub async fn at_start(client: reqwest::Client, sink: Sink) {
    let Some(exe) = installed() else { return };
    tidy(&exe);
    if let Some(v) = check(&client, RELEASE, &exe, OWN).await {
        crate::win::note_version(&v);
        sink(Event::Updated(v.into()));
    }
}
/// Reste früherer Wechsel. Was noch läuft, lässt sich nicht löschen und bleibt bis zum nächsten Mal liegen.
fn tidy(exe: &Path) {
    for e in exe.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        let name = e.file_name();
        let name = name.to_string_lossy();
        if name == NEW || name.starts_with("alt-") && name.ends_with(".tmp") {
            let _ = std::fs::remove_file(e.path());
        }
    }
}
/// Die neue Version, wenn es eine gab und sie jetzt an Ort und Stelle liegt.
async fn check(client: &reqwest::Client, base: &str, exe: &Path, own: &str) -> Option<String> {
    let note = get(client, &format!("{base}/latest.txt"), Duration::from_secs(20)).await?;
    let (version, sum) = newer(std::str::from_utf8(&note).ok()?, own)?;
    let data = get(client, &format!("{base}/spotify-lite.exe"), Duration::from_secs(600)).await?;
    let found: String = lite_api::sha256(&data).iter().map(|b| format!("{b:02x}")).collect();
    if found != sum {
        return None;
    }
    swap(exe, &data).ok()?;
    Some(version)
}
async fn get(client: &reqwest::Client, url: &str, limit: Duration) -> Option<Vec<u8>> {
    let r = client.get(url).timeout(limit).send().await.ok()?.error_for_status().ok()?;
    Some(r.bytes().await.ok()?.to_vec())
}
/// Version und Prüfsumme aus `latest.txt`, aber nur, wenn die Version höher ist als die eigene.
fn newer(note: &str, own: &str) -> Option<(String, String)> {
    let (version, sum) = note.trim().split_once(' ')?;
    let sum = sum.trim().to_ascii_lowercase();
    let good = sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit());
    (good && parts(version)? > parts(own)?).then(|| (version.into(), sum))
}
fn parts(v: &str) -> Option<[u32; 3]> {
    let mut n = v.split('.').map(|p| p.parse().ok());
    let v = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(v)
}
/// Windows lässt die exe eines laufenden Programms umbenennen, nur nicht überschreiben.
fn swap(exe: &Path, data: &[u8]) -> std::io::Result<()> {
    let new = exe.with_file_name(NEW);
    std::fs::write(&new, data)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    let old = exe.with_file_name(format!("alt-{now}.tmp"));
    std::fs::rename(exe, &old)?;
    std::fs::rename(&new, exe).inspect_err(|_| {
        let _ = std::fs::rename(&old, exe);
    })
}
/// Nach dem Beenden aufgerufen: startet die Fassung, die jetzt an der alten Stelle liegt.
pub fn start_again() {
    crate::win::release_instance();
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    const SUM: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn nur_hoehere_versionen() {
        let note = |v: &str| format!("{v} {SUM}\r\n");
        assert_eq!(newer(&note("0.10.0"), "0.9.3"), Some(("0.10.0".into(), SUM.into())));
        for v in ["0.9.3", "0.9.2", "0.8.9", "1.0", "1.0.0.0", "x.y.z", ""] {
            assert_eq!(newer(&note(v), "0.9.3"), None, "{v}");
        }
        assert_eq!(newer("1.0.0 abc", "0.9.3"), None, "Prüfsumme zu kurz");
        assert_eq!(newer("<html>Not Found</html>", "0.9.3"), None);
    }

    /// Ein kleiner Server, der diese beiden Dateien ausliefert und sonst 404 meldet.
    fn server(note: Option<String>, exe: &'static [u8]) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("Port");
        let base = format!("http://{}", l.local_addr().expect("Adresse"));
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let mut b = [0; 2048];
                let n = s.read(&mut b).unwrap_or(0);
                let path = String::from_utf8_lossy(&b[..n]).split(' ').nth(1).unwrap_or("").to_owned();
                let body = match (path.as_str(), &note) {
                    ("/latest.txt", Some(t)) => Some(t.as_bytes()),
                    ("/spotify-lite.exe", _) => Some(exe),
                    _ => None,
                };
                let status = if body.is_some() { "200 OK" } else { "404 Not Found" };
                let body = body.unwrap_or(b"Not Found");
                let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.write_all(head.as_bytes()).and_then(|()| s.write_all(body));
            }
        });
        base
    }
    fn run(name: &str, note: Option<String>) -> (Option<String>, Vec<u8>, usize) {
        let dir = std::env::temp_dir().join(format!("spotify-lite-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("Ordner");
        let exe = dir.join("spotify-lite.exe");
        std::fs::write(&exe, b"alt").expect("exe");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("Laufzeit");
        let got = rt.block_on(check(&reqwest::Client::new(), &server(note, b"abc"), &exe, "0.1.0"));
        let now = std::fs::read(&exe).expect("exe");
        let before = std::fs::read_dir(&dir).expect("Ordner").count();
        tidy(&exe);
        assert_eq!(std::fs::read_dir(&dir).expect("Ordner").count(), 1, "{name}: Reste");
        let _ = std::fs::remove_dir_all(&dir);
        (got, now, before)
    }
    #[test]
    fn tauscht_nur_eine_echte_neue_fassung() {
        assert_eq!(run("neu", Some(format!("0.2.0 {SUM}"))), (Some("0.2.0".into()), b"abc".to_vec(), 2));
        assert_eq!(run("gleich", Some(format!("0.1.0 {SUM}"))), (None, b"alt".to_vec(), 1));
        let wrong = SUM.replace("ba78", "0000");
        assert_eq!(run("summe", Some(format!("0.2.0 {wrong}"))), (None, b"alt".to_vec(), 1));
        assert_eq!(run("privat", None), (None, b"alt".to_vec(), 1));
    }
    /// Gegen das echte Release: `cargo test -p spotify-lite echtes_release -- --ignored --nocapture`
    #[test]
    #[ignore = "braucht Netz und lädt die ganze exe"]
    fn echtes_release_kommt_an() {
        let dir = std::env::temp_dir().join(format!("spotify-lite-release-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("Ordner");
        let exe = dir.join("spotify-lite.exe");
        std::fs::write(&exe, b"alt").expect("exe");
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("Laufzeit");
        let client = reqwest::Client::new();
        let got = rt.block_on(check(&client, RELEASE, &exe, "0.1.0"));
        let size = std::fs::metadata(&exe).expect("exe").len();
        let again = got.as_deref().and_then(|v| rt.block_on(check(&client, RELEASE, &exe, v)));
        println!("{got:?}, {size} Byte in {}", exe.display());
        assert!(got.is_some() && size > 5_000_000);
        assert_eq!(again, None, "die neueste Fassung lädt nichts mehr");
    }
}
