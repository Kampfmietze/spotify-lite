//! Alle Texte der Oberfläche, je Sprache eine Datei. Kurz, konkret, normale Satzschreibung, keine Ausrufezeichen.
//! Fehlt irgendwo ein Text, baut das Programm nicht.
use crate::model::Fault;
use serde::{Serialize, Serializer};
use std::sync::atomic::{AtomicU8, Ordering};

macro_rules! texts { ($($n:ident)*) => {
    pub struct Texts { $(pub $n: &'static str,)* }
    #[cfg(test)]
    impl Texts {
        fn all(&self) -> Vec<(&'static str, &'static str)> { vec![$((stringify!($n), self.$n),)*] }
    }
} }
texts! {
    library now home search_title queue recommended devices lyrics colors liked settings language language_auto
    search_hint filter_hint playlists albums artists tracks col_number col_title col_album col_time
    play pause next prev shuffle repeat repeat_one volume mute unmute position
    enqueue add_to_playlist to_album to_artist copy_link open_in_spotify like unlike remove_from_playlist new_playlist rename delete save_item unsave
    pin unpin sort sort_spotify sort_name sort_creator sort_own
    create cancel save close back forward retry minimize maximize restore refresh load_more loading later done continue_ copy sign_in sign_out
    playlist_name delete_playlist_ask recent top_artists top_tracks empty_list_title searched no_results_title home_title fault_title not_available_title this_device
    empty_library empty_filter empty_list empty_liked empty_search empty_queue empty_home nothing_playing queue_note no_devices not_playable
    spotify_credit lyrics_missing lyrics_instrumental lyrics_source lyrics_follow
    colors_cover colors_own intensity hue saturation light_1 light_2 light_3 accent accent_from_cover take_from_cover combo_name see_through calm calm_wait calm_light
    preset_night preset_ember preset_moss preset_sea preset_berry preset_smoke
    level_off level_soft level_normal level_strong level_medium level_max
    setup_title setup_1 setup_2 setup_3 change_key open_dashboard open_soloist soloist_key download_soloist
    setup_1_text setup_wait_browser setup_2_text setup_2_key setup_3_text setup_wait_pair setup_paired
    link_copied added_to_queue added_to_playlist tracks_one tracks_many selected percent seconds_one seconds_many expires_today expires_tomorrow expires_days no_results
    offline throttled server signed_out needs_premium not_available no_device soloist_missing soloist_expired not_paired crashed lyrics_offline other
    e_unreadable e_locked e_client_unknown e_refused e_client_missing e_client_invalid e_random e_timeout e_not_saved e_port e_denied
    e_scope e_device e_access e_gone e_code e_no_list e_created e_name e_key e_key_save e_soloist_off e_archive
    update_ready restart
    web_done web_failed web_foreign web_unknown
}
// In jeder Sprache gleich
pub const APP: &str = "Spotify Lite";
pub const CLIENT_ID: &str = "Client ID";
pub const SETUP_REDIRECT: &str = "http://127.0.0.1:8898/callback";
pub const CALM_3: &str = "3 s";
pub const CALM_10: &str = "10 s";
pub const CALM_30: &str = "30 s";

/// Je Zeile: Name im Programm, Datei, Kürzel, Sprachnummer von Windows, eigener Name.
macro_rules! langs { ($($v:ident $f:ident $code:literal $win:literal $name:literal;)*) => {
    $(mod $f;)*
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Lang { $($v,)* }
    impl Lang {
        /// In der Reihenfolge der Auswahl
        pub const ALL: &[Self] = &[$(Self::$v,)*];
        pub fn code(self) -> &'static str { match self { $(Self::$v => $code,)* } }
        /// So nennt sich die Sprache selbst.
        pub fn name(self) -> &'static str { match self { $(Self::$v => $name,)* } }
        fn texts(self) -> &'static Texts { match self { $(Self::$v => &$f::TEXTS,)* } }
        pub fn from_code(s: &str) -> Option<Self> { Self::ALL.iter().copied().find(|l| l.code() == s) }
        /// Aus der Kennung von Windows zählt nur die Sprache, nicht das Land. Was fehlt, wird Englisch.
        pub fn from_windows(id: u16) -> Self { match id & 0x3FF { $($win => Self::$v,)* _ => Self::En } }
    }
} }
langs! {
    Id id "id" 0x21 "Bahasa Indonesia";
    De de "de" 0x07 "Deutsch";
    En en "en" 0x09 "English";
    Es es "es" 0x0A "Español";
    Fr fr "fr" 0x0C "Français";
    It it "it" 0x10 "Italiano";
    Nl nl "nl" 0x13 "Nederlands";
    Pl pl "pl" 0x15 "Polski";
    Pt pt "pt-BR" 0x16 "Português";
    Tr tr "tr" 0x1F "Türkçe";
    Ru ru "ru" 0x19 "Русский";
    Hi hi "hi" 0x39 "हिन्दी";
    Ja ja "ja" 0x11 "日本語";
    Ko ko "ko" 0x12 "한국어";
    Zh zh "zh-Hans" 0x04 "简体中文";
}
impl Lang {
    /// Braucht die großen Ersatzschriften.
    pub fn wide(self) -> bool {
        matches!(self, Self::Hi | Self::Ja | Self::Ko | Self::Zh)
    }
}
impl Serialize for Lang {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.code())
    }
}

