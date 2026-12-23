//! Kleine Windows-Aufrufe: eine Instanz, Animationseffekte, Sichtbarkeit.
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, POINT, RECT},
    System::Threading::CreateMutexW,
    UI::WindowsAndMessaging::{
        FindWindowW, GA_ROOT, GetAncestor, GetWindowRect, IsIconic, SPI_GETCLIENTAREAANIMATION, SW_RESTORE, SetForegroundWindow,
        ShowWindow, SystemParametersInfoW, WindowFromPoint,
    },
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
/// `false`: Saite läuft schon und wurde nach vorn geholt.
pub fn first_instance(title: &str) -> bool {
    // SAFETY: Alle Zeiger zeigen auf nullterminierte Puffer, die den Aufruf überleben. Der Mutex bleibt absichtlich offen.
    unsafe {
        CreateMutexW(std::ptr::null(), 0, wide("Local\\Saite-eine-Instanz").as_ptr());
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        // Mit Fensterklasse suchen, sonst träfe es auch einen Explorer-Ordner namens „saite“.
        let w = FindWindowW(wide("Window Class").as_ptr(), wide(title).as_ptr());
        if !w.is_null() {
            if IsIconic(w) != 0 {
                ShowWindow(w, SW_RESTORE);
            }
            SetForegroundWindow(w);
        }
        false
    }
}
pub fn animations_on() -> bool {
    let mut on: i32 = 1;
    // SAFETY: `on` ist der erwartete BOOL-Ausgabepuffer.
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    on != 0
}
/// Liegt an fünf Stellen des Fensters etwas anderes obenauf, gilt es als verdeckt.
pub fn covered(hwnd: isize) -> bool {
    let h = hwnd as HWND;
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: Nur Abfragen; ein ungültiges Handle liefert 0.
    unsafe {
        if IsIconic(h) != 0 {
            return true;
        }
        if GetWindowRect(h, &raw mut r) == 0 {
            return false;
        }
        let (w, t) = (r.right - r.left, r.bottom - r.top);
        [(50, 50), (4, 6), (96, 6), (4, 94), (96, 94)].iter().all(|(x, y)| {
            let top = WindowFromPoint(POINT { x: r.left + w * x / 100, y: r.top + t * y / 100 });
            top.is_null() || GetAncestor(top, GA_ROOT) != h
        })
    }
}
