//! Warteschlange, Downloads und Dekodieren. Der UI-Thread hält nur kurz eine Sperre und wartet nie auf Arbeit.
use crate::{decode, disk::Disk, palette::palette};
use reqwest::Client;
use saite_core::Palette;
use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};
use tokio::{runtime::Handle, sync::Semaphore, task::spawn_blocking};

const WORKERS: usize = 6;
const DECODERS: usize = 2;
const QUEUE_MAX: usize = 200;
const RETRY: Duration = Duration::from_secs(30);
const TIMEOUT: Duration = Duration::from_secs(20);
const DISK_LIMIT: u64 = 200 << 20;
/// Kein Cover ist größer. Schützt vor falschen Adressen.
const DOWNLOAD_MAX: usize = 10 << 20;

/// Ein Cover in Anzeigegröße. `px` ist die angefragte Kantenlänge, `size` die wirkliche Größe.
pub struct Decoded {
    pub url: Arc<str>,
    pub px: u16,
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
    pub palette: Option<Palette>,
}

#[derive(Clone, Copy)]
struct Size {
    px: u16,
    palette: bool,
}
struct Job {
    url: Arc<str>,
    size: Size,
}

#[derive(Default)]
struct State {
    /// Neueste hinten.
    queue: VecDeque<Job>,
    /// Was gerade geladen wird. Eine URL läuft nie doppelt.
    active: HashMap<Arc<str>, Vec<Size>>,
    failed: HashMap<Arc<str>, Instant>,
    done: Vec<Decoded>,
    workers: usize,
}

struct Shared {
    state: Mutex<State>,
    disk: Disk,
    client: Client,
    decoders: Semaphore,
    retry: Duration,
    wake: Arc<dyn Fn() + Send + Sync>,
}

pub struct Artwork {
    shared: Arc<Shared>,
    rt: Handle,
}

impl Artwork {
    pub fn start(rt: &Handle, client: Client, cache_dir: PathBuf, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self::with_limits(rt, client, cache_dir, wake, DISK_LIMIT, RETRY)
    }
    pub(crate) fn with_limits(
        rt: &Handle,
        client: Client,
        cache_dir: PathBuf,
        wake: Arc<dyn Fn() + Send + Sync>,
        disk_limit: u64,
        retry: Duration,
    ) -> Self {
        let shared = Shared {
            state: Mutex::default(),
            disk: Disk::new(&cache_dir, disk_limit),
            client,
            decoders: Semaphore::new(DECODERS),
            retry,
            wake,
        };
        Self { shared: Arc::new(shared), rt: rt.clone() }
    }
    /// Darf je Bild für jedes sichtbare Cover gerufen werden. Wiederholte Anfragen rücken nur nach vorn.
    /// Alles außer `http(s)`, etwa `demo:<nummer>`, wird übergangen.
    pub fn request(&self, url: &str, px: u16, want_palette: bool) {
        if px == 0 || !(url.starts_with("https://") || url.starts_with("http://")) {
            return;
        }
        let mut st = self.shared.lock();
        if st.done.iter().any(|d| &*d.url == url && d.px == px && (d.palette.is_some() || !want_palette)) {
            return;
        }
        if let Some(size) = st.active.get_mut(url).and_then(|a| a.iter_mut().find(|s| s.px == px)) {
            size.palette |= want_palette;
            return;
        }
        if let Some(at) = st.failed.get(url) {
            if at.elapsed() < self.shared.retry {
                return;
            }
            st.failed.remove(url);
        }
        let old = st.queue.iter().position(|j| j.size.px == px && &*j.url == url).and_then(|i| st.queue.remove(i));
        let mut job = old.unwrap_or_else(|| Job { url: url.into(), size: Size { px, palette: false } });
        job.size.palette |= want_palette;
        st.queue.push_back(job);
        if st.queue.len() > QUEUE_MAX {
            st.queue.pop_front();
        }
        if st.workers < WORKERS {
            st.workers += 1;
            self.rt.spawn(work(self.shared.clone()));
        }
    }
    pub fn poll(&self) -> Vec<Decoded> {
        std::mem::take(&mut self.shared.lock().done)
    }
}
impl Drop for Artwork {
    fn drop(&mut self) {
        // Laufende Downloads enden von selbst, neue beginnen nicht mehr.
        self.shared.lock().queue.clear();
    }
}

