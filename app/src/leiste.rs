//! Zurück, Play/Pause und Weiter in der Vorschau über dem Taskleistensymbol.
//!
//! Die Fensterprozedur merkt sich nur, was passiert ist, und weckt die App. Mit der Taskleiste spricht allein `sync`:
//! Solche Aufrufe können selbst wieder Nachrichten an das Fenster auslösen.
use crate::win;
use lite_core::*;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::{
    Foundation::HWND,
    System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    UI::{
        Shell::{
            ITaskbarList3, THB_FLAGS, THB_ICON, THB_TOOLTIP, THBF_DISABLED, THBF_ENABLED, THBN_CLICKED, THUMBBUTTON,
            TaskbarList,
        },
        WindowsAndMessaging::HICON,
    },
};
use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{CreateIcon, DestroyIcon, WM_COMMAND, WM_DPICHANGED, WM_SETTINGCHANGE},
    },
};

const KEYS: [MediaKey; 3] = [MediaKey::Prev, MediaKey::Toggle, MediaKey::Next];
/// Nummer des ersten Knopfs
const FIRST: usize = 100;

struct Hook {
    sink: Sink,
    ctx: egui::Context,
    /// Nachricht „TaskbarButtonCreated“: Erst danach nimmt die Taskleiste Knöpfe an, nach einem Neustart des Explorers
    /// wieder von vorn.
    created: u32,
    new_button: AtomicBool,
    /// Farbe oder Skalierung kann sich geändert haben.
    stale: AtomicBool,
}

#[derive(Clone, Copy, PartialEq)]
struct Look {
    ready: bool,
    on: bool,
    lang: Lang,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Shape {
    Prev,
    Play,
    Pause,
    Next,
}

pub struct Bar {
    hwnd: isize,
    hook: &'static Hook,
    list: Option<ITaskbarList3>,
    shown: Option<Look>,
    icons: Option<Icons>,
}

impl Bar {
    pub fn new(hwnd: isize, ctx: egui::Context, sink: Sink) -> Self {
        // Bleibt bis zum Ende des Programms, so lange wie das Fenster.
        let hook: &'static Hook = Box::leak(Box::new(Hook {
            sink,
            ctx,
            created: win::message("TaskbarButtonCreated"),
            new_button: AtomicBool::new(false),
            stale: AtomicBool::new(false),
        }));
        // SAFETY: Das Fenster gehört diesem Thread, `hook` lebt länger als es.
        unsafe { SetWindowSubclass(hwnd as _, Some(listen), 1, std::ptr::from_ref(hook) as usize) };
        Self { hwnd, hook, list: None, shown: None, icons: None }
    }
    /// Gleicht die Knöpfe mit der Wiedergabe ab. Ohne Änderung kostet das nichts.
    pub fn sync(&mut self, p: &Playback) {
        let look = Look { ready: p.track.is_some(), on: p.on(), lang: text::lang() };
        let new = self.hook.new_button.swap(false, Ordering::Relaxed);
        let stale = self.hook.stale.swap(false, Ordering::Relaxed);
        if new {
            // SAFETY: winit hat COM auf diesem Thread schon gestartet.
            self.list = unsafe {
                CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)
                    .and_then(|l: ITaskbarList3| l.HrInit().map(|()| l))
                    .ok()
            };
        }
        let Some(list) = &self.list else { return };
        let mut old = None;
        if new || stale {
            let style = (win::icon_px(self.hwnd), win::light_taskbar());
            if self.icons.as_ref().is_none_or(|i| i.style != style) {
                old = self.icons.replace(Icons::new(style));
                self.shown = None;
            }
        }
        if !new && self.shown == Some(look) {
            return;
        }
        let Some(icons) = &self.icons else { return };
        let buttons = icons.buttons(look);
        let h = HWND(self.hwnd as _);
        // SAFETY: gültiges Fenster dieses Threads; Symbole und Knöpfe überleben den Aufruf.
        let done =
            unsafe { if new { list.ThumbBarAddButtons(h, &buttons) } else { list.ThumbBarUpdateButtons(h, &buttons) } };
        // Lehnt sie ab, ist der Explorer weg. Mit ihm kommt auch „TaskbarButtonCreated“ wieder.
        self.shown = done.is_ok().then_some(look);
        if done.is_err() {
            self.list = None;
        }
        // Die alten Symbole erst freigeben, wenn die Taskleiste die neuen hat.
        drop(old);
    }
}

unsafe extern "system" fn listen(
    h: windows_sys::Win32::Foundation::HWND,
    m: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    hook: usize,
) -> LRESULT {
    // SAFETY: `hook` stammt aus `Bar::new` und wird nie freigegeben.
    let hook = unsafe { &*(hook as *const Hook) };
    if m == WM_COMMAND
        && let Some(k) = clicked(w)
    {
        (hook.sink)(Event::Media(k));
        return 0;
    }
    if m == hook.created {
        hook.new_button.store(true, Ordering::Relaxed);
        hook.ctx.request_repaint();
    } else if matches!(m, WM_SETTINGCHANGE | WM_DPICHANGED) {
        hook.stale.store(true, Ordering::Relaxed);
        hook.ctx.request_repaint();
    }
    // SAFETY: Windows ruft uns mit gültigen Werten auf, wir reichen sie weiter.
    unsafe { DefSubclassProc(h, m, w, l) }
}
fn clicked(w: WPARAM) -> Option<MediaKey> {
    if (w >> 16) & 0xFFFF != THBN_CLICKED as usize {
        return None;
    }
    KEYS.get((w & 0xFFFF).checked_sub(FIRST)?).copied()
}

