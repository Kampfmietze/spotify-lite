//! Ganzer Weg gegen einen nachgebauten Soloist: eine Batch-Datei als Prozess, der WebSocket-Server läuft im Test.
#![allow(clippy::unwrap_used)]
use crate::{Engine, EngineConfig, save_key, supervisor::Timing};
use futures_util::{SinkExt, StreamExt};
use lite_core::{EngineCmd, EngineEvent, Event, Fault, PlayStatus, Repeat, SecretText, Uri};
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};
use tokio::{
    net::{TcpListener, TcpStream},
    runtime::Handle,
    sync::mpsc,
    time::timeout,
};
use tokio_tungstenite::{WebSocketStream, accept_async, tungstenite::Message};
use windows_sys::Win32::{
    Foundation::{CloseHandle, WAIT_TIMEOUT},
    System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
};

const LONG: Duration = Duration::from_secs(20);
const AUTH: &str = include_str!("../../../fixtures/soloist_auth_state.json");
const STATE: &str = include_str!("../../../fixtures/soloist_playback_state.json");
const TRACK: &str = "spotify:track:6rqhFgbbKwnb9MLmUQDhG6";

/// Was der falsche Soloist nach dem Start tut.
const SERVE: &str = r#">"%~dp0data\ws.addr" echo 127.0.0.1
>"%~dp0data\ws.port" echo PORT
ping -n 120 127.0.0.1 >nul"#;

