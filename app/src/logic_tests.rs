//! Zustandsfehler, die die Prüfung in Welle 3 gefunden hat. Ohne Hintergrund antwortet `demo::answer`.
use super::*;

fn logic() -> Logic {
    let mut s = Store::new(Settings::default());
    s.demo = true;
    let mut l = Logic::new(egui::Context::default(), s, None);
    // Ab hier wie im echten Betrieb, nur ohne Netz
    l.store.demo = false;
    l
}
fn playlist(n: usize) -> Context {
    Context::Uri(Uri::new(Kind::Playlist, demo::id(4, n)))
}
fn page(total: u32, tracks: usize) -> TrackPage {
    TrackPage {
        name: "x".into(),
        by: "".into(),
        by_artist: None,
        year: None,
        covers: Covers::default(),
        editable: true,
        tracks: (0..tracks).map(demo::track).collect(),
        total,
    }
}
fn tracks(l: &mut Logic, of: Context, offset: u32, page: Result<TrackPage, Fault>) {
    l.event(Event::Api(ApiEvent::Tracks { of, offset, page }));
}
fn shown(l: &Logic, c: Context) -> usize {
    l.store.pages.get(&c).and_then(Load::ready).map_or(0, |p| p.tracks.len())
}

#[test]
fn empty_liked_songs_do_not_loop() {
    let mut l = logic();
    l.store.pages.insert(Context::Liked, Load::Ready(page(0, 0)));
    l.asked.insert(Context::Liked, 0);
    l.act(Action::PlayContext(Context::Liked, None));
    assert!(l.liked_start.is_none());
    assert_eq!(l.store.notices.last().map(|n| n.text.as_str()), Some(text::t().empty_liked));
}
#[test]
fn failed_liked_songs_never_start_later() {
    let mut l = logic();
    l.liked_start = Some(None);
    tracks(&mut l, Context::Liked, 0, Err(Fault::Offline));
    assert!(l.liked_start.is_none());
    tracks(&mut l, Context::Liked, 0, Ok(page(5, 5)));
    assert!(l.store.playback.track.is_none());
}
#[test]
fn failed_paging_waits() {
    let mut l = logic();
    let c = playlist(0);
    l.store.pages.insert(c, Load::Ready(page(620, 90)));
    l.asked.insert(c, 0);
    tracks(&mut l, c, 100, Err(Fault::Server));
    l.act(Action::LoadMore(c));
    assert!(!l.paging.contains(&c), "fragt sofort wieder");
    l.blocked.clear();
    l.act(Action::LoadMore(c));
    assert!(shown(&l, c) > 0);
}
#[test]
fn late_page_is_dropped() {
    let mut l = logic();
    let c = playlist(0);
    l.store.pages.insert(c, Load::Ready(page(620, 100)));
    l.asked.insert(c, 0);
    tracks(&mut l, c, 300, Ok(page(620, 100)));
    assert_eq!(shown(&l, c), 100);
    tracks(&mut l, c, 100, Ok(page(620, 100)));
    assert_eq!(shown(&l, c), 200);
}
#[test]
fn old_state_is_forgotten_once_confirmed() {
    let mut l = logic();
    l.act(Action::PlayTracks(vec![demo::track(0).uri()]));
    l.act(Action::Seek(90_000));
    l.event(Event::Engine(EngineEvent::Position(Anchor { position_ms: 90_000, timestamp_ms: now_ms(), speed: 0.0 })));
    l.event(Event::Engine(EngineEvent::Rejected("nein".into())));
    assert_eq!(l.store.playback.position_ms(now_ms()), 90_000);
}
#[test]
fn rejected_change_is_undone() {
    let mut l = logic();
    l.act(Action::PlayTracks(vec![demo::track(0).uri()]));
    assert!(!l.store.playback.shuffle);
    l.act(Action::ToggleShuffle);
    assert!(l.store.playback.shuffle);
    l.event(Event::Engine(EngineEvent::Rejected("nein".into())));
    assert!(!l.store.playback.shuffle);
}
#[test]
fn heart_changes_library() {
    let mut l = logic();
    let u = Uri::new(Kind::Album, demo::id(2, 0));
    let has = |l: &Logic| l.store.library.ready().is_some_and(|x| x.albums.iter().any(|a| a.uri == u));
    assert!(has(&l));
    l.act(Action::Go(Route::Tracks(Context::Uri(u))));
    l.act(Action::SetSaved(vec![u], false));
    assert!(!has(&l));
    l.act(Action::SetSaved(vec![u], true));
    assert!(has(&l));
}
#[test]
fn new_sign_in_reloads_stuck_pages() {
    let mut l = logic();
    let c = playlist(1);
    l.go(Route::Tracks(c));
    l.store.pages.insert(c, Load::Loading);
    l.event(Event::Api(ApiEvent::SignedIn(Me { id: "x".into(), name: "x".into(), premium: None })));
    assert!(shown(&l, c) > 0);
}
#[test]
fn songs_played_from_search_are_remembered() {
    let mut l = logic();
    l.act(Action::FocusSearch);
    l.store.searched.clear();
    let find = |l: &mut Logic, n: usize| {
        l.act(Action::SearchText(demo::track(n).name.to_string()));
        l.search_due = Some(Instant::now());
        l.tick();
        l.store.search.ready().map(|r| r.tracks.iter().map(|t| t.uri()).collect::<Vec<_>>()).unwrap_or_default()
    };
    let names = |l: &Logic| l.store.searched.iter().map(|t| t.id).collect::<Vec<_>>();
    let (a, b) = (demo::track(0), demo::track(1));
    let hits = find(&mut l, 0);
    assert!(hits.contains(&a.uri()));
    l.act(Action::PlaySong(a.uri()));
    let _ = find(&mut l, 1);
    l.act(Action::Enqueue(vec![b.uri()]));
    assert_eq!(names(&l), [b.id, a.id]);
    // Noch einmal gespielt: rückt nach vorn, steht aber nur einmal da.
    let _ = find(&mut l, 0);
    l.act(Action::PlayTracks(vec![a.uri()]));
    assert_eq!(names(&l), [a.id, b.id]);
    // Von anderen Seiten zählt nichts, und die Liste selbst sortiert sich nicht um.
    l.act(Action::Go(Route::Home));
    l.act(Action::PlayTracks(vec![b.uri()]));
    l.act(Action::FocusSearch);
    assert!(l.store.search_query.is_empty() && l.store.search == Load::Idle);
    l.act(Action::PlayTracks(vec![b.uri()]));
    assert_eq!(names(&l), [a.id, b.id]);
    l.event(Event::Api(ApiEvent::SignedOut(None)));
    assert!(l.store.searched.is_empty());
}
#[test]
fn empty_search_text_shows_the_start_at_once() {
    let mut l = logic();
    l.act(Action::SearchText("le".into()));
    assert_eq!(l.store.search, Load::Loading);
    l.act(Action::SearchText(String::new()));
    assert_eq!(l.store.search, Load::Idle);
    assert!(l.search_due.is_none());
}
#[test]
fn pairing_has_a_way_back() {
    let mut l = logic();
    l.act(Action::SetupPair);
    l.event(Event::Engine(EngineEvent::Stopped { fault: Fault::SoloistCrashed, retry_in_s: None }));
    assert_eq!(l.store.setup_fault, Some(Fault::SoloistCrashed));
    l.act(Action::SetupChangeKey);
    assert_eq!(l.store.setup, Some(SetupStep::Soloist { progress: None, installed: true }));
    assert!(!l.store.setup_busy);
}
#[test]
fn automatic_retry_keeps_position_and_soloist_alone() {
    let mut l = logic();
    let c = playlist(0);
    l.go(Route::Tracks(c));
    let n = shown(&l, c);
    l.store.fault = Some(Fault::SoloistExpired);
    l.reload();
    assert_eq!(shown(&l, c), n);
    assert!(l.store.setup.is_none(), "lädt ungefragt Soloist");
}
#[test]
fn a_song_from_search_starts_alone_in_soloist() {
    let u = demo::track(0).uri();
    let p = |here, repeat| Playback { here, repeat, ..Playback::default() };
    let play = EngineCmd::Play(Some(u));
    assert_eq!(song_start(&p(true, Repeat::Off), u), std::slice::from_ref(&play));
    // „Titel wiederholen“ hat jemand bewusst eingeschaltet.
    assert_eq!(song_start(&p(true, Repeat::Track), u), std::slice::from_ref(&play));
    assert_eq!(song_start(&p(false, Repeat::Context), u), [EngineCmd::Repeat(Repeat::Off), EngineCmd::Activate, play]);
    let mut l = logic();
    l.store.playback.repeat = Repeat::Context;
    l.act(Action::PlaySong(u));
    assert!(l.store.is_current(u.id));
    assert_eq!(l.store.playback.repeat, Repeat::Off);
}
#[test]
fn queued_songs_stay_before_recommendations() {
    let mut l = logic();
    let q = |n: usize| demo::track(n * 7);
    l.event(Event::Engine(EngineEvent::Queue { tracks: vec![q(1), q(2), q(3)], own: 1 }));
    assert_eq!((l.store.queue.len(), l.store.queue_own), (3, 1));
    l.store.demo = true;
    l.act(Action::Enqueue(vec![q(3).uri()]));
    assert_eq!(l.store.queue.iter().map(|t| t.id).collect::<Vec<_>>(), [q(1), q(3), q(2), q(3)].map(|t| t.id));
    assert_eq!(l.store.queue_own, 2);
}
#[test]
fn media_keys_resume_a_paused_song() {
    let p = |here| Playback { here, ..Playback::default() };
    assert_eq!(resume(&p(true)), [EngineCmd::Play(None)]);
    assert_eq!(resume(&p(false)), [EngineCmd::Activate, EngineCmd::Play(None)], "Gerät war nicht mehr aktiv");
    let mut l = logic();
    l.act(Action::PlayTracks(vec![demo::track(0).uri()]));
    for status in [PlayStatus::Paused, PlayStatus::Idle] {
        for key in [MediaKey::Play, MediaKey::Toggle] {
            l.store.playback.status = status;
            l.event(Event::Media(key));
            assert!(l.store.playback.playing(), "{status:?} {key:?}");
        }
        l.event(Event::Media(MediaKey::Pause));
        assert_eq!(l.store.playback.status, PlayStatus::Paused);
        l.event(Event::Media(MediaKey::Pause));
        assert_eq!(l.store.playback.status, PlayStatus::Paused, "Pause bleibt Pause");
    }
}
