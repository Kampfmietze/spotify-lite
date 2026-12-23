//! Liedtexte von LRCLIB: laden, auf der Platte merken, zeitlich zuordnen.
#![cfg_attr(test, allow(clippy::unwrap_used))]
mod cache;
mod lrc;

pub use lrc::{active_line, parse_lrc};

use lite_core::{Fault, Lyrics, Track};
use reqwest::{Client, StatusCode, Url};
use serde::{Deserialize, de::DeserializeOwned};
use std::{path::Path, time::Duration};

const BASE: &str = "https://lrclib.net";
const AGENT: &str = "Spotify-Lite/0.1.0";
const TIMEOUT: Duration = Duration::from_secs(10);
/// Größte Abweichung der Titellänge bei Suchtreffern, in Sekunden.
const TOLERANCE: f64 = 2.0;

/// Liest erst den Plattencache, dann LRCLIB. Jeder Netz- oder Serverfehler ist [`Fault::LyricsOffline`]
/// und wird nicht gemerkt.
pub async fn fetch(client: &Client, cache_dir: &Path, track: &Track) -> Result<Lyrics, Fault> {
    fetch_from(BASE, client, cache_dir, track).await
}

async fn fetch_from(base: &str, client: &Client, cache_dir: &Path, track: &Track) -> Result<Lyrics, Fault> {
    if let Some(hit) = cache::read(cache_dir, track.id, lite_core::now_ms()).await {
        return Ok(hit);
    }
    let lyrics = load(base, client, track).await.map_err(|_| Fault::LyricsOffline)?;
    cache::write(cache_dir, track.id, &lyrics, lite_core::now_ms()).await;
    Ok(lyrics)
}

struct Failed;

async fn load(base: &str, client: &Client, track: &Track) -> Result<Lyrics, Failed> {
    let artist = track.artists.first().map_or("", |a| &*a.name);
    let secs = ((u64::from(track.duration_ms) + 500) / 1000).to_string();
    let names = [("track_name", &*track.name), ("artist_name", artist)];

    let exact = [names[0], names[1], ("album_name", &*track.album.name), ("duration", &secs)];
    let found: Option<Record> = get(client, base, "/api/get", &exact).await?;
    let lyrics = found.map_or(Lyrics::Missing, Record::into_lyrics);
    if lyrics != Lyrics::Missing {
        return Ok(lyrics);
    }
    let hits: Vec<Record> = get(client, base, "/api/search", &names).await?.unwrap_or_default();
    Ok(best(hits, f64::from(track.duration_ms) / 1000.0))
}

/// `None` heißt: LRCLIB kennt den Titel nicht.
async fn get<T: DeserializeOwned>(
    client: &Client,
    base: &str,
    path: &str,
    query: &[(&str, &str)],
) -> Result<Option<T>, Failed> {
    let url = Url::parse_with_params(&format!("{base}{path}"), query).map_err(|_| Failed)?;
    let request = client.get(url).header(reqwest::header::USER_AGENT, AGENT).timeout(TIMEOUT);
    let response = request.send().await.map_err(|_| Failed)?;
    match response.status() {
        StatusCode::NOT_FOUND => Ok(None),
        s if s.is_success() => response.json().await.map(Some).map_err(|_| Failed),
        _ => Err(Failed),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    instrumental: Option<bool>,
    #[serde(default)]
    synced_lyrics: Option<String>,
    #[serde(default)]
    plain_lyrics: Option<String>,
}
impl Record {
    fn into_lyrics(self) -> Lyrics {
        if self.instrumental == Some(true) {
            return Lyrics::Instrumental;
        }
        let lines = self.synced_lyrics.as_deref().map(parse_lrc).unwrap_or_default();
        if lines.iter().any(|l| !l.text.is_empty()) {
            return Lyrics::Synced(lines);
        }
        match self.plain_lyrics.as_deref().map(str::trim) {
            Some(text) if !text.is_empty() => Lyrics::Plain(text.replace("\r\n", "\n").into()),
            _ => Lyrics::Missing,
        }
    }
}

/// Bester Suchtreffer: synchronisiert vor reinem Text vor instrumental, danach die kleinste Abweichung.
fn best(hits: Vec<Record>, secs: f64) -> Lyrics {
    let mut top: Option<(u8, f64, Lyrics)> = None;
    for hit in hits {
        let Some(off) = hit.duration.map(|d| (d - secs).abs()).filter(|off| *off <= TOLERANCE) else { continue };
        let lyrics = hit.into_lyrics();
        let rank = match lyrics {
            Lyrics::Synced(_) => 0,
            Lyrics::Plain(_) => 1,
            Lyrics::Instrumental => 2,
            Lyrics::Missing => continue,
        };
        if top.as_ref().is_none_or(|(r, o, _)| (rank, off) < (*r, *o)) {
            top = Some((rank, off, lyrics));
        }
    }
    top.map_or(Lyrics::Missing, |(_, _, lyrics)| lyrics)
}

#[cfg(test)]
mod tests;
