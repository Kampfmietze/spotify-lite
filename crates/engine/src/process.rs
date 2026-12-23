//! Alles, was `soloist.exe` startet: Aufruf, Job-Objekt, Schlüssel und Versionsabfrage.
use crate::EngineConfig;
use lite_core::{Fault, SecretText};
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
    path::Path,
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWriteExt},
    process::{Child, Command},
};
use windows_sys::Win32::System::{
    JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
    },
    Threading::CREATE_NO_WINDOW,
};

/// Exit-Code, mit dem ein abgelaufener Build endet.
pub const EXPIRED: i32 = 10;
const KEY_WAIT: Duration = Duration::from_secs(15);

/// Laufender Soloist. Wird er fallen gelassen, endet der Prozess.
pub struct Soloist {
    pub child: Child,
    pub pid: u32,
    /// Das einzige Handle auf den Job: Schließt es sich, auch durch einen Absturz der App, beendet Windows Soloist.
    _job: OwnedHandle,
}

fn command(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.creation_flags(CREATE_NO_WINDOW).kill_on_drop(true).stdin(Stdio::null());
    cmd
}

pub fn spawn(cfg: &EngineConfig, volume: u8) -> io::Result<Soloist> {
    let mut child = command(&cfg.exe)
        .args(["--device-name", "Spotify Lite", "--ws", "127.0.0.1:0", "--cache-size", "512"])
        .args(["--initial-volume", &volume.min(100).to_string()])
        .arg("--data-dir")
        .arg(&cfg.data_dir)
        .arg("--cache-dir")
        .arg(&cfg.cache_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let gone = || io::Error::other("Soloist endete sofort");
    let pid = child.id().ok_or_else(gone)?;
    let job = contain(child.raw_handle().ok_or_else(gone)?)?;
    drain(child.stdout.take());
    drain(child.stderr.take());
    Ok(Soloist { child, pid, _job: job })
}

/// Leert die Ausgabe, damit Soloist nie an einer vollen Pipe hängt. Sie könnte Geheimnisse enthalten
/// und wird deshalb nirgends abgelegt.
fn drain(pipe: Option<impl AsyncRead + Unpin + Send + 'static>) {
    if let Some(mut pipe) = pipe {
        tokio::spawn(async move { tokio::io::copy(&mut pipe, &mut tokio::io::sink()).await });
    }
}

/// Steckt den Prozess in einen neuen Job, der ihn beendet, sobald das zurückgegebene Handle zugeht.
fn contain(process: RawHandle) -> io::Result<OwnedHandle> {
    // SAFETY: Ohne Attribute und Namen entsteht ein neuer, privater Job.
    let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if job.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: Das Handle ist frisch und gehört sonst niemandem.
    let job = unsafe { OwnedHandle::from_raw_handle(job) };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: Klasse, Struktur und Größe passen zusammen; `limits` lebt über den Aufruf hinaus.
    let set = unsafe {
        SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        )
    };
    // SAFETY: `process` gehört dem Kind, das der Aufrufer noch hält.
    if set == 0 || unsafe { AssignProcessToJobObject(job.as_raw_handle(), process) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(job)
}

/// Ausgabe von `--version`, `None` bei jedem Fehler.
pub async fn version(exe: &Path, wait: Duration) -> Option<String> {
    let output = command(exe).arg("--version").output();
    let output = tokio::time::timeout(wait, output).await.ok()?.ok()?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Legt den Schlüssel mit `setup-api-key` in Soloists Datenordner ab. Er geht nur über stdin, denn Argumente
/// sieht jeder Prozess. Soloist prüft ihn dabei nicht. Eine laufende `Engine` mit demselben Ordner vorher beenden.
pub async fn save_key(exe: &Path, data_dir: &Path, key: &SecretText) -> Result<(), Fault> {
    let other = |text: &str| Fault::Other(text.into());
    let key = key.0.trim();
    if key.is_empty() || key.len() > 4096 || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(other("Der Schlüssel ist leer oder enthält ungültige Zeichen."));
    }
    let failed = || other("Soloist konnte den Schlüssel nicht speichern.");
    if !exe.is_file() {
        return Err(Fault::SoloistMissing);
    }
    tokio::fs::create_dir_all(data_dir).await.map_err(|_| failed())?;
    let mut child = command(exe)
        .args(["setup-api-key", "--data-dir"])
        .arg(data_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| failed())?;
    let mut stdin = child.stdin.take().ok_or_else(failed)?;
    let run = async {
        let written = stdin.write_all(format!("{key}\n").as_bytes()).await;
        drop(stdin);
        (written, child.wait().await)
    };
    match tokio::time::timeout(KEY_WAIT, run).await {
        Ok((_, Ok(status))) if status.code() == Some(EXPIRED) => Err(Fault::SoloistExpired),
        Ok((Ok(()), Ok(status))) if status.success() => Ok(()),
        _ => Err(failed()),
    }
}
