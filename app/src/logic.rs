//! Zustand ändern: Aktionen aus der Oberfläche und Ereignisse aus dem Hintergrund. Kein Zeichnen hier.
use crate::{backend::Backend, demo, install};
use egui::ViewportCommand;
use lite_core::*;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::{Duration, Instant},
};

/// So viele Seiten bleiben im Speicher.
const PAGES_KEPT: usize = 6;
/// Mehr Titel auf einmal nimmt Spotify beim Abspielen nicht an.
const LIKED_MAX: usize = 500;
/// So viele zuletzt gesuchte Titel bleiben stehen.
const SEARCHED_MAX: usize = 20;

pub struct Logic {
    pub store: Store,
    pub backend: Option<Backend>,
    ctx: egui::Context,
    history: Vec<Route>,
    at: usize,
    /// Stand vor der letzten Änderung, falls Spotify sie ablehnt.
    before: Option<Playback>,
    muted_from: Option<u8>,
    search_due: Option<Instant>,
    save_due: Option<Instant>,
    volume_due: Option<Instant>,
    /// Bis wohin eine Seite schon angefordert ist.
    asked: HashMap<Context, u32>,
    /// Hier ist gerade eine weitere Seite unterwegs.
    paging: HashSet<Context>,
    /// Kontext, den Soloist nicht kennt, weil wir lose Titel daraus spielen (Lieblingssongs).
    loose: Option<Context>,
    /// Lieblingssongs ab diesem Titel spielen, sobald genug Seiten da sind.
    liked_start: Option<Option<Uri>>,
    /// Nach einem Fehler hier nicht vor diesem Zeitpunkt weiterladen.
    blocked: HashMap<Context, Instant>,
    /// Beim Verlassen verwerfen, weil sich der Inhalt geändert hat.
    dirty: HashSet<Context>,
    /// Titel für die Playlist, die gerade angelegt wird.
    new_tracks: Vec<Uri>,
    searching_more: bool,
    /// Eigene Lautstärkeänderung: Soloists verspätetes Echo so lange überhören.
    volume_mine: Option<Instant>,
    /// Bis dahin muss die Anmeldung geantwortet haben.
    sign_in_due: Option<Instant>,
    /// Nach „Spotify bremst“ oder ohne Netz von selbst neu versuchen.
    retry_due: Option<Instant>,
    order: Vec<Context>,
    /// Neue Titel mit asiatischer Schrift oder Emojis gesehen?
    pub wants_wide_fonts: bool,
    pub colors_by_hand: bool,
}

/// Startet einen einzelnen Titel mit Empfehlungen danach. Die gibt es nur, wenn Soloist ihn selbst startet: Eine Liste
/// über die Web API endet nach ihrem letzten Titel, auch wenn sie nur einen hat.
fn song_start(p: &Playback, u: Uri) -> Vec<EngineCmd> {
    let mut v = Vec::new();
    if p.repeat == Repeat::Context {
        // Der Kontext ist hier der eine Titel, er liefe sonst endlos.
        v.push(EngineCmd::Repeat(Repeat::Off));
    }
    if !p.here {
        v.push(EngineCmd::Activate);
    }
    v.push(EngineCmd::Play(Some(u)));
    v
}
/// Setzt fort. Nach längerer Pause ist Soloist oft nicht mehr das aktive Gerät; „Play“ allein liefe dann ins Leere.
fn resume(p: &Playback) -> Vec<EngineCmd> {
    if p.here { vec![EngineCmd::Play(None)] } else { vec![EngineCmd::Activate, EngineCmd::Play(None)] }
}
impl Logic {
    pub fn new(ctx: egui::Context, store: Store, backend: Option<Backend>) -> Self {
        let mut l = Self {
            store,
            backend,
            ctx,
            history: vec![Route::Home],
            at: 0,
            before: None,
            muted_from: None,
            search_due: None,
            save_due: None,
            volume_due: None,
            asked: HashMap::new(),
            paging: HashSet::new(),
            loose: None,
            liked_start: None,
            blocked: HashMap::new(),
            dirty: HashSet::new(),
            new_tracks: Vec::new(),
            searching_more: false,
            volume_mine: None,
            sign_in_due: None,
            retry_due: None,
            order: Vec::new(),
            wants_wide_fonts: false,
            colors_by_hand: false,
        };
        if l.store.demo {
            l.api(ApiCmd::Library);
            l.api(ApiCmd::Home);
            l.api(ApiCmd::Searched);
        } else {
            l.begin();
        }
        l
    }
    /// Was fehlt noch, bevor es losgehen kann?
    fn begin(&mut self) {
        let has_id = self.store.settings.client_id.is_some();
        if !has_id {
            self.store.setup = Some(SetupStep::Account);
        } else if !self.store.settings.setup_done {
            // Anmeldung läuft still über das gespeicherte Token, danach entscheidet `signed_in`.
            self.store.setup = Some(SetupStep::Account);
        } else {
            self.start_engine();
        }
        self.store.home = Load::Loading;
        self.store.library = Load::Loading;
        if has_id {
            self.sign_in_due = Some(Instant::now() + Duration::from_secs(12));
        }
    }
    fn start_engine(&mut self) {
        let v = self.store.settings.volume;
        if let Some(b) = &mut self.backend
            && let Err(f) = b.start_engine(v)
        {
            self.store.fault = Some(f);
        }
    }

    pub fn api(&mut self, c: ApiCmd) {
        if let Some(b) = &self.backend {
            b.api(c);
        } else {
            for e in demo::answer(&c) {
                self.api_event(e);
            }
        }
    }
    fn engine(&mut self, c: EngineCmd) {
        if let Some(b) = &self.backend
            && !b.engine(c)
        {
            self.store.fault.get_or_insert(Fault::SoloistMissing);
        }
    }
    pub fn notice(&mut self, text: impl Into<String>, action: Option<(String, Action)>) {
        let text = text.into();
        self.store.notices.retain(|n| n.text != text);
        self.store.notices.push(Notice { text, until_ms: Some(now_ms() + 5000), action });
        if self.store.notices.len() > 3 {
            self.store.notices.remove(0);
        }
    }

