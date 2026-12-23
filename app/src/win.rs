//! Kleine Windows-Aufrufe: eine Instanz, Animationseffekte, Sichtbarkeit.
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, FILETIME, GetLastError, HWND, POINT, RECT},
    Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
    System::{
        LibraryLoader::GetModuleHandleW,
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2},
        Threading::{CreateMutexW, GetCurrentProcess, GetProcessTimes, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE},
    },
    UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
    UI::Shell::SetCurrentProcessExplicitAppUserModelID,
    UI::WindowsAndMessaging::{
        FindWindowW, GA_ROOT, GetAncestor, GetWindowRect, ICON_BIG, ICON_SMALL, IMAGE_ICON, IsIconic, LR_SHARED,
        LoadImageW, MB_ICONINFORMATION, MB_OK, MessageBoxW, SM_CXICON, SM_CXSMICON, SPI_GETCLIENTAREAANIMATION,
        SW_RESTORE, SendMessageW, SetForegroundWindow, ShowWindow, SystemParametersInfoW, WM_SETICON, WindowFromPoint,
    },
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
/// Dieselbe Kennung trägt die Verknüpfung im Startmenü. Daraus nimmt Windows Name und Symbol für Taskleiste und
/// Medienanzeige.
const APP_ID: &str = "SpotifyLite.Player";

pub fn set_app_id() {
    // SAFETY: nullterminierter Puffer, der den Aufruf überlebt
    unsafe { SetCurrentProcessExplicitAppUserModelID(wide(APP_ID).as_ptr()) };
}
/// Symbol für Fenster, Taskleiste und Alt+Tab aus der exe, in genau den Größen, die Windows für diese Skalierung
/// verlangt. Die Nummer 1 vergibt `winresource`.
pub fn set_icon(hwnd: isize) {
    let h = hwnd as HWND;
    // SAFETY: Das Fenster gehört diesem Thread; geteilte Symbole gibt Windows selbst frei.
    unsafe {
        let dpi = GetDpiForWindow(h).max(96);
        for (kind, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let px = GetSystemMetricsForDpi(metric, dpi);
            let icon = LoadImageW(GetModuleHandleW(std::ptr::null()), 1 as _, IMAGE_ICON, px, px, LR_SHARED);
            if !icon.is_null() {
                SendMessageW(h, WM_SETICON, kind as usize, icon as isize);
            }
        }
    }
}
/// Läuft gerade ein Programm, das diesen Mutex hält?
pub fn mutex_exists(name: &str) -> bool {
    // SAFETY: nullterminierter Name; das Handle wird sofort wieder geschlossen
    unsafe {
        let h = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(name).as_ptr());
        !h.is_null() && CloseHandle(h) != 0
    }
}
/// Ein Hinweis, bevor es ein eigenes Fenster gibt.
pub fn tell(title: &str, text: &str) {
    // SAFETY: zwei nullterminierte Puffer, die den Aufruf überleben
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide(title).as_ptr(), MB_OK | MB_ICONINFORMATION) };
}
/// `false`: Spotify Lite läuft schon und wurde nach vorn geholt.
pub fn first_instance(title: &str) -> bool {
    // SAFETY: Alle Zeiger zeigen auf nullterminierte Puffer, die den Aufruf überleben. Der Mutex bleibt absichtlich offen.
    unsafe {
        CreateMutexW(std::ptr::null(), 0, wide("Local\\Spotify-Lite-eine-Instanz").as_ptr());
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        // Mit Fensterklasse suchen, sonst träfe es auch einen Explorer-Ordner gleichen Namens.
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
/// Liegt überall im Fenster etwas anderes obenauf, gilt es als verdeckt. Geprüft wird ein Raster aus 48 Stellen.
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
        // Auf einem anderen virtuellen Desktop ist es da, aber nicht zu sehen.
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
        if cloaked != 0 {
            return true;
        }
        let (w, t) = (r.right - r.left, r.bottom - r.top);
        (0..48).all(|i| {
            let (x, y) = (i % 8, i / 8);
            let at = POINT { x: r.left + w * (2 * x + 1) / 16, y: r.top + t * (2 * y + 1) / 12 };
            let top = WindowFromPoint(at);
            top.is_null() || GetAncestor(top, GA_ROOT) != h
        })
    }
}
/// Ruft `then`, sobald das Fenster nicht mehr verdeckt ist. Läuft schon eine Wache, bleibt es bei der einen.
pub fn when_uncovered(hwnd: isize, then: impl Fn() + Send + 'static) {
    static WATCHING: AtomicBool = AtomicBool::new(false);
    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let watch = std::thread::Builder::new().name("wache".into()).stack_size(128 * 1024).spawn(move || {
        while covered(hwnd) {
            std::thread::sleep(Duration::from_millis(150));
        }
        WATCHING.store(false, Ordering::SeqCst);
        then();
    });
    if watch.is_err() {
        WATCHING.store(false, Ordering::SeqCst);
    }
}
/// Privater Arbeitssatz in Byte, dieselbe Zahl wie `WorkingSetPrivate`.
pub fn private_working_set() -> usize {
    let mut m = PROCESS_MEMORY_COUNTERS_EX2::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
    m.cb = size;
    // SAFETY: Die größere Struktur ist laut Doku erlaubt, `cb` nennt ihre Länge.
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut m).cast(), size) };
    m.PrivateWorkingSetSize
}
/// Bisher verbrauchte Rechenzeit in Sekunden.
pub fn cpu_seconds() -> f64 {
    let [mut a, mut b, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: vier gültige Ausgabepuffer
    unsafe { GetProcessTimes(GetCurrentProcess(), &raw mut a, &raw mut b, &raw mut kernel, &raw mut user) };
    let s = |f: FILETIME| ((u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)) as f64 / 1e7;
    s(kernel) + s(user)
}
