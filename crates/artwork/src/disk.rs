//! Originaldateien auf der Platte, Name = Hash der URL. Alle Aufrufe blockieren.
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU32, Ordering},
    },
    time::SystemTime,
};

const EXT: &str = "cover";
const EXT_TMP: &str = "coverneu";

pub struct Disk {
    dir: PathBuf,
    limit: u64,
    /// Belegte Bytes, `None` vor dem ersten Schreiben.
    used: Mutex<Option<u64>>,
}

struct Entry {
    path: PathBuf,
    bytes: u64,
    at: SystemTime,
}

impl Disk {
    pub fn new(cache_dir: &Path, limit: u64) -> Self {
        Self { dir: cache_dir.join("covers"), limit, used: Mutex::new(None) }
    }
    pub fn path(&self, url: &str) -> PathBuf {
        self.dir.join(format!("{:032x}.{EXT}", fnv(url.as_bytes())))
    }
    pub fn read(&self, url: &str) -> Option<Vec<u8>> {
        fs::read(self.path(url)).ok()
    }
    pub fn remove(&self, url: &str) {
        let _ = fs::remove_file(self.path(url));
    }
    /// Fehler sind egal: Dann wird das Cover beim nächsten Mal neu geladen.
    pub fn write(&self, url: &str, bytes: &[u8]) {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let target = self.path(url);
        let tmp = target.with_extension(format!("{}.{EXT_TMP}", NEXT.fetch_add(1, Ordering::Relaxed)));
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        let before = used.unwrap_or_else(|| {
            let _ = fs::create_dir_all(&self.dir);
            self.clean_tmp();
            self.entries().iter().map(|e| e.bytes).sum()
        });
        if fs::write(&tmp, bytes).is_err() || fs::rename(&tmp, &target).is_err() {
            let _ = fs::remove_file(&tmp);
            *used = Some(before);
            return;
        }
        let now = before + bytes.len() as u64;
        *used = Some(if now > self.limit { self.prune() } else { now });
    }
    /// Löscht die ältesten Dateien bis 90 % der Grenze, damit nicht jedes Schreiben wieder aufräumt.
    fn prune(&self) -> u64 {
        let mut all = self.entries();
        all.sort_by_key(|e| e.at);
        let mut used: u64 = all.iter().map(|e| e.bytes).sum();
        for e in all {
            if used <= self.limit / 10 * 9 {
                break;
            }
            if fs::remove_file(&e.path).is_ok() {
                used -= e.bytes;
            }
        }
        used
    }
    /// Nur eigene Dateien, erkennbar an Name und Endung.
    fn entries(&self) -> Vec<Entry> {
        let own = |path: &Path| {
            let hex = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
            path.extension().is_some_and(|e| e == EXT) && hex.len() == 32 && hex.bytes().all(|b| b.is_ascii_hexdigit())
        };
        let Ok(dir) = fs::read_dir(&self.dir) else { return Vec::new() };
        dir.flatten()
            .filter(|e| own(&e.path()))
            .filter_map(|e| {
                let meta = e.metadata().ok().filter(fs::Metadata::is_file)?;
                Some(Entry { path: e.path(), bytes: meta.len(), at: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH) })
            })
            .collect()
    }
    /// Reste eines Absturzes mitten im Schreiben.
    fn clean_tmp(&self) {
        let Ok(dir) = fs::read_dir(&self.dir) else { return };
        for path in dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == EXT_TMP)) {
            let _ = fs::remove_file(path);
        }
    }
}

/// FNV-1a mit 128 Bit. Der Hasher der Standardbibliothek ist zwischen Rust-Versionen nicht stabil.
fn fnv(bytes: &[u8]) -> u128 {
    bytes.iter().fold(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d, |h, b| {
        (h ^ u128::from(*b)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b)
    })
}