    /// Verzögertes erledigen. Liefert, in wie vielen Sekunden das nächste Mal nachgesehen werden muss.
    pub fn tick(&mut self) -> Option<f32> {
        let now = Instant::now();
        let due = |t: &mut Option<Instant>| t.is_some_and(|d| d <= now) && t.take().is_some();
        if due(&mut self.search_due) {
            self.api(ApiCmd::Search { query: self.store.search_query.trim().into(), offset: 0 });
        }
        if due(&mut self.volume_due) {
            self.engine(EngineCmd::Volume(self.store.playback.volume));
        }
        if due(&mut self.retry_due) {
            self.reload();
        }
        if due(&mut self.sign_in_due) && self.store.me.is_none() && self.store.setup.is_none() {
            // Ohne Netz und ohne gemerktes Konto meldet sich die Anmeldung erst, wenn Spotify antwortet.
            self.store.fault.get_or_insert(Fault::Offline);
            self.retry_after(&Fault::Offline);
            self.store.home = Load::Failed(Fault::Offline);
            self.store.library = Load::Failed(Fault::Offline);
        }
        if due(&mut self.save_due) && !self.store.demo {
            let _ = self.store.settings.save();
        }
        let ms = now_ms();
        self.store.notices.retain(|n| n.until_ms.is_none_or(|u| u > ms));
        let mut next = [self.search_due, self.volume_due, self.save_due, self.retry_due, self.sign_in_due]
            .iter()
            .flatten()
            .map(|d| d.saturating_duration_since(now).as_secs_f32())
            .fold(f32::MAX, f32::min);
        for n in &self.store.notices {
            next = next.min(n.until_ms.map_or(f32::MAX, |u| u.saturating_sub(ms) as f32 / 1000.0));
        }
        (next < f32::MAX).then_some(next.max(0.02))
    }
    fn save_soon(&mut self) {
        self.save_due = Some(Instant::now() + Duration::from_millis(400));
    }
    /// Beim Beenden, damit nichts Aufgeschobenes verloren geht.
    pub fn flush(&mut self) {
        if !self.store.demo && self.save_due.take().is_some() {
            let _ = self.store.settings.save();
        }
    }

    fn go(&mut self, r: Route) {
        self.store.lyrics_big = false;
        self.store.went_back = false;
        if self.history[self.at] != r {
            self.history.truncate(self.at + 1);
            self.history.push(r);
            if self.history.len() > 50 {
                self.history.remove(0);
            }
            self.at = self.history.len() - 1;
        }
        self.arrive();
    }
    fn clear_search(&mut self) {
        self.store.search_query.clear();
        self.store.search = Load::Idle;
        self.search_due = None;
    }
    fn arrive(&mut self) {
        let r = self.history[self.at].clone();
        // Geänderte Listen beim nächsten Besuch frisch holen
        let gone: Vec<Context> = self.dirty.iter().copied().filter(|c| r != Route::Tracks(*c)).collect();
        for c in gone {
            self.dirty.remove(&c);
            self.store.pages.remove(&c);
            self.asked.remove(&c);
        }
        self.store.can_back = self.at > 0;
        self.store.can_forward = self.at + 1 < self.history.len();
        self.store.route = r.clone();
        match r {
            Route::Tracks(c) => {
                self.order.retain(|x| *x != c);
                self.order.push(c);
                while self.order.len() > PAGES_KEPT {
                    let old = self.order.remove(0);
                    self.store.pages.remove(&old);
                    self.asked.remove(&old);
                }
                if !matches!(self.store.pages.get(&c), Some(Load::Ready(_) | Load::Loading)) {
                    self.load_page(c);
                }
            }
            Route::Artist(id) if !matches!(self.store.artists.get(&id), Some(Load::Ready(_))) => {
                if self.store.artists.len() > 12 {
                    self.store.artists.clear();
                }
                self.store.artists.insert(id, Load::Loading);
                self.api(ApiCmd::Artist(id));
            }
            _ => {}
        }
    }
    /// Sammelt Seiten, bis `LIKED_MAX` Titel ab der gewählten Zeile da sind, und startet dann.
    fn play_liked(&mut self) {
        let c = Context::Liked;
        let Some(from) = self.liked_start else { return };
        let Some(p) = self.store.pages.get(&c).and_then(Load::ready) else {
            self.liked_start = None;
            return;
        };
        let start = from.and_then(|u| p.tracks.iter().position(|t| t.id == u.id)).unwrap_or(0);
        let list: Vec<Uri> = p.tracks[start..].iter().filter(|t| t.playable).take(LIKED_MAX).map(|t| t.uri()).collect();
        let next = self.asked.get(&c).and_then(|last| lite_api::next_offset(c, *last, p.total));
        let blocked = self.blocked.get(&c).is_some_and(|t| *t > Instant::now());
        if list.len() < LIKED_MAX && next.is_some() && !blocked {
            return self.act(Action::LoadMore(c));
        }
        self.liked_start = None;
        if let Some(first) = list.first().and_then(|u| self.known_track(*u)) {
            if !self.store.is_current(first.id) {
                self.show_track(first, Some(c));
            }
            self.loose = Some(c);
            self.api(ApiCmd::PlayTracks { tracks: list, device: text::APP.into() });
        } else {
            self.notice(text::t().empty_liked, None);
        }
    }
    fn load_page(&mut self, c: Context) {
        self.paging.remove(&c);
        self.blocked.remove(&c);
        self.store.pages.insert(c, Load::Loading);
        self.asked.insert(c, 0);
        self.api(ApiCmd::Tracks { of: c, offset: 0 });
    }

    /// Wiedergabe sofort ändern, die alte Fassung für eine Absage merken.
    fn change(&mut self, f: impl FnOnce(&mut Playback)) {
        self.before = Some(self.store.playback.clone());
        f(&mut self.store.playback);
    }
    fn set_anchor(&mut self, pos: u64, playing: bool) {
        self.store.playback.anchor =
            Anchor { position_ms: pos, timestamp_ms: now_ms(), speed: f32::from(u8::from(playing)) };
    }
    fn set_playing(&mut self, on: bool) {
        let pos = self.store.playback.position_ms(now_ms());
        let cmds = if on { resume(&self.store.playback) } else { vec![EngineCmd::Pause] };
        self.change(|p| p.status = if on { PlayStatus::Playing } else { PlayStatus::Paused });
        self.set_anchor(pos, on);
        for c in cmds {
            self.engine(c);
        }
        self.playback_changed(false);
    }
    /// Titel sofort zeigen, statt auf Spotify zu warten.
    fn show_track(&mut self, t: Arc<Track>, ctx: Option<Context>) {
        self.change(|p| {
            p.track = Some(t);
            p.context = ctx;
            p.status = if p.status == PlayStatus::Idle { PlayStatus::Buffering } else { PlayStatus::Playing };
            p.here = true;
        });
        let demo = self.store.demo;
        self.set_anchor(0, demo);
        if demo {
            self.store.playback.status = PlayStatus::Playing;
        }
        self.playback_changed(true);
    }
    fn playback_changed(&mut self, new_track: bool) {
        if new_track {
            self.store.lyrics = Load::Idle;
            if let Some(t) = self.store.playback.track.clone() {
                self.look(&t);
                if let Some(b) = &self.backend {
                    self.store.lyrics = Load::Loading;
                    if t.playable {
                        b.lyrics(t.clone());
                        b.api(ApiCmd::CheckSaved(vec![t.uri()]));
                    } else {
                        self.store.lyrics = Load::Ready(Lyrics::Missing);
                    }
                } else {
                    self.store.lyrics = Load::Ready(demo::lyrics(&t));
                }
            }
        }
        let playing = self.store.playback.playing() && self.store.playback.here;
        if let Some(b) = &mut self.backend {
            if let Some(m) = &b.meter {
                m.set_active(playing);
            }
            b.show_media(&self.store.playback, new_track);
        }
    }
    fn look(&mut self, t: &Track) {
        self.wants_wide_fonts = self.wants_wide_fonts
            || crate::fonts::needs_wide(&t.name)
            || t.artists.iter().any(|a| crate::fonts::needs_wide(&a.name))
            || crate::fonts::needs_wide(&t.album.name);
    }
    fn look_items(&mut self, i: &[Item]) {
        self.wants_wide_fonts = self.wants_wide_fonts
            || i.iter().any(|i| crate::fonts::needs_wide(&i.name) || crate::fonts::needs_wide(&i.sub));
    }

