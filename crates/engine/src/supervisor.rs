//! Der Aufseher: startet Soloist, hält die Verbindung und startet nach Abstürzen neu.
use crate::{
    EngineConfig,
    process::{self, EXPIRED, Soloist},
    protocol::{self, State},
    version,
};
use futures_util::{SinkExt, StreamExt};
use lite_core::{EngineCmd, EngineEvent, Event, Fault, Sink, now_ms};
use std::{
    io,
    net::Ipv4Addr,
    time::{Duration, Instant},
};
use tokio::{
    net::TcpStream,
    sync::{mpsc, watch},
    time::{sleep, timeout},
};
use tokio_tungstenite::{
    WebSocketStream, client_async_with_config,
    tungstenite::{Message, protocol::WebSocketConfig},
};

type Socket = WebSocketStream<TcpStream>;

/// Wartezeiten vor dem ersten, zweiten und dritten Neustart, in `Timing::second`.
const BACKOFF: [u32; 3] = [2, 10, 30];
/// So oft darf die Verbindung kurz nach dem Aufbau abreißen, bevor Soloist als abgestürzt gilt.
const MAX_FLAPS: u32 = 8;

/// Fristen. Einstellbar, damit Tests nicht warten müssen.
pub struct Timing {
    /// Länge einer Sekunde aus `BACKOFF`
    pub second: Duration,
    /// Lief Soloist so lange, zählen die Neustarts wieder von vorn.
    pub stable: Duration,
    /// Frist, bis die Schnittstelle nach Start oder Abriss antwortet
    pub connect: Duration,
    /// Frist zwischen Abmelden und Töten
    pub grace: Duration,
}
impl Default for Timing {
    fn default() -> Self {
        Self {
            second: Duration::from_secs(1),
            stable: Duration::from_secs(5 * 60),
            connect: Duration::from_secs(20),
            grace: Duration::from_millis(700),
        }
    }
}

/// Warum ein Lauf endete.
enum End {
    Stopped,
    Missing,
    Expired,
    Crashed,
}
/// Warum eine Verbindung endete.
enum Link {
    Stopped,
    Lost,
    Exited(End),
}

pub async fn run(
    cfg: EngineConfig,
    sink: Sink,
    cmds: mpsc::UnboundedReceiver<EngineCmd>,
    stop: watch::Receiver<bool>,
    timing: Timing,
) {
    let state = State::new(cfg.volume);
    Supervisor { cfg, sink, cmds, stop, timing, state, unsent: None }.run().await;
}

struct Supervisor {
    cfg: EngineConfig,
    sink: Sink,
    cmds: mpsc::UnboundedReceiver<EngineCmd>,
    stop: watch::Receiver<bool>,
    timing: Timing,
    state: State,
    /// Befehl, bei dessen Versand die Verbindung abriss
    unsent: Option<EngineCmd>,
}

/// Kehrt zurück, sobald beendet werden soll, auch wenn die `Engine` einfach verschwindet.
async fn stopped(stop: &mut watch::Receiver<bool>) {
    let _ = stop.wait_for(|s| *s).await;
}

impl Supervisor {
    fn emit(&self, event: EngineEvent) {
        (self.sink)(Event::Engine(event));
    }

    async fn run(mut self) {
        let mut stop = self.stop.clone();
        tokio::select! {
            () = stopped(&mut stop) => return,
            text = process::version(&self.cfg.exe, Duration::from_secs(5)) => {
                if let Some(built_at_s) = text.as_deref().and_then(version::build_date) {
                    self.emit(EngineEvent::Build { built_at_s });
                }
            }
        }
        let mut crashes = 0;
        loop {
            let started = Instant::now();
            let end = self.run_once().await;
            if !matches!(end, End::Stopped)
                && let Some(event) = self.state.halt(now_ms())
            {
                self.emit(event);
            }
            let fault = match end {
                End::Stopped => return,
                End::Missing => Fault::SoloistMissing,
                End::Expired => Fault::SoloistExpired,
                End::Crashed => Fault::SoloistCrashed,
            };
            if started.elapsed() >= self.timing.stable {
                crashes = 0;
            }
            let retry_in_s = BACKOFF.get(crashes).copied().filter(|_| fault == Fault::SoloistCrashed);
            crashes += 1;
            self.emit(EngineEvent::Stopped { fault, retry_in_s });
            let wait = retry_in_s.map(|s| self.timing.second * s);
            if !self.idle(wait).await {
                return;
            }
        }
    }

