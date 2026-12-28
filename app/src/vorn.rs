//! Kam das Fenster nach vorn, weil jemand es wollte, oder nur, weil davor eines wegfiel?
//!
//! Wird ein anderes Programm minimiert oder geschlossen, gibt Windows den Fokus an das nächste Fenster weiter. Das ist
//! kein Grund, die Ruheansicht zu beenden.
use std::cell::RefCell;
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook},
        WindowsAndMessaging::{
            EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZESTART, GWL_STYLE, GetForegroundWindow, GetWindowLongPtrW,
            IsWindowVisible, WINEVENT_OUTOFCONTEXT, WS_CAPTION,
        },
    },
};

/// So lange nach dem Minimieren kann der Fokus noch weiterwandern.
const FALL_MS: u32 = 500;

#[derive(Default)]
struct Front {
    own: isize,
    /// Zuletzt vorn: ein anderes Programmfenster. Startmenü, Taskleiste und Alt+Tab zählen nicht, sonst 0.
    before: isize,
    minimized_at: Option<u32>,
    /// Windows hat gemeldet, dass wir vorn sind.
    here: bool,
    fell: bool,
}
impl Front {
    fn minimized(&mut self, h: isize, at: u32) {
        if h != self.own {
            self.minimized_at = Some(at);
        }
    }
    fn foreground(&mut self, h: isize, at: u32, program: impl Fn(isize) -> bool, visible: impl Fn(isize) -> bool) {
        self.here = h == self.own;
        if self.here {
            let just = self.minimized_at.is_some_and(|m| at.wrapping_sub(m) < FALL_MS);
            self.fell = just || self.before != 0 && !visible(self.before);
            self.before = 0;
        } else {
            self.fell = false;
            self.before = if program(h) { h } else { 0 };
        }
    }
}
thread_local! {
    static FRONT: RefCell<Front> = RefCell::default();
}

/// Einmal auf dem Thread des Fensters aufrufen; dort kommen auch die Meldungen an.
pub fn watch(hwnd: isize) {
    // SAFETY: `listen` lebt so lange wie das Programm, die Haken bleiben bis zu dessen Ende.
    unsafe {
        for e in [EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZESTART] {
            SetWinEventHook(e, e, std::ptr::null_mut(), Some(listen), 0, 0, WINEVENT_OUTOFCONTEXT);
        }
        let here = GetForegroundWindow() as isize == hwnd;
        FRONT.set(Front { own: hwnd, here, ..Front::default() });
    }
}
/// `true`: Den Fokus hat uns niemand gegeben. Auch solange Windows den Wechsel noch nicht gemeldet hat.
pub fn fell_to_us() -> bool {
    FRONT.with_borrow(|f| f.own != 0 && (f.fell || !f.here))
}
unsafe extern "system" fn listen(_: HWINEVENTHOOK, event: u32, h: HWND, object: i32, _: i32, _: u32, at: u32) {
    // Nur das Fenster selbst, keine Teile davon
    if object != 0 {
        return;
    }
    FRONT.with_borrow_mut(|f| {
        if event == EVENT_SYSTEM_MINIMIZESTART {
            f.minimized(h as isize, at);
        } else {
            // SAFETY: reine Abfragen; ein ungültiges Handle liefert 0.
            let program =
                |h: isize| unsafe { GetWindowLongPtrW(h as HWND, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION };
            let visible = |h: isize| unsafe { IsWindowVisible(h as HWND) != 0 };
            f.foreground(h as isize, at, program, visible);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    const OWN: isize = 1;
    const APP: isize = 2;
    const SHELL: isize = 3;
    fn front(f: &mut Front, h: isize, at: u32, visible: bool) {
        f.foreground(h, at, |h| h != SHELL, |_| visible);
    }
    fn start() -> Front {
        let mut f = Front { own: OWN, ..Front::default() };
        front(&mut f, APP, 1000, true);
        f
    }
    #[test]
    fn minimieren_und_schliessen_geben_den_fokus_nur_weiter() {
        let mut f = start();
        f.minimized(APP, 5000);
        front(&mut f, OWN, 5010, true);
        assert!(f.fell);
        // Über den Knopf in der Taskleiste: Sie ist kurz selbst vorn.
        let mut f = start();
        front(&mut f, SHELL, 4900, true);
        f.minimized(APP, 5000);
        front(&mut f, OWN, 5010, true);
        assert!(f.fell);
        let mut f = start();
        front(&mut f, OWN, 5000, false);
        assert!(f.fell, "geschlossen");
        // Der Zähler von Windows läuft nach 49 Tagen über.
        let mut f = start();
        f.minimized(APP, u32::MAX - 5);
        front(&mut f, OWN, 10, true);
        assert!(f.fell);
    }
    #[test]
    fn klick_und_alt_tab_sind_absicht() {
        let mut f = start();
        front(&mut f, OWN, 5000, true);
        assert!(f.here && !f.fell);
        // Alt+Tab blendet sein eigenes Fenster aus, bevor wir an der Reihe sind.
        let mut f = start();
        front(&mut f, SHELL, 5000, true);
        front(&mut f, OWN, 5200, false);
        assert!(!f.fell);
        // Erst minimiert, später geholt
        let mut f = start();
        f.minimized(APP, 5000);
        front(&mut f, SHELL, 5010, true);
        front(&mut f, OWN, 6000, true);
        assert!(!f.fell);
        // Das eigene Fenster minimiert und zurückgeholt
        let mut f = start();
        f.minimized(OWN, 5000);
        front(&mut f, OWN, 5100, true);
        assert!(!f.fell);
    }
}