struct Fake {
    dir: PathBuf,
    listener: TcpListener,
}
impl Fake {
    async fn new(body: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!("lite-engine-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let dir = std::env::temp_dir().join(name);
        fs::create_dir_all(&dir).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port().to_string();
        let script = format!(
            r#"@echo off
if "%~1"=="--version" goto version
if "%~1"=="setup-api-key" goto key
>>"%~dp0starts.txt" echo %*
{}
exit 1
:version
echo soloist 1.3 build 1791800000 (Mon Oct 12 2026)
exit 0
:key
set /p K=
>"%~dp0key.txt" echo %K%
>"%~dp0keyargs.txt" echo %*
exit 0
"#,
            body.replace("PORT", &port)
        );
        let fake = Self { dir, listener };
        fs::write(fake.exe(), script.replace('\n', "\r\n")).unwrap();
        fake
    }
    fn exe(&self) -> PathBuf {
        self.dir.join("soloist.cmd")
    }
    fn starts(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("starts.txt")).unwrap_or_default().lines().map(str::to_owned).collect()
    }
    fn start(&self, timing: Timing) -> (Engine, Events) {
        let (tx, rx) = mpsc::unbounded_channel();
        let cfg = EngineConfig {
            exe: self.exe(),
            data_dir: self.dir.join("data"),
            cache_dir: self.dir.join("cache"),
            volume: 33,
        };
        let sink = Arc::new(move |event| {
            let Event::Engine(event) = event else { panic!("{event:?}") };
            let _ = tx.send(event);
        });
        (Engine::start_with(&Handle::current(), cfg, sink, timing), Events(rx))
    }
    async fn accept(&self) -> Server {
        let (stream, _) = timeout(LONG, self.listener.accept()).await.unwrap().unwrap();
        Server(accept_async(stream).await.unwrap())
    }
}
impl Drop for Fake {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn quick() -> Timing {
    Timing {
        second: Duration::from_millis(2),
        stable: LONG,
        connect: Duration::from_secs(10),
        grace: Duration::from_millis(300),
    }
}

struct Events(mpsc::UnboundedReceiver<EngineEvent>);
impl Events {
    async fn next(&mut self) -> EngineEvent {
        timeout(LONG, self.0.recv()).await.unwrap().unwrap()
    }
    async fn find<T>(&mut self, pick: impl Fn(&EngineEvent) -> Option<T>) -> T {
        loop {
            if let Some(found) = pick(&self.next().await) {
                return found;
            }
        }
    }
    async fn started(&mut self) -> u32 {
        self.find(|e| if let EngineEvent::Started { pid } = e { Some(*pid) } else { None }).await
    }
    async fn stopped(&mut self) -> (Fault, Option<u32>) {
        self.find(|e| match e {
            EngineEvent::Stopped { fault, retry_in_s } => Some((fault.clone(), *retry_in_s)),
            _ => None,
        })
        .await
    }
}

struct Server(WebSocketStream<TcpStream>);
impl Server {
    async fn say(&mut self, text: &str) {
        self.0.send(Message::text(text)).await.unwrap();
    }
    async fn hear(&mut self) -> Option<Value> {
        match timeout(LONG, self.0.next()).await.unwrap()? {
            Ok(Message::Text(text)) => Some(serde_json::from_str(&text).unwrap()),
            _ => None,
        }
    }
    /// Begrüßt wie Soloist bei bestehender Anmeldung und nimmt die beiden Abfragen danach entgegen.
    async fn greet(&mut self) {
        self.say(AUTH).await;
        self.say(STATE).await;
        assert_eq!(self.hear().await.unwrap()["command"], "get_state");
        assert_eq!(self.hear().await.unwrap()["command"], "get_queue");
    }
}

fn alive(pid: u32) -> bool {
    // SAFETY: Das Handle wird geprüft, nur zum Warten benutzt und wieder geschlossen.
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if process.is_null() {
            return false;
        }
        let running = WaitForSingleObject(process, 0) == WAIT_TIMEOUT;
        CloseHandle(process);
        running
    }
}
async fn wait_dead(pid: u32) {
    timeout(LONG, async {
        while alive(pid) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn verbindet_und_uebersetzt() {
    let fake = Fake::new(SERVE).await;
    // Reste eines alten Laufs dürfen nicht stören.
    fs::create_dir_all(fake.dir.join("data")).unwrap();
    fs::write(fake.dir.join("data/ws.port"), "1").unwrap();
    let (_engine, mut events) = fake.start(quick());
    assert_eq!(events.next().await, EngineEvent::Build { built_at_s: 1_791_800_000 });
    assert!(matches!(events.next().await, EngineEvent::Started { .. }));

    let mut server = fake.accept().await;
    server.greet().await;
    assert_eq!(events.next().await, EngineEvent::Auth { logged_in: true, active: true });
    // `auth_state` machte das Gerät aktiv, das ist selbst schon ein neuer Stand.
    assert!(matches!(events.next().await, EngineEvent::Playback(p) if p.here && p.volume == 33));
    assert!(matches!(events.next().await, EngineEvent::Playback(p) if p.playing() && p.track.is_some()));
    server.say("{kaputt").await;
    server.say(r#"{"type":"aus_der_zukunft"}"#).await;
    server.0.send(Message::binary(vec![0, 159])).await.unwrap();
    server.say(r#"{"type":"volume_changed","volume":7}"#).await;
    assert_eq!(events.next().await, EngineEvent::Volume(7));

    let starts = fake.starts();
    let args = starts[0].replace('"', "");
    assert!(
        args.starts_with("--device-name Spotify Lite --ws 127.0.0.1:0 --cache-size 512 --initial-volume 33"),
        "{args}"
    );
    assert!(args.contains("--data-dir ") && args.contains("--cache-dir "), "{args}");
}

#[tokio::test(flavor = "multi_thread")]
async fn befehle_als_json() {
    let fake = Fake::new(SERVE).await;
    let (engine, _events) = fake.start(quick());
    // Schon vor der Verbindung gesendet: wartet, statt verloren zu gehen.
    engine.send(EngineCmd::Activate);
    let mut server = fake.accept().await;
    server.greet().await;
    let uri = Uri::parse(TRACK).unwrap();
    for cmd in [
        EngineCmd::Play(None),
        EngineCmd::Play(Some(uri)),
        EngineCmd::Pause,
        EngineCmd::Next,
        EngineCmd::Prev,
        EngineCmd::Seek(30_000),
        EngineCmd::Volume(250),
        EngineCmd::Shuffle(true),
        EngineCmd::Repeat(Repeat::Off),
        EngineCmd::Repeat(Repeat::Context),
        EngineCmd::Repeat(Repeat::Track),
        EngineCmd::Enqueue(uri),
        EngineCmd::RefreshQueue,
    ] {
        engine.send(cmd);
    }
    for mut expected in [
        json!({"command": "activate"}),
        json!({"command": "play"}),
        json!({"command": "play", "uri": TRACK}),
        json!({"command": "pause"}),
        json!({"command": "skip_next"}),
        json!({"command": "skip_prev"}),
        json!({"command": "seek", "position_ms": 30_000}),
        json!({"command": "set_volume", "volume": 100}),
        json!({"command": "set_shuffle", "enabled": true}),
        json!({"command": "set_repeat_track", "enabled": false}),
        json!({"command": "set_repeat_context", "enabled": false}),
        json!({"command": "set_repeat_track", "enabled": false}),
        json!({"command": "set_repeat_context", "enabled": true}),
        json!({"command": "set_repeat_context", "enabled": false}),
        json!({"command": "set_repeat_track", "enabled": true}),
        json!({"command": "add_to_queue", "uri": TRACK}),
        json!({"command": "get_queue", "limit": 50}),
    ] {
        expected["type"] = json!("command");
        assert_eq!(server.hear().await, Some(expected));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn abriss_verbindet_neu_ohne_neustart() {
    let fake = Fake::new(SERVE).await;
    let (engine, mut events) = fake.start(quick());
    fake.accept().await.greet().await; // Server fällt hier weg
    let mut server = fake.accept().await;
    server.greet().await;
    engine.send(EngineCmd::Pause);
    assert_eq!(server.hear().await.unwrap()["command"], "pause");
    server.say(r#"{"type":"volume_changed","volume":7}"#).await;
    events
        .find(|e| {
            assert!(!matches!(e, EngineEvent::Stopped { .. }));
            (*e == EngineEvent::Volume(7)).then_some(())
        })
        .await;
    assert_eq!(fake.starts().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn neustart_dreimal_dann_schluss() {
    let fake = Fake::new("exit 1").await;
    let (engine, mut events) = fake.start(quick());
    for retry in [Some(2), Some(10), Some(30), None] {
        assert_eq!(events.stopped().await, (Fault::SoloistCrashed, retry));
    }
    engine.send(EngineCmd::Play(None));
    assert!(matches!(events.next().await, EngineEvent::Rejected(_)));
    assert_eq!(fake.starts().len(), 4);
}

#[tokio::test(flavor = "multi_thread")]
async fn nach_stabilem_lauf_zaehlt_es_neu() {
    let fake = Fake::new("exit 0").await;
    let (_engine, mut events) = fake.start(Timing { stable: Duration::ZERO, ..quick() });
    for _ in 0..5 {
        assert_eq!(events.stopped().await, (Fault::SoloistCrashed, Some(2)));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn absturz_haelt_die_wiedergabe_an() {
    // Die Datei `stirb` lässt den Prozess enden, während die Verbindung steht.
    let body = SERVE.replace(
        "ping -n 120 127.0.0.1 >nul",
        ":warte
if exist \"%~dp0stirb\" del \"%~dp0stirb\" & exit 3
ping -n 1 127.0.0.1 >nul
goto warte",
    );
    let fake = Fake::new(&body).await;
    let (_engine, mut events) = fake.start(quick());
    let mut server = fake.accept().await;
    server.greet().await;
    fs::write(fake.dir.join("stirb"), "").unwrap();
    events
        .find(|e| matches!(e, EngineEvent::Playback(p) if p.status == PlayStatus::Paused && !p.here).then_some(()))
        .await;
    assert_eq!(events.stopped().await, (Fault::SoloistCrashed, Some(2)));
    // Der Neustart übernimmt die zuletzt gemeldete Lautstärke.
    events.started().await;
    fake.accept().await;
    assert!(fake.starts()[1].replace('"', "").contains("--initial-volume 65"));
}

#[tokio::test(flavor = "multi_thread")]
async fn abgelaufen_startet_nicht_neu() {
    let fake = Fake::new("exit 10").await;
    let (_engine, mut events) = fake.start(quick());
    assert_eq!(events.stopped().await, (Fault::SoloistExpired, None));
    assert!(timeout(Duration::from_millis(300), events.0.recv()).await.is_err());
    assert_eq!(fake.starts().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn fehlende_exe() {
    let fake = Fake::new("").await;
    fs::remove_file(fake.exe()).unwrap();
    let (_engine, mut events) = fake.start(quick());
    assert_eq!(events.next().await, EngineEvent::Stopped { fault: Fault::SoloistMissing, retry_in_s: None });
    let key = SecretText("abc".into());
    assert_eq!(save_key(&fake.exe(), &fake.dir, &key).await, Err(Fault::SoloistMissing));
}

#[tokio::test(flavor = "multi_thread")]
async fn ohne_port_oder_auf_fremder_adresse_kein_kontakt() {
    for body in ["ping -n 120 127.0.0.1 >nul".to_owned(), SERVE.replace("echo 127.0.0.1", "echo 0.0.0.0")] {
        let fake = Fake::new(&body).await;
        let (_engine, mut events) = fake.start(Timing { connect: Duration::from_millis(700), ..quick() });
        let pid = events.started().await;
        assert_eq!(events.stopped().await, (Fault::SoloistCrashed, Some(2)));
        wait_dead(pid).await;
        assert!(timeout(Duration::from_millis(50), fake.listener.accept()).await.is_err());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn shutdown_verabschiedet_sich_und_beendet() {
    let fake = Fake::new(SERVE).await;
    let (engine, mut events) = fake.start(quick());
    let pid = events.started().await;
    let mut server = fake.accept().await;
    server.greet().await;
    events.find(|e| matches!(e, EngineEvent::Playback(p) if p.playing()).then_some(())).await;
    assert!(alive(pid));
    engine.send(EngineCmd::Pause);
    engine.send(EngineCmd::Shutdown);
    assert_eq!(server.hear().await.unwrap()["command"], "pause");
    assert_eq!(server.hear().await.unwrap()["command"], "deactivate");
    assert_eq!(server.hear().await, None);
    wait_dead(pid).await;
    // Kein `Stopped`, kein Neustart: Der Kanal schließt sich einfach.
    assert_eq!(timeout(LONG, events.0.recv()).await.unwrap(), None);
    assert_eq!(fake.starts().len(), 1);
}

#[test]
fn drop_wartet_bis_soloist_beendet_ist() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (fake, engine, pid) = rt.block_on(async {
        let fake = Fake::new(SERVE).await;
        let (engine, mut events) = fake.start(quick());
        let pid = events.started().await;
        (fake, engine, pid)
    });
    assert!(alive(pid));
    drop(engine);
    assert!(!alive(pid));
    drop(fake);
}

#[tokio::test(flavor = "multi_thread")]
async fn schluessel_geht_nur_ueber_stdin() {
    let fake = Fake::new("").await;
    let data = fake.dir.join("data");
    save_key(&fake.exe(), &data, &SecretText(" geheim123\r\n".into())).await.unwrap();
    assert_eq!(fs::read_to_string(fake.dir.join("key.txt")).unwrap().trim(), "geheim123");
    let args = fs::read_to_string(fake.dir.join("keyargs.txt")).unwrap();
    assert!(args.contains("--data-dir") && !args.contains("geheim123"), "{args}");
    for bad in ["", "  ", "zwei worte", "umlaut-ä", &"x".repeat(4097)] {
        let result = save_key(&fake.exe(), &data, &SecretText(bad.into())).await;
        let Err(Fault::Other(text)) = result else { panic!("{result:?}") };
        assert!(bad.trim().is_empty() || !text.contains(bad));
    }
}