struct Icons {
    /// Kantenlänge und helle Taskleiste
    style: (i32, bool),
    prev: HICON,
    play: HICON,
    pause: HICON,
    next: HICON,
}
impl Icons {
    fn new(style: (i32, bool)) -> Self {
        let icon = |s| {
            let (px, light) = style;
            let color = bgra(s, px as usize, if light { 0 } else { 255 });
            // Durchsichtig macht der Alphakanal; die alte Maske bleibt leer. Ihre Zeilen sind auf 16 Bit aufgefüllt.
            let mask = vec![0u8; (px as usize).div_ceil(16) * 2 * px as usize];
            // SAFETY: Beide Puffer haben genau die Größe, die `px` verlangt.
            HICON(unsafe { CreateIcon(std::ptr::null_mut(), px, px, 1, 32, mask.as_ptr(), color.as_ptr()) })
        };
        Self {
            style,
            prev: icon(Shape::Prev),
            play: icon(Shape::Play),
            pause: icon(Shape::Pause),
            next: icon(Shape::Next),
        }
    }
    fn buttons(&self, look: Look) -> [THUMBBUTTON; 3] {
        let t = text::t();
        let middle = if look.on { (self.pause, t.pause) } else { (self.play, t.play) };
        let mut n = FIRST as u32;
        [(self.prev, t.prev), middle, (self.next, t.next)].map(|(icon, tip)| {
            let mut b = THUMBBUTTON {
                dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
                iId: n,
                hIcon: icon,
                dwFlags: if look.ready { THBF_ENABLED } else { THBF_DISABLED },
                ..Default::default()
            };
            n += 1;
            // Das letzte Zeichen bleibt immer null.
            let room = b.szTip.len() - 1;
            for (to, c) in b.szTip[..room].iter_mut().zip(tip.encode_utf16()) {
                *to = c;
            }
            b
        })
    }
}
impl Drop for Icons {
    fn drop(&mut self) {
        for i in [self.prev, self.play, self.pause, self.next] {
            // SAFETY: selbst erzeugt und genau einmal freigegeben
            unsafe { DestroyIcon(i.0) };
        }
    }
}

/// Liegt der Punkt (0..1) in der Form?
fn inside(s: Shape, x: f32, y: f32) -> bool {
    let bar = |a: f32, b: f32| (a..b).contains(&x) && (0.14..0.86).contains(&y);
    let triangle = |a: f32, b: f32| (a..b).contains(&x) && (y - 0.5).abs() < 0.38 * (b - x) / (b - a);
    match s {
        Shape::Play => triangle(0.2, 0.88),
        Shape::Pause => bar(0.2, 0.41) || bar(0.59, 0.8),
        Shape::Next => triangle(0.14, 0.74) || bar(0.74, 0.86),
        Shape::Prev => inside(Shape::Next, 1.0 - x, y),
    }
}
/// Einfarbig mit weichen Kanten: 8 × 8 Stellen je Bildpunkt.
fn bgra(s: Shape, px: usize, ink: u8) -> Vec<u8> {
    const N: usize = 8;
    let at = |i: usize, k: usize| (i as f32 + (k as f32 + 0.5) / N as f32) / px as f32;
    (0..px * px)
        .flat_map(|i| {
            let hits = (0..N * N).filter(|k| inside(s, at(i % px, k % N), at(i / px, k / N))).count();
            [ink, ink, ink, (hits * 255 / (N * N)) as u8]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn klick_kommt_beim_richtigen_knopf_an() {
        let w = |code: u32, id: usize| ((code as usize) << 16) | id;
        assert_eq!([0, 1, 2].map(|n| clicked(w(THBN_CLICKED, FIRST + n))), KEYS.map(Some));
        assert_eq!(clicked(w(THBN_CLICKED, FIRST + 3)), None);
        assert_eq!(clicked(w(THBN_CLICKED, 0)), None);
        assert_eq!(clicked(w(0, FIRST)), None, "kein Knopf der Taskleiste");
    }
    #[test]
    fn symbole_sind_sichtbar_und_beruehren_den_rand_nicht() {
        for px in [16, 20, 24, 32, 48] {
            for s in [Shape::Prev, Shape::Play, Shape::Pause, Shape::Next] {
                let b = bgra(s, px, 255);
                let alpha = |x: usize, y: usize| b[(y * px + x) * 4 + 3];
                assert!(b.chunks(4).any(|p| p[3] == 255), "{s:?} {px}");
                for i in 0..px {
                    let edge = [alpha(i, 0), alpha(i, px - 1), alpha(0, i), alpha(px - 1, i)];
                    assert_eq!(edge, [0; 4], "{s:?} {px}");
                }
            }
        }
    }
}