async fn work(shared: Arc<Shared>) {
    while let Some(url) = shared.next() {
        let images = shared.load(&url).await;
        shared.finish(&url, images);
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Neueste URL, die nicht schon läuft, samt allen gewünschten Größen. Bei `None` endet der Arbeiter;
    /// das Abmelden geschieht unter derselben Sperre, damit keine Anfrage liegen bleibt.
    fn next(&self) -> Option<Arc<str>> {
        let mut st = self.lock();
        let Some(url) = st.queue.iter().rev().find(|j| !st.active.contains_key(&j.url)).map(|j| j.url.clone()) else {
            st.workers -= 1;
            return None;
        };
        let mut sizes = Vec::new();
        st.queue.retain(|j| {
            let other = j.url != url;
            if !other {
                sizes.push(j.size);
            }
            other
        });
        st.active.insert(url.clone(), sizes);
        Some(url)
    }

    fn finish(&self, url: &Arc<str>, images: Option<Vec<Decoded>>) {
        let mut st = self.lock();
        let sizes = st.active.remove(url).unwrap_or_default();
        let Some(images) = images else {
            let retry = self.retry;
            st.failed.retain(|_, at| at.elapsed() < retry);
            st.failed.insert(url.clone(), Instant::now());
            return;
        };
        // Wurde die Palette erst nach dem Dekodieren gewünscht, läuft das Bild noch einmal von der Platte.
        for size in sizes {
            if size.palette && images.iter().any(|d| d.px == size.px && d.palette.is_none()) {
                st.queue.push_back(Job { url: url.clone(), size });
            }
        }
        st.done.extend(images);
        drop(st);
        (self.wake)();
    }

    async fn load(self: &Arc<Self>, url: &Arc<str>) -> Option<Vec<Decoded>> {
        let (me, u) = (self.clone(), url.clone());
        if let Some(bytes) = spawn_blocking(move || me.disk.read(&u)).await.ok()? {
            if let Some(images) = self.decode(url, bytes, false).await {
                return Some(images);
            }
            let (me, u) = (self.clone(), url.clone());
            spawn_blocking(move || me.disk.remove(&u)).await.ok()?;
        }
        let bytes = self.download(url).await?;
        self.decode(url, bytes, true).await
    }

    async fn download(&self, url: &str) -> Option<Vec<u8>> {
        let mut response = self.client.get(url).timeout(TIMEOUT).send().await.ok()?.error_for_status().ok()?;
        let mut bytes = Vec::with_capacity(response.content_length().unwrap_or(0).min(1 << 20) as usize);
        while let Some(chunk) = response.chunk().await.ok()? {
            if bytes.len() + chunk.len() > DOWNLOAD_MAX {
                return None;
            }
            bytes.extend_from_slice(&chunk);
        }
        Some(bytes)
    }

    /// Dekodiert einmal und liefert alle gewünschten Größen. `store` legt das Original danach auf die Platte.
    async fn decode(self: &Arc<Self>, url: &Arc<str>, bytes: Vec<u8>, store: bool) -> Option<Vec<Decoded>> {
        let permit = self.decoders.acquire().await.ok()?;
        let (me, u) = (self.clone(), url.clone());
        let task = spawn_blocking(move || {
            let raw = decode::raw(&bytes)?;
            if store {
                me.disk.write(&u, &bytes);
            }
            drop(bytes);
            let sizes = me.lock().active.get(&u).cloned().unwrap_or_default();
            let colors = sizes
                .iter()
                .any(|s| s.palette)
                .then(|| palette(raw.as_raw(), raw.width() as usize, raw.height() as usize));
            let images = sizes.iter().map(|s| {
                let (size, rgba) = decode::shrink(&raw, s.px);
                Decoded { url: u.clone(), px: s.px, size, rgba, palette: colors.filter(|_| s.palette) }
            });
            Some(images.collect())
        });
        let images = task.await.ok()?;
        drop(permit);
        images
    }
}