    fn known_track(&self, u: Uri) -> Option<Arc<Track>> {
        let s = &self.store;
        let pages = s.pages.values().filter_map(Load::ready).flat_map(|p| &p.tracks);
        let home = s.home.ready().into_iter().flat_map(|h| h.recent.iter().chain(&h.top_tracks));
        let found = s.search.ready().into_iter().flat_map(|r| &r.tracks);
        pages.chain(home).chain(found).chain(&s.searched).chain(&s.queue).find(|t| t.id == u.id).cloned()
    }
    /// Merkt sich Titel, die aus Suchtreffern stammen. Aus „Zuletzt gesucht“ selbst gespielt ändert sich nichts,
    /// sonst spränge die Zeile unter der Maus weg.
    fn remember_searched(&mut self, uris: &[Uri]) {
        let Some(r) = self.store.search.ready().filter(|_| self.store.route == Route::Search) else { return };
        let mut new: Vec<_> = uris.iter().filter_map(|u| r.tracks.iter().find(|t| t.id == u.id).cloned()).collect();
        if new.is_empty() {
            return;
        }
        let old = std::mem::take(&mut self.store.searched);
        for t in old {
            if new.iter().all(|n| n.id != t.id) {
                new.push(t);
            }
        }
        new.truncate(SEARCHED_MAX);
        self.store.searched.clone_from(&new);
        self.api(ApiCmd::KeepSearched(new));
    }
    /// In der Demo gibt es keinen Player, also spielt der nächste Titel der Seite.
    fn demo_step(&mut self, by: isize) {
        let p = &self.store.playback;
        let list: Vec<Arc<Track>> = match p.context.and_then(|c| self.store.pages.get(&c)).and_then(Load::ready) {
            Some(page) => page.tracks.clone(),
            None => (0..24).map(demo::track).collect(),
        };
        let i = p.track.as_ref().and_then(|t| list.iter().position(|x| x.id == t.id)).unwrap_or(0) as isize;
        let n = (i + by).rem_euclid(list.len().max(1) as isize) as usize;
        let ctx = p.context;
        if let Some(t) = list.get(n).cloned() {
            self.show_track(t, ctx);
        }
    }