    /// Wartet ohne laufenden Soloist, ohne Frist bis zum Ende der `Engine`. Befehle werden abgelehnt statt
    /// aufgehoben: Ein „Play“ soll nicht 30 s später losgehen. `false` = beenden.
    async fn idle(&mut self, wait: Option<Duration>) -> bool {
        let mut stop = self.stop.clone();
        let wake = async {
            match wait {
                Some(wait) => sleep(wait).await,
                None => std::future::pending().await,
            }
        };
        tokio::pin!(wake);
        if self.unsent.take().is_some() {
            self.reject();
        }
        loop {
            tokio::select! {
                () = stopped(&mut stop) => return false,
                () = &mut wake => return true,
                Some(_) = self.cmds.recv() => self.reject(),
            }
        }
    }
    fn reject(&self) {
        self.emit(EngineEvent::Rejected(lite_core::text::t().e_soloist_off.into()));
    }

    /// Ein Prozess von Start bis Ende. Danach läuft er sicher nicht mehr.
    async fn run_once(&mut self) -> End {
        if !self.cfg.exe.is_file() {
            return End::Missing;
        }
        if self.prepare().await.is_err() {
            return End::Crashed;
        }
        let mut soloist = match process::spawn(&self.cfg, self.state.playback.volume) {
            Ok(soloist) => soloist,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return End::Missing,
            Err(_) => return End::Crashed,
        };
        self.emit(EngineEvent::Started { pid: soloist.pid });
        let end = self.serve(&mut soloist).await;
        // Nach einem Exit schlägt das fehl, und genau dann ist es egal.
        let _ = soloist.child.kill().await;
        end
    }

