//! Kleine Windows-Aufrufe: eine Instanz, Animationseffekte, Sichtbarkeit.
use std::{
    sync::atomic::{AtomicBool, AtomicIsize, Ordering},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, FILETIME, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
    },
    Globalization::GetUserDefaultUILanguage,
    Graphics::Dwm::{
        DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW, DWMWA_CLOAKED, DWMWA_SYSTEMBACKDROP_TYPE, DwmGetWindowAttribute,
        DwmSetWindowAttribute,
    },
    System::{
        LibraryLoader::GetModuleHandleW,
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2},
        Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW},
        Threading::{CreateMutexW, GetCurrentProcess, GetProcessTimes, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE},
    },
    UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
    UI::Shell::{DefSubclassProc, SetCurrentProcessExplicitAppUserModelID, SetWindowSubclass},
    UI::WindowsAndMessaging::{
        DefWindowProcW, FindWindowW, GA_ROOT, GetAncestor, GetSystemMetrics, GetWindowRect, ICON_BIG, ICON_SMALL,
        IMAGE_ICON, IsIconic, LR_SHARED, LoadImageW, MB_ICONINFORMATION, MB_OK, MessageBoxW, RegisterWindowMessageW,
        SM_CXICON, SM_CXSCREEN, SM_CXSMICON, SM_CXVIRTUALSCREEN, SM_XVIRTUALSCREEN, SPI_GETCLIENTAREAANIMATION,
        SW_RESTORE, SendMessageW, SetForegroundWindow, ShowWindow, SystemParametersInfoW, WM_NCACTIVATE, WM_SETICON,
        WindowFromPoint,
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
/// Kantenlänge eines großen Symbols bei der Skalierung dieses Fensters
pub fn icon_px(hwnd: isize) -> i32 {
    // SAFETY: reine Abfragen; ein ungültiges Handle liefert 0.
    unsafe { GetSystemMetricsForDpi(SM_CXICON, GetDpiForWindow(hwnd as HWND).max(96)) }.max(16)
}
/// Nummer einer Nachricht, die Windows unter diesem Namen verschickt
pub fn message(name: &str) -> u32 {
    // SAFETY: nullterminierter Puffer, der den Aufruf überlebt
    unsafe { RegisterWindowMessageW(wide(name).as_ptr()) }
}
/// Sprache der Windows-Oberfläche
pub fn language() -> lite_core::Lang {
    // SAFETY: reine Abfrage ohne Zeiger
    lite_core::Lang::from_windows(unsafe { GetUserDefaultUILanguage() })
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
static INSTANCE: AtomicIsize = AtomicIsize::new(0);
/// Kurz vor dem Ende: Ab jetzt darf eine neue Instanz starten.
pub fn release_instance() {
    let h = INSTANCE.swap(0, Ordering::Relaxed);
    if h != 0 {
        // SAFETY: Das Handle stammt aus `first_instance` und wird genau einmal geschlossen.
        unsafe { CloseHandle(h as _) };
    }
}
/// Hat das Setup die App eingerichtet, zeigt Windows unter „Installierte Apps“ dessen Version. Nach einem Wechsel stimmt
/// sie sonst nicht mehr.
pub fn note_version(v: &str) {
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{6E0B7C52-3F0D-4C1B-9B7E-51D0A2C4E8F3}_is1");
    let (name, v) = (wide("DisplayVersion"), wide(v));
    let none = std::ptr::null_mut();
    // SAFETY: nullterminierte Puffer, die beide Aufrufe überleben; die Länge zählt Bytes samt Nullzeichen.
    unsafe {
        if RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, none, none.cast(), none.cast())
            == 0
        {
            let len = size_of_val(v.as_slice()) as u32;
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, v.as_ptr().cast(), len);
        }
    }
}
/// `false`: Spotify Lite läuft schon und wurde nach vorn geholt.
pub fn first_instance(title: &str) -> bool {
    // SAFETY: Alle Zeiger zeigen auf nullterminierte Puffer, die den Aufruf überleben. Der Mutex bleibt absichtlich offen.
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, wide("Local\\Spotify-Lite-eine-Instanz").as_ptr());
        INSTANCE.store(h as isize, Ordering::Relaxed);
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
/// Diese leere Datei legt das Setup neben die exe, wenn „An Taskleiste anheften“ gewählt war. Anfragen darf nur die App
/// selbst, nicht das Setup.
fn pin_note() -> Option<std::path::PathBuf> {
    std::env::current_exe().ok().map(|e| e.with_file_name("anheften")).filter(|p| p.is_file())
}
pub fn wants_pin() -> bool {
    pin_note().is_some()
}
/// Windows fragt selbst noch einmal nach. Ist die App schon angeheftet, passiert nichts. Braucht den UI-Thread und ein
/// Fenster im Vordergrund. Ging die Anfrage nicht hinaus, bleibt die Datei für den nächsten Start liegen.
pub fn ask_to_pin() {
    let asked = windows::UI::Shell::TaskbarManager::GetDefault()
        .and_then(|t| Ok(t.IsPinningAllowed()? && t.RequestPinCurrentAppAsync().is_ok()));
    if let (Ok(true), Some(p)) = (asked, pin_note()) {
        let _ = std::fs::remove_file(p);
    }
}
/// Platz für ein Fenster auf einem Bildschirm rechts oder links neben dem Hauptbildschirm.
pub fn side_screen() -> Option<[f32; 2]> {
    // SAFETY: reine Abfragen ohne Zeiger
    let (main, left, all) = unsafe {
        (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN))
    };
    let x = if left + all > main {
        main
    } else if left < 0 {
        left
    } else {
        return None;
    };
    Some([x as f32 + 120.0, 80.0])
}
pub fn animations_on() -> bool {
    let mut on: i32 = 1;
    // SAFETY: `on` ist der erwartete BOOL-Ausgabepuffer.
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    on != 0
}
/// Sind die Transparenzeffekte in Windows eingeschaltet?
pub fn transparency_on() -> bool {
    personal("EnableTransparency", true)
}
/// Ist die Taskleiste hell?
pub fn light_taskbar() -> bool {
    personal("SystemUsesLightTheme", false)
}
/// Ein Schalter aus „Personalisierung“. Fehlt er, gilt `default`.
fn personal(name: &str, default: bool) -> bool {
    let (mut on, mut len) = (u32::from(default), 4u32);
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    // SAFETY: nullterminierte Namen, `on` fasst genau die vier Byte eines DWORD und bleibt sonst, wie es ist.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut on).cast(),
            &raw mut len,
        )
    };
    on != 0
}
/// Legt den weichgezeichneten Desktop hinter das Fenster (Acryl). `false`: Dieses Windows kann es nicht.
///
/// Ohne Fokus macht Windows daraus eine graue Fläche, und gerade dann läuft die Ruheansicht. Deshalb bleibt der
/// Rahmen für Windows immer aktiv; ob das Fenster wirklich vorn ist, erfährt winit trotzdem.
pub fn acrylic(hwnd: isize) -> bool {
    let h = hwnd as HWND;
    // SAFETY: Das Fenster gehört diesem Thread und `stay_active` lebt so lange wie das Programm.
    unsafe {
        if !set_backdrop(h, true) || SetWindowSubclass(h, Some(stay_active), 1, 0) == 0 {
            return false;
        }
        DefWindowProcW(h, WM_NCACTIVATE, 1, -1);
    }
    true
}
/// Bei „Aus“ muss Windows nichts weichzeichnen.
pub fn show_acrylic(hwnd: isize, on: bool) {
    // SAFETY: wie in `acrylic`
    unsafe { set_backdrop(hwnd as HWND, on) };
}
/// # Safety
/// `h` muss ein Fenster dieses Threads sein.
unsafe fn set_backdrop(h: HWND, on: bool) -> bool {
    let kind = if on { DWMSBT_TRANSIENTWINDOW } else { DWMSBT_NONE };
    // SAFETY: `kind` ist der erwartete Wert mit seiner Größe.
    unsafe {
        DwmSetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE as u32, (&raw const kind).cast(), size_of_val(&kind) as u32)
            >= 0
    }
}
unsafe extern "system" fn stay_active(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    // SAFETY: Windows ruft uns mit gültigen Werten auf, wir reichen sie weiter.
    unsafe {
        let r = DefSubclassProc(h, m, w, l);
        if m == WM_NCACTIVATE && w == 0 {
            DefWindowProcW(h, WM_NCACTIVATE, 1, -1);
        }
        r
    }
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