    pub fn act(&mut self, a: Action) {
        let demo = self.store.demo;
        match a {
            Action::Go(r) => self.go(r),
            Action::Back => {
                if self.store.lyrics_big {
                    self.store.lyrics_big = false;
                } else if self.at > 0 {
                    self.at -= 1;
                    self.store.went_back = true;
                    self.arrive();
                }
            }
            Action::Forward => {
                if self.at + 1 < self.history.len() {
                    self.at += 1;
                    self.store.went_back = false;
                    self.arrive();
                }
            }
            Action::FocusSearch => {
                if self.store.route != Route::Search {
                    // Frisch beginnen, dann stehen die zuletzt gesuchten Titel da.
                    self.clear_search();
                    self.go(Route::Search);
                } else if self.store.lyrics_big {
                    self.go(Route::Search);
                }
            }
            Action::SearchText(q) => {
                if self.store.route != Route::Search {
                    self.go(Route::Search);
                }
                self.wants_wide_fonts = self.wants_wide_fonts || crate::fonts::needs_wide(&q);
                if q.trim().is_empty() {
                    self.clear_search();
                    self.store.search_query = q;
                    return;
                }
                self.store.search_query = q;
                if self.store.search.ready().is_none() {
                    self.store.search = Load::Loading;
                }
                self.search_due = Some(Instant::now() + Duration::from_millis(280));
            }
            Action::SearchMore if self.searching_more => {}
            Action::SearchMore => {
                self.searching_more = true;
                let offset = self.store.search.ready().map_or(0, |r| {
                    r.tracks.len().max(r.albums.len()).max(r.artists.len()).max(r.playlists.len()).div_ceil(10) * 10
                });
                self.api(ApiCmd::Search { query: self.store.search_query.trim().into(), offset: offset as u32 });
            }
            Action::LoadMore(c) => {
                if let Some(Load::Ready(p)) = self.store.pages.get(&c) {
                    // Erst weiter, wenn die vorige Seite angekommen ist.
                    let busy = self.paging.contains(&c) || self.blocked.get(&c).is_some_and(|t| *t > Instant::now());
                    let Some(last) = self.asked.get(&c).copied().filter(|_| !busy) else { return };
                    if let Some(next) = lite_api::next_offset(c, last, p.total) {
                        self.paging.insert(c);
                        self.api(ApiCmd::Tracks { of: c, offset: next });
                    }
                }
            }
            Action::Retry => self.retry(),
            Action::PlayContext(c, t) => {
                let page = self.store.pages.get(&c).and_then(Load::ready);
                let first = t
                    .and_then(|u| self.known_track(u))
                    .or_else(|| page.and_then(|p| p.tracks.iter().find(|t| t.playable).cloned()));
                match first {
                    Some(f) => self.show_track(f, Some(c)),
                    None if demo => {
                        self.api(ApiCmd::Tracks { of: c, offset: 0 });
                        if let Some(f) =
                            self.store.pages.get(&c).and_then(Load::ready).and_then(|p| p.tracks.first().cloned())
                        {
                            self.show_track(f, Some(c));
                        }
                    }
                    None => {}
                }
                self.loose = None;
                self.liked_start = None;
                if c == Context::Liked && !demo {
                    // Soloist kann den Kontext der Lieblingssongs nicht laden, deshalb eine Titelliste.
                    self.liked_start = Some(t);
                    if self.store.pages.get(&c).and_then(Load::ready).is_some() {
                        self.play_liked();
                    } else {
                        self.order.push(c);
                        self.load_page(c);
                    }
                } else {
                    self.api(ApiCmd::PlayContext { of: c, track: t, device: text::APP.into() });
                }
            }
            Action::PlaySong(u) => {
                self.loose = None;
                self.liked_start = None;
                self.remember_searched(&[u]);
                let cmds = song_start(&self.store.playback, u);
                if self.store.playback.repeat == Repeat::Context {
                    self.store.playback.repeat = Repeat::Off;
                }
                if let Some(t) = self.known_track(u) {
                    self.show_track(t, None);
                }
                for c in cmds {
                    self.engine(c);
                }
            }
            Action::PlayTracks(v) => {
                self.loose = None;
                // Nur der erste: Dahinter kann der Rest der Warteschlange stehen, den niemand gesucht hat.
                self.remember_searched(&v[..v.len().min(1)]);
                if let Some(t) = v.first().and_then(|u| self.known_track(*u)) {
                    self.show_track(t, None);
                }
                self.api(ApiCmd::PlayTracks { tracks: v, device: text::APP.into() });
            }
            Action::TogglePlay if self.store.playback.track.is_some() => {
                let on = !self.store.playback.on();
                self.set_playing(on);
            }
            Action::TogglePlay => {}
            Action::Next if demo => self.demo_step(1),
            Action::Prev if demo => self.demo_step(-1),
            Action::Next => self.engine(EngineCmd::Next),
            Action::Prev => {
                // Wie überall: Nach drei Sekunden springt „zurück“ an den Anfang.
                if self.store.playback.position_ms(now_ms()) > 3000 {
                    self.act(Action::Seek(0));
                } else {
                    self.engine(EngineCmd::Prev);
                }
            }
            Action::Seek(ms) => {
                let playing = self.store.playback.playing();
                self.change(|_| {});
                self.set_anchor(ms, playing);
                self.engine(EngineCmd::Seek(ms));
                self.playback_changed(false);
            }
            Action::Scrubbing(on) => {
                let playing = self.store.playback.playing();
                if let Some(m) = self.backend.as_ref().and_then(|b| b.meter.as_ref()) {
                    m.set_active(!on && playing);
                }
            }
            Action::Volume(v) => {
                let v = v.min(100);
                self.store.playback.volume = v;
                if v > 0 {
                    self.store.settings.volume = v;
                    self.muted_from = None;
                }
                if let Some(m) = self.backend.as_ref().and_then(|b| b.meter.as_ref()) {
                    m.set_volume(v);
                }
                self.volume_mine = Some(Instant::now() + Duration::from_millis(700));
                // Beim Ziehen höchstens alle 60 ms ein Befehl
                self.volume_due.get_or_insert(Instant::now() + Duration::from_millis(60));
                self.save_soon();
            }
            Action::ToggleMute => {
                if self.store.playback.volume > 0 {
                    let v = self.store.playback.volume;
                    self.act(Action::Volume(0));
                    self.muted_from = Some(v);
                } else {
                    let v = self.muted_from.take().unwrap_or(self.store.settings.volume).max(5);
                    self.act(Action::Volume(v));
                }
            }
            Action::ToggleShuffle => {
                let on = !self.store.playback.shuffle;
                self.change(|p| p.shuffle = on);
                self.engine(EngineCmd::Shuffle(on));
            }
            Action::CycleRepeat => {
                let r = match self.store.playback.repeat {
                    Repeat::Off => Repeat::Context,
                    Repeat::Context => Repeat::Track,
                    Repeat::Track => Repeat::Off,
                };
                self.change(|p| p.repeat = r);
                self.engine(EngineCmd::Repeat(r));
            }
            Action::Enqueue(v) => {
                self.remember_searched(&v);
                for u in v {
                    if let Some(t) = self.known_track(u).filter(|_| demo) {
                        // Wie bei Spotify: vor den Empfehlungen
                        let at = self.store.queue_own.min(self.store.queue.len());
                        self.store.queue.insert(at, t);
                        self.store.queue_own = at + 1;
                    }
                    self.engine(EngineCmd::Enqueue(u));
                }
                self.engine(EngineCmd::RefreshQueue);
                self.notice(text::t().added_to_queue, None);
            }
            Action::SetSaved(uris, on) => {
                for u in &uris {
                    if on {
                        self.store.saved.insert(*u)
                    } else {
                        self.store.saved.remove(u)
                    };
                }
                self.drop_liked(&uris);
                self.update_library(&uris, on);
                self.api(ApiCmd::SetSaved { uris, saved: on });
            }
            Action::CreatePlaylist(n, t) => {
                self.new_tracks = t;
                self.api(ApiCmd::CreatePlaylist { name: n.into() });
            }
            Action::RenamePlaylist(id, n) => {
                let uri = Uri::new(Kind::Playlist, id);
                if let Load::Ready(l) = &mut self.store.library
                    && let Some(p) = l.playlists.iter_mut().find(|p| p.uri == uri)
                {
                    p.name = n.as_str().into();
                }
                if let Some(Load::Ready(p)) = self.store.pages.get_mut(&Context::Uri(uri)) {
                    p.name = n.as_str().into();
                }
                self.api(ApiCmd::RenamePlaylist { id, name: n.into() });
            }
            Action::DeletePlaylist(id) => {
                let uri = Uri::new(Kind::Playlist, id);
                if let Load::Ready(l) = &mut self.store.library {
                    l.playlists.retain(|p| p.uri != uri);
                }
                if self.store.route == Route::Tracks(Context::Uri(uri)) {
                    self.go(Route::Home);
                }
                self.api(ApiCmd::Unfollow(uri));
            }
            Action::AddToPlaylist(id, tracks) => {
                // Ist die Playlist ganz geladen, stehen die Titel sofort am Ende.
                let c = Context::Uri(Uri::new(Kind::Playlist, id));
                let new: Vec<_> = tracks.iter().filter_map(|u| self.known_track(*u)).collect();
                if self.all_loaded(c)
                    && let Some(Load::Ready(p)) = self.store.pages.get_mut(&c)
                {
                    p.total += new.len() as u32;
                    p.tracks.extend(new);
                }
                self.api(ApiCmd::AddToPlaylist { id, tracks });
                self.notice(text::t().added_to_playlist, None);
            }
            Action::RemoveFromPlaylist(id, tracks) => {
                if let Some(Load::Ready(p)) = self.store.pages.get_mut(&Context::Uri(Uri::new(Kind::Playlist, id))) {
                    let n = p.tracks.len();
                    p.tracks.retain(|t| !tracks.contains(&t.uri()));
                    p.total = p.total.saturating_sub((n - p.tracks.len()) as u32);
                }
                self.api(ApiCmd::RemoveFromPlaylist { id, tracks });
            }
            Action::ShowSide(s) => {
                let shown = self.store.side == s && (self.store.side_open || s != Side::Now) && !self.store.lyrics_big;
                if shown && !matches!((s, &self.store.devices), (Side::Devices, Load::Failed(_))) {
                    self.act(Action::CloseSide);
                    return;
                }
                self.store.lyrics_big = false;
                self.store.side = s;
                self.store.side_open = true;
                match s {
                    Side::Queue => self.engine(EngineCmd::RefreshQueue),
                    Side::Devices => {
                        self.store.devices = Load::Loading;
                        self.api(ApiCmd::Devices);
                    }
                    Side::Now => {}
                }
            }
            Action::CloseSide => {
                self.store.side = Side::Now;
                self.store.side_open = false;
            }
            Action::ToggleLyrics => self.store.lyrics_big = !self.store.lyrics_big,
            Action::ToggleColorPanel => self.store.color_panel = !self.store.color_panel,
            Action::SetColors(c) => {
                self.store.settings.colors = c;
                self.colors_by_hand = true;
                self.save_soon();
            }
            Action::SetSeeThrough(l) => {
                self.store.settings.see_through = l;
                self.save_soon();
            }
            Action::SetCalm(c) => {
                self.store.settings.calm = c;
                self.save_soon();
            }
            Action::Pin(u, on) => {
                self.store.settings.shelf.pin(u, on);
                self.save_soon();
            }
            Action::SortLibrary(s) => {
                self.store.settings.shelf.sort = s;
                self.save_soon();
            }
            Action::MoveInLibrary(u, before) => {
                if let Load::Ready(l) = &self.store.library {
                    self.store.settings.shelf.place(l, u, before);
                    self.save_soon();
                }
            }
            Action::SetLanguage(l) => {
                self.store.settings.language = l;
                text::set(l.unwrap_or_else(crate::win::language));
                self.save_soon();
            }
            Action::RefreshDevices => {
                self.store.devices = Load::Loading;
                self.api(ApiCmd::Devices);
            }
            Action::SelectDevice(d) => {
                if let Load::Ready(l) = &mut self.store.devices {
                    for x in l.iter_mut() {
                        x.active = x.id == d;
                    }
                }
                let play = self.store.playback.playing();
                self.api(ApiCmd::Transfer { device: d, play });
            }
            Action::CopyLink(u) => {
                self.ctx.copy_text(u.web_url());
                self.notice(text::t().link_copied, None);
            }
            Action::OpenInSpotify(u) => self.open(&u.web_url()),
            Action::OpenUrl(u) => self.open(&u),
            Action::DismissNotice(i) => {
                if i < self.store.notices.len() {
                    self.store.notices.remove(i);
                }
            }
            Action::Escape => {
                if self.store.color_panel {
                    self.store.color_panel = false;
                } else if self.store.lyrics_big {
                    self.store.lyrics_big = false;
                } else if self.store.side_open || self.store.side != Side::Now {
                    self.act(Action::CloseSide);
                }
            }
            Action::SetupClientId(id) => {
                self.store.settings.client_id = Some(id.clone());
                self.store.setup_busy = true;
                self.store.setup_fault = None;
                self.save_soon();
                self.api(ApiCmd::SignIn { client_id: id.into() });
            }
            Action::SetupInstall => {
                self.store.soloist_days_left = None;
                if self.store.setup.is_none() {
                    self.store.setup = Some(SetupStep::Soloist { progress: None, installed: false });
                }
                if let Some(SetupStep::Soloist { progress, .. }) = &mut self.store.setup {
                    *progress = Some(0.0);
                }
                self.store.fault = None;
                self.store.setup_fault = None;
                self.store.setup_busy = true;
                if let Some(b) = &mut self.backend {
                    b.install();
                }
            }
            Action::SetupKey(k) => {
                self.store.setup_busy = true;
                self.store.setup_fault = None;
                if let Some(b) = &mut self.backend {
                    b.save_key(k);
                }
            }
            Action::SetupPair => self.pair(),
            Action::SetupChangeKey => {
                if let Some(b) = &mut self.backend {
                    b.stop_engine();
                }
                self.store.setup_busy = false;
                self.store.setup_fault = None;
                self.store.setup = Some(SetupStep::Soloist { progress: None, installed: true });
            }
            Action::SetupCancel => {
                self.store.setup = None;
                self.store.setup_busy = false;
                self.store.setup_fault = None;
                if self.backend.as_ref().is_some_and(|b| !b.engine_wanted()) {
                    self.start_engine();
                }
            }
            Action::Restart => self.store.restart = true,
            Action::HideUpdate => self.store.update = None,
            Action::HideExpiry => self.store.soloist_days_left = None,
            Action::SetupDone => {
                self.store.setup = None;
                self.store.settings.setup_done = true;
                self.save_soon();
            }
            Action::SignOut => {
                if let Some(b) = &mut self.backend {
                    b.stop_engine();
                }
                self.api(ApiCmd::SignOut);
            }
            Action::Minimize => self.ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            Action::ToggleMaximize => self.ctx.send_viewport_cmd(ViewportCommand::Maximized(!self.store.maximized)),
            Action::CloseWindow => self.ctx.send_viewport_cmd(ViewportCommand::Close),
            Action::DragWindow => self.ctx.send_viewport_cmd(ViewportCommand::StartDrag),
        }
    }
    fn open(&self, url: &str) {
        self.ctx.open_url(egui::OpenUrl::new_tab(url));
    }
    /// Die Lieblingssongs stimmen jetzt nicht mehr: beim Verlassen verwerfen, beim nächsten Besuch neu laden.
    fn drop_liked(&mut self, uris: &[Uri]) {
        if self.store.demo || !uris.iter().any(|u| u.kind == Kind::Track) {
            return;
        }
        if self.store.route == Route::Tracks(Context::Liked) {
            self.dirty.insert(Context::Liked);
        } else {
            self.store.pages.remove(&Context::Liked);
        }
    }
    /// Gespeicherte Alben, Künstler und Playlists sofort in der Bibliothek zeigen oder entfernen.
    fn update_library(&mut self, uris: &[Uri], on: bool) {
        for u in uris.iter().filter(|u| u.kind != Kind::Track) {
            let item = if on { self.known_item(*u) } else { None };
            let Load::Ready(l) = &mut self.store.library else { return };
            let list = match u.kind {
                Kind::Album => &mut l.albums,
                Kind::Artist => &mut l.artists,
                _ => &mut l.playlists,
            };
            list.retain(|i| i.uri != *u);
            if let Some(i) = item {
                list.insert(0, i);
            }
        }
    }
    fn known_item(&self, u: Uri) -> Option<Item> {
        let s = &self.store;
        let new = |name: &str, sub: &str, covers: &Covers, editable| Item {
            uri: u,
            name: name.into(),
            sub: sub.into(),
            covers: covers.clone(),
            editable,
            snapshot: None,
        };
        if let Some(p) = s.pages.get(&Context::Uri(u)).and_then(Load::ready) {
            return Some(new(&p.name, &p.by, &p.covers, p.editable));
        }
        if let Some(a) = s.artists.get(&u.id).and_then(Load::ready).filter(|_| u.kind == Kind::Artist) {
            return Some(new(&a.name, "", &a.covers, false));
        }
        let found = s.search.ready().into_iter().flat_map(|r| r.albums.iter().chain(&r.artists).chain(&r.playlists));
        let home = s.home.ready().into_iter().flat_map(|h| &h.top_artists);
        let albums = s.artists.values().filter_map(Load::ready).flat_map(|a| &a.albums);
        found.chain(home).chain(albums).find(|i| i.uri == u).cloned()
    }
    fn all_loaded(&self, c: Context) -> bool {
        self.store
            .pages
            .get(&c)
            .and_then(Load::ready)
            .is_some_and(|p| self.asked.get(&c).is_none_or(|last| lite_api::next_offset(c, *last, p.total).is_none()))
    }
    /// „Erneut versuchen“: erst die Ursache beheben, dann alles Fehlgeschlagene neu laden.
    fn retry(&mut self) {
        match self.store.fault.take() {
            Some(Fault::SoloistMissing | Fault::SoloistExpired) => return self.act(Action::SetupInstall),
            Some(Fault::SignedOut) => return self.store.setup = Some(SetupStep::Account),
            Some(Fault::SoloistNotPaired) => return self.pair(),
            Some(Fault::SoloistCrashed) => self.start_engine(),
            _ => {}
        }
        if matches!(self.store.lyrics, Load::Failed(_))
            && let (Some(t), Some(b)) = (self.store.playback.track.clone(), &self.backend)
        {
            self.store.lyrics = Load::Loading;
            b.lyrics(t);
        }
        self.reload();
    }
    /// Lädt nach, was fehlt. Was schon dasteht, bleibt stehen, bis Neues da ist.
    fn reload(&mut self) {
        self.blocked.clear();
        if self.store.library.ready().is_none() {
            self.store.library = Load::Loading;
        }
        self.api(ApiCmd::Library);
        if self.store.home.ready().is_none() {
            self.store.home = Load::Loading;
            self.api(ApiCmd::Home);
        }
        let failed: Vec<Context> =
            self.store.pages.iter().filter(|(_, l)| matches!(l, Load::Failed(_))).map(|(c, _)| *c).collect();
        for c in failed {
            self.store.pages.remove(&c);
        }
        self.store.artists.retain(|_, l| !matches!(l, Load::Failed(_)));
        if matches!(self.store.search, Load::Failed(_)) {
            self.search_due = Some(Instant::now());
        }
        self.arrive();
    }
    fn pair(&mut self) {
        self.store.setup = Some(SetupStep::Pair);
        self.store.setup_busy = true;
        self.store.setup_fault = None;
        self.start_engine();
    }