    /// Ordner anlegen und alte Port-Dateien löschen. Bliebe eine liegen, verbänden wir uns mit einem fremden Port.
    async fn prepare(&self) -> io::Result<()> {
        tokio::fs::create_dir_all(&self.cfg.data_dir).await?;
        tokio::fs::create_dir_all(&self.cfg.cache_dir).await?;
        for file in ["ws.port", "ws.addr"] {
            match tokio::fs::remove_file(self.cfg.data_dir.join(file)).await {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        Ok(())
    }

    /// Verbindet, solange der Prozess lebt, notfalls mehrmals.
    async fn serve(&mut self, soloist: &mut Soloist) -> End {
        let mut stop = self.stop.clone();
        let mut flaps = 0;
        loop {
            let socket = tokio::select! {
                () = stopped(&mut stop) => return End::Stopped,
                end = exited(soloist) => return end,
                socket = timeout(self.timing.connect, self.connect()) => socket,
            };
            let Ok(socket) = socket else { return End::Crashed };
            let since = Instant::now();
            match self.talk(soloist, socket).await {
                Link::Stopped => return End::Stopped,
                Link::Exited(end) => return end,
                Link::Lost if since.elapsed() > Duration::from_secs(10) => flaps = 0,
                Link::Lost => flaps += 1,
            }
            if flaps > MAX_FLAPS {
                return End::Crashed;
            }
            // Beim Absturz reißt oft zuerst die Verbindung ab. Die Pause lässt `exited` den Grund sehen.
            tokio::select! {
                () = stopped(&mut stop) => return End::Stopped,
                end = exited(soloist) => return end,
                () = sleep(Duration::from_millis(50 << flaps)) => {}
            }
        }
    }

    /// Versucht es, bis es klappt. Die Frist setzt der Aufrufer.
    async fn connect(&self) -> Socket {
        loop {
            // Jedes Mal neu lesen: Die Datei kann beim ersten Blick halb geschrieben sein.
            if let Some(port) = self.port().await
                && let Ok(socket) = open(port).await
            {
                return socket;
            }
            sleep(Duration::from_millis(50)).await;
        }
    }
    async fn port(&self) -> Option<u16> {
        let read = |file| tokio::fs::read_to_string(self.cfg.data_dir.join(file));
        let port = read("ws.port").await.ok()?.trim().parse().ok().filter(|p| *p != 0)?;
        // Hört Soloist entgegen unserer Vorgabe auf einer anderen Adresse, reden wir nicht mit ihm.
        read("ws.addr").await.map_or(true, |addr| addr.trim() == "127.0.0.1").then_some(port)
    }

    /// Eine Verbindung von `auth_state` bis zum Abriss.
    async fn talk(&mut self, soloist: &mut Soloist, mut socket: Socket) -> Link {
        let mut stop = self.stop.clone();
        // Soloist meldet sich zuerst mit `auth_state`. Vorher weiß er mit Befehlen nichts anzufangen.
        let mut greeted = false;
        let mut logged_in = false;
        loop {
            if greeted && let Some(cmd) = self.unsent.take() {
                for text in protocol::commands(&cmd) {
                    if socket.send(Message::text(text)).await.is_err() {
                        self.unsent = Some(cmd);
                        return Link::Lost;
                    }
                }
            }
            tokio::select! {
                () = stopped(&mut stop) => {
                    self.farewell(soloist, socket).await;
                    return Link::Stopped;
                }
                end = exited(soloist) => return Link::Exited(end),
                Some(cmd) = self.cmds.recv(), if greeted => self.unsent = Some(cmd),
                message = socket.next() => {
                    let text = match message {
                        Some(Ok(Message::Text(text))) => text,
                        Some(Ok(Message::Close(_)) | Err(_)) | None => return Link::Lost,
                        Some(Ok(_)) => continue,
                    };
                    for event in self.state.apply(&text, now_ms()) {
                        greeted |= matches!(event, EngineEvent::Auth { .. });
                        self.emit(event);
                    }
                    // Nach dem Koppeln kommt nur `auth_state`, und die Warteschlange kommt nie von selbst.
                    if greeted && self.state.logged_in && !logged_in {
                        let queue = protocol::commands(&EngineCmd::RefreshQueue);
                        for text in std::iter::once(protocol::get_state()).chain(queue) {
                            if socket.send(Message::text(text)).await.is_err() {
                                return Link::Lost;
                            }
                        }
                    }
                    logged_in = self.state.logged_in;
                }
            }
        }
    }

    /// Letzte Befehle senden, das Gerät abgeben und kurz auf ein eigenes Ende warten. Einen Befehl zum
    /// Beenden kennt Soloist nicht; bleibt er da, tötet ihn `run_once`.
    async fn farewell(&mut self, soloist: &mut Soloist, mut socket: Socket) {
        let mut texts = vec![];
        while let Some(cmd) = self.unsent.take().or_else(|| self.cmds.try_recv().ok()) {
            texts.extend(protocol::commands(&cmd));
        }
        if self.state.playback.here {
            texts.push(protocol::deactivate());
        }
        let goodbye = async {
            for text in texts {
                socket.send(Message::text(text)).await.ok()?;
            }
            socket.close(None).await.ok()?;
            soloist.child.wait().await.ok()
        };
        let _ = timeout(self.timing.grace, goodbye).await;
    }
}

async fn exited(soloist: &mut Soloist) -> End {
    match soloist.child.wait().await {
        Ok(status) if status.code() == Some(EXPIRED) => End::Expired,
        _ => End::Crashed,
    }
}

/// Nur 127.0.0.1: Die Schnittstelle kennt keine Anmeldung.
async fn open(port: u16) -> Result<Socket, Box<dyn std::error::Error + Send + Sync>> {
    const LIMIT: usize = 8 << 20;
    let config = WebSocketConfig::default().max_message_size(Some(LIMIT)).max_frame_size(Some(LIMIT));
    let handshake = async {
        let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
        let (socket, _) = client_async_with_config(format!("ws://127.0.0.1:{port}/"), stream, Some(config)).await?;
        Ok(socket)
    };
    timeout(Duration::from_secs(5), handshake).await?
}