static NOW: AtomicU8 = AtomicU8::new(Lang::De as u8);
/// Gilt sofort für die ganze Oberfläche.
pub fn set(l: Lang) {
    NOW.store(l as u8, Ordering::Relaxed);
}
pub fn lang() -> Lang {
    Lang::ALL.get(usize::from(NOW.load(Ordering::Relaxed))).copied().unwrap_or(Lang::En)
}
/// Die Texte der gewählten Sprache
pub fn t() -> &'static Texts {
    lang().texts()
}
/// Setzt den Wert an die Stelle von `{}`.
pub fn fill(s: &str, v: impl std::fmt::Display) -> String {
    s.replacen("{}", &v.to_string(), 1)
}

pub fn fault(f: &Fault) -> String {
    let t = t();
    match f {
        Fault::Offline => t.offline.into(),
        Fault::Throttled(s) => fill(t.throttled, seconds(*s)),
        Fault::Server => t.server.into(),
        Fault::SignedOut => t.signed_out.into(),
        Fault::NeedsPremium => t.needs_premium.into(),
        Fault::NotAvailable => t.not_available.into(),
        Fault::NoDevice => t.no_device.into(),
        Fault::SoloistMissing => t.soloist_missing.into(),
        Fault::SoloistExpired => t.soloist_expired.into(),
        Fault::SoloistNotPaired => t.not_paired.into(),
        Fault::SoloistCrashed => t.crashed.into(),
        Fault::LyricsOffline => t.lyrics_offline.into(),
        Fault::Other(s) => fill(t.other, s),
    }
}
pub fn seconds(s: u32) -> String {
    fill(if s == 1 { t().seconds_one } else { t().seconds_many }, s)
}
pub fn soloist_expires(days: u32) -> String {
    match days {
        0 => t().expires_today.into(),
        1 => t().expires_tomorrow.into(),
        d => fill(t().expires_days, d),
    }
}
pub fn percent(v: u8) -> String {
    fill(t().percent, v)
}
pub fn no_results(q: &str) -> String {
    fill(t().no_results, q.trim())
}
pub fn track_count(n: u32) -> String {
    fill(if n == 1 { t().tracks_one } else { t().tracks_many }, n)
}
pub fn selected(n: usize) -> String {
    fill(t().selected, n)
}
/// 3:42 oder 1:02:07
pub fn time(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jede_sprache_ist_vollstaendig() {
        let de = Lang::De.texts().all();
        for (i, l) in Lang::ALL.iter().enumerate() {
            assert_eq!(*l as usize, i);
            assert_eq!(Lang::from_code(l.code()), Some(*l));
            for ((name, text), (_, german)) in l.texts().all().into_iter().zip(&de) {
                assert!(!text.trim().is_empty() && text.trim() == text, "{l:?} {name}");
                assert_eq!(text.matches("{}").count(), german.matches("{}").count(), "{l:?} {name}");
            }
        }
    }
    #[test]
    fn windows_gibt_die_sprache_vor() {
        let of = Lang::from_windows;
        assert_eq!(
            [of(0x0407), of(0x0C07), of(0x0409), of(0x0416), of(0x0804)],
            [Lang::De, Lang::De, Lang::En, Lang::Pt, Lang::Zh]
        );
        assert_eq!(of(0x041D), Lang::En, "Schwedisch gibt es nicht");
    }
}
