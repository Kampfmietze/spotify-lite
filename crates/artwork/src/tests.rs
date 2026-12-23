//! Laden gegen einen kleinen lokalen Server, mit erzeugten Bildern.
use crate::{Artwork, Decoded, disk::Disk};
use reqwest::Client;
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, AtomicUsize, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    runtime::Handle,
};

const SECOND: Duration = Duration::from_secs(1);

fn picture(w: u32, h: u32) -> image::RgbImage {
    image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 255 / w) as u8, (y * 255 / h) as u8, 60]))
}
fn encoded(w: u32, h: u32, format: image::ImageFormat) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    picture(w, h).write_to(&mut out, format).unwrap();
    out.into_inner()
}

#[derive(Default)]
struct Log {
    paths: Mutex<Vec<String>>,
    now: AtomicUsize,
    peak: AtomicUsize,
}
struct Server {
    base: String,
    log: Arc<Log>,
}
impl Server {
    /// `/f…` antwortet mit 500, `/k…` mit Unsinn, `/w…` mit WebP, alles andere mit einem JPEG 300 × 200.
    async fn start(delay: Duration) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let log = Arc::new(Log::default());
        let l = log.clone();
        let jpeg = Arc::new(encoded(300, 200, image::ImageFormat::Jpeg));
        let webp = Arc::new(encoded(100, 160, image::ImageFormat::WebP));
        tokio::spawn(async move {
            loop {
                let (mut s, _) = listener.accept().await.unwrap();
                let (l, jpeg, webp) = (l.clone(), jpeg.clone(), webp.clone());
                tokio::spawn(async move {
                    let mut head = Vec::new();
                    while !head.ends_with(b"\r\n\r\n") {
                        let Ok(b) = s.read_u8().await else { return };
                        head.push(b);
                    }
                    let path = String::from_utf8(head).unwrap().split(' ').nth(1).unwrap().to_owned();
                    l.paths.lock().unwrap().push(path.clone());
                    l.peak.fetch_max(l.now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                    tokio::time::sleep(delay).await;
                    let (code, body): (u16, &[u8]) = match path.as_bytes()[1] {
                        b'f' => (500, b""),
                        b'k' => (200, b"kein Bild"),
                        b'w' => (200, &webp),
                        _ => (200, &jpeg),
                    };
                    let head =
                        format!("HTTP/1.1 {code} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
                    l.now.fetch_sub(1, Ordering::SeqCst);
                    let _ = s.write_all(head.as_bytes()).await;
                    let _ = s.write_all(body).await;
                });
            }
        });
        Self { base, log }
    }
    fn url(&self, name: &str) -> String {
        format!("{}/{name}", self.base)
    }
    fn paths(&self) -> Vec<String> {
        self.log.paths.lock().unwrap().clone()
    }
}

struct Dir(PathBuf);
impl Dir {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!("saite-artwork-{}-{n}", std::process::id())))
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn artwork(dir: &Dir, retry: Duration) -> (Artwork, Arc<AtomicUsize>) {
    let wakes = Arc::new(AtomicUsize::new(0));
    let w = wakes.clone();
    let wake = Arc::new(move || {
        w.fetch_add(1, Ordering::SeqCst);
    });
    let a = Artwork::with_limits(&Handle::current(), Client::new(), dir.0.clone(), wake, 200 << 20, retry);
    (a, wakes)
}
async fn collect(a: &Artwork, n: usize) -> Vec<Decoded> {
    let start = Instant::now();
    let mut out = Vec::new();
    while out.len() < n {
        assert!(start.elapsed() < 20 * SECOND, "nur {} von {n}", out.len());
        out.extend(a.poll());
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    out
}
async fn until(mut ok: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ok() {
        assert!(start.elapsed() < 20 * SECOND);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn ein_download_fuer_viele_anfragen_und_groessen() {
    let (server, dir) = (Server::start(Duration::from_millis(100)).await, Dir::new());
    let (a, wakes) = artwork(&dir, SECOND);
    let url = server.url("a");
    for _ in 0..20 {
        a.request(&url, 60, false);
        a.request(&url, 60, true);
        a.request(&url, 1000, false);
    }
    a.request("demo:3", 60, true);
    let mut got = collect(&a, 2).await;
    got.sort_by_key(|d| d.px);
    assert_eq!((got[0].px, got[0].size, got[0].rgba.len()), (60, [60, 40], 60 * 40 * 4));
    assert!(got[0].palette.is_some() && got[1].palette.is_none());
    assert_eq!(got[1].size, [300, 200], "nie vergrößern");
    assert!(got[0].rgba.chunks(4).all(|p| p[3] == 255));
    assert_eq!(server.paths(), ["/a"]);
    assert!(wakes.load(Ordering::SeqCst) >= 1);

    // Zweiter Start: alles kommt von der Platte.
    let (b, _) = artwork(&dir, SECOND);
    b.request(&url, 30, true);
    assert_eq!(collect(&b, 1).await[0].size, [30, 20]);
    assert_eq!(server.paths().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn webp_im_hochformat() {
    let (server, dir) = (Server::start(Duration::ZERO).await, Dir::new());
    let (a, _) = artwork(&dir, SECOND);
    a.request(&server.url("w"), 40, false);
    assert_eq!(collect(&a, 1).await[0].size, [25, 40]);
}

#[tokio::test(flavor = "multi_thread")]
async fn fehlschlaege_machen_pause() {
    let (server, dir) = (Server::start(Duration::ZERO).await, Dir::new());
    let (a, _) = artwork(&dir, SECOND);
    let count = |p: &str| server.paths().iter().filter(|x| *x == p).count();
    for name in ["f", "k"] {
        let path = format!("/{name}");
        a.request(&server.url(name), 40, false);
        until(|| count(&path) == 1).await;
        for _ in 0..20 {
            a.request(&server.url(name), 40, false);
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(count(&path), 1, "{name}");
        tokio::time::sleep(SECOND).await;
        a.request(&server.url(name), 40, false);
        until(|| count(&path) == 2).await;
    }
    assert!(a.poll().is_empty());
    assert!(!Disk::new(&dir.0, 0).path(&server.url("k")).exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn kaputte_datei_wird_neu_geladen() {
    let (server, dir) = (Server::start(Duration::ZERO).await, Dir::new());
    let url = server.url("a");
    let disk = Disk::new(&dir.0, 1 << 20);
    disk.write(&url, b"Schrott");
    let (a, _) = artwork(&dir, SECOND);
    a.request(&url, 40, false);
    collect(&a, 1).await;
    assert_ne!(disk.read(&url).unwrap(), b"Schrott");
}

#[tokio::test(flavor = "multi_thread")]
async fn neueste_zuerst_hoechstens_sechs_und_begrenzte_schlange() {
    let (server, dir) = (Server::start(Duration::from_millis(20)).await, Dir::new());
    let (a, _) = artwork(&dir, SECOND);
    for i in 0..300 {
        a.request(&server.url(&format!("{i}")), 40, false);
    }
    // Sechs dürfen schon laufen, 200 warten, der Rest ist herausgefallen.
    let mut got = collect(&a, 200).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    got.extend(a.poll());
    let paths = server.paths();
    assert!((200..=230).contains(&paths.len()), "{}", paths.len());
    assert_eq!(got.len(), paths.len());
    assert!(server.log.peak.load(Ordering::SeqCst) <= 6);
    let place = |i: usize| paths.iter().position(|p| *p == format!("/{i}")).unwrap();
    assert!(place(299) < 20 && place(299) < place(150));
    // Herausgefallenes darf wieder angefragt werden.
    let lost = (0..300).find(|i| !paths.contains(&format!("/{i}"))).unwrap();
    a.request(&server.url(&format!("{lost}")), 40, false);
    collect(&a, 1).await;
}

#[test]
fn platte_bleibt_begrenzt_und_laesst_fremdes_liegen() {
    let dir = Dir::new();
    let disk = Disk::new(&dir.0, 1000);
    std::fs::create_dir_all(dir.0.join("covers")).unwrap();
    let other = dir.0.join("covers").join("fremd.jpg");
    std::fs::write(&other, vec![0; 5000]).unwrap();
    for i in 0..12u64 {
        let url = format!("https://x/{i}");
        disk.write(&url, &[1; 100]);
        // Die Reihenfolge soll nicht von der Auflösung der Dateizeit abhängen.
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + i);
        std::fs::File::options().write(true).open(disk.path(&url)).unwrap().set_modified(at).unwrap();
    }
    let there: Vec<bool> = (0..12).map(|i| disk.read(&format!("https://x/{i}")).is_some()).collect();
    assert!(!there[0] && !there[1] && there[2..].iter().all(|t| *t), "{there:?}");
    assert!(other.exists());
}

/// Messung von Hand: `cargo test --release -p saite-artwork -- --ignored --nocapture`.
/// Mit `SAITE_COVER=<url>` zusätzlich gegen ein echtes Cover.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "Messung"]
async fn dauer() {
    let jpeg = encoded(640, 640, image::ImageFormat::Jpeg);
    let time = |name: &str, f: &dyn Fn()| {
        let start = Instant::now();
        (0..20).for_each(|_| f());
        println!("{name}: {:.2} ms", start.elapsed().as_secs_f64() * 50.0);
    };
    let raw = crate::decode::raw(&jpeg).unwrap();
    time("dekodieren 640", &|| drop(crate::decode::raw(&jpeg)));
    time("verkleinern auf 56", &|| drop(crate::decode::shrink(&raw, 56)));
    time("verkleinern auf 320", &|| drop(crate::decode::shrink(&raw, 320)));
    time("palette", &|| {
        crate::palette(raw.as_raw(), 640, 640);
    });
    if let Ok(url) = std::env::var("SAITE_COVER") {
        let dir = Dir::new();
        let (a, _) = artwork(&dir, SECOND);
        let start = Instant::now();
        a.request(&url, 320, true);
        let d = collect(&a, 1).await.remove(0);
        println!("echt: {:?} in {} ms, {:?}", d.size, start.elapsed().as_millis(), d.palette);
    }
}
