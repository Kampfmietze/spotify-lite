//! Startet Spotifys Player „Soloist“ als Kindprozess, steuert ihn über seine lokale
//! WebSocket-Schnittstelle und meldet Ereignisse über die `Sink`.
mod process;
mod protocol;
mod supervisor;
#[cfg(test)]
mod tests;
mod version;

pub use process::save_key;
pub use version::build_date;

use saite_core::{EngineCmd, Sink};
use std::{path::PathBuf, sync::mpsc as std_mpsc, time::Duration};
use tokio::{
    runtime::Handle,
    sync::{mpsc, watch},
};

pub struct EngineConfig {
    pub exe: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    /// Anfangslautstärke, 0..=100
    pub volume: u8,
}

/// Drop beendet Soloist und wartet darauf höchstens `DROP_WAIT`.
pub struct Engine {
    cmds: mpsc::UnboundedSender<EngineCmd>,
    stop: watch::Sender<bool>,
    /// Schließt sich, sobald der Aufseher fertig ist. Der Mutex macht `Engine` nur `Sync`.
    done: std::sync::Mutex<std_mpsc::Receiver<()>>,
}

const DROP_WAIT: Duration = Duration::from_secs(2);

impl Engine {
    pub fn start(rt: &Handle, cfg: EngineConfig, sink: Sink) -> Engine {
        Self::start_with(rt, cfg, sink, supervisor::Timing::default())
    }
    fn start_with(rt: &Handle, cfg: EngineConfig, sink: Sink, timing: supervisor::Timing) -> Engine {
        let (cmds, cmd_rx) = mpsc::unbounded_channel();
        let (stop, stop_rx) = watch::channel(false);
        let (done_tx, done) = std_mpsc::channel();
        rt.spawn(async move {
            supervisor::run(cfg, sink, cmd_rx, stop_rx, timing).await;
            drop(done_tx);
        });
        Engine { cmds, stop, done: std::sync::Mutex::new(done) }
    }
    /// Blockiert nie. Solange Soloist noch startet, warten Befehle; läuft er nicht, kommt `Rejected` zurück.
    /// Nach `Shutdown` folgt kein Ereignis mehr.
    pub fn send(&self, cmd: EngineCmd) {
        if cmd == EngineCmd::Shutdown {
            self.stop.send_replace(true);
        } else {
            // Schlägt nur fehl, wenn schon beendet wurde.
            let _ = self.cmds.send(cmd);
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop.send_replace(true);
        // In einem Tokio-Thread darf nichts blockieren. Dort räumt der Aufseher allein auf,
        // und endet die App vorher, beendet das Job-Objekt Soloist.
        if Handle::try_current().is_err()
            && let Ok(done) = self.done.get_mut()
        {
            let _ = done.recv_timeout(DROP_WAIT);
        }
    }
}
