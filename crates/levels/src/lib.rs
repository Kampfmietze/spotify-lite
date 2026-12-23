//! Pegel eines einzelnen Prozesses und daraus die Bewegung der Soundbar.
//!
//! [`Wave`] ist die reine Formel aus docs/STYLE.md, [`Meter`] speist sie aus dem Mitschnitt.
//! Punkte daraus machen (Faktor 11, Abfall mit dem Abstand) ist Sache des Zeichnens.

mod capture;
mod wave;

pub use capture::Meter;
pub use wave::{HIST, SILENCE_DB, Snapshot, Wave, rms_db, undo_volume};
