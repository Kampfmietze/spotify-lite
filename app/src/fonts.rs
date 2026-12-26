//! Schriften direkt aus Windows. Als Datei eingeblendet (mmap) zählen sie nicht zum privaten Speicher.
use egui::{Context, FontData, FontDefinitions, FontFamily};
use lite_core::Lang;
use lite_ui::widgets::{FONT_ICON, FONT_ICON_FILL, FONT_STRONG};
use std::{fs::File, sync::Arc};

fn map(file: &str) -> Option<&'static [u8]> {
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let f = File::open(format!("{dir}\\Fonts\\{file}")).ok()?;
    // SAFETY: Windows sperrt Systemschriften gegen Änderungen, solange sie benutzt werden.
    let m = unsafe { memmap2::Mmap::map(&f) }.ok()?;
    Some(Box::leak(Box::new(m)))
}

/// `wide`: auch chinesische, japanische, koreanische und indische Schrift und Emojis laden. Viele Zeichen teilen sich
/// Chinesisch und Japanisch, sehen aber verschieden aus: Die Schrift der gewählten Sprache kommt zuerst.
pub fn install(ctx: &Context, wide: bool, lang: Lang) {
    let mut d = FontDefinitions::empty();
    let mut text: Vec<String> = Vec::new();
    let mut strong: Vec<String> = Vec::new();
    let add = |d: &mut FontDefinitions, name: &str, bytes: &'static [u8]| {
        d.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    };
    if let Some(b) = map("SegUIVar.ttf") {
        add(&mut d, "segoe", b);
        text.push("segoe".into());
        strong.push("segoe".into());
    } else {
        // Windows 10: zwei Dateien statt einer variablen
        for (file, name, list) in [("segoeui.ttf", "segoe", &mut text), ("seguisb.ttf", "segoe-strong", &mut strong)] {
            if let Some(b) = map(file) {
                add(&mut d, name, b);
                list.push(name.into());
            }
        }
    }
    if wide {
        let mut files = ["YuGothM.ttc", "msyh.ttc", "malgun.ttf", "Nirmala.ttc", "seguisym.ttf", "seguiemj.ttf"];
        match lang {
            Lang::Zh => files.swap(0, 1),
            Lang::Ko => files.swap(0, 2),
            _ => {}
        }
        for file in files {
            if let Some(b) = map(file) {
                add(&mut d, file, b);
                text.push(file.into());
                strong.push(file.into());
            }
        }
    }
    add(&mut d, FONT_ICON, egui_phosphor_font(false));
    add(&mut d, FONT_ICON_FILL, egui_phosphor_font(true));
    d.families.insert(FontFamily::Monospace, text.clone());
    d.families.insert(FontFamily::Proportional, text);
    d.families.insert(FontFamily::Name(FONT_STRONG.into()), strong);
    d.families.insert(FontFamily::Name(FONT_ICON.into()), vec![FONT_ICON.into()]);
    d.families.insert(FontFamily::Name(FONT_ICON_FILL.into()), vec![FONT_ICON_FILL.into()]);
    ctx.set_fonts(d);
}
fn egui_phosphor_font(fill: bool) -> &'static [u8] {
    lite_ui::icon_font(fill)
}
/// Braucht dieser Text die großen Ersatzschriften?
pub fn needs_wide(s: &str) -> bool {
    s.chars().any(|c| matches!(c as u32, 0x0900..=0x0D7F | 0x1100..=0x11FF | 0x2600..=0x27BF | 0x2E80..=0xD7FF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x1F000..=0x1FAFF | 0x20000..=0x3FFFF))
}
