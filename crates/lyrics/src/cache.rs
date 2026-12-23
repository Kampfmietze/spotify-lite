//! Plattencache: eine JSON-Datei je Titel im Unterordner `lyrics`.
use saite_core::{Id, LyricLine, Lyrics};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

/// Ein „nicht gefunden“ gilt sieben Tage.
pub const MISSING_MS: u64 = 7 * 24 * 60 * 60 * 1000;
const VERSION: u8 = 1;

#[derive(Serialize, Deserialize)]
struct Stored {
    v: u8,
    /// Unix-Zeit in Millisekunden
    at: u64,
    body: Body,
}
#[derive(Serialize, Deserialize)]
enum Body {
    Synced(Vec<(u32, Box<str>)>),
    Plain(Box<str>),
    Instrumental,
    Missing,
}

pub fn path(dir: &Path, id: Id) -> PathBuf {
    // Hex statt Base62: Windows unterscheidet bei Dateinamen nicht zwischen groß und klein.
    dir.join("lyrics").join(format!("{:032x}.json", u128::from_be_bytes(id.0)))
}

pub async fn read(dir: &Path, id: Id, now: u64) -> Option<Lyrics> {
    let bytes = tokio::fs::read(path(dir, id)).await.ok()?;
    let stored: Stored = serde_json::from_slice(&bytes).ok().filter(|s: &Stored| s.v == VERSION)?;
    Some(match stored.body {
        Body::Synced(l) => Lyrics::Synced(l.into_iter().map(|(at_ms, text)| LyricLine { at_ms, text }).collect()),
        Body::Plain(t) => Lyrics::Plain(t),
        Body::Instrumental => Lyrics::Instrumental,
        // `abs_diff`, damit eine verstellte Uhr den Eintrag nicht verewigt.
        Body::Missing if now.abs_diff(stored.at) < MISSING_MS => Lyrics::Missing,
        Body::Missing => return None,
    })
}

/// Schlägt das Schreiben fehl, wird beim nächsten Mal eben neu geladen.
pub async fn write(dir: &Path, id: Id, lyrics: &Lyrics, now: u64) {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let body = match lyrics {
        Lyrics::Synced(l) => Body::Synced(l.iter().map(|l| (l.at_ms, l.text.clone())).collect()),
        Lyrics::Plain(t) => Body::Plain(t.clone()),
        Lyrics::Instrumental => Body::Instrumental,
        Lyrics::Missing => Body::Missing,
    };
    let Ok(bytes) = serde_json::to_vec(&Stored { v: VERSION, at: now, body }) else { return };
    let target = path(dir, id);
    let Some(folder) = target.parent() else { return };
    let tmp = target.with_extension(format!("{}.tmp", NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = tokio::fs::create_dir_all(folder).await;
    let ok = tokio::fs::write(&tmp, bytes).await.is_ok() && tokio::fs::rename(&tmp, &target).await.is_ok();
    if !ok {
        let _ = tokio::fs::remove_file(&tmp).await;
    }
}