    pub fn event(&mut self, e: Event) {
        match e {
            Event::Engine(e) => self.engine_event(e),
            Event::Api(e) => self.api_event(e),
            Event::Lyrics { track, result } => {
                if self.store.is_current(track) {
                    self.store.lyrics = match result {
                        Ok(l) => {
                            let wide = match &l {
                                Lyrics::Synced(v) => v.iter().any(|l| crate::fonts::needs_wide(&l.text)),
                                Lyrics::Plain(s) => crate::fonts::needs_wide(s),
                                _ => false,
                            };
                            self.wants_wide_fonts |= wide;
                            Load::Ready(l)
                        }
                        Err(f) => Load::Failed(f),
                    };
                }
            }
            Event::Install(Ok(InstallStep::Progress(p))) => {
                if let Some(SetupStep::Soloist { progress, .. }) = &mut self.store.setup {
                    *progress = Some(p);
                }
            }
            Event::Install(Ok(InstallStep::Installed)) => {
                self.store.setup_busy = false;
                if self.store.settings.setup_done {
                    // Nur eine neue Fassung: Schlüssel und Kopplung gelten weiter.
                    self.store.setup = None;
                    self.start_engine();
                } else if install::has_data() {
                    self.pair();
                } else {
                    self.store.setup = Some(SetupStep::Soloist { progress: None, installed: true });
                }
            }
            Event::Install(Ok(InstallStep::KeySaved)) => self.pair(),
            Event::Install(Err(f)) => {
                self.store.setup_busy = false;
                self.store.setup_fault = Some(f);
            }
            Event::Updated(v) => self.store.update = Some(v),
            Event::Media(k) => match k {
                MediaKey::Toggle => self.act(Action::TogglePlay),
                MediaKey::Play if !self.store.playback.on() => self.act(Action::TogglePlay),
                MediaKey::Pause if self.store.playback.on() => self.act(Action::TogglePlay),
                MediaKey::Next => self.act(Action::Next),
                MediaKey::Prev => self.act(Action::Prev),
                MediaKey::SeekTo(ms) => self.act(Action::Seek(ms)),
                _ => {}
            },
        }
    }
    fn engine_event(&mut self, e: EngineEvent) {
        match e {
            EngineEvent::Started { pid } => {
                let (v, on) = (self.store.playback.volume, self.store.playback.playing());
                if let Some(b) = &mut self.backend {
                    b.start_meter(pid, v, on);
                }
                if matches!(self.store.fault, Some(Fault::SoloistCrashed)) {
                    self.store.fault = None;
                }
            }
            EngineEvent::Auth { logged_in, .. } => {
                if self.store.setup == Some(SetupStep::Pair) {
                    self.store.setup_busy = !logged_in;
                    if logged_in {
                        self.store.setup_fault = None;
                    }
                } else if logged_in && self.store.fault == Some(Fault::SoloistNotPaired) {
                    self.store.fault = None;
                } else if !logged_in {
                    self.store.fault.get_or_insert(Fault::SoloistNotPaired);
                }
            }
            EngineEvent::Playback(mut p) => {
                let old = self.store.playback.track.as_ref().map(|t| t.id);
                let new = p.track.as_ref().map(|t| t.id);
                // Die Web API kennt Album und Künstler genauer als Soloist.
                if let Some(t) = &p.track
                    && let Some(k) = self.known_track(t.uri())
                {
                    p.track = Some(k);
                }
                if p.context.is_none() {
                    p.context = if new == old { self.store.playback.context } else { self.loose };
                }
                self.before = None;
                self.store.playback = p;
                if let Some(m) = self.backend.as_ref().and_then(|b| b.meter.as_ref()) {
                    m.set_volume(self.store.playback.volume);
                }
                self.playback_changed(new != old);
            }
            EngineEvent::Position(a) => {
                self.before = None;
                self.store.playback.anchor = a;
            }
            EngineEvent::Volume(v) => {
                if self.volume_mine.is_some_and(|t| t > Instant::now()) {
                    return;
                }
                if self.volume_due.is_none() {
                    self.store.playback.volume = v;
                }
                if let Some(m) = self.backend.as_ref().and_then(|b| b.meter.as_ref()) {
                    m.set_volume(v);
                }
            }
            EngineEvent::Options { shuffle, repeat } => {
                self.before = None;
                self.store.playback.shuffle = shuffle;
                self.store.playback.repeat = repeat;
            }
            EngineEvent::Queue { tracks, own } => {
                for t in &tracks {
                    self.look(t);
                }
                self.store.queue = tracks;
                self.store.queue_own = own;
            }
            EngineEvent::Rejected(why) => {
                if let Some(b) = self.before.take() {
                    let new = b.track.as_ref().map(|t| t.id) != self.store.playback.track.as_ref().map(|t| t.id);
                    self.store.playback = b;
                    self.playback_changed(new);
                }
                self.notice(text::fault(&Fault::Other(why)), None);
            }
            EngineEvent::Stopped { fault, retry_in_s } => {
                if let Some(b) = &mut self.backend {
                    b.meter = None;
                    if retry_in_s.is_none() {
                        b.engine_gave_up();
                    }
                }
                if self.store.setup.is_some() {
                    self.store.setup_fault = Some(fault.clone());
                    if fault == Fault::SoloistExpired {
                        self.store.setup = Some(SetupStep::Soloist { progress: None, installed: false });
                        self.store.setup_busy = false;
                    }
                } else if retry_in_s.is_none() || fault != Fault::SoloistCrashed {
                    self.store.fault = Some(fault);
                } else {
                    self.notice(text::fault(&fault), None);
                }
            }
            EngineEvent::Build { built_at_s } => {
                let left = (built_at_s + 90 * 86_400).saturating_sub(now_ms() / 1000) / 86_400;
                self.store.soloist_days_left = (left <= 14).then_some(left as u32);
            }
        }
    }
    fn signed_in(&mut self) {
        self.store.setup_busy = false;
        self.store.setup_fault = None;
        if self.store.fault == Some(Fault::SignedOut) {
            self.store.fault = None;
        }
        if self.store.setup == Some(SetupStep::Account) {
            if self.store.settings.setup_done {
                self.store.setup = None;
                if self.backend.as_ref().is_some_and(|b| !b.engine_wanted()) {
                    self.start_engine();
                }
            } else if install::find_exe().is_none() {
                self.store.setup = Some(SetupStep::Soloist { progress: None, installed: false });
            } else if install::has_data() {
                self.pair();
            } else {
                self.store.setup = Some(SetupStep::Soloist { progress: None, installed: true });
            }
        }
        // Mit der neuen Anmeldung sind offene Anfragen verfallen.
        self.sign_in_due = None;
        self.paging.clear();
        self.searching_more = false;
        self.store.pages.retain(|_, l| l.ready().is_some());
        self.store.artists.retain(|_, l| l.ready().is_some());
        self.api(ApiCmd::Library);
        self.api(ApiCmd::Home);
        self.api(ApiCmd::Searched);
        self.arrive();
    }
    fn api_event(&mut self, e: ApiEvent) {
        match e {
            ApiEvent::OpenBrowser(u) => self.open(&u),
            ApiEvent::SignedIn(me) => {
                let free = me.premium == Some(false);
                self.store.me = Some(me);
                self.signed_in();
                if free {
                    self.store.fault = Some(Fault::NeedsPremium);
                }
            }
            ApiEvent::SignedOut(f) => {
                if f.is_none() {
                    // Selbst abgemeldet: Der Zwischenspeicher ist leer, hier bleibt auch nichts stehen.
                    self.clear_search();
                    self.store.searched.clear();
                }
                self.store.me = None;
                self.store.setup_busy = false;
                self.store.setup = Some(SetupStep::Account);
                self.store.setup_fault = f;
            }
            ApiEvent::Library(Ok(l)) => {
                for v in [&l.playlists, &l.albums, &l.artists] {
                    self.look_items(v);
                }
                self.store.library = Load::Ready(l);
                if self.store.fault == Some(Fault::Offline) {
                    self.store.fault = None;
                }
            }
            ApiEvent::Library(Err(f)) => {
                self.retry_after(&f);
                if self.store.library.ready().is_some() {
                    self.store.fault = Some(f);
                } else {
                    self.store.library = Load::Failed(f);
                }
            }
            ApiEvent::Home(r) => {
                if let Ok(h) = &r {
                    let all: Vec<_> = h.recent.iter().chain(&h.top_tracks).cloned().collect();
                    all.iter().for_each(|t| self.look(t));
                    self.look_items(&h.top_artists);
                    self.check_saved(&all);
                }
                if let Err(f) = &r {
                    self.retry_after(f);
                }
                if self.store.home.ready().is_none() || r.is_ok() {
                    self.store.home = into_load(r);
                }
            }
            ApiEvent::Tracks { of, offset, page } => self.tracks(of, offset, page),
            ApiEvent::Artist { id, page } => {
                if let Ok(p) = &page {
                    self.look_items(&p.albums);
                    self.wants_wide_fonts = self.wants_wide_fonts || crate::fonts::needs_wide(&p.name);
                }
                self.store.artists.insert(id, into_load(page));
            }
            ApiEvent::Search { query, offset, results } => {
                if offset > 0 {
                    self.searching_more = false;
                }
                if *query != *self.store.search_query.trim() {
                    return;
                }
                if let Ok(r) = &results {
                    r.tracks.iter().for_each(|t| self.look(t));
                    for v in [&r.artists, &r.albums, &r.playlists] {
                        self.look_items(v);
                    }
                    self.check_saved(&r.tracks);
                }
                match (offset, results, &mut self.store.search) {
                    (0, r, s) => *s = into_load(r),
                    (_, Ok(r), Load::Ready(old)) => {
                        old.tracks.extend(r.tracks);
                        old.artists.extend(r.artists);
                        old.albums.extend(r.albums);
                        old.playlists.extend(r.playlists);
                        old.more = r.more;
                    }
                    (_, Err(f), _) => self.notice(text::fault(&f), None),
                    _ => {}
                }
            }
            ApiEvent::Searched(t) => {
                t.iter().for_each(|t| self.look(t));
                self.check_saved(&t);
                self.store.searched = t;
            }
            ApiEvent::Devices(d) => self.store.devices = into_load(d),
            ApiEvent::Saved(v) => {
                for (u, on) in v {
                    if on {
                        self.store.saved.insert(u)
                    } else {
                        self.store.saved.remove(&u)
                    };
                }
            }
            ApiEvent::PlaylistChanged { id } => {
                let c = Context::Uri(Uri::new(Kind::Playlist, id));
                if self.store.route != Route::Tracks(c) {
                    self.store.pages.remove(&c);
                } else if self.all_loaded(c) {
                    // Die Anzeige stimmt schon; neu laden würde nur die Rollposition kosten.
                    self.dirty.insert(c);
                } else {
                    self.asked.insert(c, 0);
                    self.api(ApiCmd::Tracks { of: c, offset: 0 });
                }
            }
            ApiEvent::PlaylistCreated(i) => {
                self.wants_wide_fonts |= crate::fonts::needs_wide(&i.name);
                let tracks = std::mem::take(&mut self.new_tracks);
                if !tracks.is_empty() {
                    self.api(ApiCmd::AddToPlaylist { id: i.uri.id, tracks });
                }
                let r = Route::Tracks(Context::Uri(i.uri));
                if let Load::Ready(l) = &mut self.store.library {
                    l.playlists.insert(0, i);
                }
                self.go(r);
            }
            ApiEvent::Failed { cmd, fault } => self.failed(cmd, fault),
        }
    }
    /// Eine Änderung wurde abgelehnt: zurücknehmen und sagen, warum.
    fn failed(&mut self, cmd: ApiCmd, fault: Fault) {
        match cmd {
            ApiCmd::SetSaved { uris, saved } => {
                if uris.iter().any(|u| u.kind != Kind::Track) {
                    self.api(ApiCmd::Library);
                }
                for u in uris {
                    if saved {
                        self.store.saved.remove(&u)
                    } else {
                        self.store.saved.insert(u)
                    };
                }
            }
            ApiCmd::PlayContext { .. } | ApiCmd::PlayTracks { .. } => {
                if let Some(b) = self.before.take() {
                    self.store.playback = b;
                    self.playback_changed(true);
                }
            }
            ApiCmd::RemoveFromPlaylist { id, .. } => self.load_page(Context::Uri(Uri::new(Kind::Playlist, id))),
            ApiCmd::AddToPlaylist { id, .. } => {
                let c = Context::Uri(Uri::new(Kind::Playlist, id));
                if self.store.route == Route::Tracks(c) {
                    self.load_page(c);
                } else {
                    self.store.pages.remove(&c);
                }
            }
            ApiCmd::RenamePlaylist { id, .. } => {
                self.api(ApiCmd::Library);
                let c = Context::Uri(Uri::new(Kind::Playlist, id));
                if self.store.route == Route::Tracks(c) {
                    self.load_page(c);
                } else {
                    self.store.pages.remove(&c);
                }
            }
            ApiCmd::CreatePlaylist { .. } => self.new_tracks.clear(),
            ApiCmd::Unfollow(_) => self.api(ApiCmd::Library),
            ApiCmd::Transfer { .. } => self.api(ApiCmd::Devices),
            ApiCmd::SignIn { .. } => {
                self.store.setup_busy = false;
                self.store.setup_fault = Some(fault);
                return;
            }
            _ => {}
        }
        self.notice(text::fault(&fault), None);
    }
    /// Gebremst oder ohne Netz: von selbst wiederkommen. Liefert die Wartezeit in Sekunden.
    fn retry_after(&mut self, f: &Fault) -> u64 {
        let s = match f {
            Fault::Throttled(s) => u64::from(*s).min(86_400) + 1,
            Fault::Offline => 15,
            _ => return 10,
        };
        self.retry_due = Some(Instant::now() + Duration::from_secs(s));
        s
    }
    fn check_saved(&mut self, t: &[Arc<Track>]) {
        if self.backend.is_some() && !t.is_empty() {
            self.api(ApiCmd::CheckSaved(t.iter().filter(|t| t.playable).map(|t| t.uri()).collect()));
        }
    }
    fn tracks(&mut self, of: Context, offset: u32, page: Result<TrackPage, Fault>) {
        if let Ok(p) = &page {
            p.tracks.iter().for_each(|t| self.look(t));
            if of == Context::Liked {
                self.store.saved.extend(p.tracks.iter().map(|t| t.uri()));
            } else {
                let t = p.tracks.clone();
                self.check_saved(&t);
            }
        }
        self.paging.remove(&of);
        if let Err(f) = &page {
            let s = self.retry_after(f);
            self.blocked.insert(of, Instant::now() + Duration::from_secs(s));
        }
        // Eine Seite, die inzwischen verdrängt wurde, bleibt draußen.
        let slot = self.store.pages.get_mut(&of);
        match (page, slot) {
            // Eine späte Antwort von vor einem Neuladen passt nicht mehr und bleibt draußen.
            (Ok(p), Some(Load::Ready(old)))
                if offset > 0
                    && self.asked.get(&of).and_then(|l| lite_api::next_offset(of, *l, old.total)) == Some(offset) =>
            {
                old.total = p.total;
                old.tracks.extend(p.tracks);
                self.asked.insert(of, offset);
            }
            (Ok(p), _) if offset == 0 => {
                self.asked.insert(of, 0);
                self.store.pages.insert(of, Load::Ready(p));
            }
            (Err(f), Some(Load::Ready(_))) => {
                // `asked` bleibt stehen, beim Weiterrollen wird dieselbe Seite neu geholt.
                self.notice(text::fault(&f), None);
            }
            (Err(f), _) => {
                self.store.pages.insert(of, Load::Failed(f));
            }
            _ => {}
        }
        if of == Context::Liked && self.liked_start.is_some() {
            self.play_liked();
        }
    }
}
fn into_load<T>(r: Result<T, Fault>) -> Load<T> {
    match r {
        Ok(t) => Load::Ready(t),
        Err(f) => Load::Failed(f),
    }
}

#[cfg(test)]
#[path = "logic_tests.rs"]
mod tests;
